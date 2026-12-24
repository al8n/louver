use super::*;
use std::{collections::BTreeSet, vec::Vec};

#[test]
fn every_parameter_stands_in_a_field_and_every_shared_input_is_there() {
  fn used(of: Of, seen: &mut BTreeSet<u8>) {
    match of {
      Of::Param(n) | Of::List(n) => {
        seen.insert(n);
      }
      Of::Shared(SharedOf { name, args }) => {
        let input = inputs().iter().find(|i| i.name() == name).expect(name);
        assert_eq!(args.len(), input.params().len(), "{name}");
        args.iter().for_each(|a| used(*a, seen));
      }
      _ => {}
    }
  }
  for i in inputs() {
    let mut seen = BTreeSet::new();
    i.fields().for_each(|f| used(f.of(), &mut seen));
    assert!(
      seen.iter().copied().eq(0..i.params().len() as u8),
      "{}",
      i.name()
    );
  }
}

#[test]
fn the_inputs_are_sorted_and_each_field_stands_once() {
  let names: Vec<_> = inputs().iter().map(Input::name).collect();
  assert_eq!(
    names,
    [
      "Each",
      "EachOrNull",
      "Equal",
      "EqualOrNull",
      "Flags",
      "FlagsOrNull",
      "Items",
      "ItemsOrNull",
      "Matching",
      "MatchingOrNull",
      "Ordered",
      "OrderedOrNull",
      "Span",
      "Stretch",
      "StretchOrNull",
      "Textual",
      "TextualOrNull",
      "To"
    ]
  );
  assert!(names.is_sorted());
  for i in inputs() {
    assert_eq!(
      i.fields()
        .map(InputField::wire)
        .collect::<BTreeSet<_>>()
        .len(),
      i.fields().count(),
      "{}",
      i.name()
    );
  }
}

#[test]
fn a_twin_is_its_input_with_the_tests_on_null_in_front() {
  let find = |name: &str| inputs().iter().find(|i| i.name() == name);
  let mut twins = 0;
  for twin in inputs() {
    let Some(one) = twin.name().strip_suffix("OrNull") else {
      continue;
    };
    let one = find(one).expect(one);
    let front: Vec<_> = twin
      .fields()
      .take(twin.fields().count() - one.fields().count())
      .map(InputField::wire)
      .collect();
    let has_eq = one.fields().any(|f| f.wire() == "eq");
    assert_eq!(
      front,
      if has_eq {
        &["isNull", "differsFrom"][..]
      } else {
        &["isNull"]
      },
      "{}",
      twin.name()
    );
    assert!(
      twin.fields().skip(front.len()).eq(one.fields()) && twin.params() == one.params(),
      "{}",
      twin.name()
    );
    twins += 1;
  }
  assert_eq!(twins, 8);
  assert!(find("SpanOrNull").is_none() && find("ToOrNull").is_none());
}

#[test]
fn the_fields_are_those_of_the_table() {
  let wire = |name: &str| {
    inputs()
      .iter()
      .find(|i| i.name() == name)
      .unwrap()
      .fields()
      .map(InputField::wire)
      .collect::<Vec<_>>()
      .join(" ")
  };
  assert_eq!(wire("Equal"), "eq ne in notIn");
  assert_eq!(wire("Ordered"), "eq ne in notIn lt le gt ge");
  assert_eq!(
    wire("Textual"),
    "eq ne in notIn lt le gt ge startsWith endsWith contains asciiCi"
  );
  assert_eq!(
    wire("Matching"),
    "eq ne in notIn lt le gt ge startsWith endsWith contains asciiCi matches"
  );
  assert_eq!(wire("Flags"), "eq ne in notIn hasAll hasAny hasNone");
  assert_eq!(wire("Stretch"), "overlaps encloses enclosedBy");
  assert_eq!(wire("Each"), "any all none isEmpty count");
  assert_eq!(
    wire("Items"),
    "has hasAll hasAny withinSet any all none isEmpty count"
  );
  assert_eq!(wire("To"), "is isFound");
  assert_eq!(wire("Span"), "start end");
  assert_eq!(
    wire("TextualOrNull"),
    "isNull differsFrom eq ne in notIn lt le gt ge startsWith endsWith contains asciiCi"
  );
  assert_eq!(
    wire("ItemsOrNull"),
    "isNull has hasAll hasAny withinSet any all none isEmpty count"
  );
  assert!(
    inputs()
      .iter()
      .flat_map(Input::fields)
      .all(|f| f.needed() == (f.wire() == "start" || f.wire() == "end"))
  );
  // the one place where two inputs give one field another meaning: a mask, and a list of elements
  let of = |i: &str, f: &str| {
    inputs()
      .iter()
      .find(|x| x.name() == i)
      .unwrap()
      .fields()
      .find(|x| x.rust() == f)
      .unwrap()
      .of()
  };
  assert_eq!(
    (
      of("Flags", "has_all"),
      of("Items", "has_all"),
      of("Items", "any"),
      of("Each", "any")
    ),
    (Of::Param(0), Of::List(0), Of::Param(1), Of::Param(0))
  );
  assert_eq!(
    (of("Each", "count"), of("Stretch", "overlaps")),
    (
      Of::Shared(SharedOf::new("Ordered", &[Of::Int])),
      Of::Shared(SharedOf::new("Span", &[Of::Param(0)]))
    )
  );
}

#[test]
fn a_name_on_the_wire_is_the_rust_name_in_camel_case() {
  let camel = |rust: &str| {
    let mut up = false;
    rust
      .chars()
      .filter_map(|c| {
        if c == '_' {
          up = true;
          None
        } else if core::mem::take(&mut up) {
          Some(c.to_ascii_uppercase())
        } else {
          Some(c)
        }
      })
      .collect::<std::string::String>()
  };
  for f in inputs().iter().flat_map(Input::fields) {
    assert_eq!(
      f.wire(),
      if f.rust() == "is_in" {
        "in".into()
      } else {
        camel(f.rust())
      }
    );
  }
  let words: Vec<_> = WORDS.iter().map(|w| (w.name(), w.values())).collect();
  assert_eq!(
    words,
    [
      ("Direction", &[("Asc", "ASC"), ("Desc", "DESC")][..]),
      ("Nulls", &[("First", "FIRST"), ("Last", "LAST")])
    ]
  );
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[test]
fn a_schema_text_comes_from_the_facts() {
  use std::{borrow::ToOwned, format, string::String};

  fn text(of: Of, params: &[&str], needed: bool) -> String {
    let t = match of {
      Of::Param(n) => params[n as usize].to_owned(),
      Of::List(n) => format!("[{}!]", params[n as usize]),
      Of::Text => "String".into(),
      Of::Flag => "Boolean".into(),
      Of::Int => "Int".into(),
      Of::Shared(SharedOf { name, args }) => format!(
        "{name}<{}>",
        args
          .iter()
          .map(|a| text(*a, params, false))
          .collect::<Vec<_>>()
          .join(", ")
      ),
    };
    if needed { format!("{t}!") } else { t }
  }
  let print = |name: &str| {
    let i = inputs().iter().find(|i| i.name() == name).unwrap();
    format!(
      "input {}<{}> {{ {} }}",
      i.name(),
      i.params().join(", "),
      i.fields()
        .map(|f| format!("{}: {}", f.wire(), text(f.of(), i.params(), f.needed())))
        .collect::<Vec<_>>()
        .join(", ")
    )
  };
  assert_eq!(
    print("Equal"),
    "input Equal<T> { eq: T, ne: T, in: [T!], notIn: [T!] }"
  );
  assert_eq!(print("Span"), "input Span<T> { start: T!, end: T! }");
  assert_eq!(
    print("Each"),
    "input Each<F> { any: F, all: F, none: F, isEmpty: Boolean, count: Ordered<Int> }"
  );
  assert_eq!(
    print("StretchOrNull"),
    "input StretchOrNull<T> { isNull: Boolean, overlaps: Span<T>, encloses: Span<T>, enclosedBy: Span<T> }"
  );
}

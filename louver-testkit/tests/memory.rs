//! What is made in the memory of a caller's allocator, as another crate makes it: a thing is whole,
//! or it says that the memory ran out. The counts are those of a target with 64 bits and atomics: there
//! thirty bytes lie in the handle, and a longer text can be shared.
//!
//! case_a_text_of_the_heap: E0277, "`String` cannot be made in the memory of `&Metered`"
//! case_a_catch_all_of_the_heap: E0277, "a catch-all of `String` cannot be made in the memory of `&Metered`"
//! case_a_codec_for_the_heap: E0277, "`Grade` cannot be made in the memory of `&Metered`"
//! case_rows_of_another_entity: E0271, "`<Issue as Row>::Entity == Project`"
//! case_metadata_on_rows_of_another_entity: E0271, "`<Issue as Row>::Entity == Issue`"
#![allow(unexpected_cfgs)]

use louver::{enums::*, guard::Ready, kind, ops, path::Maybe, *};
use louver_testkit::memory::{Metered, whole_or_out_of_memory};
use packvec::Utf8Bytes;
use std::{
  alloc::{Allocator, Global},
  fmt::Debug,
};

/// Longer than the thirty bytes that packvec keeps in the handle.
const LONG: &str = "a title that does not lie in the handle";

// ---- values
/// It owns no memory, so it is made in every one.
#[derive(Debug, PartialEq)]
enum State {
  Open,
  Done,
}

static STATE: EnumMeta =
  EnumMeta::by_name("state", &[EnumValue::new("open"), EnumValue::new("done")]);

impl Scalar for State {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;

  fn lower(v: &Self) -> &str {
    match v {
      Self::Open => "open",
      Self::Done => "done",
    }
  }
}

impl<A> LiftIn<A> for State {
  fn lift_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
    match STATE.lift(v)? {
      Meant::Value(0) => Ok(Self::Open),
      _ => Ok(Self::Done),
    }
  }
}

/// Its catch-all is made where the value is made.
#[derive(Debug, PartialEq)]
enum Label<T> {
  Bug,
  Other(T),
}

static LABEL: EnumMeta =
  EnumMeta::by_name("label", &[EnumValue::new("bug")]).with_unknown::<String>();

impl<T: Unknown> Scalar for Label<T> {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;

  fn lower(v: &Self) -> &str {
    match v {
      Self::Bug => "bug",
      Self::Other(other) => match other.held() {
        Held::Name(name) => name,
        _ => NO_NAME,
      },
    }
  }
}

impl<T: UnknownIn<A>, A> LiftIn<A> for Label<T> {
  fn lift_in(v: ValueRef<'_>, alloc: &A) -> Result<Self, BadValue> {
    match LABEL.lift(v)? {
      Meant::Unknown(Held::Name(name)) => T::from_name_in(name, alloc)?
        .map(Self::Other)
        .ok_or(BadValue::Unknown(&LABEL)),
      _ => Ok(Self::Bug),
    }
  }
}

/// A codec that knows of no memory but the heap.
#[derive(Debug, PartialEq)]
struct Grade(i64);

impl Scalar for Grade {
  type Value = Self;
  type Kind = kind::Number;
  type Ops = ops::Ordered;

  fn lower(v: &Self) -> Number<'_> {
    i64::lower(&v.0)
  }
}

impl Lift for Grade {
  fn lift(v: ValueRef<'_>) -> Result<Self, BadValue> {
    i64::lift(v).map(Self)
  }
}

/// How `K` prints a value that it makes there.
fn made<K: LiftIn<A, Value: Debug>, A>(v: ValueRef<'_>, alloc: &A) -> String {
  format!("{:?}", K::lift_in(v, alloc))
}

#[test]
fn a_value_is_whole_or_out_of_memory() {
  let text = ValueRef::Text(LONG);
  let bytes = ValueRef::Bytes(LONG.as_bytes());
  let asked = [
    whole_or_out_of_memory(|a| made::<Utf8Bytes<&Metered>, _>(text, &a)),
    whole_or_out_of_memory(|a| made::<Blob<&Metered>, _>(bytes, &a)),
    whole_or_out_of_memory(|a| made::<Label<Utf8Bytes<&Metered>>, _>(text, &a)),
    // on the program's heap, beside it
    whole_or_out_of_memory(|_| made::<String, _>(text, &Global)),
    whole_or_out_of_memory(|_| made::<Label<String>, _>(text, &Global)),
    // what is short lies in the handle, and what owns no memory asks for none
    whole_or_out_of_memory(|a| made::<Utf8Bytes<&Metered>, _>(ValueRef::Text(&LONG[..30]), &a)),
    whole_or_out_of_memory(|a| made::<State, _>(ValueRef::Text("done"), a)),
    whole_or_out_of_memory(|a| made::<i64, _>(ValueRef::Number(Number::int(7)), a)),
  ];
  assert_eq!(asked, [1, 1, 1, 0, 0, 0, 0, 0]);
  #[cfg(case_a_text_of_the_heap)]
  made::<String, &Metered>(text, &&Metered::granting_all());
  #[cfg(case_a_catch_all_of_the_heap)]
  made::<Label<String>, &Metered>(text, &&Metered::granting_all());
  #[cfg(case_a_codec_for_the_heap)]
  made::<Grade, &Metered>(text, &&Metered::granting_all());
}

#[test]
fn a_number_is_whole_or_out_of_memory() {
  let digits = "1234567890".repeat(12);
  let kept = NumberBuf::parse(&digits, 200).unwrap();
  let long = kept.as_number();
  // how it prints, down to the digits, which `Debug` keeps to itself
  let said = |n: Result<NumberBuf<&Metered>, BadValue>, want: Number<'_>| {
    n.map_or_else(
      |why| format!("{why:?}"),
      |n| format!("{}", n.as_number() == want),
    )
  };
  let out = |_| BadValue::OutOfMemory;
  let read = whole_or_out_of_memory(|a| match NumberBuf::parse_in(&digits, 200, a) {
    Ok(n) => said(Ok(n), long),
    Err(why) => format!("{why:?}"),
  });
  let copied = whole_or_out_of_memory(|a| said(NumberBuf::keep_in(long, a).map_err(out), long));
  // a coefficient that grows, one that is cut, and one that needs no other scale
  let fitted = [(0, 40), (9, 0), (4, 4)].map(|(from, to)| {
    whole_or_out_of_memory(|a| {
      let of = Holds::decimal(400, to);
      match long.over(from).fit_in(of, a) {
        Ok(Fit::Exact(n)) => format!("{}", n.as_number() == long.over(from)),
        Ok(Fit::Between(n)) => format!("between, {}", n.as_number() < long.over(from)),
        fit => format!("{fit:?}"),
      }
    })
  });
  assert!(read > 0 && copied > 0 && fitted.iter().all(|n| *n > 0));
  // a number of thirty bytes lies in the handle
  let short = Number::int(i128::MIN);
  let asked = whole_or_out_of_memory(|a| said(NumberBuf::keep_in(short, a).map_err(out), short));
  assert_eq!(asked, 0);
}

#[test]
fn on_the_heap_both_forms_of_a_codec_say_the_same() {
  fn both<K: LiftIn<Global, Value: Debug>>(v: ValueRef<'_>) {
    assert_eq!(format!("{:?}", K::lift(v)), made::<K, _>(v, &Global));
    let read = (K::read(v), K::read_in(v, &Global));
    assert_eq!(format!("{:?}", read.0), format!("{:?}", read.1));
  }
  for v in [
    ValueRef::Text(LONG),
    ValueRef::Text("done"),
    ValueRef::Text("7.0"),
    ValueRef::Bytes(b"done"),
    ValueRef::Number(Number::int(7)),
  ] {
    both::<String>(v);
    both::<Utf8Bytes>(v);
    both::<Blob>(v);
    both::<State>(v);
    both::<Label<String>>(v);
    both::<i64>(v);
    both::<char>(v);
    both::<f64>(v);
  }
  // whoever writes the plain form alone has no other
  assert_eq!(Grade::lift(ValueRef::Number(Number::int(7))), Ok(Grade(7)));
}

// ---- rows
/// A row whose text lies in the memory of `A`. The metadata stand at the default, once.
struct Project<A: Allocator = Global> {
  id: i64,
  name: Utf8Bytes<A>,
}

struct Issue {
  id: i64,
  project_id: Option<i64>,
}

impl Project {
  const ID: Path<Project, i64> = Path::new(0);
  const NAME: Path<Project, Utf8Bytes> = Path::new(1);
  const ISSUES: Link<Project, Issue, Many> =
    Link::join(0, "issues", &[pair(Project::ID, Issue::PROJECT_ID)]);
}

impl Issue {
  const ID: Path<Issue, i64> = Path::new(0);
  const PROJECT_ID: Path<Issue, i64, Maybe> = Path::new(1);
}

impl<A: Allocator> Row for Project<A> {
  type Entity = Project;

  fn cell(&self, member: u16) -> Cell<'_> {
    match member {
      0 => Cell::Value(i64::lower(&self.id).into()),
      1 => Cell::Value(self.name.as_str().into()),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Row for Issue {
  #[cfg(not(case_metadata_on_rows_of_another_entity))]
  type Entity = Self;
  #[cfg(case_metadata_on_rows_of_another_entity)]
  type Entity = Project;

  fn cell(&self, member: u16) -> Cell<'_> {
    match (member, &self.project_id) {
      (0, _) => Cell::Value(i64::lower(&self.id).into()),
      (1, Some(id)) => Cell::Value(i64::lower(id).into()),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Members for Project {
  type Guarding = Ready;
  const PARTS: Parts = Parts::new(
    "Project",
    &[Project::ID.named("id"), Project::NAME.named("name")],
    &[Project::ISSUES.raw()],
  );
}

impl Entity for Project {
  type Key = i64;
  type KeyPaths = (Path<Project, i64>,);
  const KEY: Self::KeyPaths = (Project::ID,);
}

impl Members for Issue {
  type Guarding = Ready;
  const PARTS: Parts = Parts::new(
    "Issue",
    &[Issue::ID.named("id"), Issue::PROJECT_ID.named("project_id")],
    &[],
  );
}

impl Entity for Issue {
  type Key = i64;
  type KeyPaths = (Path<Issue, i64>,);
  const KEY: Self::KeyPaths = (Issue::ID,);
}

/// Three rows, and two of them are the same.
fn projects<A: Allocator + Clone>(alloc: A) -> [Project<A>; 3] {
  [7, 8, 7].map(|id| Project {
    id,
    name: Utf8Bytes::try_copy_from_str_in(LONG, alloc.clone()).unwrap(),
  })
}

#[test]
fn a_relation_leads_on_from_rows_in_any_memory() {
  let (memory, here) = (Metered::granting_all(), projects(Global));
  let there = projects(&memory);
  assert_eq!(memory.asked(), 3);
  let asked: [Request<Issue>; 2] = [
    Request::targets(Project::ISSUES, &here),
    Request::targets(Project::ISSUES, &there),
  ];
  let said = asked.map(|r| format!("{r:?}"));
  assert!(said[0] == said[1] && said[0].contains("len: 2"), "{said:?}");
  #[cfg(case_rows_of_another_entity)]
  let _: Request<Issue> = Request::targets(
    Project::ISSUES,
    &[Issue {
      id: 1,
      project_id: None,
    }],
  );
}

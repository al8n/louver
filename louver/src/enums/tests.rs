use crate::{
  enums::{EnumValue, Meant, NO_NAME},
  fixture::*,
  *,
};
use std::format;

#[test]
fn an_enum_keeps_a_value_that_it_does_not_know() {
  // by number: stored, found, and read as known by the build that knows it
  let v = old::Numbered::Other(2);
  assert_eq!(
    (
      old::Numbered::storable(&v),
      ValueRef::from(old::Numbered::lower(&v)),
      old::Numbered::lift(n(2, 0)),
      new::Numbered::lift(n(2, 0))
    ),
    (Ok(()), n(2, 0), Ok(v.clone()), Ok(new::Numbered::Done))
  );
  // by name, a name in the catch-all: the same
  heap! {
    let (v, done) = (old::HeldName::Other("done".into()), ValueRef::Text("done"));
    assert_eq!((old::HeldName::storable(&v), old::HeldName::lower(&v)), (Ok(()), "done"));
    assert_eq!((old::HeldName::lift(done), new::HeldName::lift(done)), (Ok(v.clone()), Ok(new::HeldName::Done)));
  }
  // by name, a number in the catch-all: refused by name, and never a silent digit
  assert_eq!(
    (
      old::Name::storable(&old::Name::Other(2)),
      old::Name::storable(&old::Name::Todo)
    ),
    (Err(Unstorable::new("name", 2)), Ok(()))
  );
  assert_eq!(
    format!("{}", Unstorable::new("name", 2)),
    "`name` is stored by name, and its unknown value 2 has none"
  );
  assert_eq!(
    old::Name::lift(ValueRef::Text("done")),
    Err(BadValue::Unknown(old::Name::META))
  );
  // the names are asked once: a catch-all that holds numbers is never handed one
  let done = ValueRef::Text("done");
  assert_eq!(
    [old::Name::META.lift(done), old::Name::META.read(done)],
    [Err(BadValue::Unknown(old::Name::META)); 2]
  );
  // in memory such a value is not `todo`, and no name is it
  let low = old::Name::lower(&old::Name::Other(2));
  assert!(low == NO_NAME && low != "2" && low != "done" && !low.is_empty());
  assert!(
    std::panic::catch_unwind(|| EnumMeta::by_name(
      "state",
      const { &[EnumValue::new("a"), EnumValue::new(NO_NAME)] }
    ))
    .is_err()
  );
}

#[test]
fn opening_an_enum_changes_no_stored_value() {
  assert_eq!(
    [Closed::lower(&Closed::Todo), Closed::lower(&Closed::Done)],
    [
      new::Name::lower(&new::Name::Todo),
      new::Name::lower(&new::Name::Done)
    ]
  );
  heap! {
    let held = [new::HeldName::lower(&new::HeldName::Todo), new::HeldName::lower(&new::HeldName::Done)];
    assert_eq!([Closed::lower(&Closed::Todo), Closed::lower(&Closed::Done)], held);
  }
  assert_eq!(
    [ClosedNumber::Todo, ClosedNumber::Done].map(|v| ClosedNumber::lower(&v).coefficient()),
    [new::Numbered::Todo, new::Numbered::Done].map(|v| new::Numbered::lower(&v).coefficient())
  );
  assert_eq!(
    (Closed::HOLDS, ClosedNumber::HOLDS),
    (new::Name::HOLDS, new::Numbered::HOLDS)
  );
}

#[test]
fn an_open_enum_is_read_exactly_and_a_closed_one_in_any_case() {
  let t = ValueRef::Text;
  assert_eq!(
    [
      Closed::read(t("DONE")),
      Closed::read(t("done")),
      Closed::lift(t("done")),
      Closed::lift(t("DONE")),
      Closed::read(t("dönE"))
    ],
    [
      Ok(Closed::Done),
      Ok(Closed::Done),
      Ok(Closed::Done),
      Err(BadValue::Unknown(Closed::META)),
      Err(BadValue::Unknown(Closed::META))
    ]
  );
  // or `Done` would never again ask for the rows that hold `Done`
  heap! {
    assert_eq!(new::HeldName::read(t("Done")), Ok(new::HeldName::Other("Done".into())));
    assert_eq!(new::HeldName::read(t("done")), Ok(new::HeldName::Done));
  }
  // an enum by number is asked for by its names too, since those are what a client is told
  assert_eq!(
    [
      ClosedNumber::read(t("Done")),
      ClosedNumber::read(n(20, 1)),
      ClosedNumber::read(n(3, 0)),
      ClosedNumber::read(n(15, 1)),
      ClosedNumber::lift(t("done"))
    ],
    [
      Ok(ClosedNumber::Done),
      Ok(ClosedNumber::Done),
      Err(BadValue::Unknown(ClosedNumber::META)),
      Err(BadValue::Unknown(ClosedNumber::META)),
      Err(BadValue::Kind(BadKind::new(
        KindName::Number,
        KindName::Text
      )))
    ]
  );
  assert_eq!(
    [
      new::Numbered::read(t("done")),
      new::Numbered::read(t("DONE")),
      new::Numbered::lift(n(-1, 0)),
      new::Numbered::lift(n(1 << 32, 0)),
      new::Numbered::lift(n(u32::MAX as i128, 0))
    ],
    [
      Ok(new::Numbered::Done),
      Err(BadValue::Unknown(new::Numbered::META)),
      Err(BadValue::Range),
      Err(BadValue::Range),
      Ok(new::Numbered::Other(u32::MAX))
    ]
  );
  // one stored by name never takes a number, which it could not store
  assert_eq!(
    [new::Name::read(n(2, 0)).err(), Closed::read(n(2, 0)).err()],
    [Some(BadValue::Kind(BadKind::new(
      KindName::Text,
      KindName::Number
    ))); 2]
  );
  assert_eq!(
    format!("{}", Closed::read(t("gone")).unwrap_err()),
    "no value of `closed`, which has `todo`, `done`"
  );
  // two names that differ in case alone: the exact one first
  const TWO: &EnumMeta = &EnumMeta::by_name("two", &[EnumValue::new("a"), EnumValue::new("A")]);
  assert_eq!(
    [TWO.read(t("A")), TWO.read(t("a"))],
    [Ok(Meant::Value(1)), Ok(Meant::Value(0))]
  );
  let was = EnumMeta::by_name(
    "state",
    const { &[EnumValue::new("open").with_was(&["new"])] },
  )
  .with_was(&["phase"]);
  assert_eq!(
    (
      was.was(),
      was.values()[0].was(),
      was.is_open(),
      was.is_by_number()
    ),
    (&["phase"][..], &["new"][..], false, false)
  );
}

use crate::{
  enums::{Held, Meant},
  fixture::*,
  *,
};
use core::cmp::Ordering;
use std::format;

#[test]
fn values_of_two_kinds_are_neither_equal_nor_ordered() {
  for (i, a) in ONE_OF_EACH.iter().enumerate() {
    for (j, b) in ONE_OF_EACH.iter().enumerate() {
      assert_eq!(
        (a.partial_cmp(b), a == b),
        ((i == j).then_some(Ordering::Equal), i == j)
      )
    }
  }
  assert_eq!(ValueRef::from(7u8), n(70, 1));
}

#[test]
fn no_message_shows_a_value() {
  let shown = format!(
    "{:?}",
    [
      ValueRef::Number(Number::int(77777)),
      ValueRef::Float(77777.0),
      ValueRef::Text("77777"),
      ValueRef::Bytes(b"77777"),
      ValueRef::Time(Nanos::new(77777))
    ]
  );
  assert_eq!(
    shown,
    "[Number(..), Float(..), Text(..), Bytes(..), Time(..)]"
  );
  heap! {
    let kept = NumberBuf::parse("77777", 9).unwrap();
    let shown = format!("{kept:?} {:?} {:?}", kept.as_number(), kept.as_number().fit(Holds::signed(64)).unwrap());
    assert_eq!(shown, "NumberBuf(..) Number(..) Exact(NumberBuf(..))");
  }
  let shown = format!(
    "{:?} {:?} {:?}",
    Meant::Unknown(Held::Name("77777")),
    Held::Number(77777),
    Unstorable::new("state", 77777)
  );
  assert_eq!(
    shown,
    "Unknown(Name(..)) Number(..) Unstorable { of: \"state\", .. }"
  );
  assert_eq!(
    [
      i64::read(ValueRef::Text("77777x")).unwrap_err(),
      u8::read(ValueRef::Text("77777")).unwrap_err(),
      bool::lift(n(77777, 0)).unwrap_err()
    ]
    .map(|e| format!("{e}")),
    [
      "a plain decimal number is wanted",
      "outside what the type holds",
      "a bool is wanted, and this is a number"
    ]
  );
}

#[test]
fn a_borrowed_value_crosses_threads() {
  fn sent<T: Send + Sync>() {}
  sent::<ValueRef<'_>>();
  sent::<Number<'_>>();
  sent::<BadValue>();
  heap! { sent::<NumberBuf>() }
  assert!(
    size_of::<ValueRef<'_>>() <= 64,
    "{}",
    size_of::<ValueRef<'_>>()
  );
}

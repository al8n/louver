use super::*;
use crate::{FieldPath, fixture::entities::*};
use std::{boxed::Box, format};

#[test]
fn a_row_gives_what_its_type_says() {
  let mut dice = Dice(1);
  dice.of::<Project>(50).iter().for_each(agrees);
  dice.of::<Issue>(200).iter().for_each(agrees);
  dice.of::<User>(50).iter().for_each(agrees);
  dice.of::<Desk>(50).iter().for_each(agrees);
  dice.of::<Label>(50).iter().for_each(agrees);
  dice.of::<Note>(50).iter().for_each(agrees);
}

/// The check itself, held against a `Row` that breaks its word.
#[test]
#[should_panic(expected = "Loose.n is never null")]
fn a_row_that_breaks_its_word_is_found() {
  let of = Loose { n: Shaky(-1) };
  agrees(&Strange {
    of,
    ..Strange::default()
  })
}

#[test]
fn a_type_is_known_by_its_id_and_not_by_an_address() {
  let (here, there) = (
    Meta::of::<Issue>(),
    &*Box::leak(Box::new(Meta::of::<Issue>().again())),
  );
  assert!(!core::ptr::eq(here, there));
  assert_eq!(here, there);
  assert_ne!(here, Meta::of::<Project>());
  let way = Steps::one(Hop::Relation(0));
  assert_eq!(FieldPath::new(here, way), FieldPath::new(there, way));
  assert_eq!(format!("{here:?}"), "Meta(\"Issue\")");
}

#[test]
fn a_guard_is_made_from_its_own_context_alone() {
  let made = |of: &'static Meta, by: &dyn Any| of.guard_fn().map(|f| f(by));
  let by = Viewer { tenant: 7 };
  let tenant = made(Meta::of::<Issue>(), &by).unwrap().unwrap();
  assert_eq!(
    format!("{tenant:?}"),
    "[In(Member([Member(2)]), [Number(..)])]"
  );
  assert!(made(Meta::of::<Issue>(), &7i64).unwrap().is_none());
  assert!(made(Meta::of::<Label>(), &by).is_none());
  assert!(made(Meta::of::<Place>(), &by).is_none());
  let guarded = [
    Meta::of::<Issue>(),
    Meta::of::<Label>(),
    Meta::of::<Place>(),
  ];
  assert_eq!(guarded.map(Meta::is_guarded), [true, false, false]);
}

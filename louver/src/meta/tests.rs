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
  let made = |of: &'static Meta, by: &dyn Any| of.guard_fn().map(|f| f(by, &std::alloc::Global));
  let by = Viewer { tenant: 7 };
  let Some(Some(MadeGuard::Heap(tenant))) = made(Meta::of::<Issue>(), &by) else {
    panic!()
  };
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

#[test]
fn a_walk_says_so_where_it_cannot_note_every_type() {
  let asked = core::cell::Cell::new(0);
  let none = |_: &'static Meta| {
    asked.set(asked.get() + 1);
    false
  };
  // with the innermost they are 64, and then 65
  let most = Meta::of::<SixtyThree<Place>>().any_within(none);
  assert_eq!((most, asked.get()), (Some(false), 64));
  assert_eq!(
    Meta::of::<Around<SixtyThree<Place>>>().any_within(none),
    None
  );
  // one that holds itself has an end
  asked.set(0);
  assert_eq!(Meta::of::<Note>().any_within(none), Some(false));
  assert!(asked.get() < 9);
}

/// Where a catch-all holds names, that text is one of them. Where it holds numbers, it stands for
/// one that has no name.
#[test]
fn a_name_that_a_catch_all_holds_has_a_form() {
  use crate::{ValueRef, enums::NO_NAME, fixture::new};
  let said = |m: MemberMeta| m.lacks_form(ValueRef::Text(NO_NAME));
  let held = Path::<Issue, new::HeldName>::new(0).named("held");
  assert_eq!(said(held), None);
  let state = Path::<Issue, State>::new(0).named("state");
  assert_eq!(said(state), Some("state"));
}

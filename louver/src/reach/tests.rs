use super::*;
use crate::fixture::entities::*;
use std::{boxed::Box, format, string::String};

#[test]
fn a_passed_relation_is_known_by_its_place_and_not_by_an_address() {
  let there = &*Box::leak(Box::new(Meta::of::<Issue>().again()));
  let reach = |of, n| Reach::new(of, Steps::one(Hop::Relation(n))).unwrap();
  let here = Meta::of::<Issue>();
  assert_eq!(reach(here, 0), reach(there, 0));
  assert_ne!(reach(here, 0), reach(here, 1));
  assert_ne!(reach(here, 0), reach(Meta::of::<Project>(), 0));
}

/// A relation as a query passes it, in one line.
fn passed(of: &'static Meta, at: Steps) -> String {
  let r = match Reach::new(of, at) {
    Ok(r) => r,
    Err(why) => return format!("{why}"),
  };
  let list = r.list().map(|at| {
    let holder = if r.raw().is_back() { r.far() } else { of };
    format!(" over {}", FieldPath::new(holder, at))
  });
  format!(
    "{}{:?} -> {}{}: {:?}={:?}",
    of.name(),
    r.prefix(),
    r.far().name(),
    list.unwrap_or_default(),
    r.held(),
    r.named()
  )
}

#[test]
fn a_query_passes_a_relation_from_either_side() {
  let issue = Meta::of::<Issue>();
  let relation = |n| Steps::one(Hop::Relation(n));
  assert_eq!(
    [
      passed(issue, relation(1)),
      passed(issue, relation(2)),
      passed(issue, relation(3)),
      passed(issue, relation(4)),
      passed(issue, relation(5)),
      passed(issue, Issue::TIES.each(Tie::ISSUE).at()),
      passed(issue, Issue::BATCH.to(Batch::LABELS).at()),
      passed(Meta::of::<User>(), relation(2)),
      passed(Meta::of::<User>(), User::WORK.to(Place::KEEPER).at()),
      passed(Meta::of::<Note>(), relation(0)),
    ],
    [
      "Issue[] -> Issue: [[Member(0)], [Member(5)]]=[[Member(0)], [Member(1)]]",
      "Issue[] -> Issue: [[Member(0)], [Member(5)]]=[[Member(0)], [Member(1)]]",
      "Issue[] -> Label over Issue.label_ids: [[]]=[[Member(0)]]",
      "Issue[] -> Issue over Issue.ties: [[Member(0), Member(0)], [Member(0), Member(1)]]=[[Member(0)], [Member(1)]]",
      "Issue[] -> Issue over Issue.ties: [[Member(0), Member(0)], [Member(0), Member(1)]]=[[Member(0)], [Member(1)]]",
      "Issue[Member(7)] -> Issue over Issue.ties: [[Member(0), Member(0)], [Member(0), Member(1)]]=[[Member(0)], [Member(1)]]",
      "Issue[Member(13)] -> Label over Issue.batch.label_ids: [[]]=[[Member(0)]]",
      "User[] -> User: [[Member(4), Member(1)]]=[[Member(0)]]",
      "User[Member(4)] -> User: [[Member(4), Member(1)]]=[[Member(0)]]",
      "Note[] -> Note: [[Member(2)], [Member(0)]]=[[Member(2)], [Member(0)]]",
    ]
  );
  // no relation at the end, none of that number, one beyond another, one beyond two collections
  let none = [
    Steps::NONE,
    Issue::TITLE.at(),
    relation(8),
    relation(0).then(relation(0)),
    Issue::BATCHES.at().then(relation(0)),
  ];
  for at in none {
    let field = FieldPath::new(issue, at);
    assert_eq!(
      Reach::new(issue, at).err(),
      Some(Rejection::NotOne(NotOneRejection::new(field)))
    );
  }
}

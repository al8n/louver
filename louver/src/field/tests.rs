use super::*;
use crate::fixture::entities::*;
use std::format;

#[test]
fn a_way_prints_by_names() {
  let name = |of, at| format!("{}", FieldPath::new(of, at));
  let issue = Meta::of::<Issue>();
  let city = Issue::PROJECT.then(Project::LEAD.then(User::HOME.then(Place::CITY)));
  assert_eq!(name(issue, city.at()), "Issue.project.lead.home.city");
  assert_eq!(name(issue, Steps::NONE), "Issue");
  let beyond = Issue::NO.at().then(Steps::one(Hop::Member(0)));
  assert_eq!(name(issue, beyond), "Issue.no.?");
  assert_eq!(name(issue, Steps::one(Hop::Relation(99))), "Issue.?");
}

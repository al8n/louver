//! What the tests of several modules begin with.
use crate::{
  AskedAs, Guarding, JoinTie, Member, Model, Ops, Pair, ReferenceTie, Relation, Shape, Tie,
};
use std::vec;

fn member(name: &str, rust: &str, said: &str, ops: Ops) -> Member {
  Member::new(name, rust).with_asked(AskedAs::new(said, Shape::One(ops)))
}

/// An entity that is right, with a relation of each sort of number.
pub(crate) fn issue() -> Model {
  let project = Relation::new(
    "project",
    "Project",
    "rows::Project",
    Tie::Reference(ReferenceTie::new(vec!["project_id".into()])),
  )
  .with_asked(true);
  let beside = Relation::new(
    "beside",
    "Issue",
    "rows::Issue",
    Tie::Join(JoinTie::new(vec![Pair::new(
      "project_id",
      "Issue::PROJECT_ID",
    )])),
  );
  Model::entity("Issue", "rows", &["id"], Guarding::Guarded)
    .with_revision(2)
    .with_earlier_name("Ticket".into())
    .with_unique_members(vec!["project_id".into(), "title".into()])
    .with_sort_path(vec!["project".into(), "name".into()])
    .with_member(member("id", "i64", "Int", Ops::Ordered))
    .with_member(member("title", "String", "String", Ops::Textual))
    .with_member(member("not", "i64", "Int", Ops::Equal))
    .with_member(
      Member::new("project_id", "Option<i64>")
        .with_asked(AskedAs::or_null("Int", Shape::One(Ops::Ordered))),
    )
    .with_relation(project)
    .with_relation(beside)
}

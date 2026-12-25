use super::*;
use crate::{FieldPath, fixture::entities::*};
use std::{alloc::Global, format, string::String, vec::Vec};

/// A relation in one line: `<-` is read against the reference, and `!` is what a policy is told.
fn line(link: &RawLink) -> String {
  let near = if link.is_back() {
    link.to()
  } else {
    link.root()
  };
  let pairs = link.pairs().iter().map(|p| {
    assert_eq!(p.op(), PairOp::Same);
    let mine = FieldPath::new(link.root(), link.way().then(p.mine()));
    format!(" {mine}={}", FieldPath::new(link.to(), p.its()))
  });
  format!(
    "{}.{}{} {} {} {}:{}",
    near.name(),
    link.name(),
    if link.is_restricted() { "!" } else { "" },
    if link.is_back() { "<-" } else { "->" },
    if link.is_one() { "one" } else { "many" },
    link.far().name(),
    pairs.collect::<String>()
  )
}

#[test]
fn a_relation_says_what_it_was_told() {
  let of = [
    Meta::of::<Project>(),
    Meta::of::<Issue>(),
    Meta::of::<Desk>(),
    Meta::of::<User>(),
    Meta::of::<Label>(),
    Meta::of::<Note>(),
    Meta::of::<Tie>(),
    Meta::of::<Place>(),
    Meta::of::<Batch>(),
  ];
  let said: Vec<_> = of.iter().flat_map(|m| m.relations()).map(line).collect();
  assert_eq!(
    said,
    [
      "Project.lead -> one User: Project.lead_id=User.id",
      "Project.issues <- many Issue: Issue.project_id=Project.id",
      "Issue.project -> one Project: Issue.project_id=Project.id",
      "Issue.parent -> one Issue: Issue.project_id=Issue.project_id Issue.parent_no=Issue.no",
      "Issue.parts <- many Issue: Issue.project_id=Issue.project_id Issue.parent_no=Issue.no",
      "Issue.labels -> many Label: Issue.label_ids=Label.id",
      "Issue.tied -> many Issue: Issue.ties.key.project_id=Issue.project_id Issue.ties.key.no=Issue.no",
      "Issue.tied_from <- many Issue: Issue.ties.key.project_id=Issue.project_id Issue.ties.key.no=Issue.no",
      "Issue.namesakes -> many User: Issue.title=User.name",
      // an open member beside one that a closed type does not open
      "Issue.named! -> many Label: Issue.title=Label.name",
      // a restricted member beside an open one, whichever way it is read
      "Desk.owner! -> one User: Desk.owner_id=User.id",
      "Desk.twin -> one Desk: Desk.pass=Desk.pass",
      // two restricted ones
      "Desk.owners -> many Desk: Desk.owner_id=Desk.owner_id",
      // a member that follows from a restricted one tells it
      "Desk.marked! -> many User: Desk.mark=User.id",
      "User.desk! <- one Desk: Desk.owner_id=User.id",
      "User.keeps <- many User: User.home.keeper_id=User.id",
      // the composite on the way is restricted
      "User.worked_by! <- many User: User.work.keeper_id=User.id",
      // its own word
      "User.leads <- many Project: Project.lead_id=User.id",
      // and so does one that follows from a composite with a restricted member in it
      "User.towns! -> many User: User.town=User.name",
      // a closed type, and there one that says `open`
      "Label.same! -> many Label: Label.id=Label.id",
      "Label.alike -> many Label: Label.name=Label.name",
      "Label.notes! -> many Note: Label.id=Note.shift.start",
      "Label.spans -> many Label: Label.span=Label.span",
      "Note.alike -> many Note: Note.state=Note.state Note.about=Note.about",
      "Note.as_deep -> many Note: Note.deep=Note.deep",
      // the same from the type that is not closed
      "Note.labels <- many Label: Label.id=Note.shift.start",
      "Note.as_low -> many Note: Note.depth=Note.depth",
      "Tie.issue -> one Issue: Tie.key.project_id=Issue.project_id Tie.key.no=Issue.no",
      "Place.keeper -> one User: Place.keeper_id=User.id",
      // a closed type again, whose pair is open on both sides
      "Batch.labels! -> many Label: Batch.label_ids=Label.id",
    ]
  );
  let raw = |l: RawLink| (l.is_restricted(), l.policy());
  let (open, restricted) = (PolicyWord::Open, PolicyWord::Restricted);
  assert_eq!(raw(Desk::OWNER.open().raw()), (false, open));
  assert_eq!(raw(Issue::PROJECT.restricted().raw()), (true, restricted));
  let back = Issue::PROJECT.restricted().back(0, "x");
  assert_eq!(raw(back.raw()), (true, restricted));
  assert_eq!(raw(back.open().raw()), (false, open));
}

/// A walk notes 64 types. Of a member that follows from more of them nobody can say whether it
/// tells something, so its relation is kept back whatever the other side is.
#[test]
fn a_relation_that_cannot_be_judged_is_restricted() {
  fn by<T: Composite>() -> [bool; 2] {
    [Desk::TENANT, Desk::OWNER_ID].map(|its| {
      let by = Link::<Around<T>, Desk, Many>::join(0, "by", &[pair(Around::MARK, its)]);
      by.raw().is_restricted()
    })
  }
  // beside an open member, and beside a restricted one
  assert_eq!(by::<Shift>(), [false, true]);
  assert_eq!(by::<Place>(), [true, false]);
  assert_eq!(by::<SixtyThree<Shift>>(), [false, true]);
  assert_eq!(by::<SixtyThree<Place>>(), [true, false]);
  assert_eq!(by::<Around<SixtyThree<Shift>>>(), [true, true]);
}

#[test]
fn a_composites_relation_is_seen_from_its_holder() {
  let work = User::WORK.to(Place::KEEPER).raw();
  assert_eq!(
    line(&work),
    "User.keeper! -> one User: User.work.keeper_id=User.id"
  );
  let at = Desk::PRICE.then(Price::AT).to(Place::KEEPER).raw();
  assert_eq!(
    line(&at),
    "Desk.keeper -> one User: Desk.price.at.keeper_id=User.id"
  );
  let each = Issue::TIES.each(Tie::ISSUE).raw();
  assert_eq!(
    line(&each),
    "Issue.issue -> many Issue: Issue.ties.key.project_id=Issue.project_id Issue.ties.key.no=Issue.no"
  );
  // the composite that states it is closed, and the holder is not
  let batch = Issue::BATCH.to(Batch::LABELS).raw();
  assert_eq!(
    line(&batch),
    "Issue.labels! -> many Label: Issue.batch.label_ids=Label.id"
  );
}

#[test]
fn a_way_is_the_same_in_another_memory() {
  let ways = (
    Issue::PROJECT.then(Project::NAME),
    Issue::FILED.to(Place::KEEPER),
  );
  let there = (ways.0.within(&Global), ways.1.within(&Global));
  assert_eq!(format!("{there:?}"), format!("{ways:?}"));
}

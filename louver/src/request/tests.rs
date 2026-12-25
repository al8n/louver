use super::*;
use crate::{Lift, ListKind, fixture::entities::*, path::Hop};
use std::format;

#[test]
fn a_request_keeps_what_it_is_told() {
  let name = Issue::PROJECT.then(Project::NAME);
  let r = Request::<Issue>::list()
    .filter(Issue::NO.eq(1))
    .filter(Issue::NO.eq(2))
    .order([Issue::TITLE.desc().nulls_first()])
    .order([Issue::NO.asc(), name.asc().nulls_last()])
    .with(name)
    .take(Take::last(5).after("a s3cret").before("a s3cret"));
  let two =
    "[In(Member([Member(1)]), [Number(..)]), In(Member([Member(1)]), [Number(..)]), All(2)]";
  assert_eq!(format!("{:?}", r.filter), two);
  let order = |r: &Request<Issue>| -> Vec<_> {
    let keys = r.order.iter().map(|key| key.raw());
    keys
      .map(|k| (k.at(), k.is_descending(), k.nulls()))
      .collect()
  };
  let keys = [
    (Issue::TITLE.at(), true, Some(NullPlace::First)),
    (Issue::NO.at(), false, None),
    (name.at(), false, Some(NullPlace::Last)),
  ];
  assert_eq!(order(&r), keys);
  assert_eq!((r.with.len(), r.with[0].at), (1, name.at()));
  let take = (r.take.is_last(), r.take.size());
  assert_eq!(take, (true, Some(5)));
  let tokens = (r.after.as_deref(), r.before.as_deref());
  assert_eq!(tokens, (Some("a s3cret"), Some("a s3cret")));
  let said = format!("{r:?}");
  assert_eq!(said, format!("{:?}", r.clone()));
  assert!(!said.contains("s3cret"), "{said}");
  assert!(said.contains("after: true, before: true"), "{said}");
  let none = Request::from(Issue::NO.eq(1));
  let first = (
    none.take.is_last(),
    none.take.size(),
    none.take.after_token(),
  );
  assert_eq!(
    (first, none.order.len(), none.keys.is_none()),
    ((false, None, None), 0, true)
  );
  assert_eq!(
    (Take::first(3).size(), Take::first(3).is_last()),
    (Some(3), false)
  );
}

/// One key too many is there to be refused by.
#[test]
fn an_order_is_read_one_key_past_the_most() {
  let most = Limit::SortKeys.cap() as usize;
  let mut read = 0;
  let keys = (0..100).map(|_| {
    read += 1;
    Issue::NO.asc()
  });
  let r = Request::<Issue>::list().order(keys);
  assert_eq!((r.order.len(), read), (most + 1, most + 1));
  assert_eq!(r.order([Issue::NO.asc()]).order.len(), most + 1);
  let two = Request::list()
    .order([Issue::NO.asc()])
    .order(vec![Issue::TITLE.asc(); most - 1]);
  assert_eq!(two.order.len(), most);
}

/// A part of a key, to be compared.
fn text(v: ValueRef<'_>) -> String {
  match v {
    ValueRef::Text(v) => format!("{v:?}"),
    v => format!("{}", i64::lift(v).unwrap()),
  }
}

/// The values that a row has at those members: one set of them, or one for each element of the
/// collection that they pass.
fn stands<T: Members>(row: &T, members: &[Steps]) -> Vec<Vec<Option<String>>> {
  let of = Meta::of::<T>();
  // the way to the collection, as the first of them has it
  let first = members[0];
  let mut list = (1..=first.len()).map(|n| {
    let way = first.iter().take(n);
    way.fold(Steps::NONE, |s, hop| s.then(Steps::one(hop)))
  });
  let list = list.rfind(|at| !matches!(member(of, *at).unwrap().list(), ListKind::No));
  let skip = list.map_or(0, |at| at.len());
  let mut out = vec![];
  let mut one = |cell: Cell<'_>| {
    let value = members.iter().map(|at| {
      let below = at.iter().skip(skip);
      let below = below.fold(Steps::NONE, |s, hop| s.then(Steps::one(hop)));
      match cell.at(below) {
        Cell::Value(v) => Some(text(v)),
        Cell::Null => None,
        _ => panic!("no key has this"),
      }
    });
    out.push(value.collect());
    false
  };
  match list {
    None => {
      one(Cell::Row(row));
    }
    Some(at) => {
      Cell::Row(row).each(at, &mut one);
    }
  }
  out
}

/// Whether the list names that row.
fn names<T: Members>(list: &KeyList, row: &T) -> bool {
  let stands = stands(row, list.members());
  (0..list.len()).any(|i| {
    let value = list.get(i).unwrap().map(|v| Some(text(v)));
    stands.contains(&value.collect())
  })
}

/// Every relation, held against what it means, said again in plain Rust.
fn leads<S: Held + Members, T: Held + Entity, A>(
  link: Link<S, T, A>,
  meets: impl Fn(&S, &T) -> bool,
) {
  let mut dice = Dice(7);
  let (mut some, mut none) = (0, 0);
  for round in 0..200 {
    let from: Vec<S> = dice.of(round % 4);
    let to: Vec<T> = dice.of(12);
    let asked = Request::targets(link, &from);
    let list = asked.keys.as_ref().unwrap();
    assert_eq!(list.refused(), None);
    for row in &to {
      let want = from.iter().any(|s| meets(s, row));
      assert_eq!(names(list, row), want, "{:?}", link.raw());
      (some, none) = (some + u32::from(want), none + u32::from(!want));
    }
    let value = |i| list.get(i).unwrap().map(text).collect::<Vec<_>>();
    let once: BTreeSet<_> = (0..list.len()).map(value).collect();
    assert_eq!((once.len(), once.is_empty()), (list.len(), list.is_empty()));
  }
  assert!(some > 20 && none > 20, "{:?}: {some}, {none}", link.raw());
}

#[test]
fn targets_are_the_rows_to_which_a_relation_leads() {
  let named = |keeper: Option<i64>, u: &User| keeper == Some(u.id);
  leads(Project::LEAD, |p, u| named(p.lead_id, u));
  leads(Project::ISSUES, |p, i| i.project_id == p.id);
  leads(Issue::PROJECT, |i, p| i.project_id == p.id);
  let above = |i: &Issue, j: &Issue| i.project_id == j.project_id && i.parent_no == Some(j.no);
  leads(Issue::PARENT, above);
  leads(Issue::PARTS, |i, j| above(j, i));
  leads(Issue::LABELS, |i, l| i.label_ids.contains(&Some(l.id)));
  let ties = |i: &Issue, j: &Issue| {
    let mut keys = i.ties.iter().map(|t| (t.key.project_id, t.key.no));
    keys.any(|key| key == (j.project_id, j.no))
  };
  leads(Issue::TIED, ties);
  leads(Issue::TIES.each(Tie::ISSUE), ties);
  leads(Issue::TIED_FROM, |i, j| ties(j, i));
  leads(Issue::NAMESAKES, |i, u| i.title.as_ref() == Some(&u.name));
  leads(Issue::NAMED, |i, l| i.title.as_ref() == Some(&l.name));
  leads(Issue::BATCH.to(Batch::LABELS), |i, l| {
    i.batch.label_ids.contains(&l.id)
  });
  leads(Desk::OWNER, |d, u| d.owner_id == u.id);
  leads(Desk::TWIN, |a, b| a.pass.is_some() && a.pass == b.pass);
  leads(Desk::OWNERS, |a, b| a.owner_id == b.owner_id);
  leads(Desk::MARKED, |d, u| d.mark == u.id);
  let at = |p: &Option<Place>| p.as_ref().and_then(|p| p.keeper_id);
  let priced = Desk::PRICE.then(Price::AT);
  leads(priced.to(Place::KEEPER), |d, u| named(at(&d.price.at), u));
  leads(User::DESK, |u, d| d.owner_id == u.id);
  leads(User::KEEPS, |u, v| named(v.home.keeper_id, u));
  leads(User::WORKED_BY, |u, v| named(at(&v.work), u));
  leads(User::WORK.to(Place::KEEPER), |u, v| named(at(&u.work), v));
  leads(User::LEADS, |u, p| named(p.lead_id, u));
  leads(User::TOWNS, |u, v| u.town == v.name);
  leads(Label::ALIKE, |a, b| a.name == b.name);
  leads(Label::NOTES, |l, n| l.id == n.shift.start);
  leads(Note::LABELS, |n, l| l.id == n.shift.start);
  leads(Note::AS_LOW, |a, b| a.depth == b.depth);
  // a null meets nothing, one inside a composite too
  let from = |l: &Label| l.span.as_ref().and_then(|s| s.from);
  leads(Label::SPANS, |a, b| from(a).is_some() && a.span == b.span);
}

#[test]
fn a_value_without_a_form_and_a_whole_without_an_end_name_no_rows() {
  let refused = |r: Request<Note>| r.keys.unwrap().refused();
  let note = |state| Note {
    state,
    ..Note::default()
  };
  let known = [note(State::Todo), note(State::Done), note(State::Todo)];
  let of = Request::targets(Note::ALIKE, &known).keys.unwrap();
  assert_eq!((of.refused(), of.len(), of.members().len()), (None, 2, 3));
  let field = FieldPath::new(Meta::of::<Note>(), Note::STATE.at());
  assert_eq!(
    refused(Request::targets(
      Note::ALIKE,
      &[note(State::Todo), note(State::Other(7))]
    )),
    Some(Rejection::Unstorable(UnstorableRejection::new(
      field, "state", None
    )))
  );
  assert_eq!(
    refused(Request::targets(Note::AS_DEEP, &[note(State::Todo)])),
    Some(Rejection::over(Limit::Steps))
  );
}

/// The parts of a key, each as it prints.
fn key<E>(r: &Request<E>, i: usize) -> Vec<String> {
  r.keys.as_ref().unwrap().get(i).unwrap().map(text).collect()
}

#[test]
fn rows_are_asked_for_by_the_members_of_their_keys() {
  let one = Request::<Issue>::by_ids(&[(1, 2), (3, 4), (1, 2)]);
  let keys = one.keys.as_ref().unwrap();
  assert_eq!(keys.members(), [Issue::PROJECT_ID.at(), Issue::NO.at()]);
  assert_eq!(
    (keys.len(), keys.is_empty(), keys.refused()),
    (3, false, None)
  );
  assert_eq!(
    (key(&one, 0), key(&one, 1)),
    (vec!["1".into(), "2".into()], vec!["3".into(), "4".into()])
  );
  assert_eq!(key(&one, 0), key(&one, 2));
  assert!(keys.get(3).is_none());
  // a whole composite stands there by its members
  let about = IssueKey {
    project_id: 5,
    no: 6,
  };
  let note = Request::<Note>::by_id(&(about, 7));
  let members = [
    Note::ABOUT.then(IssueKey::PROJECT_ID).at(),
    Note::ABOUT.then(IssueKey::NO).at(),
    Note::FROM.at(),
  ];
  assert_eq!(note.keys.as_ref().unwrap().members(), members);
  assert_eq!(key(&note, 0), ["5", "6", "7"]);
  let none = Request::<Issue>::by_ids(&[]).keys.unwrap();
  assert_eq!(
    (none.len(), none.is_empty(), none.refused()),
    (0, true, None)
  );
  assert!(none.get(0).is_none());
}

/// A key of too few parts would take some of the next one's.
#[test]
fn a_row_that_is_not_as_its_type_says_names_no_rows() {
  let keys = [1, -1, -2, -3, 2].map(|n| (5, Loose { n: Shaky(n) }, 6));
  let some = Request::<Strange>::by_ids(&keys);
  assert_eq!(some.keys.as_ref().unwrap().len(), 2);
  assert_eq!(key(&some, 0), ["5", "1", "6"]);
  assert_eq!(key(&some, 1), ["5", "2", "6"]);
  let rows = [1, -1].map(|n| Strange {
    at: Shaky(n),
    ..Strange::default()
  });
  let same = Request::targets(Strange::SAME, &rows).keys.unwrap();
  assert_eq!((same.len(), same.refused()), (0, None));
  // a part that names no member of its type meets nothing either
  let nowhere = Strange::OF.at().then(Steps::one(Hop::Member(9)));
  let said = spread(Meta::of::<Strange>(), nowhere, Cell::Null, &mut vec![]);
  assert_eq!(said, Ok(false));
}

#[test]
fn no_list_of_keys_is_longer_than_a_list_may_be() {
  let cap = Limit::Items.cap() as usize;
  let refused = |r: &Request<User>| {
    let keys = r.keys.as_ref().unwrap();
    (keys.refused(), keys.len())
  };
  let over = Some(Rejection::over(Limit::Items));
  let same = |n| core::iter::repeat_n(&7, n);
  assert_eq!(refused(&Request::by_ids(same(cap))), (None, cap));
  assert_eq!(refused(&Request::by_ids(same(cap + 1))), (over, 0));
  // it does not wait for an end
  assert_eq!(refused(&Request::by_ids(core::iter::repeat(&7))), (over, 0));
  let lead = |n| Project {
    lead_id: Some(n),
    ..Project::default()
  };
  let rows: Vec<_> = (0..cap as i64 + 100).map(lead).collect();
  let mut seen = 0;
  let count = |_: &&Project| seen += 1;
  let many = Request::targets(Project::LEAD, rows.iter().inspect(count));
  assert_eq!((refused(&many), seen), ((over, 0), cap + 1));
  let fits = Request::targets(Project::LEAD, &rows[..cap]);
  assert_eq!(refused(&fits), (None, cap));
  // the same row again and again is one
  let same = Request::targets(Project::LEAD, core::iter::repeat_n(&rows[3], cap + 100));
  assert_eq!(refused(&same), (None, 1));
}

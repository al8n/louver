use super::*;
use crate::{Lift, ListKind, fixture::entities::*, path::Hop};
use std::{collections::BTreeSet, format, string::String, vec, vec::Vec};

fn asked<E>(r: Request<E>) -> Asked<E> {
  r.asked.ok().unwrap()
}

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
  let said = format!("{r:?}");
  assert_eq!(said, format!("{:?}", r.clone()));
  assert!(!said.contains("s3cret"), "{said}");
  assert!(said.contains("after: true, before: true"), "{said}");
  let r = asked(r);
  assert_eq!(format!("{:?}", r.filter), two);
  let order = |r: &Asked<Issue>| -> Vec<_> {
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
  let none = asked(Issue::NO.eq(1).into());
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

/// One key too many is enough to be refused for.
#[test]
fn an_order_is_read_one_key_past_the_most() {
  let most = Limit::SortKeys.cap() as usize;
  let mut read = 0;
  let keys = (0..100).map(|_| {
    read += 1;
    Issue::NO.asc()
  });
  let over = Some(Rejection::over(Limit::SortKeys));
  let long = Request::<Issue>::list().order(keys);
  assert_eq!((long.asked.err(), read), (over, most + 1));
  let two = Request::list()
    .order([Issue::NO.asc()])
    .order(vec![Issue::TITLE.asc(); most - 1]);
  assert_eq!(asked(two.clone()).order.len(), most);
  assert_eq!(two.clone().order([Issue::NO.asc()]).asked.err(), over);
  assert_eq!(asked(two.order([])).order.len(), most);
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

/// The keys of a request that names some.
fn named<E>(r: Request<E>) -> KeyList {
  asked(r).keys.unwrap()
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
    let list = &named(Request::targets(link, &from));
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
  let note = |state| Note {
    state,
    ..Note::default()
  };
  let known = [note(State::Todo), note(State::Done), note(State::Todo)];
  let of = named(Request::targets(Note::ALIKE, &known));
  assert_eq!((of.len(), of.members().len()), (2, 3));
  let field = FieldPath::new(Meta::of::<Note>(), Note::STATE.at());
  let unknown = Request::targets(Note::ALIKE, &[note(State::Todo), note(State::Other(7))]);
  let no_form = UnstorableRejection::new(field, "state", None);
  assert_eq!(unknown.asked.err(), Some(Rejection::Unstorable(no_form)));
  let deep = Request::targets(Note::AS_DEEP, &[note(State::Todo)]);
  assert_eq!(deep.asked.err(), Some(Rejection::over(Limit::Steps)));
}

/// The parts of a key, each as it prints.
fn key(of: &KeyList, i: usize) -> Vec<String> {
  of.get(i).unwrap().map(text).collect()
}

#[test]
fn rows_are_asked_for_by_the_members_of_their_keys() {
  let keys = named(Request::<Issue>::by_ids(&[(1, 2), (3, 4), (1, 2)]));
  assert_eq!(keys.members(), [Issue::PROJECT_ID.at(), Issue::NO.at()]);
  assert_eq!((keys.len(), keys.is_empty()), (3, false));
  assert_eq!(
    (key(&keys, 0), key(&keys, 1)),
    (vec!["1".into(), "2".into()], vec!["3".into(), "4".into()])
  );
  assert_eq!(key(&keys, 0), key(&keys, 2));
  assert!(keys.get(3).is_none());
  // a whole composite stands there by its members
  let about = IssueKey {
    project_id: 5,
    no: 6,
  };
  let note = named(Request::<Note>::by_id(&(about, 7)));
  let members = [
    Note::ABOUT.then(IssueKey::PROJECT_ID).at(),
    Note::ABOUT.then(IssueKey::NO).at(),
    Note::FROM.at(),
  ];
  assert_eq!(note.members(), members);
  assert_eq!(key(&note, 0), ["5", "6", "7"]);
  let none = named(Request::<Issue>::by_ids(&[]));
  assert_eq!((none.len(), none.is_empty()), (0, true));
  assert!(none.get(0).is_none());
}

/// A row that knows its key alone, and not always all of it.
struct Named<'a>(&'a i64, Option<&'a i64>);

impl Row for Named<'_> {
  type Of = Issue;

  fn cell(&self, member: u16) -> Cell<'_> {
    let part = match member {
      0 => Some(self.0),
      1 => self.1,
      _ => None,
    };
    part.map_or(Cell::Null, |part| Cell::Value(i64::lower(part).into()))
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

#[test]
fn rows_are_asked_for_by_the_keys_of_other_rows() {
  let rows = Dice(11).of::<Issue>(6);
  let ids: Vec<_> = rows.iter().map(|row| (row.project_id, row.no)).collect();
  let said = held(&Request::<Issue>::by_ids(&ids));
  assert_eq!(held(&Request::by_rows(&rows)), said);
  let known = ids
    .iter()
    .map(|(project_id, no)| Named(project_id, Some(no)));
  assert_eq!(held(&Request::by_rows(&known.collect::<Vec<_>>())), said);
  assert_eq!(named(Request::by_rows(&rows[..0])).len(), 0);
  // a key that is not whole is refused, and never left out
  let refused = |of, at| {
    let null = NullRejection::new(FieldPath::new(of, at), Some(Ask::In));
    format!("{:?}", Rejection::Null(null))
  };
  let half = [Named(&1, Some(&2)), Named(&3, None)];
  let no = refused(Meta::of::<Issue>(), Issue::NO.at());
  assert_eq!(held(&Request::by_rows(&half)), no);
  let loose = |n| Strange {
    no: 5,
    of: Loose { n: Shaky(n) },
    ..Strange::default()
  };
  let whole = Request::<Strange>::by_ids(&[(5, Loose { n: Shaky(1) }, 5)]);
  assert_eq!(held(&Request::by_rows(&[loose(1)])), held(&whole));
  let of = refused(Meta::of::<Strange>(), Strange::OF.at());
  for n in [-1, -2, -3] {
    assert_eq!(held(&Request::by_rows(&[loose(1), loose(n)])), of)
  }
}

/// All that a request holds, a key and a token by their values. Of its condition it is the shape.
fn held<E, A: Allocator + Clone>(r: &Request<E, A>) -> String {
  let r = match &r.asked {
    Ok(r) => r,
    Err(why) => return format!("{why:?}"),
  };
  let keys = r.keys.as_ref().map(|keys| {
    let values = (0..keys.len()).map(|i| keys.get(i).unwrap().map(text).collect());
    (keys.members(), keys.bytes, values.collect::<Vec<Vec<_>>>())
  });
  let tokens = [&r.after, &r.before].map(|token| token.as_deref());
  let with: Vec<_> = r.with.iter().map(|member| member.at).collect();
  format!("{:?}", (&r.filter, keys, &r.order, r.take, tokens, with))
}

/// `&Global` is another memory by its type, so that all of it is kept anew.
#[test]
fn a_copy_in_another_memory_is_the_same_request() {
  let name = Issue::PROJECT.then(Project::NAME);
  let whole = Request::<Issue>::by_ids(&[(1, 2), (3, 4)])
    .filter(Issue::NO.eq(1))
    .order([Issue::TITLE.desc().nulls_first(), Issue::NO.asc()])
    .with(name)
    .take(Take::last(5).after("the row above").before("the row below"));
  let said = held(&whole);
  for part in [
    r#"[["1", "2"], ["3", "4"]]"#,
    r#"[Some("the row above"), Some("the row below")]"#,
  ] {
    assert!(said.contains(part), "{said}");
  }
  let refused = Request::list().filter(Issue::NO.is_in(0..));
  for r in [whole, refused, Request::list()] {
    let said = held(&r);
    assert_eq!(held(&r.copy_in(&Global)), said);
    assert_eq!(held(&r.clone()), said);
  }
}

/// A key of too few parts would take some of the next one's.
#[test]
fn a_row_that_is_not_as_its_type_says_names_no_rows() {
  let keys = [1, -1, -2, -3, 2].map(|n| (5, Loose { n: Shaky(n) }, 6));
  let some = named(Request::<Strange>::by_ids(&keys));
  assert_eq!(some.len(), 2);
  assert_eq!(key(&some, 0), ["5", "1", "6"]);
  assert_eq!(key(&some, 1), ["5", "2", "6"]);
  let rows = [1, -1].map(|n| Strange {
    at: Shaky(n),
    ..Strange::default()
  });
  assert_eq!(named(Request::targets(Strange::SAME, &rows)).len(), 0);
  // a part that names no member of its type meets nothing either
  let nowhere = Strange::OF.at().then(Steps::one(Hop::Member(9)));
  let mut list = KeyList::new(Meta::of::<Strange>(), [Strange::NO.at()], Global).unwrap();
  let said = spread(
    Meta::of::<Strange>(),
    nowhere,
    Cell::Null,
    &mut list,
    Sum::Now,
  );
  assert_eq!((said, list.len()), (Ok(false), 0));
}

/// Nothing is asked of a part that comes after a null, whoever names the key.
#[test]
fn a_key_with_a_null_in_it_is_left_out_whatever_its_other_parts_are() {
  let word = |n, state| Word {
    of: Loose { n: Shaky(n) },
    size: Size(state),
    ..Word::default()
  };
  let key = |w: &Word| (w.of.clone(), w.size.clone(), w.text.clone());
  let (null, unknown) = (word(-1, State::Other(7)), word(1, State::Other(7)));
  assert_eq!(named(Request::<Word>::by_ids(&[key(&null)])).len(), 0);
  assert_eq!(named(Request::targets(Word::SAME, [&null])).len(), 0);
  let field = |at| FieldPath::new(Meta::of::<Word>(), at);
  let why = |r: Request<Word>| r.asked.err();
  let no = NullRejection::new(field(Word::OF.at()), Some(Ask::In));
  assert_eq!(why(Request::by_rows([&null])), Some(Rejection::Null(no)));
  // where no null stands before it, a value without a stored form refuses all three
  let no = UnstorableRejection::new(field(Word::SIZE.at()), "state", None);
  for r in [
    Request::<Word>::by_ids(&[key(&unknown)]),
    Request::targets(Word::SAME, [&unknown]),
    Request::by_rows([&unknown]),
  ] {
    assert_eq!(why(r), Some(Rejection::Unstorable(no)))
  }
  // a part that came before the null is not counted any more
  let list = named(Request::<Strange>::by_ids(&[(
    5,
    Loose { n: Shaky(-1) },
    5,
  )]));
  assert_eq!((list.len(), list.bytes), (0, 0));
  // inside one part too
  let (user, home) = (Meta::of::<User>(), User::HOME.at());
  let place = Place {
    state: Some(State::Other(7)),
    ..Place::default()
  };
  let mut list = KeyList::new(user, [home], Global).unwrap();
  let said = spread(user, home, Cell::Row(&place), &mut list, Sum::Now);
  assert_eq!(said, Ok(false));
}

/// More limbs than a number may have.
struct Long;

impl crate::Limbs for Long {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    Limit::NumberBytes.cap() as usize / 8 + 1
  }

  fn limb(&self, _: usize) -> u64 {
    7
  }
}

#[test]
fn the_keys_of_a_request_are_held_to_their_bytes() {
  let (issue, no) = (Meta::of::<Issue>(), Issue::NO.at());
  let mut list = KeyList::new(issue, [no], Global).unwrap();
  let long = Cell::Value(ValueRef::Number(crate::Number::wide(&Long)));
  let said = spread(issue, no, long, &mut list, Sum::Now);
  assert_eq!(said, Err(Rejection::over(Limit::NumberBytes)));
  let part = Limit::OperandBytes.cap() as usize;
  let all = Limit::KeyBytes.cap() as usize;
  // a number and an enum by its name stand before each text
  let word = |n: usize, len: usize| {
    let end = format!("{n}");
    Word {
      of: Loose { n: Shaky(0) },
      size: Size::default(),
      text: "t".repeat(len - end.len()) + &end,
      ..Word::default()
    }
  };
  let bytes = |r: Request<Word>| r.asked.map(|asked| asked.keys.unwrap().bytes);
  let key = |w: &Word| (w.of.clone(), w.size.clone(), w.text.clone());
  let beside = bytes(Request::by_rows([&word(1, 1)])).unwrap() - 1;
  let three = |rows: &[Word]| {
    let keys: Vec<_> = rows.iter().map(key).collect();
    [
      bytes(Request::by_ids(&keys)),
      bytes(Request::by_rows(rows)),
      bytes(Request::targets(Word::SAME, rows)),
    ]
  };
  // each part
  assert_eq!(three(&[word(1, part)]), [Ok(part + beside); 3]);
  let over = Err(Rejection::over(Limit::OperandBytes));
  assert_eq!(three(&[word(1, part + 1)]), [over; 3]);
  // and their sum
  let len = all / 16 - beside;
  let mut rows: Vec<_> = (0..16).map(|n| word(n, len)).collect();
  assert_eq!(three(&rows), [Ok(all); 3]);
  let over = Err(Rejection::over(Limit::KeyBytes));
  rows.push(word(16, 2));
  assert_eq!(three(&rows), [over; 3]);
  rows[15].text.pop();
  assert_eq!(three(&rows), [over; 3]);
  // of rows that name one, it is what is kept
  let text = |n| word(n, part);
  let twice: Vec<_> = (0..64).map(|n| text(n % 16)).collect();
  assert_eq!(bytes(Request::targets(Word::ALIKE, &twice)), Ok(all));
  let last = text(16);
  let more = Request::targets(Word::ALIKE, twice.iter().chain([&last]));
  assert_eq!(bytes(more), over);
}

#[test]
fn no_list_of_keys_is_longer_than_a_list_may_be() {
  let cap = Limit::Items.cap() as usize;
  let len = |r: Request<User>| r.asked.map(|asked| asked.keys.unwrap().len());
  let over = Err(Rejection::over(Limit::Items));
  let same = |n| core::iter::repeat_n(&7, n);
  assert_eq!(len(Request::by_ids(same(cap))), Ok(cap));
  assert_eq!(len(Request::by_ids(same(cap + 1))), over);
  // it does not wait for an end, whether the list says that it has none or not
  assert_eq!(len(Request::by_ids(core::iter::repeat(&7))), over);
  assert_eq!(len(Request::by_ids(core::iter::from_fn(|| Some(&7)))), over);
  let lead = |n| Project {
    lead_id: Some(n),
    ..Project::default()
  };
  let rows: Vec<_> = (0..cap as i64 + 100).map(lead).collect();
  let mut seen = 0;
  let count = |_: &&Project| seen += 1;
  let many = Request::targets(Project::LEAD, rows.iter().inspect(count));
  assert_eq!((len(many), seen <= 2 * cap + 1), (over, true));
  let fits = Request::targets(Project::LEAD, &rows[..cap]);
  assert_eq!(len(fits), Ok(cap));
  // the same row again and again is one
  let same = Request::targets(Project::LEAD, core::iter::repeat_n(&rows[3], cap + 100));
  assert_eq!(len(same), Ok(1));
}

/// An allocator without a size takes no room in any of these.
#[test]
#[cfg(target_pointer_width = "64")]
fn what_a_request_is_made_of_has_not_grown() {
  let sizes = [
    size_of::<Path<Issue, i64>>(),
    size_of::<Link<Issue, Project, crate::One>>(),
    size_of::<Filter<Issue>>(),
    size_of::<Request<Issue>>(),
    size_of::<crate::plan::Plan>(),
  ];
  let most = [18, 416, 56, 272, 472];
  assert!(
    sizes.iter().zip(most).all(|(n, most)| *n <= most),
    "{sizes:?}"
  );
}

/// Whatever is said first, and whichever part it is about.
#[test]
fn a_request_says_a_limit_before_the_memory() {
  let ran_out = || Request::<User> {
    asked: Err(Rejection::OutOfMemory),
  };
  let why = |r: Request<User>| r.asked.err().unwrap();
  let one = || User::ID.eq(1);
  let long = "t".repeat(Limit::Token.cap() as usize + 1);
  let many = [User::ID.asc(); MOST_KEYS + 1];
  for (over, limit) in [
    (ran_out().filter(User::ID.is_in(0..)), Limit::Items),
    (ran_out().take(Take::first(1).after(&long)), Limit::Token),
    (ran_out().take(Take::first(1).before(&long)), Limit::Token),
    (ran_out().order(many), Limit::SortKeys),
  ] {
    assert_eq!(why(over.clone()), Rejection::over(limit));
    // no later step takes its place, nor makes a request of it again
    let later = over.filter(one()).take(Take::first(1)).order([]);
    assert_eq!(why(later), Rejection::over(limit));
  }
  let later = ran_out().filter(one()).take(Take::first(1)).order([]);
  assert_eq!(why(later), Rejection::OutOfMemory);
  // what stands against the keys is said, and never that all rows are asked for
  let keys = Request::<User>::by_ids(core::iter::repeat(&7)).filter(one());
  assert_eq!(why(keys), Rejection::over(Limit::Items));
}

/// Wherever the memory ends in a key, what is wrong with a later part of it is said.
#[test]
fn a_later_part_of_a_key_is_looked_at_without_memory() {
  let (long, memory) = (Rejection::over(Limit::OperandBytes), Rejection::OutOfMemory);
  assert_eq!(also(Err(memory), || Err(long)), Err(long));
  assert_eq!(also(Err(memory), || Ok(true)), Err(memory));
  assert_eq!(also(Err(memory), || Err(memory)), Err(memory));
  assert_eq!(also(Ok(true), || Err(memory)), Err(memory));
  // nothing is said of what comes after a limit, or after a null
  for said in [Err(long), Ok(false)] {
    assert_eq!(also(said, || unreachable!()), said)
  }
}

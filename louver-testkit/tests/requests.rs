//! What a caller asks of an entity, and what an application brings, as another crate writes them;
//! and what must not compile, beside lines that do.
//!
//! case_a_sort_on_equal: E0277, "this type's operators do not include an order"
//! case_a_sort_on_a_composite: E0599
//! case_a_sort_on_a_list: E0599
//! case_a_sort_on_a_count: E0599
//! case_a_sort_beyond_many: E0277, "this relation leads to many rows"
//! case_a_sort_of_another_entity: E0308
//! case_a_filter_of_another_entity: E0308
//! case_a_member_of_the_row_itself: E0277, "Wanted<_>: From<"
//! case_a_member_of_another_entity: E0277, "Wanted<Project>: From<"
//! case_a_key_of_another_type: E0271
//! case_a_key_of_a_composite: E0277, "Entity` is not satisfied"
//! case_targets_of_another_entity: E0308
//! case_targets_from_another_entity: E0271
//! case_a_use_by_hand: E0451
//! case_a_use_by_its_fields: E0451
//! case_every_verdict: E0004
#![allow(unexpected_cfgs, dead_code)]
use louver::{guard::Ready, ops, path::*, *};
use std::error::Error;

// ---- two entities and a composite, all by hand
/// It has equality and no order.
#[derive(Clone, Copy, Default)]
struct Done(bool);

impl Scalar for Done {
  type Value = Self;
  type Kind = kind::Bool;
  type Ops = ops::Equal;

  fn lower(v: &Self) -> bool {
    v.0
  }
}

#[derive(Clone, Default)]
struct Place {
  city: String,
}

#[derive(Clone, Default)]
struct Project {
  id: i64,
  owner_id: Option<i64>,
}

#[derive(Clone, Default)]
struct Issue {
  id: i64,
  title: Option<String>,
  done: Done,
  project_id: i64,
  place: Place,
  tags: Vec<String>,
}

impl Place {
  const CITY: Path<Place, String> = Path::new(0);
}

impl Project {
  const ID: Path<Project, i64> = Path::new(0);
  const OWNER_ID: Path<Project, i64, Maybe> = Path::new(1);
  const ISSUES: Link<Project, Issue, Many> = Issue::PROJECT.back(0, "issues");
}

impl Issue {
  const ID: Path<Issue, i64> = Path::new(0);
  const TITLE: Path<Issue, String, Maybe> = Path::new(1);
  const DONE: Path<Issue, Done> = Path::new(2);
  const PROJECT_ID: Path<Issue, i64> = Path::new(3);
  const PLACE: Path<Issue, Whole<Place>> = Path::new(4);
  const TAGS: Path<Issue, List<String>> = Path::new(5);
  const PROJECT: Link<Issue, Project, One> =
    Link::reference(0, "project", &[pair(Issue::PROJECT_ID, Project::KEY.0)]);
}

fn cell<K: Scalar>(v: &K::Value) -> Cell<'_> {
  Cell::Value(K::lower(v).into())
}

impl Row for Place {
  type Entity = Self;

  fn cell(&self, member: u16) -> Cell<'_> {
    match member {
      0 => cell::<String>(&self.city),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Row for Project {
  type Entity = Self;

  fn cell(&self, member: u16) -> Cell<'_> {
    match member {
      0 => cell::<i64>(&self.id),
      1 => self.owner_id.as_ref().map_or(Cell::Null, cell::<i64>),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Row for Issue {
  type Entity = Self;

  fn cell(&self, member: u16) -> Cell<'_> {
    match member {
      0 => cell::<i64>(&self.id),
      1 => self.title.as_ref().map_or(Cell::Null, cell::<String>),
      2 => cell::<Done>(&self.done),
      3 => cell::<i64>(&self.project_id),
      4 => Cell::Row(&self.place),
      5 => Cell::List,
      _ => Cell::Null,
    }
  }

  fn each(&self, member: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    match member {
      5 => Some(self.tags.iter().any(|tag| f(cell::<String>(tag)))),
      _ => None,
    }
  }
}

impl Members for Place {
  type Guarding = guard::Anywhere;
  const PARTS: Parts = Parts::new("Place", &[Place::CITY.named("city")], &[]);
}

impl Composite for Place {
  type Ops = ops::Equal;
}

impl Members for Project {
  type Guarding = Ready;
  const PARTS: Parts = Parts::new(
    "Project",
    &[Project::ID.named("id"), Project::OWNER_ID.named("owner_id")],
    &[Project::ISSUES.raw()],
  );
}

impl Entity for Project {
  type Key = i64;
  type KeyPaths = (Path<Project, i64>,);
  const KEY: Self::KeyPaths = (Project::ID,);
}

impl Members for Issue {
  type Guarding = Ready;
  const PARTS: Parts = Parts::new(
    "Issue",
    &[
      Issue::ID.named("id"),
      Issue::TITLE.named("title"),
      Issue::DONE.named("done"),
      Issue::PROJECT_ID.named("project_id"),
      Issue::PLACE.named("place"),
      Issue::TAGS.named("tags"),
    ],
    &[Issue::PROJECT.raw()],
  );
}

impl Entity for Issue {
  type Key = i64;
  type KeyPaths = (Path<Issue, i64>,);
  const KEY: Self::KeyPaths = (Issue::ID,);
}

// ---- requests
fn requests() -> Vec<Request<Issue>> {
  let project = Project::default();
  vec![
    Request::list(),
    Issue::TITLE.eq("a s3cret".into()).into(),
    Request::list()
      .filter(Issue::DONE.eq(Done(true)))
      .filter(Issue::PROJECT.is(Project::ID.eq(1)))
      .order([Issue::TITLE.desc().nulls_last(), Issue::ID.asc()])
      .order([Issue::PLACE.then(Place::CITY).asc()])
      .order([Issue::PROJECT.then(Project::ID).asc()])
      .with(Issue::PROJECT.then(Project::OWNER_ID))
      .take(Take::first(20).after("a s3cret")),
    Request::by_id(&777),
    Request::by_ids(&[777, 778]),
    Request::targets(Project::ISSUES, [&project]).take(Take::last(5)),
    #[cfg(case_a_sort_on_equal)]
    Request::list().order([Issue::DONE.desc()]),
    #[cfg(case_a_sort_on_a_composite)]
    Request::list().order([Issue::PLACE.asc()]),
    #[cfg(case_a_sort_on_a_list)]
    Request::list().order([Issue::TAGS.asc()]),
    #[cfg(case_a_sort_on_a_count)]
    Request::list().order([Issue::TAGS.count().asc()]),
    #[cfg(case_a_sort_of_another_entity)]
    Request::list().order([Issue::ID.asc(), Project::ID.asc()]),
    #[cfg(case_a_filter_of_another_entity)]
    Request::list().filter(Project::ID.eq(1)),
    #[cfg(case_a_member_of_the_row_itself)]
    Request::list().with(Issue::TITLE),
    #[cfg(case_a_key_of_another_type)]
    Request::by_id(&"777"),
    #[cfg(case_targets_of_another_entity)]
    Request::targets(Issue::PROJECT, &[Issue::default()]),
    #[cfg(case_targets_from_another_entity)]
    Request::targets(Project::ISSUES, &[Issue::default()]),
  ]
}

#[cfg(case_a_sort_beyond_many)]
fn beyond_many() -> SortKey<Project> {
  Project::ISSUES.then(Issue::ID).asc()
}

#[cfg(case_a_member_of_another_entity)]
fn from_another() -> Request<Project> {
  Request::<Project>::list().with(Issue::PROJECT.then(Project::OWNER_ID))
}

#[cfg(case_a_key_of_a_composite)]
fn of_a_composite() -> Request<Place> {
  Request::by_id(&1)
}

#[test]
fn a_request_prints_what_it_asks_and_never_with_what() {
  for r in requests() {
    let said = format!("{r:?}");
    assert!(!said.contains("s3cret") && !said.contains("777"), "{said}");
  }
  let keys = |r: &Request<Issue>| {
    let said = format!("{r:?}");
    let from = said.find("KeyList").map(|i| said[i..].to_owned());
    from.map(|s| s[..=s.find('}').unwrap()].to_owned())
  };
  let all = requests();
  let key = |member: u8, len: u8| {
    Some(format!(
      "KeyList {{ members: [[Member({member})]], len: {len} }}"
    ))
  };
  assert_eq!([keys(&all[3]), keys(&all[4])], [key(0, 1), key(0, 2)]);
  // the rows of a relation are asked for by the member that holds the reference
  assert_eq!([keys(&all[5]), keys(&all[0])], [key(3, 1), None]);
}

#[test]
fn a_sort_key_says_what_it_was_told() {
  let said = |key: SortKey<Issue>| {
    let raw = key.raw();
    (raw.at().len(), raw.is_descending(), raw.nulls())
  };
  assert_eq!(said(Issue::ID.asc()), (1, false, None));
  assert_eq!(said(Issue::TITLE.desc()), (1, true, None));
  let far = Issue::PROJECT.then(Project::OWNER_ID).asc();
  assert_eq!(said(far.nulls_first()), (2, false, Some(NullPlace::First)));
  assert_eq!(said(far.nulls_last()), (2, false, Some(NullPlace::Last)));
}

// ---- what an application brings
/// A list of what may be asked, and how.
struct Listed;

impl Policy for Listed {
  fn check(&self, field: &FieldRef<'_>, usage: Use) -> Verdict {
    match (field.of(), field.name(), usage) {
      ("Issue", "title", Use::Test(test)) => match test.op() {
        Op::In | Op::Range if !test.is_negated() => Verdict::Allow,
        _ => Verdict::Refuse,
      },
      ("Issue", "id" | "title", Use::Order) => Verdict::Allow,
      ("Issue", "id" | "title", Use::Cursor(cursor)) if cursor.is_hidden() => Verdict::Allow,
      #[cfg(case_a_use_by_its_fields)]
      ("Issue", _, Use::Cursor(CursorUse { hidden: true })) => Verdict::Refuse,
      _ => Verdict::Refuse,
    }
  }
}

#[cfg(case_a_use_by_hand)]
const BY_HAND: Use = Use::Cursor(CursorUse { hidden: true });

#[cfg(case_every_verdict)]
fn both(v: Verdict) -> bool {
  match v {
    Verdict::Allow => true,
    Verdict::Refuse => false,
  }
}

/// Without a line of its own it refuses what is restricted.
struct Silent;

impl Policy for Silent {}

/// An index of titles: it has one table, and compares texts alone.
struct Titles;

impl Profile for Titles {
  fn answers(&self, _: &[FieldPath], field: FieldPath, usage: Use) -> Answer {
    match (format!("{field}").as_str(), usage) {
      ("Issue.title", Use::Test(test)) if test.op() == Op::In => Answer::Exact,
      ("Issue.project", _) => Answer::Refused(Reason::Relation),
      ("Issue.title", Use::Order) => Answer::Refused(Reason::Other("it sorts by rank")),
      _ => Answer::Refused(Reason::Unknown),
    }
  }
}

/// The members that are open, and one more.
struct Shown;

impl Projection<Issue> for Shown {
  fn wants(&self, member: &FieldRef<'_>) -> bool {
    !member.is_restricted() || member.name() == "title"
  }
}

/// No cryptography, and enough to show that `bind` counts.
struct Toy(u8);

impl Toy {
  fn tag(&self, bind: &[u8], token: &[u8]) -> u8 {
    let all = bind.iter().chain(token);
    all.fold(self.0, |tag, b| tag.rotate_left(3) ^ b)
  }
}

impl Seal for Toy {
  fn hides(&self) -> bool {
    false
  }

  fn overhead(&self) -> usize {
    1
  }

  fn seal(&self, bind: &[u8], token: &mut [u8], len: usize) -> Result<usize, SealError> {
    let tag = self.tag(bind, token.get(..len).ok_or(SealError)?);
    *token.get_mut(len).ok_or(SealError)? = tag;
    Ok(len + 1)
  }

  fn open(&self, bind: &[u8], token: &mut [u8]) -> Result<usize, SealError> {
    match token {
      [token @ .., tag] if *tag == self.tag(bind, token) => Ok(token.len()),
      _ => Err(SealError),
    }
  }
}

#[test]
fn an_application_brings_its_own_and_louver_holds_it_by_reference() {
  let open = FieldRef::open(Meta::of::<Issue>(), "title", &[]);
  let restricted = FieldRef::restricted(Meta::of::<Issue>(), "title", &[]);
  let ask = |by: &dyn Policy, field| by.check(field, Use::Order);
  let (yes, no) = (Verdict::Allow, Verdict::Refuse);
  assert_eq!([ask(&Listed, &open), ask(&Listed, &restricted)], [yes, yes]);
  assert_eq!([ask(&Silent, &open), ask(&Silent, &restricted)], [yes, no]);
  let wants: &dyn Projection<Issue> = &Shown;
  assert!(wants.wants(&restricted));
  let profile: &dyn Profile = &Titles;
  let field = |at| FieldPath::new(Meta::of::<Issue>(), at);
  let by_title = field(Issue::TITLE.steps());
  let why = profile.answers(&[], by_title, Use::Order);
  assert_eq!(why, Answer::Refused(Reason::Other("it sorts by rank")));
  assert!(!profile.is_indexed(&[], by_title));
  let seal: &dyn Seal = &Toy(0x5A);
  let mut token = *b"title=7..";
  let len = seal.seal(b"Issue", &mut token, 7);
  assert_eq!(len, Ok(7 + seal.overhead()));
  assert_eq!(seal.open(b"Project", &mut token[..8]), Err(SealError));
  assert_eq!(seal.open(b"Issue", &mut token[..8]), Ok(7));
  assert_eq!((&token[..7], seal.hides()), (&b"title=7"[..], false));
}

#[test]
fn a_refusal_goes_wherever_an_error_goes() {
  fn sent(e: impl Error + Send + Sync + 'static) -> Box<dyn Error + Send + Sync> {
    e.into()
  }
  assert_eq!(
    sent(Rejection::OtherQuery).to_string(),
    "this is a part of another query"
  );
  assert_eq!(
    sent(SealError).to_string(),
    "the page token could not be sealed or opened"
  );
}

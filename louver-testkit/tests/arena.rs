//! A program that takes all its memory at the start. What it reads, asks and keeps lies in an
//! arena; the heap grants nothing any more, and is not asked. Texts that come from outside are only
//! borrowed.
//!
//! case_a_number_for_a_text: E0277, "this operand cannot be borrowed for `Utf8Vec`"
//! case_a_number_borrowed: E0277, "this operand cannot be borrowed for `i64`"
//! case_a_text_for_an_enum: E0308, "expected `&Kind<_>`, found `&str`"
//! case_a_text_for_one_that_folds: E0277, "this operand cannot be borrowed for `Email`"
//! case_a_value_of_another_newtype: E0277, "this operand cannot be borrowed for `Email`"
//! case_a_row_of_another_composite: E0271, "`<Span as Row>::Entity == Place`"
//! case_ends_of_another_type: E0277, "this operand cannot be borrowed for `Utf8Vec`"
//! case_rows_of_another_entity: E0271, "`<Project as Row>::Entity == Issue`"
#![allow(dead_code, unexpected_cfgs)]

use louver::{enums::*, guard::*, ops, path::*, plan::Context, *};
use louver_testkit::memory::{
  Arena, Heap, Metered, beside_the_heap as beside, whole_or_out_of_memory,
};
use packvec::Utf8Bytes;
use std::{
  alloc::{Allocator, Global},
  fmt::Debug,
};

#[global_allocator]
static HEAP: Heap = Heap;

// ---- what comes from outside: longer than what lies in a handle, so it takes memory to be kept
const ID: &str = "0198f3c2-7d0a-7c31-9a41-5b1c2f0e6d77";
const OTHER: &str = "0198f3c2-7d0a-7c31-9a41-5b1c2f0e6d78";
const LONG: &str = "a text that is longer than what lies in the handle";
const DAYS: [&str; 2] = [
  "2026-12-26T00:00:00.000000000+00:00",
  "2026-12-27T00:00:00.000000000+00:00",
];

// ---- values
/// One that it does not know is kept by its name.
#[derive(Debug)]
enum Kind<A: Allocator = Global> {
  Bug,
  Other(Utf8Bytes<A>),
}

static KIND: EnumMeta =
  EnumMeta::by_name("kind", &[EnumValue::new("bug")]).with_unknown::<Utf8Bytes>();

impl<A: Allocator> Scalar for Kind<A> {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;
  const ENUM: Option<&'static EnumMeta> = Some(&KIND);

  fn lower(v: &Self) -> &str {
    match v {
      Self::Bug => "bug",
      Self::Other(name) => name.as_str(),
    }
  }
}

impl<A: Allocator + Clone> LiftIn<A> for Kind<A> {
  fn lift_in(v: ValueRef<'_>, alloc: &A) -> Result<Self, BadValue> {
    match KIND.lift(v)? {
      Meant::Unknown(Held::Name(name)) => Utf8Bytes::from_name_in(name, alloc)?
        .map(Self::Other)
        .ok_or(BadValue::Unknown(&KIND)),
      _ => Ok(Self::Bug),
    }
  }
}

/// Its own values from any memory.
impl<A: Allocator, B: Allocator> Borrows<Kind<B>> for Kind<A> {
  fn lower_borrowed(v: &Kind<B>) -> &str {
    Kind::lower(v)
  }

  fn storable_borrowed(v: &Kind<B>) -> Result<(), Unstorable> {
    Kind::storable(v)
  }
}

/// Every text is one, so it borrows what a text does; and its own values from any memory.
#[derive(Debug)]
struct UserId<A: Allocator = Global>(Utf8Bytes<A>);

impl<A: Allocator> Scalar for UserId<A> {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;

  fn lower(v: &Self) -> &str {
    v.0.as_str()
  }
}

impl<A: Allocator, V: ?Sized> Borrows<V> for UserId<A>
where
  Utf8Bytes<A>: Borrows<V, Kind = kind::Text>,
{
  fn lower_borrowed(v: &V) -> &str {
    Utf8Bytes::<A>::lower_borrowed(v)
  }

  fn storable_borrowed(v: &V) -> Result<(), Unstorable> {
    Utf8Bytes::<A>::storable_borrowed(v)
  }
}

impl<A: Allocator, B: Allocator> Borrows<UserId<B>> for UserId<A> {
  fn lower_borrowed(v: &UserId<B>) -> &str {
    UserId::lower(v)
  }

  fn storable_borrowed(v: &UserId<B>) -> Result<(), Unstorable> {
    UserId::storable(v)
  }
}

/// Its constructor folds the case, so a bare text stands for none.
#[derive(Debug)]
struct Email<A: Allocator = Global>(Utf8Bytes<A>);

impl<A: Allocator> Scalar for Email<A> {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;

  fn lower(v: &Self) -> &str {
    v.0.as_str()
  }
}

// ---- rows in any memory, and two that only borrow
#[derive(Debug)]
struct Place<A: Allocator = Global> {
  city: Utf8Bytes<A>,
  floor: Option<i64>,
}

/// From an instant up to another, each by its text.
#[derive(Debug)]
struct Span<A: Allocator = Global> {
  start: Utf8Bytes<A>,
  end: Utf8Bytes<A>,
}

#[derive(Debug)]
struct Issue<A: Allocator = Global> {
  id: Utf8Bytes<A>,
  title: Option<Utf8Bytes<A>>,
  kind: Kind<A>,
  author: UserId<A>,
  email: Email<A>,
  tenant: i64,
  place: Place<A>,
  open: Span<A>,
  tags: Vec<Utf8Bytes<A>, A>,
}

struct Project {
  id: i64,
}

/// An issue of which its key alone is known.
struct IssueKey<'a>(&'a str);

struct PlaceRef<'a> {
  city: &'a str,
  floor: Option<i64>,
}

/// The context of a guard.
#[derive(Clone, Copy)]
struct Viewer {
  tenant: i64,
}

impl Place {
  const CITY: Path<Place, Utf8Bytes> = Path::new(0);
  const FLOOR: Path<Place, i64, Maybe> = Path::new(1);
}

impl Span {
  const FROM: Path<Span, Utf8Bytes> = Path::new(0);
  const TO: Path<Span, Utf8Bytes> = Path::new(1);
}

impl Project {
  const ID: Path<Project, i64> = Path::new(0);
}

impl Issue {
  const ID: Path<Issue, Utf8Bytes> = Path::new(0);
  const TITLE: Path<Issue, Utf8Bytes, Maybe> = Path::new(1);
  const KIND: Path<Issue, Kind> = Path::new(2);
  const AUTHOR: Path<Issue, UserId> = Path::new(3);
  const EMAIL: Path<Issue, Email> = Path::new(4);
  const TENANT: Path<Issue, i64> = Path::new(5);
  const PLACE: Path<Issue, Whole<Place>> = Path::new(6);
  const OPEN: Path<Issue, Whole<Span>> = Path::new(7);
  const TAGS: Path<Issue, List<Utf8Bytes>> = Path::new(8);
}

fn cell<K: Scalar>(v: &K::Value) -> Cell<'_> {
  Cell::Value(K::lower(v).into())
}

fn text(v: &str) -> Cell<'_> {
  Cell::Value(ValueRef::Text(v))
}

/// A row without a collection.
macro_rules! rows {
  ($([$($of:tt)*] $row:ty as $entity:ty, $me:ident: $($n:literal => $cell:expr),+;)*) => { $(
    impl<$($of)*> Row for $row {
      type Entity = $entity;

      fn cell(&self, member: u16) -> Cell<'_> {
        let $me = self;
        match member {
          $($n => $cell,)+
          _ => Cell::Null,
        }
      }

      fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
        None
      }
    }
  )* };
}

rows! {
  [A: Allocator] Place<A> as Place, v:
    0 => text(&v.city),
    1 => v.floor.as_ref().map_or(Cell::Null, cell::<i64>);
  [] PlaceRef<'_> as Place, v:
    0 => text(v.city),
    1 => v.floor.as_ref().map_or(Cell::Null, cell::<i64>);
  [A: Allocator] Span<A> as Span, v: 0 => text(&v.start), 1 => text(&v.end);
  [] Project as Project, v: 0 => cell::<i64>(&v.id);
  [] IssueKey<'_> as Issue, v: 0 => text(v.0);
}

impl<A: Allocator> Row for Issue<A> {
  type Entity = Issue;

  fn cell(&self, member: u16) -> Cell<'_> {
    match member {
      0 => text(&self.id),
      1 => self.title.as_ref().map_or(Cell::Null, |v| text(v)),
      2 => cell::<Kind<A>>(&self.kind),
      3 => cell::<UserId<A>>(&self.author),
      4 => cell::<Email<A>>(&self.email),
      5 => cell::<i64>(&self.tenant),
      6 => Cell::Row(&self.place),
      7 => Cell::Row(&self.open),
      8 => Cell::List,
      _ => Cell::Null,
    }
  }

  fn each(&self, member: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    (member == 8).then(|| self.tags.iter().any(|tag| f(text(tag))))
  }
}

impl Members for Place {
  type Guarding = Anywhere;
  const PARTS: Parts = Parts::new(
    "Place",
    &[Place::CITY.named("city"), Place::FLOOR.named("floor")],
    &[],
  );
}

impl Composite for Place {
  type Ops = ops::Equal;
}

impl Members for Span {
  type Guarding = Anywhere;
  const PARTS: Parts = Parts::new(
    "Span",
    &[Span::FROM.named("start"), Span::TO.named("end")],
    &[],
  );
}

impl Composite for Span {
  type Ops = ops::Equal;
}

impl Ranged for Span {
  type Point = Utf8Bytes;
  const START: Path<Span, Utf8Bytes> = Span::FROM;
  const END: Path<Span, Utf8Bytes> = Span::TO;
}

impl Members for Project {
  type Guarding = Ready;
  const PARTS: Parts = Parts::new("Project", &[Project::ID.named("id")], &[]);
}

impl Entity for Project {
  type Key = i64;
  type KeyPaths = (Path<Project, i64>,);
  const KEY: Self::KeyPaths = (Project::ID,);
}

impl Members for Issue {
  type Guarding = NeedsGuard<Viewer>;
  const PARTS: Parts = Parts::new(
    "Issue",
    &[
      Issue::ID.named("id"),
      Issue::TITLE.named("title"),
      Issue::KIND.named("kind"),
      Issue::AUTHOR.named("author"),
      Issue::EMAIL.named("email"),
      Issue::TENANT.named("tenant"),
      Issue::PLACE.named("place"),
      Issue::OPEN.named("open"),
      Issue::TAGS.named("tags"),
    ],
    &[],
  );
}

impl Entity for Issue {
  type Key = Utf8Bytes;
  type KeyPaths = (Path<Issue, Utf8Bytes>,);
  const KEY: Self::KeyPaths = (Issue::ID,);
}

/// The rows of its own tenant, and those of one author.
impl GuardIn for Issue {
  type By = Viewer;

  fn guard_in<'m>(by: &Viewer, memory: Memory<'m>) -> Filter<Self, Memory<'m>> {
    let author = Issue::AUTHOR.within(memory).borrowed();
    Issue::TENANT
      .within(memory)
      .eq(by.tenant)
      .or(author.eq(OTHER))
  }
}

// ---- the program
/// A row that is read into that memory.
fn read<A: Allocator + Clone>(alloc: &A) -> Result<Issue<A>, BadValue> {
  let text = |v| Utf8Bytes::lift_in(ValueRef::Text(v), alloc);
  let mut tags = Vec::new_in(alloc.clone());
  tags.try_reserve(2).map_err(|_| OutOfMemory)?;
  tags.extend([text(LONG)?, text("ui")?]);
  Ok(Issue {
    id: text(ID)?,
    title: Some(text(LONG)?),
    kind: Kind::lift_in(ValueRef::Text(LONG), alloc)?,
    author: UserId(text(OTHER)?),
    email: Email(text(LONG)?),
    tenant: 7,
    place: Place {
      city: text(LONG)?,
      floor: None,
    },
    open: Span {
      start: text(DAYS[0])?,
      end: text(DAYS[1])?,
    },
    tags,
  })
}

/// Conditions whose operands are only borrowed: from outside, or from a row in that memory.
fn asked<A: Allocator + Clone>(row: &Issue<A>, a: A) -> [Filter<Issue, A>; 13] {
  let here = PlaceRef {
    city: LONG,
    floor: Some(3),
  };
  [
    Issue::ID.within(a.clone()).borrowed().is_in([ID, OTHER]),
    Issue::ID.within(a.clone()).borrowed().ne(&row.id),
    Issue::TITLE.within(a.clone()).borrowed().eq(LONG),
    Issue::KIND.within(a.clone()).borrowed().eq(&row.kind),
    Issue::AUTHOR.within(a.clone()).borrowed().eq(ID),
    Issue::AUTHOR.within(a.clone()).borrowed().ne(&row.author),
    Issue::PLACE.within(a.clone()).borrowed().eq(&here),
    Issue::PLACE.within(a.clone()).borrowed().ne(&row.place),
    Issue::OPEN
      .within(a.clone())
      .borrowed()
      .overlaps(DAYS[0]..DAYS[1]),
    Issue::OPEN
      .within(a.clone())
      .borrowed()
      .encloses(&row.open.start..&row.open.end),
    Issue::OPEN
      .within(a.clone())
      .borrowed()
      .enclosed_by(DAYS[0]..DAYS[0]),
    Issue::TAGS.within(a.clone()).borrowed().has(LONG),
    Issue::TAGS.within(a).borrowed().has_all(&row.tags),
  ]
}

/// From what was sent up to the questions, a guard and its context: all of it lies in `a`.
fn program<A: Allocator + Clone + Debug>(a: A) -> Result<impl Debug, BadValue> {
  let row = read(&a)?;
  let [one, more @ ..] = asked(&row, a.clone());
  let list = Request::list_in(a.clone())
    .filter(one.and(Filter::any_in(more, a.clone())))
    .order([Issue::ID.desc()])
    .take(Take::first(20).after(LONG));
  let copy = list.copy_in(a.clone());
  let named = Request::by_rows_in(&[IssueKey(ID), IssueKey(OTHER)], a.clone());
  let again = Request::by_rows_in([&row], a.clone());
  let by = Context::new_in(Viewer { tenant: 7 }, a.clone());
  let guard = by.as_ref().map(|by| {
    let by = by.get().downcast_ref().expect("the viewer");
    Issue::guard_in(by, &a).copy_in(a.clone())
  });
  let guard = guard.map_err(|why| *why);
  Ok((row, list, copy, named, again, guard))
}

#[test]
fn a_program_in_an_arena_asks_the_heap_for_nothing() {
  let arena = Arena::new(1 << 16);
  let said = beside(|| program(&arena));
  assert_eq!(said, format!("{:?}", program(Global)));
  assert!(!said.contains("OutOfMemory") && arena.used() > 0, "{said}");
}

#[test]
fn a_program_is_whole_or_out_of_memory() {
  let asked = whole_or_out_of_memory(|memory| beside(|| program(memory)));
  assert!(asked > 60, "{asked}");
}

/// To pass an operand takes nothing, and to keep it takes what it does by value.
#[test]
fn a_borrowed_operand_takes_what_its_value_takes() {
  let (own, there) = (Metered::granting_all(), Metered::granting_all());
  let row = read(&&own).unwrap();
  let before = own.asked();
  let title = || Issue::TITLE.within(&there);
  drop(title().borrowed().eq(row.title.as_ref().unwrap()));
  let borrowed = there.asked();
  drop(title().eq(Utf8Bytes::copy_from_str(LONG)));
  assert!(borrowed > 0 && there.asked() == 2 * borrowed);
  assert_eq!((there.held(), own.asked()), (0, before))
}

#[cfg(case_a_number_for_a_text)]
fn wrong() -> Filter<Issue> {
  Issue::TITLE.borrowed().eq(&5)
}

#[cfg(case_a_number_borrowed)]
fn wrong() -> Filter<Issue> {
  Issue::TENANT.borrowed().is_in(&[5])
}

#[cfg(case_a_text_for_an_enum)]
fn wrong() -> Filter<Issue> {
  Issue::KIND.borrowed().eq("bug")
}

#[cfg(case_a_text_for_one_that_folds)]
fn wrong() -> Filter<Issue> {
  Issue::EMAIL.borrowed().is_in(["Bob@X.org"])
}

#[cfg(case_a_value_of_another_newtype)]
fn wrong(row: &Issue) -> Filter<Issue> {
  Issue::EMAIL.borrowed().is_in([&row.author])
}

#[cfg(case_a_row_of_another_composite)]
fn wrong(row: &Issue) -> Filter<Issue> {
  Issue::PLACE.borrowed().is_in([&row.open])
}

#[cfg(case_ends_of_another_type)]
fn wrong() -> Filter<Issue> {
  Issue::OPEN.borrowed().overlaps(&1..&2)
}

#[cfg(case_rows_of_another_entity)]
fn wrong(rows: &[Project]) -> Request<Issue> {
  Request::<Issue>::by_rows(rows)
}

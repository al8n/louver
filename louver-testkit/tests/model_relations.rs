//! A model of relations in the types, in the plan and in memory. A path is at most eight numbers, a link is a path whose last step is a relation, and the
//! metadata hold the rest; so a reference inside a composite or an element is an ordinary link, lifted by the path that leads to it. It states that
//!   - filters over every relation, in both signs and over up to three hops, answer like a separate evaluator of three values that knows no metadata;
//!   - no road reads an entity whose guard the plan lacks: a filter, `narrow`, `replace`, `nested`, an order, a member read through a reference. The query
//!     keeps the context that its guards are made from, so a condition that comes later brings its guards and takes no context;
//!   - an entity is known by its type's id, and a relation by its holder's id, its prefix and its number, never by an address: a debug build may hold one
//!     constant in several places. Here every link names its types by a second copy of their metadata (`twin`), so every build does;
//!   - a relation is restricted when one of its pairs ties a restricted member to an open one;
//!   - rows under a parent, a relation test answered elsewhere and an order through references are right, and a row costs no allocation;
//!   - only the key, or a `unique` whose members are never null, completes an order; pages in memory go by `compare`, also from a position that nobody issued,
//!     and the plan's own seek, whose value only a join has, agrees.
//! A macro stands in for the derive. A constant of a type that nobody uses is never evaluated, so its assertions never run: whoever writes a relation also
//! writes `const _: () = { let _ = Comment::ISSUE; };`.
//! `fault_guards_of_the_filter_alone` adds no guard later, takes a test's handle for any query and restricts no relation; `fault_known_by_address` knows an
//! entity and a relation by the address of their constants; `fault_null_completes` lets a `unique` complete an order though its member may be null.
//!
//! case_back_of_a_member: E0599
//! case_back_of_another: E0308
//! case_back_of_nothing: E0599
//! case_composite_elsewhere: E0599
//! case_composite_unguarded: E0599
//! case_far_in_a_pair: E0277, "a path through a reference names no member of this row"
//! case_foreign_element: E0308
//! case_half_a_key: E0080, "a reference names every part of its target's key"
//! case_is_on_many: E0599
//! case_join_to_many_as_one: E0080, "to one: the pairs cover the target's key or a `unique`"
//! case_lift_of_another: E0308
//! case_lift_too_long: E0080, "make more than eight steps"
//! case_no_guard: E0599
//! case_no_guard_nested: E0599
//! case_nullable_key: E0308
//! case_other_context: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_other_entity: E0308
//! case_two_may_point_back: E0080, "back to one: mark the reference `unique`"
//! case_two_members: E0308
//! case_unguarded_to_guarded: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_wrong_key: E0308
//! fault_guards_of_the_filter_alone: fails when run
//! fault_known_by_address: fails when run
//! fault_null_completes: fails when run
#![allow(clippy::all, unexpected_cfgs)]
#![deny(unsafe_code)]
#![allow(dead_code)]
use std::{
  alloc::{GlobalAlloc, Layout, System},
  any::{Any, TypeId},
  cmp::Ordering,
  collections::BTreeMap,
  marker::PhantomData,
};

// ================================================================================= values and rows
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum V<'a> {
  Int(i64),
  Text(&'a str),
}

#[derive(Clone, PartialEq, PartialOrd, Debug)]
pub enum Own {
  Int(i64),
  Text(String),
}

impl Own {
  fn get(&self) -> V<'_> {
    match self {
      Own::Int(v) => V::Int(*v),
      Own::Text(v) => V::Text(v),
    }
  }
}

impl V<'_> {
  fn own(self) -> Own {
    match self {
      V::Int(v) => Own::Int(v),
      V::Text(v) => Own::Text(v.into()),
    }
  }
}

pub enum Cell<'a> {
  Null,
  One(V<'a>),
  Row(&'a dyn Row),
  List(&'a dyn Items),
}

pub trait Items {
  fn len(&self) -> usize;

  fn at(&self, i: usize) -> Cell<'_>;
} // an element: a value, or a row

pub trait Row {
  fn cell(&self, member: u16) -> Cell<'_>;
}

pub trait Scalar: Sized + 'static {
  fn view(&self) -> V<'_>;

  fn from(v: &Val) -> Self;
}

/// What the type of a field says of itself, for the metadata.
pub trait Member: Sized {
  const NULLABLE: bool = false;
  const LIST: bool = false;
  const INSIDE: Option<MetaFn> = None;

  fn cell(&self) -> Cell<'_>;

  fn read(v: &Val) -> Self;
}

impl<T: Scalar> Member for T {
  fn cell(&self) -> Cell<'_> {
    Cell::One(self.view())
  }

  fn read(v: &Val) -> Self {
    T::from(v)
  }
}

impl<T: Scalar> Member for Option<T> {
  const NULLABLE: bool = true;

  fn cell(&self) -> Cell<'_> {
    self.as_ref().map_or(Cell::Null, |v| Cell::One(v.view()))
  }

  fn read(v: &Val) -> Self {
    (*v != Val::Null).then(|| T::from(v))
  }
}

impl<T: Member> Items for Vec<T> {
  fn len(&self) -> usize {
    Vec::len(self)
  }

  fn at(&self, i: usize) -> Cell<'_> {
    self[i].cell()
  }
}

impl<T: Scalar> Member for Vec<T> {
  const LIST: bool = true;

  fn cell(&self) -> Cell<'_> {
    Cell::List(self)
  }

  fn read(v: &Val) -> Self {
    v.list().iter().map(T::from).collect()
  }
}

impl Scalar for i64 {
  fn view(&self) -> V<'_> {
    V::Int(*self)
  }

  fn from(v: &Val) -> Self {
    v.int()
  }
}

impl Scalar for String {
  fn view(&self) -> V<'_> {
    V::Text(self)
  }

  fn from(v: &Val) -> Self {
    let Val::Text(t) = v else { panic!() };
    t.clone()
  }
}

macro_rules! ids { ($($N:ident)*) => { $(#[derive(Clone, Copy, PartialEq, Debug)] pub struct $N(pub i64); impl Scalar for $N { fn view(&self) -> V<'_> { V::Int(self.0) } fn from(v: &Val) -> Self { $N(v.int()) } })* } }

ids!(ProjectId UserId LabelId CountryId Tenant);

// ================================================================================= paths: numbers into the metadata
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Steps {
  len: u8,
  at: [u16; 8],
}

const LINK: u16 = 0x8000; // the number of a relation, not of a member

impl Steps {
  const NONE: Steps = Steps { len: 0, at: [0; 8] };

  const fn one(at: u16) -> Self {
    let mut s = Self::NONE;
    s.at[0] = at;
    s.len = 1;
    s
  }

  const fn then(mut self, o: Steps) -> Self {
    assert!(self.len + o.len <= 8, "a path has at most eight steps");
    let mut i = 0;
    while i < o.len {
      self.at[(self.len + i) as usize] = o.at[i as usize];
      i += 1
    }
    self.len += o.len;
    self
  }

  const fn starts_with(&self, o: &Steps) -> bool {
    if self.len < o.len {
      return false;
    }
    let mut i = 0;
    while i < o.len as usize {
      if self.at[i] != o.at[i] {
        return false;
      }
      i += 1
    }
    true
  }

  fn get(&self) -> &[u16] {
    &self.at[..self.len as usize]
  }
}

/// Whether a path can be null. `Far`: it passes a reference, so it is null where a step finds no visible row, and no member that a row holds.
pub struct Never;

pub struct Maybe;

pub struct Far;

pub trait NullState {
  type Or<M: NullState>: NullState;
  type Else: NullState;
}

impl NullState for Never {
  type Or<M: NullState> = M;
  type Else = Maybe;
}

impl NullState for Maybe {
  type Or<M: NullState> = M::Else;
  type Else = Maybe;
}

impl NullState for Far {
  type Or<M: NullState> = Far;
  type Else = Far;
}

/// Only a member that the entity's own row holds can be a key's part, a pair's side, an index's column.
#[diagnostic::on_unimplemented(
  message = "a path through a reference names no member of this row",
  label = "it passes a reference"
)]
pub trait Stored: NullState {}

impl Stored for Never {}

impl Stored for Maybe {}

pub trait CanBeNull: NullState {}

impl CanBeNull for Maybe {}

impl CanBeNull for Far {}

pub struct List<K>(PhantomData<K>);

pub struct Path<R, K, N = Never> {
  at: Steps,
  of: PhantomData<fn() -> (R, K, N)>,
}

impl<R, K, N> Clone for Path<R, K, N> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<R, K, N> Copy for Path<R, K, N> {}

impl<R, K, N> Path<R, K, N> {
  const fn member(at: u16) -> Self {
    Path {
      at: Steps::one(at),
      of: PhantomData,
    }
  }
}

// ================================================================================= metadata: constants, linked by function pointers where two types name each other
pub type MetaFn = fn() -> &'static Meta;

type GuardFn = fn(&dyn Any) -> Option<Vec<Said>>;

#[derive(Clone, Copy)]
pub struct MemberMeta {
  name: &'static str,
  nullable: bool,
  restricted: bool,
  list: bool,
  inside: Option<MetaFn>,
}

/// What the derive writes, or a hand: names and shapes. It has no place to say that there is a guard, or none.
pub struct Parts {
  name: &'static str,
  keys: &'static [&'static [Steps]],
  members: &'static [MemberMeta],
  relations: &'static [RawLink],
  closed: bool,
}

impl Parts {
  const fn new(
    name: &'static str,
    keys: &'static [&'static [Steps]],
    members: &'static [MemberMeta],
    relations: &'static [RawLink],
    closed: bool,
  ) -> Self {
    let mut i = 0;
    while i < relations.len() {
      assert!(
        relations[i].number as usize == i,
        "a relation's number is its place in the metadata"
      );
      i += 1
    }
    Parts {
      name,
      keys,
      members,
      relations,
      closed,
    }
  }
}

/// Made by louver alone, out of a type's parts and of what the type says of a guard.
pub struct Meta {
  parts: &'static Parts,
  id: fn() -> TypeId,
  standing: Standing,
  copy: u8,
}

impl std::ops::Deref for Meta {
  type Target = Parts;

  fn deref(&self) -> &Parts {
    self.parts
  }
}

#[derive(Clone, Copy)]
pub enum Standing {
  Composite,
  Unguarded,
  By(GuardFn),
}

mod meta {
  use super::*;

  struct Made<T>(PhantomData<T>);

  impl<T: Members> Made<T> {
    const META: &'static Meta = &Meta {
      parts: &T::PARTS,
      id: TypeId::of::<T>,
      standing: <T::Guarding as Stands<T>>::STANDING,
      copy: 0,
    };
  }

  impl Meta {
    pub const fn of<T: Members>() -> &'static Meta {
      Made::<T>::META
    }

    pub fn id(&self) -> TypeId {
      (self.id)()
    }
  }

  /// The same again at another address, as a debug build or a second crate may hold it. Every link here names its types by this one, so nothing can lean on an address.
  struct Twin<T>(PhantomData<T>);

  impl<T: Members> Twin<T> {
    const META: &'static Meta = &Meta {
      parts: &T::PARTS,
      id: TypeId::of::<T>,
      standing: <T::Guarding as Stands<T>>::STANDING,
      copy: 1,
    };
  }

  pub const fn twin<T: Members>() -> &'static Meta {
    Twin::<T>::META
  }
}

/// Whether two metadata are one type's.
fn same(a: &'static Meta, b: &'static Meta) -> bool {
  if cfg!(fault_known_by_address) {
    std::ptr::eq(a, b)
  } else {
    a.id() == b.id()
  }
}

/// The type's one statement. An entity: `Ready`, or `NeedsGuard<By>`. A composite: `Anywhere`, or `Inside<By>`, the context that its references need.
pub struct Ready;

pub struct NeedsGuard<By>(PhantomData<fn() -> By>);

pub struct Anywhere;

pub struct Inside<By>(PhantomData<fn() -> By>);

pub trait Stands<T> {
  const STANDING: Standing;
}

impl<T> Stands<T> for Ready {
  const STANDING: Standing = Standing::Unguarded;
}

impl<T> Stands<T> for Anywhere {
  const STANDING: Standing = Standing::Composite;
}

impl<T, By> Stands<T> for Inside<By> {
  const STANDING: Standing = Standing::Composite;
}

impl<T: Guarded<By = By>, By: Clone + Send + Sync + 'static> Stands<T> for NeedsGuard<By> {
  const STANDING: Standing = Standing::By(|by| by.downcast_ref::<By>().map(|by| T::guard(by).0));
}

pub trait OfRows {}

impl OfRows for Ready {}

impl<By> OfRows for NeedsGuard<By> {}

/// A type with members: an entity or a composite. `KEYS`: the sets of members that name one row, the key first, then each `unique` one.
pub trait Members: Row + Sized + 'static {
  type Guarding: Stands<Self>;
  const KEYS: &'static [&'static [Steps]];
  const PARTS: Parts;
}

pub trait Entity: Members<Guarding: OfRows> {
  type KeyPaths;
  const KEY: Self::KeyPaths;
}

pub trait Composite: Members {}

pub trait Guarded: Entity<Guarding = NeedsGuard<Self::By>> {
  type By: Clone + Send + Sync + 'static;

  fn guard(by: &Self::By) -> Filter<Self>;
}

/// Which rows may be reached from which: both need one context, or the target needs none.
#[diagnostic::on_unimplemented(
  message = "a relation would reach rows that need a guard this side cannot give",
  note = "guard both entities by one context; `fn guard(_) -> Filter::always()` is a guard that lets every row pass",
  note = "a composite that holds a reference to a guarded entity says whose: `#[louver(context = Viewer)]`"
)]
pub trait ReachedFrom<S> {}

impl<By> ReachedFrom<NeedsGuard<By>> for NeedsGuard<By> {}

impl<By> ReachedFrom<Inside<By>> for NeedsGuard<By> {}

impl<S> ReachedFrom<S> for Ready {}

impl<By> ReachedFrom<NeedsGuard<By>> for Inside<By> {}

impl<By> ReachedFrom<Inside<By>> for Inside<By> {}

impl<S> ReachedFrom<S> for Anywhere {}

// ================================================================================= links
pub struct One;

pub struct Many;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Access {
  Unsaid,
  Open,
  Restricted,
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
pub enum PairOp {
  Same,
} // overlaps and encloses may come

#[derive(Clone, Copy)]
pub struct RawPair {
  mine: Steps,
  its: Steps,
  op: PairOp,
} // from the row that holds the reference; from the row it names

/// A relation. `way` leads from `root`, an entity or a composite, to the row that holds the reference: through composites, and at most one collection.
#[derive(Clone, Copy)]
pub struct RawLink {
  name: &'static str,
  number: u16,
  root: MetaFn,
  to: MetaFn,
  way: Steps,
  pairs: [RawPair; 9],
  len: u8,
  back: bool,
  one: bool,
  access: Access,
}

pub struct Pair<S, T>(RawPair, PhantomData<fn() -> (S, T)>);

/// Two members of one type, one on each side: the only place where louver lets two members meet.
pub const fn pair<S, T, K, N: Stored, M: Stored>(
  mine: Path<S, K, N>,
  its: Path<T, K, M>,
) -> Pair<S, T> {
  Pair(
    RawPair {
      mine: mine.at,
      its: its.at,
      op: PairOp::Same,
    },
    PhantomData,
  )
}

impl<S, K: Scalar, N> Path<S, List<K>, N> {
  /** An element's own path. */
  pub const fn item(self) -> Path<K, K, Never> {
    Path {
      at: Steps::NONE,
      of: PhantomData,
    }
  }
}

pub struct Link<S, T, A> {
  at: Steps,
  raw: RawLink,
  of: PhantomData<fn() -> (S, T, A)>,
}

impl<S, T, A> Clone for Link<S, T, A> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<S, T, A> Copy for Link<S, T, A> {}

/// Whether the pairs name every part of one of these sets. A pair of two composites names every part inside them.
const fn covers(raw: &RawLink, theirs: bool, keys: &[&[Steps]]) -> bool {
  let mut k = 0;
  while k < keys.len() {
    let (mut p, mut all) = (0, keys[k].len() > 0);
    while p < keys[k].len() {
      let (mut i, mut found) = (0, false);
      while i < raw.len as usize {
        let side = if theirs {
          raw.pairs[i].its
        } else {
          raw.way.then(raw.pairs[i].mine)
        };
        if keys[k][p].starts_with(&side) {
          found = true
        }
        i += 1
      }
      if !found {
        all = false
      }
      p += 1
    }
    if all {
      return true;
    }
    k += 1
  }
  false
}

const fn make<S, T>(
  number: u16,
  name: &'static str,
  root: MetaFn,
  to: MetaFn,
  way: Steps,
  pairs: &[Pair<S, T>],
  one: bool,
) -> RawLink {
  assert!(
    !pairs.is_empty() && pairs.len() <= 9,
    "a link has one to nine pairs: eight parts of a key, and one for a tag"
  );
  let mut raw = [RawPair {
    mine: Steps::NONE,
    its: Steps::NONE,
    op: PairOp::Same,
  }; 9];
  let mut i = 0;
  while i < pairs.len() {
    raw[i] = pairs[i].0;
    i += 1
  }
  RawLink {
    name,
    number,
    root,
    to,
    way,
    pairs: raw,
    len: pairs.len() as u8,
    back: false,
    one,
    access: Access::Unsaid,
  }
}

impl<S: Members, T: Entity> Link<S, T, One> {
  /// This row holds the target's whole key.
  pub const fn reference(number: u16, name: &'static str, pairs: &[Pair<S, T>]) -> Self
  where
    T::Guarding: ReachedFrom<S::Guarding>,
  {
    let raw = make(
      number,
      name,
      meta::twin::<S>,
      meta::twin::<T>,
      Steps::NONE,
      pairs,
      true,
    );
    assert!(
      covers(&raw, true, &[T::KEYS[0]]),
      "a reference names every part of its target's key"
    );
    Self::of(raw)
  }
}

impl<S: Members, T: Entity> Link<S, T, Many> {
  /// A stored list of references: each element is the target's key, or a composite that holds it.
  pub const fn references<K, N: Stored>(
    number: u16,
    name: &'static str,
    list: Path<S, List<K>, N>,
    pairs: &[Pair<K, T>],
  ) -> Self
  where
    T::Guarding: ReachedFrom<S::Guarding>,
  {
    let raw = make(
      number,
      name,
      meta::twin::<S>,
      meta::twin::<T>,
      list.at,
      pairs,
      false,
    );
    assert!(
      covers(&raw, true, &[T::KEYS[0]]),
      "a reference names every part of its target's key"
    );
    Self::of(raw)
  }

  /// Rows whose members are equal, without a reference.
  pub const fn join(number: u16, name: &'static str, pairs: &[Pair<S, T>]) -> Self
  where
    T::Guarding: ReachedFrom<S::Guarding>,
  {
    Self::of(make(
      number,
      name,
      meta::twin::<S>,
      meta::twin::<T>,
      Steps::NONE,
      pairs,
      false,
    ))
  }
}

impl<S: Members, T: Entity> Link<S, T, One> {
  /// The same, to one: the pairs cover the target's key, or a `unique` of it. A null meets nothing, so there the `unique` may hold nulls.
  pub const fn join_one(number: u16, name: &'static str, pairs: &[Pair<S, T>]) -> Self
  where
    T::Guarding: ReachedFrom<S::Guarding>,
  {
    let raw = make(
      number,
      name,
      meta::twin::<S>,
      meta::twin::<T>,
      Steps::NONE,
      pairs,
      true,
    );
    assert!(
      covers(&raw, true, T::KEYS),
      "to one: the pairs cover the target's key or a `unique`, or several rows may be meant"
    );
    Self::of(raw)
  }
}

/// The way through a composite, put before the way of its reference. A part of the key lies at the end of both, and that path has its eight steps too.
const fn lifted(before: Steps, raw: &RawLink) -> Steps {
  let way = before.then(raw.way);
  let mut i = 0;
  while i < raw.len as usize {
    assert!(
      way.len + raw.pairs[i].mine.len <= 8,
      "the lift and the reference's member make more than eight steps"
    );
    i += 1
  }
  way
}

impl<S, T, A> Link<S, T, A> {
  const fn of(raw: RawLink) -> Self {
    Link {
      at: Steps::one(LINK | raw.number),
      raw,
      of: PhantomData,
    }
  }

  pub const fn open(mut self) -> Self {
    self.raw.access = Access::Open;
    self
  }

  pub const fn restricted(mut self) -> Self {
    self.raw.access = Access::Restricted;
    self
  }
}

impl<S: Entity, T: Entity, A> Link<S, T, A> {
  const fn turned(self, number: u16, name: &'static str, one: bool) -> RawLink {
    assert!(!self.raw.back, "a way back is made from the reference");
    RawLink {
      name,
      number,
      back: true,
      one,
      ..self.raw
    }
  }

  /// The reference read backward. It takes the reference's own `open` or `restricted`, unless it says otherwise.
  pub const fn back(self, number: u16, name: &'static str) -> Link<T, S, Many>
  where
    S::Guarding: ReachedFrom<T::Guarding>,
  {
    Link::of(self.turned(number, name, false))
  }

  pub const fn back_to_one(self, number: u16, name: &'static str) -> Link<T, S, One>
  where
    S::Guarding: ReachedFrom<T::Guarding>,
  {
    assert!(
      covers(&self.raw, false, S::KEYS),
      "back to one: mark the reference `unique`, or several rows may point here"
    );
    Link::of(self.turned(number, name, true))
  }
}

/// A composite's reference, seen from the row that holds the composite. The composite's context is the holder's, or it needs none.
impl<R: Members, C: Composite, N: Stored> Path<R, C, N>
where
  C::Guarding: ReachedFrom<R::Guarding>,
{
  pub const fn to<T: Members, A>(self, link: Link<C, T, A>) -> Link<R, T, A> {
    Link {
      at: self.at.then(link.at),
      raw: RawLink {
        root: meta::twin::<R>,
        way: lifted(self.at, &link.raw),
        ..link.raw
      },
      of: PhantomData,
    }
  }
}

/// The references that the elements of a collection hold, seen from the row that holds the collection.
impl<R: Members, C: Composite, N: Stored> Path<R, List<C>, N>
where
  C::Guarding: ReachedFrom<R::Guarding>,
{
  pub const fn each<T: Members>(self, link: Link<C, T, One>) -> Link<R, T, Many> {
    Link {
      at: self.at.then(link.at),
      raw: RawLink {
        root: meta::twin::<R>,
        way: lifted(self.at, &link.raw),
        one: false,
        ..link.raw
      },
      of: PhantomData,
    }
  }
}

// ================================================================================= filters, orders, requests: what a caller says
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
  Null,
  Eq,
  Lt,
  StartsWith,
  Has,
  KeyIn,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Quant {
  Is,
  Found,
  Any,
  All,
  CountGe(i64),
}

#[derive(Clone, Debug)]
pub enum Said {
  All(u32),
  Any(u32),
  Not(u32),
  Test(Steps, Op, Vec<Own>),
  Through(Steps, Quant, u32),
} // the number: nodes inside. `Through`: a relation, or a collection

pub struct Filter<E>(Vec<Said>, PhantomData<fn() -> E>);

impl<E> Clone for Filter<E> {
  fn clone(&self) -> Self {
    Filter(self.0.clone(), PhantomData)
  }
}

fn put(head: Said, tail: impl IntoIterator<Item = Said>) -> Vec<Said> {
  std::iter::once(head).chain(tail).collect()
}

impl<E> Filter<E> {
  pub fn always() -> Self {
    Filter(vec![Said::All(0)], PhantomData)
  }

  pub fn all(of: Vec<Filter<E>>) -> Self {
    let v: Vec<Said> = of.into_iter().flat_map(|f| f.0).collect();
    Filter(put(Said::All(v.len() as u32), v), PhantomData)
  }

  pub fn any(of: Vec<Filter<E>>) -> Self {
    let v: Vec<Said> = of.into_iter().flat_map(|f| f.0).collect();
    Filter(put(Said::Any(v.len() as u32), v), PhantomData)
  }

  pub fn not(self) -> Self {
    Filter(put(Said::Not(self.0.len() as u32), self.0), PhantomData)
  }

  pub fn and(self, o: Self) -> Self {
    Self::all(vec![self, o])
  }
}

impl<E, K: Scalar, N> Path<E, K, N> {
  fn test(self, op: Op, args: Vec<Own>) -> Filter<E> {
    Filter(vec![Said::Test(self.at, op, args)], PhantomData)
  }

  pub fn eq(self, v: K) -> Filter<E> {
    self.test(Op::Eq, vec![v.view().own()])
  }

  pub fn lt(self, v: K) -> Filter<E> {
    self.test(Op::Lt, vec![v.view().own()])
  }

  pub fn is_in(self, v: Vec<K>) -> Filter<E> {
    self.test(
      Op::KeyIn,
      sorted(v.iter().map(|v| v.view().own()).collect()),
    )
  }

  pub fn asc(self) -> SortKey<E> {
    SortKey {
      at: self.at,
      desc: false,
      first: true,
      of: PhantomData,
    }
  }

  pub fn desc(self) -> SortKey<E> {
    SortKey {
      at: self.at,
      desc: true,
      first: false,
      of: PhantomData,
    }
  } // nulls below every value
}

fn sorted(mut v: Vec<Own>) -> Vec<Own> {
  v.sort_by(|a, b| a.partial_cmp(b).unwrap());
  v
}

impl<E, N> Path<E, String, N> {
  pub fn starts_with(self, v: &str) -> Filter<E> {
    self.test(Op::StartsWith, vec![Own::Text(v.into())])
  }
}

impl<E, K: Scalar, N: CanBeNull> Path<E, K, N> {
  pub fn is_null(self) -> Filter<E> {
    self.test(Op::Null, vec![])
  }
}

impl<R: Members, C: Composite, N: NullState> Path<R, C, N>
where
  C::Guarding: ReachedFrom<R::Guarding>,
{
  pub const fn then<K, M: NullState>(self, to: Path<C, K, M>) -> Path<R, K, N::Or<M>> {
    Path {
      at: self.at.then(to.at),
      of: PhantomData,
    }
  }
}

impl<R: Members, C: Composite, N> Path<R, List<C>, N>
where
  C::Guarding: ReachedFrom<R::Guarding>,
{
  pub fn any(self, p: Filter<C>) -> Filter<R> {
    say(self.at, Quant::Any, p)
  }

  pub fn all(self, p: Filter<C>) -> Filter<R> {
    say(self.at, Quant::All, p)
  }
}

fn say<S, T>(at: Steps, q: Quant, p: Filter<T>) -> Filter<S> {
  Filter(
    put(Said::Through(at, q, p.0.len() as u32), p.0),
    PhantomData,
  )
}

impl<S, T> Link<S, T, One> {
  pub fn is(self, p: Filter<T>) -> Filter<S> {
    say(self.at, Quant::Is, p)
  }

  pub fn is_found(self) -> Filter<S> {
    say(self.at, Quant::Found, Filter::<T>::always())
  }

  /// A member reached through a reference, used as one of this row's own.
  pub const fn then<K, N>(self, to: Path<T, K, N>) -> Path<S, K, Far> {
    Path {
      at: self.at.then(to.at),
      of: PhantomData,
    }
  }
}

impl<S, T> Link<S, T, Many> {
  pub fn any(self, p: Filter<T>) -> Filter<S> {
    say(self.at, Quant::Any, p)
  }

  pub fn all(self, p: Filter<T>) -> Filter<S> {
    say(self.at, Quant::All, p)
  }

  pub fn none(self, p: Filter<T>) -> Filter<S> {
    self.any(p).not()
  }

  pub fn count_ge(self, n: i64) -> Filter<S> {
    say(self.at, Quant::CountGe(n), Filter::<T>::always())
  }
}

pub struct SortKey<E> {
  at: Steps,
  desc: bool,
  first: bool,
  of: PhantomData<fn() -> E>,
}

/// A member of a related row, wanted in the same statement: named here, so that its entity's guard is made with the others.
pub struct Wanted<E> {
  at: Steps,
  of: PhantomData<fn() -> E>,
}

impl<E, K, N> From<Path<E, K, N>> for Wanted<E> {
  fn from(p: Path<E, K, N>) -> Self {
    Wanted {
      at: p.at,
      of: PhantomData,
    }
  }
}

pub struct Request<E> {
  filter: Filter<E>,
  order: Vec<SortKey<E>>,
  with: Vec<Wanted<E>>,
}

impl<E> Request<E> {
  pub fn list() -> Self {
    Request {
      filter: Filter::always(),
      order: vec![],
      with: vec![],
    }
  }

  pub fn filter(mut self, f: Filter<E>) -> Self {
    self.filter = f;
    self
  }

  pub fn order(mut self, by: impl IntoIterator<Item = SortKey<E>>) -> Self {
    self.order = by.into_iter().collect();
    self
  }

  pub fn with(mut self, m: impl Into<Wanted<E>>) -> Self {
    self.with.push(m.into());
    self
  }
}

impl<E> From<Filter<E>> for Request<E> {
  fn from(f: Filter<E>) -> Self {
    Request::list().filter(f)
  }
}

// ================================================================================= the plan, the gate, the guard
#[non_exhaustive]
#[derive(Clone)]
pub enum Node {
  Always,
  Never,
  And(Group),
  Or(Group),
  Test(Test),
  Each(Each),
  Related(Related),
}

#[derive(Clone)]
pub struct Group {
  len: u32,
}

/// What a test asks: a member of the row at hand, or in a seek the n-th key of the resolved order, which may lie beyond a reference: only its join has the value.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Subject {
  Member(Steps),
  Key(u8),
}

#[derive(Clone)]
pub struct Test {
  of: Subject,
  op: Op,
  negated: bool,
  args: Vec<Own>,
}

#[derive(Clone)]
pub struct Each {
  at: Steps,
  q: Quant,
  negated: bool,
  len: u32,
}

#[derive(Clone)]
pub struct Related {
  link: u16,
  q: Quant,
  negated: bool,
  len: u32,
} // `link`: its place in the plan's list

/// A relation as a plan holds it, each once: which rows to read, and the parts of the key on both sides, from the row or from the element that holds them.
#[derive(Clone)]
pub struct Reach {
  from: &'static Meta,
  prefix: Steps,
  raw: &'static RawLink,
  far: &'static Meta,
  list: Option<Steps>,
  held: Vec<Steps>,
  named: Vec<Steps>,
}

/// The guard of an entity, or the reason why it has none. One entry for each guarded entity that any part of the plan reads.
#[derive(Clone)]
pub struct Entry {
  of: &'static Meta,
  by: Kept,
}

#[derive(Clone)]
pub enum Kept {
  Guard(Vec<Node>),
  Waived(&'static str),
}

/// What the guards are made from: the query's own copy of the context, so that a condition which comes later needs none; or a waiver, for whatever it reaches too.
pub enum By {
  Unsaid,
  Context(Box<dyn Held>),
  Waived(&'static str),
}

impl Clone for By {
  fn clone(&self) -> Self {
    match self {
      By::Unsaid => By::Unsaid,
      By::Context(b) => By::Context((**b).held_again()),
      By::Waived(w) => By::Waived(w),
    }
  }
}

pub trait Held: Send + Sync {
  fn as_context(&self) -> &dyn Any;

  fn held_again(&self) -> Box<dyn Held>;
}

impl<T: Clone + Send + Sync + 'static> Held for T {
  fn as_context(&self) -> &dyn Any {
    self
  }

  fn held_again(&self) -> Box<dyn Held> {
    Box::new(self.clone())
  }
} // it is on every type, so its names are nobody else's

#[derive(Clone)]
pub struct Key {
  route: Vec<u16>,
  at: Steps,
  desc: bool,
  first: bool,
  nullable: bool,
}

#[derive(Clone)]
pub struct Plan {
  meta: &'static Meta,
  links: Vec<Reach>,
  by: By,
  guards: Vec<Entry>,
  scope: Vec<Node>,
  filter: Vec<Node>,
  order: Vec<Key>,
  with: Vec<Key>,
}

pub struct Checked<E, G = Ready> {
  plan: Plan,
  of: PhantomData<fn() -> (E, G)>,
}

impl<E, G> Clone for Checked<E, G> {
  fn clone(&self) -> Self {
    Checked {
      plan: self.plan.clone(),
      of: PhantomData,
    }
  }
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
pub enum Rejection {
  Refused {
    entity: &'static str,
    member: &'static str,
  },
  TooDeep {
    limit: u8,
  },
  NeedsRows {
    entity: &'static str,
    relation: &'static str,
  },
  OtherContext {
    entity: &'static str,
  },
  NullUnderNot {
    entity: &'static str,
    member: &'static str,
  },
  NotThisEntity {
    entity: &'static str,
  },
  NoGuard {
    entity: &'static str,
  },
  OtherQuery,
  /// A sort key, a wanted member, or a test without a quantifier, on the far side of a relation to many or of a collection.
  NotOne {
    entity: &'static str,
    member: &'static str,
  },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Asked {
  Test(Op),
  Through(Quant),
  Order,
}

pub trait Policy {
  fn allows(
    &self,
    holder: &'static str,
    member: &'static str,
    restricted: bool,
    asked: Asked,
    negated: bool,
  ) -> bool {
    let _ = (holder, member, asked, negated);
    !restricted
  }
}

pub struct Default_;

impl Policy for Default_ {}

pub struct Gate<'p> {
  policy: Option<&'p dyn Policy>,
  depth: u8,
}

/// One relation test of one query. It borrows the query, so it names this query and no other.
pub struct RelationTest<'q> {
  plan: &'q Plan,
  at: usize,
}

mod gate {
  use super::{memory::*, *};

  impl RawLink {
    pub(crate) fn far(&self) -> &'static Meta {
      if self.back {
        (self.root)()
      } else {
        (self.to)()
      }
    }

    /// Restricted unless a word says `open`: where the type is `closed`, and where a pair ties a restricted member to an open one, for then a test beyond the
    /// relation decides the restricted one. Two restricted sides tell nothing that a client may name.
    pub(crate) fn restricted(&self) -> bool {
      if cfg!(fault_guards_of_the_filter_alone) {
        return false;
      }
      match self.access {
        Access::Open => false,
        Access::Restricted => true,
        Access::Unsaid => {
          let (root, to) = ((self.root)(), (self.to)());
          (if self.back { to } else { root }).closed
            || self.pairs[..self.len as usize]
              .iter()
              .any(|p| hidden(root, self.way.then(p.mine).get()) != hidden(to, p.its.get()))
        }
      }
    }
  }

  fn hidden(mut m: &'static Meta, at: &[u16]) -> bool {
    at.iter().any(|s| {
      let x = &m.members[*s as usize];
      let h = x.restricted || m.closed;
      if let Some(inside) = x.inside {
        m = inside()
      }
      h
    })
  }

  pub(crate) struct Walk<'a> {
    policy: Option<&'a dyn Policy>,
    depth: u8,
    whole: bool,
    links: &'a mut Vec<Reach>,
  } // `whole`: a null would change the answer under a sign

  pub(crate) struct Found {
    route: Vec<u16>,
    at: Steps,
    holder: &'static Meta,
    name: &'static str,
    nullable: bool,
    restricted: bool,
    inside: Option<MetaFn>,
    list: bool,
    ends_in_link: bool,
  }

  impl Walk<'_> {
    fn ask(
      &self,
      holder: &'static Meta,
      member: &'static str,
      restricted: bool,
      asked: Asked,
      negated: bool,
    ) -> Result<(), Rejection> {
      if self
        .policy
        .is_some_and(|p| !p.allows(holder.name, member, restricted, asked, negated))
      {
        return Err(Rejection::Refused {
          entity: holder.name,
          member,
        });
      }
      Ok(())
    }

    /// Follows a path through the metadata. Each relation on the way is put to the policy, as a member of the type that declares it.
    /// `several`: whether the last step may lead to many rows, or to a collection. No other step may: a test, a key or a wanted member has one value.
    pub(crate) fn follow(
      &mut self,
      m: &'static Meta,
      steps: &Steps,
      last: Asked,
      negated: bool,
      several: bool,
    ) -> Result<Found, Rejection> {
      let (mut from, mut here, mut route, mut at) = (m, m, vec![], Steps::NONE);
      let mut f = Found {
        route: vec![],
        at,
        holder: m,
        name: "",
        nullable: false,
        restricted: false,
        inside: None,
        list: false,
        ends_in_link: false,
      };
      for (i, s) in steps.get().iter().enumerate() {
        if s & LINK != 0 {
          let number = s & !LINK;
          let raw = &here.relations[number as usize];
          let end = i + 1 == steps.len as usize;
          let far = raw.far();
          self.ask(
            here,
            raw.name,
            f.restricted || raw.restricted(),
            if end {
              last
            } else if last == Asked::Order {
              last
            } else {
              Asked::Through(Quant::Is)
            },
            negated,
          )?;
          if cfg!(not(fault_guards_of_the_filter_alone))
            && (f.list || !raw.one)
            && !(end && several)
          {
            return Err(Rejection::NotOne {
              entity: here.name,
              member: raw.name,
            });
          }
          let list = if f.list { Some(at) } else { None }; // the path passed a collection: the reference is in its elements
          let way = if raw.back { raw.way } else { at.then(raw.way) };
          let pairs = &raw.pairs[..raw.len as usize];
          let (list, held) = split(if raw.back { (raw.root)() } else { from }, way, pairs, list);
          let reach = Reach {
            from,
            prefix: at,
            raw,
            far,
            list,
            held,
            named: pairs.iter().map(|p| p.its).collect(),
          };
          let n = self
            .links
            .iter()
            .position(|l| {
              same(l.from, from)
                && l.prefix == at
                && if cfg!(fault_known_by_address) {
                  std::ptr::eq(l.raw, raw)
                } else {
                  l.raw.number == number
                }
            })
            .unwrap_or_else(|| {
              self.links.push(reach);
              self.links.len() - 1
            });
          route.push(n as u16);
          (from, here, at) = (far, far, Steps::NONE);
          f = Found {
            route: vec![],
            at,
            holder: far,
            name: "",
            nullable: false,
            restricted: false,
            inside: None,
            list: false,
            ends_in_link: true,
          };
        } else {
          let x = &here.members[*s as usize];
          at = at.then(Steps::one(*s));
          if cfg!(not(fault_guards_of_the_filter_alone)) && f.list {
            return Err(Rejection::NotOne {
              entity: f.holder.name,
              member: f.name,
            });
          }
          f = Found {
            route: vec![],
            at,
            holder: here,
            name: x.name,
            nullable: f.nullable || x.nullable,
            restricted: f.restricted || x.restricted || here.closed,
            inside: x.inside,
            list: x.list,
            ends_in_link: false,
          };
          if let Some(inside) = x.inside {
            here = inside()
          }
        }
      }
      if !f.ends_in_link {
        self.ask(f.holder, f.name, f.restricted, last, negated)?;
        if cfg!(not(fault_guards_of_the_filter_alone)) && f.list && !several {
          return Err(Rejection::NotOne {
            entity: f.holder.name,
            member: f.name,
          });
        }
      }
      f.route = route;
      Ok(f)
    }

    pub(crate) fn walk(
      &mut self,
      said: &[Said],
      m: &'static Meta,
      neg: bool,
      depth: u8,
      out: &mut Vec<Node>,
    ) -> Result<(), Rejection> {
      let mut i = 0;
      while i < said.len() {
        let (len, inner) = match &said[i] {
          Said::All(n) | Said::Any(n) | Said::Not(n) | Said::Through(_, _, n) => {
            (*n as usize, &said[i + 1..i + 1 + *n as usize])
          }
          _ => (0, &said[..0]),
        };
        match &said[i] {
          Said::Not(_) => self.walk(inner, m, !neg, depth, out)?,
          Said::All(_) | Said::Any(_) => {
            let at = out.len();
            out.push(Node::Always);
            self.walk(inner, m, neg, depth, out)?;
            let len = (out.len() - at - 1) as u32;
            out[at] = if matches!(said[i], Said::All(_)) != neg {
              Node::And(Group { len })
            } else {
              Node::Or(Group { len })
            };
          }
          Said::Test(steps, op, args) => {
            let f = self.follow(m, steps, Asked::Test(*op), neg, false)?;
            if self.whole && *op != Op::Null && (f.nullable || !f.route.is_empty()) {
              return Err(Rejection::NullUnderNot {
                entity: f.holder.name,
                member: f.name,
              });
            }
            if *op == Op::KeyIn && args.is_empty() {
              out.push(if neg { Node::Always } else { Node::Never })
            }
            // decided by no value, not even by a null
            else {
              // through references: `is(..)` at each step. A null test has two values: there is, or is not, a visible row whose member is present
              let (q, inside, outside) = if *op == Op::Null {
                (Quant::Any, true, !neg)
              } else {
                (Quant::Is, neg, false)
              };
              if depth as usize + f.route.len() > self.depth as usize {
                return Err(Rejection::TooDeep { limit: self.depth });
              }
              for (n, link) in f.route.iter().enumerate() {
                out.push(Node::Related(Related {
                  link: *link,
                  q,
                  negated: outside && n == 0,
                  len: (f.route.len() - n) as u32,
                }))
              }
              out.push(Node::Test(Test {
                of: Subject::Member(f.at),
                op: *op,
                negated: if f.route.is_empty() { neg } else { inside },
                args: args.clone(),
              }));
            }
          }
          Said::Through(steps, q, _) => {
            let f = self.follow(
              m,
              steps,
              Asked::Through(*q),
              neg,
              matches!(q, Quant::Any | Quant::All | Quant::CountGe(_)),
            )?;
            let hops = f.route.len() - f.ends_in_link as usize;
            if depth as usize + hops + 1 > self.depth as usize {
              return Err(Rejection::TooDeep { limit: self.depth });
            }
            let start = out.len();
            for link in &f.route[..hops] {
              out.push(Node::Related(Related {
                link: *link,
                q: Quant::Is,
                negated: false,
                len: 0,
              }))
            }
            let at = out.len();
            out.push(Node::Always);
            let far = if f.ends_in_link {
              self.links[*f.route.last().unwrap() as usize].far
            } else {
              f.inside.unwrap()()
            };
            self.walk(
              inner,
              far,
              neg && *q == Quant::Is,
              depth + hops as u8 + 1,
              out,
            )?; // `not is(p)` is `is(not p)`: a missing row passes neither
            let (negated, len) = (neg && *q != Quant::Is, (out.len() - at - 1) as u32);
            out[at] = if f.ends_in_link {
              Node::Related(Related {
                link: *f.route.last().unwrap(),
                q: *q,
                negated,
                len,
              })
            } else {
              Node::Each(Each {
                at: f.at,
                q: *q,
                negated,
                len,
              })
            };
            let end = out.len();
            for n in start..at {
              if let Node::Related(r) = &mut out[n] {
                r.len = (end - n - 1) as u32
              }
            }
          }
        }
        i += 1 + len;
      }
      Ok(())
    }

    fn key(
      &mut self,
      m: &'static Meta,
      at: &Steps,
      desc: bool,
      first: bool,
    ) -> Result<Key, Rejection> {
      let f = self.follow(m, at, Asked::Order, false, false)?;
      Ok(Key {
        nullable: f.nullable || !f.route.is_empty(),
        route: f.route,
        at: f.at,
        desc,
        first,
      })
    }

    /// The order as it will be run. A repeated key decides nothing, and nothing does after a set of members that names one row: the key, or a `unique`
    /// whose members are never null, since any number of rows may have none. Every key is put to the policy first. What the key lacks is appended.
    fn resolve(
      &mut self,
      m: &'static Meta,
      asked: &[(Steps, bool, bool)],
    ) -> Result<Vec<Key>, Rejection> {
      let mut order: Vec<Key> = vec![];
      let has = |order: &[Key], part: &Steps| {
        order.iter().any(|k| {
          k.route.is_empty() && k.at == *part && (cfg!(fault_null_completes) || !k.nullable)
        })
      };
      for (at, desc, first) in asked {
        let k = self.key(m, at, *desc, *first)?;
        if !order.iter().any(|o| o.route == k.route && o.at == k.at)
          && !m.keys.iter().any(|set| set.iter().all(|p| has(&order, p)))
        {
          order.push(k)
        }
      }
      for part in m.keys[0] {
        if !has(&order, part) {
          let desc = order.last().is_some_and(|k| k.desc);
          order.push(self.key(m, part, desc, !desc)?)
        }
      }
      Ok(order)
    }
  }

  /// The tests that hold for the rows after a position: later in the first key, or level with it and later in the second, and so on.
  pub(crate) fn seek(order: &[Key], from: &[Option<Own>]) -> Vec<Node> {
    let test = |n: usize, op: Op, negated: bool, args: Vec<Own>| {
      Node::Test(Test {
        of: Subject::Key(n as u8),
        op,
        negated,
        args,
      })
    };
    let mut out = vec![Node::Never];
    for (n, (k, v)) in order.iter().zip(from).enumerate().rev() {
      let mut later = vec![];
      match v {
        None => {
          if k.first {
            later.push(test(n, Op::Null, true, vec![]))
          }
        }
        Some(v) => {
          if k.desc {
            later.push(test(n, Op::Lt, false, vec![v.clone()]))
          } else {
            later.extend([
              Node::And(Group { len: 2 }),
              test(n, Op::Lt, true, vec![v.clone()]),
              test(n, Op::Eq, true, vec![v.clone()]),
            ])
          }
          if k.nullable && !k.first {
            later.push(test(n, Op::Null, false, vec![]))
          }
        }
      }
      let tie = v.as_ref().map_or_else(
        || test(n, Op::Null, false, vec![]),
        |v| test(n, Op::Eq, false, vec![v.clone()]),
      );
      let len = (later.len() + 2 + out.len()) as u32;
      let mut new = vec![Node::Or(Group { len })];
      new.extend(later);
      new.push(Node::And(Group {
        len: 1 + out.len() as u32,
      }));
      new.push(tie);
      new.append(&mut out);
      out = new;
    }
    out
  }

  /// Where on the way to the reference a collection lies, if one does, and the key's parts from there on.
  fn split(
    root: &'static Meta,
    way: Steps,
    pairs: &[RawPair],
    passed: Option<Steps>,
  ) -> (Option<Steps>, Vec<Steps>) {
    let (mut m, mut before) = (root, Steps::NONE);
    for (i, s) in way.get().iter().enumerate() {
      let x = &m.members[*s as usize];
      before = before.then(Steps::one(*s));
      if x.list {
        let mut after = Steps::NONE;
        for s in &way.get()[i + 1..] {
          after = after.then(Steps::one(*s))
        }
        return (
          Some(before),
          pairs.iter().map(|p| after.then(p.mine)).collect(),
        );
      }
      if let Some(inside) = x.inside {
        m = inside()
      }
    }
    debug_assert!(passed.is_none());
    (None, pairs.iter().map(|p| way.then(p.mine)).collect())
  }

  pub(crate) fn reached(nodes: &[Node]) -> impl Iterator<Item = u16> + '_ {
    nodes.iter().filter_map(|n| {
      if let Node::Related(r) = n {
        Some(r.link)
      } else {
        None
      }
    })
  }

  impl<'p> Gate<'p> {
    pub fn untrusted() -> Self {
      Gate {
        policy: Some(&Default_),
        depth: 3,
      }
    }

    pub fn policy(self, p: &'p dyn Policy) -> Self {
      Gate {
        policy: Some(p),
        ..self
      }
    }

    pub fn check<E: Entity>(
      &self,
      asked: impl Into<Request<E>>,
    ) -> Result<Checked<E, E::Guarding>, Rejection> {
      let (asked, mut links, mut filter): (Request<E>, _, _) =
        (asked.into(), Vec::new(), Vec::new());
      let m = Meta::of::<E>();
      let mut w = Walk {
        policy: self.policy,
        depth: self.depth,
        whole: false,
        links: &mut links,
      };
      w.walk(&asked.filter.0, m, false, 0, &mut filter)?;
      let order = w.resolve(
        m,
        &asked
          .order
          .iter()
          .map(|k| (k.at, k.desc, k.first))
          .collect::<Vec<_>>(),
      )?;
      w.policy = None;
      let with = asked
        .with
        .iter()
        .map(|x| w.key(m, &x.at, false, true))
        .collect::<Result<Vec<_>, _>>()?; // what a caller may see is the response type's affair
      Ok(Checked {
        plan: Plan {
          meta: m,
          links,
          by: By::Unsaid,
          guards: vec![],
          scope: vec![],
          filter,
          order,
          with,
        },
        of: PhantomData,
      })
    }
  }

  impl Plan {
    fn walk(
      &mut self,
      said: &[Said],
      m: &'static Meta,
      neg: bool,
      whole: bool,
    ) -> Result<Vec<Node>, Rejection> {
      let mut out = Vec::new();
      Walk {
        policy: None,
        depth: 8,
        whole,
        links: &mut self.links,
      }
      .walk(said, m, neg, 0, &mut out)?;
      Ok(out)
    }

    /// Every entity whose rows some part of the plan reads. Rows that a guard asks for are not among them: it takes them as they are.
    pub(crate) fn reads(&self) -> Vec<&'static Meta> {
      let mut seen = vec![self.meta];
      let mut add = |m: &'static Meta| {
        if !seen.iter().any(|s| same(s, m)) {
          seen.push(m)
        }
      };
      let routes = self
        .order
        .iter()
        .chain(&self.with)
        .flat_map(|k| k.route.iter().copied());
      if cfg!(fault_guards_of_the_filter_alone) {
        reached(&self.filter).for_each(|l| add(self.links[l as usize].far))
      } else {
        reached(&self.filter)
          .chain(reached(&self.scope))
          .chain(routes)
          .for_each(|l| add(self.links[l as usize].far))
      }
      seen
    }

    /// Afterwards there is one entry for each guarded entity that the plan reads, and no other. An entry that is there stays. Before the guard there is nothing
    /// to make one from; who reads asks for the entries, and finds none.
    fn fill(&mut self) -> Result<(), Rejection> {
      if let By::Unsaid = self.by {
        return Ok(());
      }
      let read = self.reads();
      self.guards.retain(|g| read.iter().any(|m| same(m, g.of)));
      for m in read {
        if let Standing::By(make) = m.standing
          && !self.guards.iter().any(|g| same(g.of, m))
        {
          let by = match &self.by {
            By::Context(by) => {
              let said =
                make((**by).as_context()).ok_or(Rejection::OtherContext { entity: m.name })?;
              Kept::Guard(self.walk(&said, m, false, false)?)
            }
            By::Waived(why) => Kept::Waived(why),
            By::Unsaid => unreachable!(),
          };
          self.guards.push(Entry { of: m, by })
        }
      }
      Ok(())
    }

    /// The only way to an entity's guard. Whoever reads an entity's rows asks here first, and has nothing to read where there is no entry.
    pub(crate) fn guard_for(&self, m: &'static Meta) -> Result<Option<&[Node]>, Rejection> {
      match m.standing {
        Standing::Unguarded => return Ok(None),
        Standing::Composite => return Err(Rejection::NoGuard { entity: m.name }),
        Standing::By(_) => {}
      }
      match self.guards.iter().find(|g| same(g.of, m)) {
        Some(Entry {
          by: Kept::Guard(g), ..
        }) => Ok(Some(g)),
        Some(_) => Ok(None),
        None if cfg!(fault_guards_of_the_filter_alone) => Ok(None),
        None => Err(Rejection::NoGuard { entity: m.name }),
      }
    }
  }

  impl<E: Entity, G> Checked<E, G> {
    /// A condition of the server's, before the guard or after it. What it reaches gets its guard, from the context that the query keeps.
    pub fn narrow(mut self, f: Filter<E>) -> Result<Self, Rejection> {
      let new = self.plan.walk(&f.0, Meta::of::<E>(), false, false)?;
      self.plan.scope.extend(new);
      if cfg!(not(fault_guards_of_the_filter_alone)) {
        self.plan.fill()?
      }
      Ok(self)
    }
  }

  impl<E: Entity<Guarding = NeedsGuard<B>>, B: Clone + Send + Sync + 'static>
    Checked<E, NeedsGuard<B>>
  {
    /// Puts into the plan the guard of every entity that it reads: through its filter, its order, and the related members it wants.
    pub fn guard(mut self, by: &B) -> Result<Checked<E>, Rejection> {
      self.plan.by = By::Context(Box::new(by.clone()));
      self.plan.fill()?;
      Ok(Checked {
        plan: self.plan,
        of: PhantomData,
      })
    }

    /// Every guard of this query is waived, in plain view, with its reason: of what it reads now, and of what a later condition reaches.
    pub fn without_guard(mut self, why: &'static str) -> Checked<E> {
      self.plan.by = By::Waived(why);
      self
        .plan
        .fill()
        .expect("nothing is made, so nothing can fail");
      Checked {
        plan: self.plan,
        of: PhantomData,
      }
    }
  }

  impl<'q> RelationTest<'q> {
    fn node(&self) -> &'q Related {
      let Node::Related(r) = &self.plan.filter[self.at] else {
        unreachable!()
      };
      r
    }

    pub fn name(&self) -> &'static str {
      self.plan.links[self.node().link as usize].raw.name
    }
  }

  impl<E: Entity> Checked<E, Ready> {
    /// Only the rows that hang under this parent: the pairs of the link, with the parent's values as operands. It reaches no other entity.
    pub fn under<S: Entity<Guarding = E::Guarding>>(
      self,
      link: Link<S, E, Many>,
      parent: &S,
    ) -> Result<Self, Rejection> {
      let mut links = vec![];
      Walk {
        policy: None,
        depth: 8,
        whole: false,
        links: &mut links,
      }
      .follow(
        Meta::of::<S>(),
        &link.at,
        Asked::Through(Quant::Any),
        false,
        true,
      )?;
      Ok(self.beneath(&links[0], parent))
    }

    fn beneath(mut self, reach: &Reach, parent: &dyn Row) -> Self {
      let mut rows = vec![]; // an `or` over the parent's keys, each an `and` over the parts
      let (mine, its) = if reach.raw.back {
        (&reach.named, &reach.held)
      } else {
        (&reach.held, &reach.named)
      };
      let mut one = |e: Elem<'_>| {
        let vs: Option<Vec<Own>> = mine.iter().map(|p| value(e, p).map(V::own)).collect();
        if let Some(vs) = vs
          && !rows.contains(&vs)
        {
          rows.push(vs)
        }
        false
      };
      if reach.raw.back || reach.list.is_none() {
        one(Elem::Row(parent));
      } else {
        elements(parent, &reach.list.unwrap(), &mut |_, e| one(e));
      }
      let mut or = vec![Node::Or(Group { len: 0 })];
      for vs in rows {
        let tests = its.iter().zip(vs).map(|(p, v)| {
          Node::Test(Test {
            of: Subject::Member(*p),
            op: Op::Eq,
            negated: false,
            args: vec![v],
          })
        });
        or.push(Node::And(Group {
          len: its.len() as u32,
        }));
        or.extend(tests);
      }
      or[0] = Node::Or(Group {
        len: or.len() as u32 - 1,
      });
      if reach.raw.back
        && let Some(list) = reach.list
      {
        or.insert(
          0,
          Node::Each(Each {
            at: list,
            q: Quant::Any,
            negated: false,
            len: or.len() as u32,
          }),
        )
      }
      self.plan.scope.extend(or);
      self
    }

    /// The relation tests of this entity's own level, for server code that answers one of them elsewhere.
    pub fn relations(&self) -> Vec<RelationTest<'_>> {
      let (mut i, mut out) = (0, vec![]);
      while i < self.plan.filter.len() {
        match &self.plan.filter[i] {
          Node::Related(r) => {
            out.push(RelationTest {
              plan: &self.plan,
              at: i,
            });
            i += r.len as usize
          }
          Node::Each(e) => i += e.len as usize,
          _ => {}
        }
        i += 1
      }
      out
    }

    fn mine(&self, test: &RelationTest<'_>) -> Result<(), Rejection> {
      if cfg!(fault_guards_of_the_filter_alone) || std::ptr::eq(test.plan, &self.plan) {
        Ok(())
      } else {
        Err(Rejection::OtherQuery)
      }
    }

    /// The condition on the related rows, as a query of its own: it keeps the guards of what it reads.
    pub fn nested<T: Entity>(&self, test: &RelationTest<'_>) -> Result<Checked<T>, Rejection> {
      self.mine(test)?;
      let node = test.node();
      let far = test.plan.links[node.link as usize].far;
      if Meta::of::<T>().id() != far.id() {
        return Err(Rejection::NotThisEntity { entity: far.name });
      }
      let filter = test.plan.filter[test.at + 1..test.at + 1 + node.len as usize].to_vec();
      let mut plan = Plan {
        meta: Meta::of::<T>(),
        links: test.plan.links.clone(),
        by: self.plan.by.clone(),
        guards: self.plan.guards.clone(),
        scope: vec![],
        filter,
        order: T::KEYS[0]
          .iter()
          .map(|k| Key {
            route: vec![],
            at: *k,
            desc: false,
            first: true,
            nullable: false,
          })
          .collect(),
        with: vec![],
      };
      if cfg!(not(fault_guards_of_the_filter_alone)) {
        let read = plan.reads();
        plan.guards.retain(|g| read.iter().any(|m| same(m, g.of)));
        for m in read {
          plan.guard_for(m)?;
        }
      }
      Ok(Checked {
        plan,
        of: PhantomData,
      })
    }

    /// Puts another condition on the same entity in the place of a relation test. louver applies the test's sign; the guards stay, and those of what the condition reaches are added.
    pub fn replace(&self, test: &RelationTest<'_>, with: Filter<E>) -> Result<Self, Rejection> {
      self.mine(test)?;
      let mut plan = self.plan.clone();
      let (neg, at, end) = (
        test.node().negated,
        test.at,
        test.at + 1 + test.node().len as usize,
      );
      let new = plan.walk(&with.0, Meta::of::<E>(), neg, neg)?;
      let grown = new.len() as i64 - (end - at) as i64;
      let mut i = 0;
      while i < at {
        if let Node::And(g) | Node::Or(g) = &mut plan.filter[i]
          && i + g.len as usize >= at
        {
          g.len = (g.len as i64 + grown) as u32
        }
        i += 1
      }
      plan.filter.splice(at..end, new);
      if cfg!(not(fault_guards_of_the_filter_alone)) {
        plan.fill()?
      }
      Ok(Checked {
        plan,
        of: PhantomData,
      })
    }
  }
}

// ================================================================================= in memory
#[derive(Clone, Copy)]
pub enum Elem<'a> {
  Row(&'a dyn Row),
  Value(V<'a>),
}

#[derive(Default)]
pub struct Loaded<'r> {
  rows: Vec<(&'static str, TypeId, Vec<&'r dyn Row>)>,
}

/// The far rows of a relation, sorted by their side of the pairs: a row, its number, and which element of its list holds the reference. A row is once under a key.
pub struct Index<'r> {
  rows: Vec<(&'r dyn Row, u32, u32)>,
}

pub struct Matcher<'q, 'r, E> {
  plan: &'q Plan,
  indexes: Vec<Index<'r>>,
  of: PhantomData<fn() -> E>,
}

mod memory {
  use super::{gate::reached, *};

  fn down<'a>(row: &'a dyn Row, at: &[u16]) -> Cell<'a> {
    let mut r = row;
    for (i, s) in at.iter().enumerate() {
      let c = r.cell(*s);
      if i + 1 == at.len() {
        return c;
      }
      let Cell::Row(next) = c else {
        return Cell::Null;
      };
      r = next
    }
    Cell::Row(row)
  }

  pub(crate) fn value<'a>(e: Elem<'a>, at: &Steps) -> Option<V<'a>> {
    match e {
      Elem::Value(v) => Some(v),
      Elem::Row(r) => {
        if let Cell::One(v) = down(r, at.get()) {
          Some(v)
        } else {
          None
        }
      }
    }
  }

  pub(crate) fn elements<'a>(
    row: &'a dyn Row,
    list: &Steps,
    f: &mut dyn FnMut(usize, Elem<'a>) -> bool,
  ) -> bool {
    let Cell::List(l) = down(row, list.get()) else {
      return false;
    };
    (0..l.len()).any(|i| match l.at(i) {
      Cell::One(v) => f(i, Elem::Value(v)),
      Cell::Row(r) => f(i, Elem::Row(r)),
      _ => false,
    })
  }

  impl<'r> Loaded<'r> {
    /** An entity named twice: the slices are read one after the other. */
    pub fn with<E: Entity>(mut self, rows: &'r [E]) -> Self {
      let m = Meta::of::<E>();
      let id = m.id();
      let new = rows.iter().map(|r| r as &dyn Row);
      match self.rows.iter_mut().find(|l| l.1 == id) {
        Some(l) => l.2.extend(new),
        None => self.rows.push((m.name, id, new.collect())),
      }
      self
    }
  }

  impl Reach {
    fn theirs(&self) -> &[Steps] {
      if self.raw.back {
        &self.held
      } else {
        &self.named
      }
    }

    fn entry<'r>(&self, (row, _, i): (&'r dyn Row, u32, u32)) -> Elem<'r> {
      if self.raw.back
        && let Some(list) = &self.list
      {
        let Cell::List(l) = down(row, list.get()) else {
          unreachable!()
        };
        match l.at(i as usize) {
          Cell::Row(r) => Elem::Row(r),
          Cell::One(v) => Elem::Value(v),
          _ => unreachable!(),
        }
      } else {
        Elem::Row(row)
      }
    }
  }

  impl<E: Entity> Checked<E, Ready> {
    /// For rows by themselves. A test that needs other rows is refused by name, before any row is looked at.
    pub fn matcher(&self) -> Result<Matcher<'_, 'static, E>, Rejection> {
      self.matcher_with(&Loaded::default())
    }

    /// For rows whose related rows are at hand. After this nothing can fail: every entity that is read has its entry, and its rows.
    pub fn matcher_with<'r>(&self, loaded: &Loaded<'r>) -> Result<Matcher<'_, 'r, E>, Rejection> {
      let p = &self.plan;
      for m in p.reads() {
        p.guard_for(m)?;
      }
      let mut indexes: Vec<Index<'r>> = Vec::new();
      let used: Vec<u16> = reached(&p.filter)
        .chain(reached(&p.scope))
        .chain(
          p.guards
            .iter()
            .flat_map(|g| reached(if let Kept::Guard(n) = &g.by { n } else { &[] })),
        )
        .chain(
          p.order
            .iter()
            .chain(&p.with)
            .flat_map(|k| k.route.iter().copied()),
        )
        .collect();
      for (n, r) in p.links.iter().enumerate() {
        if !used.contains(&(n as u16)) {
          indexes.push(Index { rows: vec![] });
          continue;
        }
        let Some((_, _, rows)) = loaded.rows.iter().find(|l| l.1 == r.far.id()) else {
          return Err(Rejection::NeedsRows {
            entity: r.from.name,
            relation: r.raw.name,
          });
        };
        let mut of: Vec<(&'r dyn Row, u32, u32)> = vec![];
        let theirs = r.theirs();
        for (i, row) in rows.iter().enumerate() {
          if r.raw.back
            && let Some(list) = &r.list
          {
            elements(*row, list, &mut |k, e| {
              if theirs.iter().all(|p| value(e, p).is_some()) {
                of.push((*row, i as u32, k as u32))
              }
              false
            });
          } else if theirs.iter().all(|p| value(Elem::Row(*row), p).is_some()) {
            of.push((*row, i as u32, 0))
          }
        }
        let by = |a: &(&'r dyn Row, u32, u32), b: &(&'r dyn Row, u32, u32)| {
          theirs
            .iter()
            .map(|p| {
              value(r.entry(*a), p)
                .partial_cmp(&value(r.entry(*b), p))
                .unwrap()
            })
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
        };
        of.sort_by(|a, b| by(a, b).then(a.1.cmp(&b.1)));
        of.dedup_by(|a, b| a.1 == b.1 && by(a, b).is_eq());
        indexes.push(Index { rows: of });
      }
      Ok(Matcher {
        plan: p,
        indexes,
        of: PhantomData,
      })
    }
  }

  impl<'r, E: Entity> Matcher<'_, 'r, E> {
    pub fn matches(&self, row: &E) -> bool {
      self.passes(row, self.plan.meta)
        && self.holds(&self.plan.scope, Elem::Row(row), false)
        && self.holds(&self.plan.filter, Elem::Row(row), false)
    }

    fn passes(&self, row: &dyn Row, m: &'static Meta) -> bool {
      match self.plan.guard_for(m) {
        Ok(Some(guard)) => self.holds(guard, Elem::Row(row), true),
        Ok(None) => true,
        Err(_) => false,
      }
    }

    /// Every node holds (the nodes of one level are joined by AND). `inside`: in a guard, related rows are taken as they are.
    fn holds(&self, nodes: &[Node], row: Elem<'_>, inside: bool) -> bool {
      let mut i = 0;
      while i < nodes.len() {
        let (ok, len) = self.node(&nodes[i..], row, inside);
        if !ok {
          return false;
        }
        i += 1 + len
      }
      true
    }

    fn node(&self, nodes: &[Node], row: Elem<'_>, inside: bool) -> (bool, usize) {
      match &nodes[0] {
        Node::Always => (true, 0),
        Node::Never => (false, 0),
        Node::And(g) => (
          self.holds(&nodes[1..1 + g.len as usize], row, inside),
          g.len as usize,
        ),
        Node::Or(g) => {
          let (mut i, end) = (1, 1 + g.len as usize);
          let mut any = false;
          while i < end {
            let (ok, len) = self.node(&nodes[i..end], row, inside);
            if ok {
              any = true;
              break;
            }
            i += 1 + len
          }
          (any, g.len as usize)
        }
        Node::Test(t) => {
          let Subject::Member(at) = &t.of else {
            unreachable!("a seek is no part of what is evaluated")
          };
          (
            test(
              t,
              match row {
                Elem::Value(v) => Cell::One(v),
                Elem::Row(r) => down(r, at.get()),
              },
            ),
            0,
          )
        }
        Node::Each(e) => {
          let Elem::Row(r) = row else { unreachable!() };
          let inner = &nodes[1..1 + e.len as usize];
          if !matches!(down(r, e.at.get()), Cell::List(_)) {
            return (false, e.len as usize);
          }
          let hit = self.quantify(&e.q, &mut |f| {
            elements(r, &e.at, &mut |_, x| {
              f(self.wants(&e.q) && self.holds(inner, x, inside))
            });
          });
          (hit != e.negated, e.len as usize)
        }
        Node::Related(r) => {
          let Elem::Row(row) = row else { unreachable!() };
          let inner = &nodes[1..1 + r.len as usize];
          let far = self.plan.links[r.link as usize].far;
          let hit = self.quantify(&r.q, &mut |f| {
            self.related(r.link, row, &mut |t| {
              (inside || self.passes(t, far))
                && f(self.wants(&r.q) && self.holds(inner, Elem::Row(t), inside))
            })
          });
          (hit != r.negated, r.len as usize)
        }
      }
    }

    fn wants(&self, q: &Quant) -> bool {
      matches!(q, Quant::Is | Quant::Any | Quant::All)
    }

    /// `over` calls its argument for each row or element, with whether it holds, until it answers true.
    fn quantify(&self, q: &Quant, over: &mut dyn FnMut(&mut dyn FnMut(bool) -> bool)) -> bool {
      let (mut count, mut some, mut every) = (0, false, true);
      over(&mut |ok| {
        count += 1;
        some |= ok;
        every &= ok;
        match q {
          Quant::Is | Quant::Any => some,
          Quant::Found => true,
          Quant::All => !every,
          Quant::CountGe(n) => count >= *n,
        }
      });
      match q {
        Quant::Is | Quant::Any => some,
        Quant::Found => count > 0,
        Quant::All => every,
        Quant::CountGe(n) => count >= *n,
      }
    }

    /// The related rows, until `f` returns true. A list gives a row for each of its elements, repeats too; the way back gives each row once.
    fn related(&self, link: u16, row: &dyn Row, f: &mut dyn FnMut(&'r dyn Row) -> bool) {
      let (r, index) = (
        &self.plan.links[link as usize],
        &self.indexes[link as usize].rows,
      );
      let (mine, theirs) = (if r.raw.back { &r.named } else { &r.held }, r.theirs());
      let mut look = |e: Elem<'_>| {
        if mine.iter().any(|p| value(e, p).is_none()) {
          return false;
        }
        let order = |x: &(&'r dyn Row, u32, u32)| {
          mine
            .iter()
            .zip(theirs)
            .map(|(m, t)| value(r.entry(*x), t).partial_cmp(&value(e, m)).unwrap())
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
        };
        let at = index.partition_point(|x| order(x).is_lt());
        index[at..]
          .iter()
          .take_while(|x| order(x).is_eq())
          .any(|x| f(x.0))
      };
      if !r.raw.back
        && let Some(list) = &r.list
      {
        elements(row, list, &mut |_, e| look(e));
      } else {
        look(Elem::Row(row));
      }
    }

    /// What a sort key, or a wanted member, is for this row: null where a step finds no visible row.
    fn read<'a>(&self, row: &'a dyn Row, key: &Key) -> Option<V<'a>>
    where
      'r: 'a,
    {
      let mut at: &'a dyn Row = row;
      for l in &key.route {
        let (far, mut next) = (self.plan.links[*l as usize].far, None);
        self.related(*l, at, &mut |t| {
          if self.passes(t, far) {
            next = Some(t)
          }
          next.is_some()
        });
        at = next?
      }
      value(Elem::Row(at), &key.at)
    }

    /// Where a key's value stands to another. For two rows, and for a row and a position.
    fn stands(k: &Key, x: Option<V<'_>>, y: Option<V<'_>>) -> Ordering {
      match (x, y) {
        (None, None) => Ordering::Equal,
        (None, _) => {
          if k.first {
            Ordering::Less
          } else {
            Ordering::Greater
          }
        }
        (_, None) => {
          if k.first {
            Ordering::Greater
          } else {
            Ordering::Less
          }
        }
        (Some(x), Some(y)) => {
          let o = x.partial_cmp(&y).unwrap();
          if k.desc { o.reverse() } else { o }
        }
      }
    }

    pub fn compare(&self, a: &E, b: &E) -> Ordering {
      self
        .plan
        .order
        .iter()
        .map(|k| Self::stands(k, self.read(a, k), self.read(b, k)))
        .find(|o| o.is_ne())
        .unwrap_or(Ordering::Equal)
    }

    fn against(&self, a: &E, from: &[Option<Own>]) -> Ordering {
      self
        .plan
        .order
        .iter()
        .zip(from)
        .map(|(k, v)| Self::stands(k, self.read(a, k), v.as_ref().map(Own::get)))
        .find(|o| o.is_ne())
        .unwrap_or(Ordering::Equal)
    }

    /// A row's place in the order: what a token carries.
    pub fn position(&self, row: &E) -> Vec<Option<Own>> {
      self
        .plan
        .order
        .iter()
        .map(|k| self.read(row, k).map(V::own))
        .collect()
    }

    /// A page after a position, by `compare` alone: no seek is evaluated here.
    pub fn page<'a>(&self, rows: &'a [E], after: Option<&[Option<Own>]>, n: usize) -> Vec<&'a E> {
      let mut v: Vec<&E> = rows
        .iter()
        .filter(|r| self.matches(r) && after.is_none_or(|p| self.against(r, p).is_gt()))
        .collect();
      v.sort_by(|a, b| self.compare(a, b));
      v.truncate(n);
      v
    }

    /// For this model: the plan's own seek, as a database would answer it, whose tests name keys of the order.
    pub fn sought(&self, row: &E, seek: &[Node]) -> bool {
      fn go<E: Entity>(m: &Matcher<'_, '_, E>, nodes: &[Node], row: &E) -> (bool, usize) {
        match &nodes[0] {
          Node::Never => (false, 0),
          Node::Test(t) => {
            let Subject::Key(n) = t.of else {
              unreachable!()
            };
            (
              test(
                t,
                m.read(row, &m.plan.order[n as usize])
                  .map_or(Cell::Null, Cell::One),
              ),
              0,
            )
          }
          Node::And(g) | Node::Or(g) => {
            let (all, mut i, mut any, mut every) =
              (matches!(nodes[0], Node::And(_)), 1, false, true);
            while i < 1 + g.len as usize {
              let (ok, len) = go(m, &nodes[i..], row);
              any |= ok;
              every &= ok;
              i += 1 + len
            }
            (if all { every } else { any }, g.len as usize)
          }
          _ => unreachable!(),
        }
      }
      go(self, seek, row).0
    }

    pub fn list<'a>(&self, rows: &'a [E]) -> Vec<&'a E> {
      let mut v: Vec<&E> = rows.iter().filter(|r| self.matches(r)).collect();
      v.sort_by(|a, b| self.compare(a, b));
      v
    }

    /// The members of related rows that the request named, in its order.
    pub fn wanted(&self, row: &E) -> Vec<Option<Own>> {
      self
        .plan
        .with
        .iter()
        .map(|k| self.read(row, k).map(V::own))
        .collect()
    }
  }

  fn test(t: &Test, cell: Cell<'_>) -> bool {
    let hit = match (cell, t.op) {
      (Cell::Null, Op::Null) => return !t.negated,
      (Cell::Null, _) => return false,
      (_, Op::Null) => false,
      (Cell::List(k), Op::Has) => {
        (0..k.len()).any(|i| matches!(k.at(i), Cell::One(v) if v == t.args[0].get()))
      }
      (Cell::One(v), Op::Eq) => v == t.args[0].get(),
      (Cell::One(v), Op::Lt) => v < t.args[0].get(),
      (Cell::One(v), Op::KeyIn) => t
        .args
        .binary_search_by(|a| a.get().partial_cmp(&v).unwrap())
        .is_ok(),
      (Cell::One(V::Text(v)), Op::StartsWith) => {
        let V::Text(p) = t.args[0].get() else {
          unreachable!()
        };
        v.starts_with(p)
      }
      _ => unreachable!(),
    };
    hit != t.negated
  }
}

// ================================================================================= what the derives emit, by a macro
macro_rules! members {
    (@flag $w:ident $($x:ident)*) => { { const fn has(words: &[&str]) -> bool { let w = stringify!($w).as_bytes(); let mut i = 0; while i < words.len() { let x = words[i].as_bytes(); if x.len() == w.len() && x[0] == w[0] { return true } i += 1 } false } has(&[$(stringify!($x)),*]) } };
    ($E:ident: $guarding:ty, closed $closed:literal, keys [$($key:expr),*], { $($i:literal $C:ident $f:ident: $F:ty => $K:ty, $N:ident $(, $w:ident)*;)+ } relations [$($r:expr),*]) => {
        #[derive(Clone, Debug)] pub struct $E { $(pub $f: $F),+ }
        impl Row for $E { fn cell(&self, member: u16) -> Cell<'_> { match member { $($i => Member::cell(&self.$f),)+ _ => unreachable!() } } }
        impl $E { $(pub const $C: Path<$E, $K, $N> = Path::member($i);)+ fn of(o: &Obj) -> Self { $E { $($f: Member::read(&o[stringify!($f)])),+ } } }
        impl Members for $E { type Guarding = $guarding; const KEYS: &'static [&'static [Steps]] = &[$(&$key),*];
            const PARTS: Parts = Parts::new(stringify!($E), Self::KEYS, &[$(MemberMeta { name: stringify!($f), nullable: <$F as Member>::NULLABLE, restricted: members!(@flag restricted $($w)*), list: <$F as Member>::LIST, inside: <$F as Member>::INSIDE }),+], &[$($r.raw),*], $closed); }
    };
}

macro_rules! composite { ($($E:ident)*) => { $(impl Composite for $E {}
    impl Member for $E { const INSIDE: Option<MetaFn> = Some(Meta::of::<$E>); fn cell(&self) -> Cell<'_> { Cell::Row(self) } fn read(v: &Val) -> Self { let Val::Obj(o) = v else { panic!() }; $E::of(o) } }
    impl Member for Option<$E> { const NULLABLE: bool = true; const INSIDE: Option<MetaFn> = Some(Meta::of::<$E>); fn cell(&self) -> Cell<'_> { self.as_ref().map_or(Cell::Null, |v| Cell::Row(v)) } fn read(v: &Val) -> Self { (*v != Val::Null).then(|| Member::read(v)) } }
    impl Member for Vec<$E> { const LIST: bool = true; const INSIDE: Option<MetaFn> = Some(Meta::of::<$E>); fn cell(&self) -> Cell<'_> { Cell::List(self) } fn read(v: &Val) -> Self { v.list().iter().map(Member::read).collect() } })* } }

macro_rules! entity { ($E:ident, ($($k:ident: $Kt:ty),+)) => { impl Entity for $E { type KeyPaths = ($(Path<$E, $Kt>,)+); const KEY: Self::KeyPaths = ($($E::$k,)+); } } }

const fn s(at: u16) -> Steps {
  Steps::one(at)
}

/// Who asks. A plain service's own type; louver only hands it to the guards.
#[derive(Clone)]
pub struct Viewer {
  tenant: Tenant,
}

type ByViewer = NeedsGuard<Viewer>;

macro_rules! by_tenant { ($($E:ident)*) => { $(impl Guarded for $E { type By = Viewer; fn guard(by: &Viewer) -> Filter<Self> { $E::TENANT.eq(by.tenant) } })* } }

by_tenant!(Project User Label Desk Badge Comment Country);

impl Guarded for Issue {
  type By = Viewer;

  fn guard(by: &Viewer) -> Filter<Self> {
    Issue::TENANT
      .eq(by.tenant)
      .and(Issue::PROJECT.is(Project::SECRET.eq(0)))
  }
} // a guard may use a relation

// ---- composites: one with a reference to a guarded entity, so it says whose; one that stands in a list and holds a key of two parts
members!(Place: Inside<Viewer>, closed false, keys [], { 0 COUNTRY_ID country_id: Option<CountryId> => CountryId, Maybe; 1 CITY city: String => String, Never; } relations [Place::COUNTRY]);

members!(Tie: Inside<Viewer>, closed false, keys [], { 0 PROJECT_ID project_id: ProjectId => ProjectId, Never; 1 NO no: Option<i64> => i64, Maybe; 2 WEIGHT weight: Option<i64> => i64, Maybe; } relations [Tie::ISSUE]);

composite!(Place Tie IssueKey);

impl Place {
  pub const COUNTRY: Link<Place, Country, One> =
    Link::reference(0, "country", &[pair(Place::COUNTRY_ID, Country::KEY.0)]);
}

impl Tie {
  pub const ISSUE: Link<Tie, Issue, One> = Link::reference(
    0,
    "issue",
    &[
      pair(Tie::PROJECT_ID, Issue::KEY.0),
      pair(Tie::NO, Issue::KEY.1),
    ],
  );
}

// What the derive makes for a key of several parts: a composite. A member may be one, and a list may hold them.
members!(IssueKey: Anywhere, closed false, keys [], { 0 PROJECT_ID project_id: ProjectId => ProjectId, Never; 1 NO no: i64 => i64, Never; } relations []);

members!(Project: NeedsGuard<<Project as Guarded>::By>, closed false, keys [[s(0)]], { 0 ID id: ProjectId => ProjectId, Never; 1 TENANT tenant: Tenant => Tenant, Never; 2 NAME name: String => String, Never; 3 SECRET secret: i64 => i64, Never, restricted; 4 LEAD_ID lead_id: Option<UserId> => UserId, Maybe; } relations [Project::LEAD, Project::ISSUES]);

entity!(Project, (ID: ProjectId));

impl Project {
  pub const LEAD: Link<Project, User, One> =
    Link::reference(0, "lead", &[pair(Project::LEAD_ID, User::KEY.0)]);
  pub const ISSUES: Link<Project, Issue, Many> = Issue::PROJECT.back(1, "issues");

  #[cfg(case_back_of_nothing)]
  pub const X: Link<Project, Issue, Many> = Issue::PROJEKT.back(2, "x");

  #[cfg(case_back_of_a_member)]
  pub const X: Link<Project, Issue, Many> = Issue::NO.back(2, "x");

  #[cfg(case_back_of_another)]
  pub const X: Link<Project, Issue, Many> = Issue::ASSIGNEE.back(2, "x");
}

// A key of two parts, one of which is a reference; a reference to itself that shares a part with the key; a stored list of keys; a list of composites that hold a key.
members!(Issue: NeedsGuard<<Issue as Guarded>::By>, closed false, keys [[s(0), s(1)]], {
    0 PROJECT_ID project_id: ProjectId => ProjectId, Never; 1 NO no: i64 => i64, Never; 2 TENANT tenant: Tenant => Tenant, Never; 3 TITLE title: Option<String> => String, Maybe; 4 ASSIGNEE_ID assignee_id: Option<UserId> => UserId, Maybe; 5 PARENT_NO parent_no: Option<i64> => i64, Maybe;
    6 LABEL_IDS label_ids: Vec<LabelId> => List<LabelId>, Never; 7 TIES ties: Vec<Tie> => List<Tie>, Never; 8 FILED filed: Place => Place, Never; }
    relations [Issue::PROJECT, Issue::ASSIGNEE, Issue::PARENT, Issue::PARTS, Issue::LABELS, Issue::COMMENTS, Issue::TIED_FROM, Issue::ABOUT, Issue::MENTIONED]);

entity!(Issue, (PROJECT_ID: ProjectId, NO: i64));

impl Issue {
  pub const PROJECT: Link<Issue, Project, One> =
    Link::reference(0, "project", &[pair(Issue::PROJECT_ID, Project::KEY.0)]);
  pub const ASSIGNEE: Link<Issue, User, One> =
    Link::reference(1, "assignee", &[pair(Issue::ASSIGNEE_ID, User::KEY.0)]);
  pub const PARENT: Link<Issue, Issue, One> = Link::reference(
    2,
    "parent",
    &[
      pair(Issue::PROJECT_ID, Issue::KEY.0),
      pair(Issue::PARENT_NO, Issue::KEY.1),
    ],
  );
  pub const PARTS: Link<Issue, Issue, Many> = Issue::PARENT.back(3, "parts");
  pub const LABELS: Link<Issue, Label, Many> = Link::references(
    4,
    "labels",
    Issue::LABEL_IDS,
    &[pair(Issue::LABEL_IDS.item(), Label::KEY.0)],
  );
  pub const COMMENTS: Link<Issue, Comment, Many> = Comment::ISSUE.back(5, "comments");
  pub const TIED_FROM: Link<Issue, Issue, Many> = Issue::TIES.each(Tie::ISSUE).back(6, "tied_from"); // the way back from a reference in an element
  pub const ABOUT: Link<Issue, Comment, Many> = Comment::ABOUT_ISSUE.back(7, "about");
  pub const MENTIONED: Link<Issue, Comment, Many> = Comment::MENTIONS_ISSUES.back(8, "mentioned");

  #[cfg(case_wrong_key)]
  pub const X: Link<Issue, User, One> =
    Link::reference(9, "x", &[pair(Issue::PROJECT_ID, User::KEY.0)]);

  #[cfg(case_far_in_a_pair)]
  pub const X: Link<Issue, User, One> = Link::reference(
    9,
    "x",
    &[pair(Issue::PROJECT.then(Project::LEAD_ID), User::KEY.0)],
  );
}

members!(Comment: NeedsGuard<<Comment as Guarded>::By>, closed false, keys [[s(0)]], { 0 ID id: i64 => i64, Never; 1 TENANT tenant: Tenant => Tenant, Never; 2 PROJECT_ID project_id: ProjectId => ProjectId, Never; 3 ISSUE_NO issue_no: i64 => i64, Never; 4 AUTHOR_ID author_id: UserId => UserId, Never; 5 STARS stars: Option<i64> => i64, Maybe; 6 ABOUT about: Option<IssueKey> => IssueKey, Maybe; 7 MENTIONS mentions: Vec<IssueKey> => List<IssueKey>, Never; }
    relations [Comment::ISSUE, Comment::AUTHOR, Comment::BESIDE, Comment::ABOUT_ISSUE, Comment::MENTIONS_ISSUES]);

entity!(Comment, (ID: i64));

impl Comment {
  pub const ISSUE: Link<Comment, Issue, One> = Link::reference(
    0,
    "issue",
    &[
      pair(Comment::PROJECT_ID, Issue::KEY.0),
      pair(Comment::ISSUE_NO, Issue::KEY.1),
    ],
  );
  pub const AUTHOR: Link<Comment, User, One> =
    Link::reference(1, "author", &[pair(Comment::AUTHOR_ID, User::KEY.0)]);

  /// Equal members and no reference: the comments of the same project, this one among them.
  pub const BESIDE: Link<Comment, Comment, Many> = Link::join(
    2,
    "beside",
    &[pair(Comment::PROJECT_ID, Comment::PROJECT_ID)],
  );
  pub const ABOUT_ISSUE: Link<Comment, Issue, One> = Link::reference(
    3,
    "about_issue",
    &[
      pair(Comment::ABOUT.then(IssueKey::PROJECT_ID), Issue::KEY.0),
      pair(Comment::ABOUT.then(IssueKey::NO), Issue::KEY.1),
    ],
  );
  pub const MENTIONS_ISSUES: Link<Comment, Issue, Many> = Link::references(
    4,
    "mentions_issues",
    Comment::MENTIONS,
    &[
      pair(IssueKey::PROJECT_ID, Issue::KEY.0),
      pair(IssueKey::NO, Issue::KEY.1),
    ],
  );

  #[cfg(case_join_to_many_as_one)]
  pub const X: Link<Comment, Issue, One> =
    Link::join_one(9, "x", &[pair(Comment::PROJECT_ID, Issue::PROJECT_ID)]);

  #[cfg(case_half_a_key)]
  pub const X: Link<Comment, Issue, One> =
    Link::reference(9, "x", &[pair(Comment::PROJECT_ID, Issue::KEY.0)]);
}

members!(User: NeedsGuard<<User as Guarded>::By>, closed false, keys [[s(0)]], { 0 ID id: UserId => UserId, Never; 1 TENANT tenant: Tenant => Tenant, Never; 2 NAME name: String => String, Never; 3 HOME home: Place => Place, Never; 4 WORK work: Option<Place> => Place, Maybe; } relations [User::ASSIGNED, User::COMMENTS, User::DESK, User::BADGE]);

entity!(User, (ID: UserId));

impl User {
  pub const ASSIGNED: Link<User, Issue, Many> = Issue::ASSIGNEE.back(0, "assigned");
  pub const COMMENTS: Link<User, Comment, Many> = Comment::AUTHOR.back(1, "comments");
  pub const DESK: Link<User, Desk, One> = Desk::OWNER.back_to_one(2, "desk");
  pub const BADGE: Link<User, Badge, One> = Badge::OWNER.back_to_one(3, "badge"); // a unique member; a key that is the reference

  #[cfg(case_two_may_point_back)]
  pub const X: Link<User, Comment, One> = Comment::AUTHOR.back_to_one(9, "x");
}

// `owner_id` is restricted, so whoever may not ask for it may not ask through it either, from neither side
members!(Desk: NeedsGuard<<Desk as Guarded>::By>, closed false, keys [[s(0)], [s(2)]], { 0 ID id: i64 => i64, Never; 1 TENANT tenant: Tenant => Tenant, Never; 2 OWNER_ID owner_id: UserId => UserId, Never, restricted, unique; 3 FLOOR floor: i64 => i64, Never; } relations [Desk::OWNER, Desk::PASS]);

entity!(Desk, (ID: i64));

impl Desk {
  pub const OWNER: Link<Desk, User, One> =
    Link::reference(0, "owner", &[pair(Desk::OWNER_ID, User::KEY.0)]);
  pub const PASS: Link<Desk, Badge, One> =
    Link::join_one(1, "pass", &[pair(Desk::OWNER_ID, Badge::OWNER_ID)]);
} // equal members, to one: the pair covers the badge's key

members!(Badge: NeedsGuard<<Badge as Guarded>::By>, closed false, keys [[s(0)]], { 0 OWNER_ID owner_id: UserId => UserId, Never; 1 TENANT tenant: Tenant => Tenant, Never; } relations [Badge::OWNER]);

entity!(Badge, (OWNER_ID: UserId));

impl Badge {
  pub const OWNER: Link<Badge, User, One> =
    Link::reference(0, "owner", &[pair(Badge::OWNER_ID, User::KEY.0)]);
}

members!(Label: NeedsGuard<<Label as Guarded>::By>, closed false, keys [[s(0)], [s(3)]], { 0 ID id: LabelId => LabelId, Never; 1 TENANT tenant: Tenant => Tenant, Never; 2 NAME name: String => String, Never; 3 CODE code: Option<String> => String, Maybe; } relations [Label::ISSUES]); // `code` is unique, and a label may have none

entity!(Label, (ID: LabelId));

impl Label {
  pub const ISSUES: Link<Label, Issue, Many> = Issue::LABELS.back(0, "issues");
}

// The ways back from a composite's reference: through the path that leads to it, once for each place where the composite stands.
members!(Country: NeedsGuard<<Country as Guarded>::By>, closed false, keys [[s(0)]], { 0 ID id: CountryId => CountryId, Never; 1 TENANT tenant: Tenant => Tenant, Never; 2 NAME name: String => String, Never; } relations [Country::RESIDENTS, Country::WORKERS, Country::FILED]);

entity!(Country, (ID: CountryId));

impl Country {
  pub const RESIDENTS: Link<Country, User, Many> =
    User::HOME.to(Place::COUNTRY).back(0, "residents");
  pub const WORKERS: Link<Country, User, Many> = User::WORK.to(Place::COUNTRY).back(1, "workers");
  pub const FILED: Link<Country, Issue, Many> = Issue::FILED.to(Place::COUNTRY).back(2, "filed");
}

// ---- an unguarded entity, and one of another context
members!(Unit: Ready, closed false, keys [[s(0)]], { 0 ID id: i64 => i64, Never; 1 AT at: Place => Place, Never; } relations []);

entity!(Unit, (ID: i64));

#[cfg(case_unguarded_to_guarded)]
impl Unit {
  pub const X: Link<Unit, Comment, One> =
    Link::reference(0, "x", &[pair(Unit::ID, Comment::KEY.0)]);
}

#[derive(Clone)]
pub struct Clerk;

impl Guarded for Ledger {
  type By = Clerk;

  fn guard(_: &Clerk) -> Filter<Self> {
    Filter::always()
  }
}

members!(Ledger: NeedsGuard<<Ledger as Guarded>::By>, closed false, keys [[s(0)]], { 0 ID id: i64 => i64, Never; 1 USER_ID user_id: UserId => UserId, Never; 2 AT at: Place => Place, Never; 3 UNIT_ID unit_id: i64 => i64, Never; } relations [Ledger::UNIT]);

entity!(Ledger, (ID: i64));

impl Ledger {
  pub const UNIT: Link<Ledger, Unit, One> =
    Link::reference(0, "unit", &[pair(Ledger::UNIT_ID, Unit::KEY.0)]); // guarded to unguarded

  #[cfg(case_other_context)]
  pub const X: Link<Ledger, User, One> =
    Link::reference(9, "x", &[pair(Ledger::USER_ID, User::KEY.0)]);
}

#[cfg(case_composite_elsewhere)]
fn x() -> Filter<Ledger> {
  Ledger::AT
    .to(Place::COUNTRY)
    .is(Country::NAME.eq("a".into()))
}

#[cfg(case_composite_unguarded)]
fn x() -> Filter<Unit> {
  Unit::AT
    .then(Place::COUNTRY.then(Country::NAME))
    .eq("a".into())
}

#[cfg(case_foreign_element)]
fn x() -> Filter<Issue> {
  Issue::TIES.any(Issue::NO.eq(1))
}

#[cfg(case_lift_of_another)]
fn x() -> Link<User, Issue, One> {
  User::HOME.to(Tie::ISSUE)
}

// a composite inside itself, whose reference is held by a composite: seven steps down and the relation are eight; the member that holds the key would be the ninth
members!(Deep: Inside<Viewer>, closed false, keys [], { 0 INNER inner: Option<Box<Deep>> => Deep, Maybe; 1 ABOUT about: IssueKey => IssueKey, Never; } relations [Deep::ISSUE]);

impl Composite for Deep {}

impl Member for Option<Box<Deep>> {
  const NULLABLE: bool = true;
  const INSIDE: Option<MetaFn> = Some(Meta::of::<Deep>);

  fn cell(&self) -> Cell<'_> {
    self.as_ref().map_or(Cell::Null, |v| Cell::Row(&**v))
  }

  fn read(_: &Val) -> Self {
    None
  }
}

impl Deep {
  pub const ISSUE: Link<Deep, Issue, One> = Link::reference(
    0,
    "issue",
    &[
      pair(Deep::ABOUT.then(IssueKey::PROJECT_ID), Issue::KEY.0),
      pair(Deep::ABOUT.then(IssueKey::NO), Issue::KEY.1),
    ],
  );
  const SIX: Path<Deep, Deep, Maybe> = Deep::INNER
    .then(Deep::INNER)
    .then(Deep::INNER)
    .then(Deep::INNER)
    .then(Deep::INNER)
    .then(Deep::INNER);
  const LIFTED: Link<Deep, Issue, One> = Deep::SIX.to(Deep::ISSUE);

  #[cfg(case_lift_too_long)]
  const X: Link<Deep, Issue, One> = Deep::SIX.then(Deep::INNER).to(Deep::ISSUE);
}

const _: () = {
  let _ = Deep::LIFTED;
};

#[cfg(case_lift_too_long)]
const _: () = {
  let _ = Deep::X;
};

/// One part of a question, answered by another service.
struct Search;

impl Search {
  fn issues_with(&self, _: &Checked<Comment>) -> Result<Vec<i64>, Rejection> {
    Ok(vec![1, 2])
  }
}

fn answer_elsewhere(query: Checked<Issue>, search: &Search) -> Result<Checked<Issue>, Rejection> {
  let test = query
    .relations()
    .into_iter()
    .find(|t| t.name() == "comments");
  let Some(test) = test else {
    return Ok(query.clone());
  };
  let ids = search.issues_with(&query.nested::<Comment>(&test)?)?;
  query.replace(&test, Issue::NO.is_in(ids))
}

#[cfg(any(case_half_a_key, case_join_to_many_as_one))]
const _: () = {
  let _ = Comment::X;
};

#[cfg(case_two_may_point_back)]
const _: () = {
  let _ = User::X;
};

const _: () = {
  let _ = (
    Issue::PROJECT,
    Issue::ASSIGNEE,
    Issue::PARENT,
    Issue::LABELS,
    Issue::TIED_FROM,
    Comment::ISSUE,
    Comment::AUTHOR,
    Comment::ABOUT_ISSUE,
    Comment::MENTIONS_ISSUES,
    Country::RESIDENTS,
    User::DESK,
    Desk::OWNER,
    Desk::PASS,
    User::BADGE,
  );
};

#[cfg(case_no_guard)]
fn x(c: Checked<Issue, ByViewer>) {
  let _ = c.matcher();
}

#[cfg(case_no_guard_nested)]
fn x(c: Checked<Issue, ByViewer>) {
  let _ = c.relations();
}

#[cfg(case_other_entity)]
fn x() -> Filter<Issue> {
  Issue::COMMENTS.any(Issue::NO.eq(1))
}

#[cfg(case_is_on_many)]
fn x() -> Filter<Issue> {
  Issue::COMMENTS.is(Comment::ID.eq(1))
}

#[cfg(case_two_members)]
fn x() -> Filter<Issue> {
  Issue::NO.eq(Issue::PARENT_NO)
}

#[cfg(case_nullable_key)]
const X: (Path<Issue, i64>,) = (Issue::PARENT_NO,);

// ================================================================================= a separate evaluator, three-valued, over plain objects: it knows names, and no metadata
#[derive(Clone, PartialEq, PartialOrd, Debug)]
pub enum Val {
  Null,
  Int(i64),
  Text(String),
  Obj(Obj),
  List(Vec<Val>),
}

type Obj = BTreeMap<&'static str, Val>;

type T3 = Option<bool>;

impl Val {
  fn int(&self) -> i64 {
    let Val::Int(v) = self else {
      panic!("{self:?}")
    };
    *v
  }

  fn list(&self) -> &[Val] {
    let Val::List(v) = self else { panic!() };
    v
  }
}

type World = BTreeMap<&'static str, Vec<Obj>>;

const TENANT: i64 = 1;

fn and3(xs: impl Iterator<Item = T3>) -> T3 {
  let mut u = false;
  for x in xs {
    match x {
      Some(false) => return Some(false),
      None => u = true,
      _ => {}
    }
  }
  if u { None } else { Some(true) }
}

/// Paths are written with dots. `Rel`: a relation, or a collection of composites. `of`: the type whose rows the condition inside asks.
#[derive(Clone, Debug)]
enum F {
  Cmp(String, Op, Val),
  In(String, Vec<Val>),
  Not(Box<F>),
  All(Vec<F>),
  Any(Vec<F>),
  Rel(String, Quant, Box<F>),
}

fn rows<'w>(w: &'w World, e: &str, p: impl Fn(&Obj) -> bool) -> Vec<&'w Obj> {
  w[e].iter().filter(|r| p(r)).collect()
}

/// Each relation as a person would say it: (its rows as they are, their entity).
fn rel<'w>(w: &'w World, e: &str, name: &str, r: &'w Obj) -> (Vec<&'w Obj>, &'static str) {
  let same = |t: &Obj, a: &'static str, b: &'static str| t[a] == r[b] && r[b] != Val::Null;
  let place =
    |t: &Obj, at: &'static str| matches!(&t[at], Val::Obj(p) if p["country_id"] == r["id"]);
  let has = |t: &Obj, l: &'static str, p: &dyn Fn(&Val) -> bool| t[l].list().iter().any(p);
  let tie = |x: &Val| {
    let Val::Obj(x) = x else { panic!() };
    (x["project_id"].clone(), x["no"].clone())
  };
  match (e, name) {
    ("Project", "lead") => (rows(w, "User", |t| same(t, "id", "lead_id")), "User"),
    ("Project", "issues") => (rows(w, "Issue", |t| t["project_id"] == r["id"]), "Issue"),
    ("Issue", "project") => (
      rows(w, "Project", |t| t["id"] == r["project_id"]),
      "Project",
    ),
    ("Issue", "assignee") => (rows(w, "User", |t| same(t, "id", "assignee_id")), "User"),
    ("Issue", "parent") => (
      rows(w, "Issue", |t| {
        t["project_id"] == r["project_id"] && same(t, "no", "parent_no")
      }),
      "Issue",
    ),
    ("Issue", "parts") => (
      rows(w, "Issue", |t| {
        t["project_id"] == r["project_id"] && t["parent_no"] == r["no"]
      }),
      "Issue",
    ),
    ("Issue", "labels") => (
      r["label_ids"]
        .list()
        .iter()
        .flat_map(|l| rows(w, "Label", |t| t["id"] == *l))
        .collect(),
      "Label",
    ),
    ("Issue", "comments") => (
      rows(w, "Comment", |t| {
        t["project_id"] == r["project_id"] && t["issue_no"] == r["no"]
      }),
      "Comment",
    ),
    ("Issue", "ties") => (
      r["ties"]
        .list()
        .iter()
        .map(|x| if let Val::Obj(x) = x { x } else { panic!() })
        .collect(),
      "Tie",
    ),
    ("Tie", "issue") => (
      rows(w, "Issue", |t| {
        t["project_id"] == r["project_id"] && same(t, "no", "no")
      }),
      "Issue",
    ),
    ("Issue", "ties.issue") => (
      r["ties"]
        .list()
        .iter()
        .flat_map(|x| {
          let k = tie(x);
          rows(w, "Issue", move |t| {
            (&t["project_id"], &t["no"]) == (&k.0, &k.1)
          })
        })
        .collect(),
      "Issue",
    ),
    ("Issue", "tied_from") => (
      rows(w, "Issue", |t| {
        has(t, "ties", &|x| {
          tie(x) == (r["project_id"].clone(), r["no"].clone())
        })
      }),
      "Issue",
    ),
    ("Place", "country") => (
      rows(w, "Country", |t| same(t, "id", "country_id")),
      "Country",
    ),
    ("Comment", "issue") => (
      rows(w, "Issue", |t| {
        t["project_id"] == r["project_id"] && t["no"] == r["issue_no"]
      }),
      "Issue",
    ),
    ("Comment", "author") => (rows(w, "User", |t| t["id"] == r["author_id"]), "User"),
    ("Comment", "beside") => (
      rows(w, "Comment", |t| t["project_id"] == r["project_id"]),
      "Comment",
    ),
    ("Comment", "about_issue") => (
      match &r["about"] {
        Val::Obj(k) => rows(w, "Issue", |t| {
          t["project_id"] == k["project_id"] && t["no"] == k["no"]
        }),
        _ => vec![],
      },
      "Issue",
    ),
    ("Comment", "mentions_issues") => (
      r["mentions"]
        .list()
        .iter()
        .flat_map(|x| {
          let k = tie(x);
          rows(w, "Issue", move |t| {
            (&t["project_id"], &t["no"]) == (&k.0, &k.1)
          })
        })
        .collect(),
      "Issue",
    ),
    ("Issue", "about") => (
      rows(
        w,
        "Comment",
        |t| matches!(&t["about"], Val::Obj(k) if k["project_id"] == r["project_id"] && k["no"] == r["no"]),
      ),
      "Comment",
    ),
    ("Issue", "mentioned") => (
      rows(w, "Comment", |t| {
        has(t, "mentions", &|x| {
          tie(x) == (r["project_id"].clone(), r["no"].clone())
        })
      }),
      "Comment",
    ),
    ("User", "assigned") => (rows(w, "Issue", |t| t["assignee_id"] == r["id"]), "Issue"),
    ("User", "comments") => (rows(w, "Comment", |t| t["author_id"] == r["id"]), "Comment"),
    ("User", "desk") => (rows(w, "Desk", |t| t["owner_id"] == r["id"]), "Desk"),
    ("User", "badge") => (rows(w, "Badge", |t| t["owner_id"] == r["id"]), "Badge"),
    ("Desk", "pass") => (
      rows(w, "Badge", |t| t["owner_id"] == r["owner_id"]),
      "Badge",
    ),
    ("Desk", "owner") | ("Badge", "owner") => {
      (rows(w, "User", |t| t["id"] == r["owner_id"]), "User")
    }
    ("Label", "issues") => (
      rows(w, "Issue", |t| has(t, "label_ids", &|l| *l == r["id"])),
      "Issue",
    ),
    ("Country", "residents") => (rows(w, "User", |t| place(t, "home")), "User"),
    ("Country", "workers") => (rows(w, "User", |t| place(t, "work")), "User"),
    ("Country", "filed") => (rows(w, "Issue", |t| place(t, "filed")), "Issue"),
    _ => panic!("{e} {name}"),
  }
}

fn seen(w: &World, e: &str, r: &Obj) -> bool {
  matches!(e, "Tie" | "Place")
    || r["tenant"] == Val::Int(TENANT)
      && (e != "Issue"
        || w["Project"]
          .iter()
          .any(|p| p["id"] == r["project_id"] && p["secret"] == Val::Int(0)))
} // the project as it is: no guard inside a guard

/// What a path is for a row: a member, a member of a composite, or a member of a row that references lead to, if each step finds one that is visible.
fn val<'w>(w: &'w World, e: &str, r: &'w Obj, path: &str) -> Val {
  let (head, tail) = path
    .split_once('.')
    .map_or((path, None), |(a, b)| (a, Some(b)));
  if let Some(v) = r.get(head) {
    return match (v, tail) {
      (v, None) => v.clone(),
      (Val::Obj(o), Some(t)) => o.get(t).cloned().unwrap_or_else(|| val(w, "Place", o, t)),
      _ => Val::Null,
    };
  }
  let (rs, to) = rel(w, e, head, r);
  rs.into_iter()
    .find(|t| seen(w, to, t))
    .map_or(Val::Null, |t| val(w, to, t, tail.unwrap()))
}

fn ev(w: &World, e: &str, r: &Obj, f: &F) -> T3 {
  match f {
    F::Not(p) => ev(w, e, r, p).map(|x| !x),
    F::All(v) => and3(v.iter().map(|p| ev(w, e, r, p))),
    F::Any(v) => and3(v.iter().map(|p| ev(w, e, r, p).map(|x| !x))).map(|x| !x),
    F::In(p, vs) => {
      if vs.is_empty() {
        Some(false)
      } else {
        let v = val(w, e, r, p);
        (v != Val::Null).then(|| vs.contains(&v))
      }
    }
    F::Cmp(p, Op::Null, _) => Some(val(w, e, r, p) == Val::Null),
    F::Cmp(p, op, x) => match (val(w, e, r, p), op) {
      (Val::Null, _) => None,
      (v, Op::Eq) => Some(v == *x),
      (v, Op::Lt) => Some(v < *x),
      (Val::Text(v), Op::StartsWith) => {
        let Val::Text(x) = x else { panic!() };
        Some(v.starts_with(x.as_str()))
      }
      _ => panic!(),
    },
    F::Rel(name, q, p) => {
      // a relation of a composite: a composite that is null holds no key
      let (rs, to) = match name.split_once('.') {
        Some((at, inner)) if e != "Issue" || at != "ties" => match &r[at] {
          Val::Obj(o) => rel(w, "Place", inner, o),
          _ => (vec![], "Country"),
        },
        _ => rel(w, e, name, r),
      };
      let mut rs = rs.into_iter().filter(|t| seen(w, to, t));
      match q {
        Quant::Is => rs.next().and_then(|t| ev(w, to, t, p)),
        Quant::Found => Some(rs.next().is_some()),
        Quant::Any => Some(rs.any(|t| ev(w, to, t, p) == Some(true))),
        Quant::All => Some(rs.all(|t| ev(w, to, t, p) == Some(true))),
        Quant::CountGe(n) => Some(rs.count() as i64 >= *n),
      }
    }
  }
}

/// From names to the numbers a path holds, by the metadata: this is how a decoder without types would do it.
fn steps(mut m: &'static Meta, path: &str) -> (Steps, &'static Meta) {
  let mut at = Steps::NONE;
  for name in path.split('.') {
    if let Some(i) = m.members.iter().position(|x| x.name == name) {
      at = at.then(s(i as u16));
      if let Some(inside) = m.members[i].inside {
        m = inside()
      }
    } else {
      let i = m
        .relations
        .iter()
        .position(|x| x.name == name)
        .unwrap_or_else(|| panic!("{} {name}", m.name));
      at = at.then(s(LINK | i as u16));
      m = m.relations[i].far()
    }
  }
  (at, m)
}

fn own(v: &Val) -> Own {
  match v {
    Val::Int(v) => Own::Int(*v),
    Val::Text(v) => Own::Text(v.clone()),
    _ => panic!(),
  }
}

fn tell(m: &'static Meta, f: &F) -> Vec<Said> {
  match f {
    F::Not(p) => {
      let p = tell(m, p);
      put(Said::Not(p.len() as u32), p)
    }
    F::All(v) => {
      let v: Vec<_> = v.iter().flat_map(|p| tell(m, p)).collect();
      put(Said::All(v.len() as u32), v)
    }
    F::Any(v) => {
      let v: Vec<_> = v.iter().flat_map(|p| tell(m, p)).collect();
      put(Said::Any(v.len() as u32), v)
    }
    F::In(p, vs) => vec![Said::Test(
      steps(m, p).0,
      Op::KeyIn,
      sorted(vs.iter().map(own).collect()),
    )],
    F::Cmp(p, op, v) => vec![Said::Test(
      steps(m, p).0,
      *op,
      if *op == Op::Null {
        vec![]
      } else {
        vec![own(v)]
      },
    )],
    F::Rel(name, q, p) => {
      let (at, to) = steps(m, name);
      let p = tell(to, p);
      put(Said::Through(at, *q, p.len() as u32), p)
    }
  }
}

struct Rng(u64);

impl Rng {
  fn next(&mut self) -> u64 {
    self.0 ^= self.0 << 13;
    self.0 ^= self.0 >> 7;
    self.0 ^= self.0 << 17;
    self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33
  }

  fn to(&mut self, n: i64) -> i64 {
    (self.next() % n as u64) as i64
  }

  fn yes(&mut self, of: i64) -> bool {
    self.to(of) == 0
  }

  fn pick<T: Copy>(&mut self, of: &[T]) -> T {
    of[self.to(of.len() as i64) as usize]
  }
}

const NAMES: [&str; 4] = ["", "a", "ab", "b"];

fn world(g: &mut Rng) -> World {
  fn text(g: &mut Rng) -> Val {
    Val::Text(g.pick(&NAMES).into())
  }

  fn maybe(g: &mut Rng, v: impl Fn(&mut Rng) -> Val) -> Val {
    if g.yes(3) { Val::Null } else { v(g) }
  }

  fn int(n: i64) -> impl Fn(&mut Rng) -> Val {
    move |g| Val::Int(g.to(n))
  }

  fn place(g: &mut Rng) -> Val {
    Val::Obj([("country_id", maybe(g, int(5))), ("city", text(g))].into())
  }

  fn key(g: &mut Rng) -> Val {
    Val::Obj([("project_id", Val::Int(g.to(6))), ("no", Val::Int(g.to(6)))].into())
  }
  let t = |g: &mut Rng| ("tenant", Val::Int(if g.yes(4) { 2 } else { 1 }));
  let id = |i: i64| ("id", Val::Int(i));
  let mut w = World::new();
  w.insert(
    "Project",
    (1..=4)
      .map(|i| {
        [
          id(i),
          t(g),
          ("name", text(g)),
          ("secret", Val::Int(g.yes(4) as i64)),
          ("lead_id", maybe(g, int(6))),
        ]
        .into()
      })
      .collect(),
  );
  w.insert(
    "Issue",
    (1..=5)
      .flat_map(|p| (1..=4).map(move |n| (p, n)))
      .map(|(p, n)| {
        [
          ("project_id", Val::Int(p)),
          ("no", Val::Int(n)),
          t(g),
          ("title", maybe(g, text)),
          ("assignee_id", maybe(g, int(6))),
          ("parent_no", maybe(g, int(6))),
          ("filed", place(g)),
          (
            "label_ids",
            Val::List((0..g.to(4)).map(|_| Val::Int(g.to(4))).collect()),
          ),
          (
            "ties",
            Val::List(
              (0..g.to(4))
                .map(|_| {
                  Val::Obj(
                    [
                      ("project_id", Val::Int(g.to(6))),
                      ("no", maybe(g, int(6))),
                      ("weight", maybe(g, int(4))),
                    ]
                    .into(),
                  )
                })
                .collect(),
            ),
          ),
        ]
        .into()
      })
      .collect(),
  );
  w.insert(
    "Comment",
    (1..=24)
      .map(|i| {
        [
          id(i),
          t(g),
          ("project_id", Val::Int(g.to(6))),
          ("issue_no", Val::Int(g.to(6))),
          ("author_id", Val::Int(g.to(6))),
          ("stars", maybe(g, int(4))),
          ("about", maybe(g, key)),
          (
            "mentions",
            Val::List((0..g.to(3)).map(|_| key(g)).collect()),
          ),
        ]
        .into()
      })
      .collect(),
  );
  w.insert(
    "User",
    (1..=5)
      .map(|i| {
        [
          id(i),
          t(g),
          ("name", text(g)),
          ("home", place(g)),
          ("work", maybe(g, place)),
        ]
        .into()
      })
      .collect(),
  );
  w.insert(
    "Desk",
    (1..=4)
      .map(|i| {
        [
          id(i),
          t(g),
          ("owner_id", Val::Int(i + 1)),
          ("floor", Val::Int(g.to(4))),
        ]
        .into()
      })
      .collect(),
  );
  w.insert(
    "Badge",
    (2..=5)
      .map(|i| [("owner_id", Val::Int(i)), t(g)].into())
      .collect(),
  );
  w.insert(
    "Label",
    (1..=3)
      .map(|i| {
        [
          id(i),
          t(g),
          ("name", text(g)),
          ("code", maybe(g, |_| Val::Text(format!("c{}", 4 - i)))),
        ]
        .into()
      })
      .collect(),
  );
  w.insert(
    "Country",
    (1..=4)
      .map(|i| [id(i), t(g), ("name", text(g))].into())
      .collect(),
  );
  w
}

/// For each type: its texts, its numbers (far ones too), members that may be null, relations to one, relations to many and collections, each with the type it leads to.
type Vocabulary = (
  &'static [&'static str],
  &'static [&'static str],
  &'static [&'static str],
  &'static [(&'static str, &'static str)],
  &'static [(&'static str, &'static str)],
);

fn words(e: &str) -> Vocabulary {
  match e {
    "Project" => (
      &["name", "lead.name", "lead.home.country.name"],
      &["id", "lead.desk.floor"],
      &["lead_id", "lead.name"],
      &[("lead", "User")],
      &[("issues", "Issue")],
    ),
    "Issue" => (
      &[
        "title",
        "filed.city",
        "filed.country.name",
        "project.name",
        "parent.title",
        "project.lead.name",
      ],
      &["parent_no", "no", "parent.parent_no", "parent.parent.no"],
      &[
        "title",
        "assignee_id",
        "parent.title",
        "filed.country_id",
        "filed.country.name",
        "project.lead.work.city",
      ],
      &[
        ("project", "Project"),
        ("assignee", "User"),
        ("parent", "Issue"),
        ("filed.country", "Country"),
      ],
      &[
        ("parts", "Issue"),
        ("labels", "Label"),
        ("comments", "Comment"),
        ("ties", "Tie"),
        ("ties.issue", "Issue"),
        ("tied_from", "Issue"),
        ("about", "Comment"),
        ("mentioned", "Comment"),
      ],
    ),
    "Tie" => (
      &["issue.title"],
      &["weight", "no", "issue.parent_no"],
      &["weight", "no", "issue.title"],
      &[("issue", "Issue")],
      &[],
    ),
    "Comment" => (
      &["issue.title", "author.name", "author.work.city"],
      &["stars", "issue.parent_no"],
      &[
        "stars",
        "issue.title",
        "author.work.country_id",
        "about.no",
        "about_issue.title",
      ],
      &[
        ("issue", "Issue"),
        ("author", "User"),
        ("about_issue", "Issue"),
      ],
      &[("beside", "Comment"), ("mentions_issues", "Issue")],
    ),
    "User" => (
      &[
        "name",
        "home.city",
        "work.city",
        "work.country.name",
        "home.country.name",
      ],
      &["id", "desk.floor"],
      &[
        "work.city",
        "work.country.name",
        "desk.floor",
        "badge.owner_id",
      ],
      &[
        ("home.country", "Country"),
        ("work.country", "Country"),
        ("desk", "Desk"),
        ("badge", "Badge"),
      ],
      &[("assigned", "Issue"), ("comments", "Comment")],
    ),
    "Desk" => (
      &["owner.name", "owner.home.country.name"],
      &["floor", "id", "owner_id"],
      &["owner.work.city", "pass.owner_id"],
      &[("owner", "User"), ("pass", "Badge")],
      &[],
    ),
    "Badge" => (
      &["owner.name"],
      &["owner_id"],
      &["owner.name"],
      &[("owner", "User")],
      &[],
    ),
    "Label" => (
      &["name", "code"],
      &["id"],
      &["code"],
      &[],
      &[("issues", "Issue")],
    ),
    "Country" => (
      &["name"],
      &["id"],
      &[],
      &[],
      &[
        ("residents", "User"),
        ("workers", "User"),
        ("filed", "Issue"),
      ],
    ),
    _ => panic!(),
  }
}

fn make_up(g: &mut Rng, e: &str, depth: u8, hops: u8) -> F {
  let (texts, nums, nulls, ones, manys) = words(e);
  let far = |p: &&str| p.matches('.').count() as u8 <= hops;
  let text = |g: &mut Rng, of: &[&'static str]| -> String {
    let of: Vec<_> = of.iter().copied().filter(|p| far(&p)).collect();
    if of.is_empty() {
      nums[0].into()
    } else {
      g.pick(&of).into()
    }
  };
  match if depth == 0 { g.to(5) } else { g.to(14) } {
    0 if texts.iter().any(|p| far(&p)) => {
      let p = text(g, texts);
      F::Cmp(
        p,
        g.pick(&[Op::StartsWith, Op::Eq]),
        Val::Text(g.pick(&NAMES).into()),
      )
    }
    0 | 1 => F::Cmp(text(g, nums), g.pick(&[Op::Lt, Op::Eq]), Val::Int(g.to(5))),
    2 | 3 if !nulls.is_empty() => F::Cmp(text(g, nulls), Op::Null, Val::Null),
    2..=4 => F::In(
      text(g, nums),
      (0..g.to(4)).map(|_| Val::Int(g.to(6))).collect(),
    ),
    5 | 6 => F::Not(Box::new(make_up(g, e, depth - 1, hops))),
    k @ (7 | 8) => {
      let v = (0..g.to(4))
        .map(|_| make_up(g, e, depth - 1, hops))
        .collect();
      if k == 7 { F::All(v) } else { F::Any(v) }
    }
    _ if hops == 0 => F::In(nums[0].into(), vec![Val::Int(1), Val::Int(2)]),
    k if !ones.is_empty() && (k < 11 || manys.is_empty()) => {
      let (n, to) = g.pick(ones);
      if g.yes(5) {
        F::Rel(n.into(), Quant::Found, Box::new(F::All(vec![])))
      } else {
        F::Rel(
          n.into(),
          Quant::Is,
          Box::new(make_up(g, to, depth - 1, hops - 1)),
        )
      }
    }
    _ => {
      let (n, to) = g.pick(manys);
      match g.to(4) {
        0 => F::Rel(n.into(), Quant::CountGe(g.to(4)), Box::new(F::All(vec![]))),
        1 => F::Rel(
          n.into(),
          Quant::All,
          Box::new(make_up(g, to, depth - 1, hops - 1)),
        ),
        _ => F::Rel(
          n.into(),
          Quant::Any,
          Box::new(make_up(g, to, depth - 1, hops - 1)),
        ),
      }
    }
  }
}

#[derive(Default)]
struct Tally {
  filters: u64,
  rows: u64,
  kept: u64,
  wrong: u64,
  narrowed: u64,
  replaced: u64,
  nested: u64,
  lists: u64,
  ordered: u64,
  wanted: u64,
  paged: u64,
  sought: u64,
  under: u64,
  beneath: u64,
}

const TRUSTED: Gate<'static> = Gate {
  policy: None,
  depth: 8,
};

fn mark(n: u64, what: &str, f: &F) {
  if n < 3 {
    println!("  {what}: {f:?}")
  }
}

/// One entity: random filters, then the same query by every later road, each against the separate evaluator.
fn run<E: Entity<Guarding = ByViewer> + Clone>(
  rows: &[E],
  g: &mut Rng,
  w: &World,
  loaded: &Loaded<'_>,
  n: &mut Tally,
) {
  let m = Meta::of::<E>();
  let (e, me) = (
    m.name,
    Viewer {
      tenant: Tenant(TENANT),
    },
  );
  let objs = &w[e];
  let say = |f: &F| Filter::<E>(tell(m, f), PhantomData);
  let holds = |f: &F, r: &Obj| ev(w, e, r, f) == Some(true);
  for _ in 0..20 {
    let f = make_up(g, e, 4, 3);
    let q = TRUSTED.check(say(&f)).unwrap().guard(&me).unwrap();
    let k = q.matcher_with(loaded).unwrap();
    n.filters += 1;
    for (r, o) in rows.iter().zip(objs) {
      let want = seen(w, e, o) && holds(&f, o);
      let got = k.matches(r);
      n.rows += 1;
      n.kept += got as u64;
      if want != got {
        mark(n.wrong, "filter", &f);
        n.wrong += 1
      }
    }
    // narrowed after the guard was made, by a condition that may reach entities the client's filter did not
    let more = make_up(g, e, 3, 2);
    let q2 = q.clone().narrow(say(&more)).unwrap();
    let k = q2.matcher_with(loaded).unwrap();
    for (r, o) in rows.iter().zip(objs) {
      if (seen(w, e, o) && holds(&f, o) && holds(&more, o)) != k.matches(r) {
        mark(n.narrowed, "narrow", &more);
        n.narrowed += 1
      }
    }
  }
  // an order by members of related rows, and such members read beside the list
  let (texts, nums, nulls, ..) = words(e);
  let all: Vec<&'static str> = texts.iter().chain(nums).chain(nulls).copied().collect();
  for _ in 0..6 {
    let keys: Vec<(&str, bool, bool)> = (0..g.to(4))
      .map(|_| (g.pick(&all), g.yes(2), g.yes(2)))
      .collect();
    let also: Vec<&str> = (0..g.to(3)).map(|_| g.pick(&all)).collect();
    let f = make_up(g, e, 1, 1);
    let asked = Request {
      filter: say(&f),
      order: keys
        .iter()
        .map(|(p, desc, first)| SortKey {
          at: steps(m, p).0,
          desc: *desc,
          first: *first,
          of: PhantomData,
        })
        .collect(),
      with: also
        .iter()
        .map(|p| Wanted {
          at: steps(m, p).0,
          of: PhantomData,
        })
        .collect(),
    };
    let q = TRUSTED.check(asked).unwrap().guard(&me).unwrap();
    let k = q.matcher_with(loaded).unwrap();
    let got: Vec<usize> = k
      .list(rows)
      .into_iter()
      .map(|r| rows.iter().position(|x| std::ptr::eq(x, r)).unwrap())
      .collect();
    let mut want: Vec<usize> = (0..objs.len())
      .filter(|i| seen(w, e, &objs[*i]) && holds(&f, &objs[*i]))
      .collect();
    let last = keys
      .iter()
      .enumerate()
      .rfind(|(i, k)| !keys[..*i].iter().any(|o| o.0 == k.0))
      .is_some_and(|(_, k)| k.1);
    n.lists += 1; // a repeated key is no key: the appended one goes with the last of the others
    want.sort_by(|a, b| {
      for (p, desc, first) in &keys {
        let (x, y) = (val(w, e, &objs[*a], p), val(w, e, &objs[*b], p));
        let o = match (x == Val::Null, y == Val::Null) {
          (true, true) => Ordering::Equal,
          (true, _) => {
            if *first {
              Ordering::Less
            } else {
              Ordering::Greater
            }
          }
          (_, true) => {
            if *first {
              Ordering::Greater
            } else {
              Ordering::Less
            }
          }
          _ => {
            let o = x.partial_cmp(&y).unwrap();
            if *desc { o.reverse() } else { o }
          }
        };
        if o.is_ne() {
          return o;
        }
      }
      if last { b.cmp(a) } else { a.cmp(b) }
    }); // rows are made in the order of their keys
    if got != want {
      n.ordered += 1
    }
    // page by page, by `compare`; and from a position that nobody issued, where the plan's own seek has to agree
    let size = 1 + g.to(4) as usize;
    let (mut pages, mut at): (Vec<&E>, Option<Vec<Option<Own>>>) = (vec![], None);
    loop {
      let page = k.page(rows, at.as_deref(), size);
      let Some(last) = page.last() else { break };
      at = Some(k.position(last));
      let whole = page.len() == size;
      pages.extend(page);
      if !whole || pages.len() > rows.len() {
        break;
      }
    }
    n.paged += (pages
      .iter()
      .map(|r| *r as *const E)
      .ne(k.list(rows).into_iter().map(|r| r as *const E))) as u64;
    let nobody: Vec<Option<Own>> = (0..q.plan.order.len())
      .map(|i| k.position(&rows[g.to(rows.len() as i64) as usize])[i].clone())
      .collect();
    let seek = gate::seek(&q.plan.order, &nobody);
    n.sought += k
      .list(rows)
      .into_iter()
      .filter(|r| k.sought(r, &seek))
      .map(|r| r as *const E)
      .ne(
        k.page(rows, Some(&nobody), rows.len())
          .into_iter()
          .map(|r| r as *const E),
      ) as u64;
    for i in &want {
      let read: Vec<Option<Own>> = also
        .iter()
        .map(|p| match val(w, e, &objs[*i], p) {
          Val::Null => None,
          v => Some(own(&v)),
        })
        .collect();
      n.wanted += (k.wanted(&rows[*i]) != read) as u64
    }
  }
}

/// The rows under each parent, through every kind of relation to many.
fn hang<S: Entity<Guarding = ByViewer>, T: Entity<Guarding = ByViewer>>(
  link: Link<S, T, Many>,
  name: &str,
  parents: &[S],
  rows: &[T],
  g: &mut Rng,
  w: &World,
  loaded: &Loaded<'_>,
  n: &mut Tally,
) {
  let me = Viewer {
    tenant: Tenant(TENANT),
  };
  let (s, t) = (Meta::of::<S>().name, Meta::of::<T>().name);
  let f = make_up(g, t, 2, 1);
  let q = TRUSTED
    .check(Filter::<T>(tell(Meta::of::<T>(), &f), PhantomData))
    .unwrap()
    .guard(&me)
    .unwrap();
  for (p, po) in parents.iter().zip(&w[s]) {
    let u = q.clone().under(link, p).unwrap();
    let k = u.matcher_with(loaded).unwrap();
    let kids: Vec<&Obj> = match name.split_once('.') {
      Some((at, inner)) if at != "ties" => {
        let Val::Obj(o) = &po[at] else { panic!() };
        rel(w, "Place", inner, o).0
      }
      _ => rel(w, s, name, po).0,
    };
    for (r, o) in rows.iter().zip(&w[t]) {
      let want =
        seen(w, t, o) && ev(w, t, o, &f) == Some(true) && kids.iter().any(|x| std::ptr::eq(*x, o));
      n.under += 1;
      n.beneath += (want != k.matches(r)) as u64
    }
  }
}

struct Counting;

thread_local! { static ALLOCS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) } }

#[global_allocator]
static A: Counting = Counting;

#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
  unsafe fn alloc(&self, l: Layout) -> *mut u8 {
    let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
    unsafe { System.alloc(l) }
  }

  unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
    unsafe { System.dealloc(p, l) }
  }
}

#[test]
fn laws() {
  let mut g = Rng(0x9E37_79B9_7F4A_7C15);
  let mut n = Tally::default();
  let me = Viewer {
    tenant: Tenant(TENANT),
  };
  // the constants of the types and the names of the metadata give the same paths
  let same = |a: Steps, m: &'static Meta, p: &str| assert_eq!(a, steps(m, p).0, "{p}");
  same(
    Issue::PROJECT
      .then(Project::LEAD.then(User::HOME.then(Place::COUNTRY.then(Country::NAME))))
      .at,
    Meta::of::<Issue>(),
    "project.lead.home.country.name",
  );
  same(
    User::HOME.to(Place::COUNTRY).at,
    Meta::of::<User>(),
    "home.country",
  );
  same(
    Issue::TIES.each(Tie::ISSUE).at,
    Meta::of::<Issue>(),
    "ties.issue",
  );
  same(Country::RESIDENTS.at, Meta::of::<Country>(), "residents");
  for _ in 0..300 {
    let w = world(&mut g);
    macro_rules! typed { ($($v:ident $E:ident)*) => { $(let $v: Vec<$E> = w[stringify!($E)].iter().map($E::of).collect();)* } }
    typed!(projects Project issues Issue comments Comment users User desks Desk badges Badge labels Label countries Country);
    let loaded = Loaded::default()
      .with(&projects)
      .with(&issues[..7])
      .with(&issues[7..])
      .with(&comments)
      .with(&users)
      .with(&desks)
      .with(&badges)
      .with(&labels)
      .with(&countries); // one entity in two slices
    run(&projects, &mut g, &w, &loaded, &mut n);
    run(&issues, &mut g, &w, &loaded, &mut n);
    run(&comments, &mut g, &w, &loaded, &mut n);
    run(&users, &mut g, &w, &loaded, &mut n);
    run(&desks, &mut g, &w, &loaded, &mut n);
    run(&badges, &mut g, &w, &loaded, &mut n);
    run(&labels, &mut g, &w, &loaded, &mut n);
    run(&countries, &mut g, &w, &loaded, &mut n);
    macro_rules! hangs { ($($l:expr, $n:literal, $p:ident, $r:ident;)*) => { $(hang($l, $n, &$p, &$r, &mut g, &w, &loaded, &mut n);)* } }
    hangs!(Issue::COMMENTS, "comments", issues, comments; Issue::PARTS, "parts", issues, issues; Issue::LABELS, "labels", issues, labels; Label::ISSUES, "issues", labels, issues; Issue::TIES.each(Tie::ISSUE), "ties.issue", issues, issues; Issue::TIED_FROM, "tied_from", issues, issues;
            Country::RESIDENTS, "residents", countries, users; Country::WORKERS, "workers", countries, users; Country::FILED, "filed", countries, issues; Comment::BESIDE, "beside", comments, comments; Comment::MENTIONS_ISSUES, "mentions_issues", comments, issues; Issue::ABOUT, "about", issues, comments; Issue::MENTIONED, "mentioned", issues, comments; User::ASSIGNED, "assigned", users, issues; Project::ISSUES, "issues", projects, issues;);
    // a relation test answered elsewhere: run the nested plan by itself, put the keys in its place, get the same rows. Then a condition that reaches a third entity takes its place.
    for negated in [false, true] {
      let p = make_up(&mut g, "Comment", 2, 1);
      let test = Issue::COMMENTS.any(Filter(tell(Meta::of::<Comment>(), &p), PhantomData));
      let title = Issue::TITLE.starts_with("a").not();
      let q = TRUSTED
        .check(Filter::any(vec![
          title.clone().and(if negated { test.not() } else { test }),
          Issue::NO.eq(4),
        ]))
        .unwrap()
        .guard(&me)
        .unwrap();
      let t = &q.relations()[0];
      let nested: Checked<Comment> = q.nested(t).unwrap();
      let nm = nested.matcher_with(&loaded).unwrap();
      let hits: Vec<&Comment> = comments.iter().filter(|c| nm.matches(c)).collect();
      n.nested += comments
        .iter()
        .zip(&w["Comment"])
        .filter(|(c, o)| {
          nm.matches(c) != (seen(&w, "Comment", o) && ev(&w, "Comment", o, &p) == Some(true))
        })
        .count() as u64;
      let r = q
        .replace(
          t,
          Filter::any(
            hits
              .iter()
              .map(|c| {
                Issue::PROJECT_ID
                  .eq(c.project_id)
                  .and(Issue::NO.eq(c.issue_no))
              })
              .collect(),
          ),
        )
        .unwrap();
      let (a, b) = (
        q.matcher_with(&loaded).unwrap(),
        r.matcher_with(&loaded).unwrap(),
      );
      for i in &issues {
        n.replaced += (a.matches(i) != b.matches(i)) as u64
      }
      let third = make_up(&mut g, "Country", 1, 1);
      let by = Issue::FILED.to(Place::COUNTRY);
      let r = q
        .replace(
          t,
          if negated {
            by.is_found()
          } else {
            by.is(Filter(tell(Meta::of::<Country>(), &third), PhantomData))
          },
        )
        .unwrap();
      let b = r.matcher_with(&loaded).unwrap();
      let inner = if negated {
        F::Not(Box::new(F::Rel(
          "filed.country".into(),
          Quant::Found,
          Box::new(F::All(vec![])),
        )))
      } else {
        F::Rel("filed.country".into(), Quant::Is, Box::new(third))
      };
      let whole = F::Any(vec![
        F::All(vec![
          F::Not(Box::new(F::Cmp(
            "title".into(),
            Op::StartsWith,
            Val::Text("a".into()),
          ))),
          inner,
        ]),
        F::Cmp("no".into(), Op::Eq, Val::Int(4)),
      ]);
      for (i, o) in issues.iter().zip(&w["Issue"]) {
        let want = seen(&w, "Issue", o) && ev(&w, "Issue", o, &whole) == Some(true);
        if want != b.matches(i) {
          n.replaced += 1
        }
      }
    }
    // asking many rows allocates nothing: the indexes are made once, with the matcher
    let q =
      TRUSTED
        .check(
          Request::list()
            .filter(Issue::COMMENTS.any(Comment::AUTHOR.is(
              User::ASSIGNED.all(Issue::TIES.any(Tie::ISSUE.is(Issue::TITLE.starts_with("a")))),
            )))
            .order([Issue::PROJECT.then(Project::LEAD.then(User::NAME)).asc()]),
        )
        .unwrap()
        .guard(&me)
        .unwrap();
    let m = q.matcher_with(&loaded).unwrap();
    let before = ALLOCS.get();
    for a in &issues {
      std::hint::black_box((m.matches(a), m.compare(a, &issues[0])));
    }
    assert_eq!(ALLOCS.get(), before);
  }
  println!(
    "filters over every relation: {} on {} rows, {} kept, wrong: {}",
    n.filters, n.rows, n.kept, n.wrong
  );
  println!(
    "by the later roads, wrong: narrowed {}, nested {}, replaced {}; of {} lists ordered through references {}, their wanted members {}, their pages {}, their seeks {}",
    n.narrowed, n.nested, n.replaced, n.lists, n.ordered, n.wanted, n.paged, n.sought
  );
  println!(
    "rows under a parent: {} asked, wrong: {};  no allocation for a row",
    n.under, n.beneath
  );
  assert_eq!(
    (
      n.wrong, n.narrowed, n.nested, n.replaced, n.ordered, n.wanted, n.beneath, n.paged, n.sought
    ),
    (0, 0, 0, 0, 0, 0, 0, 0, 0)
  );
  roads(&me);

  let gate = Gate::untrusted();
  // The target's own rule speaks for a member reached through a relation, by a test, a path or an order; the relation is asked too, even with nothing inside.
  let secret = Some(Rejection::Refused {
    entity: "Project",
    member: "secret",
  });
  assert_eq!(
    gate.check(Issue::PROJECT.is(Project::SECRET.eq(1))).err(),
    secret
  );
  assert_eq!(
    gate.check(Issue::PROJECT.then(Project::SECRET).eq(1)).err(),
    secret
  );
  assert_eq!(
    gate
      .check(Request::<Issue>::list().order([Issue::PROJECT.then(Project::SECRET).asc()]))
      .err(),
    secret
  );
  struct NoComments;
  impl Policy for NoComments {
    fn allows(&self, e: &'static str, m: &'static str, r: bool, a: Asked, _: bool) -> bool {
      !r && !(e == "Issue" && m == "comments" && matches!(a, Asked::Through(_)))
    }
  }
  assert_eq!(
    gate
      .policy(&NoComments)
      .check(Issue::COMMENTS.any(Filter::always()))
      .err(),
    Some(Rejection::Refused {
      entity: "Issue",
      member: "comments"
    })
  );
  let gate = Gate::untrusted();
  assert_eq!(
    gate
      .check(
        Issue::PROJECT
          .is(Project::ISSUES.any(Issue::PROJECT.is(Project::ISSUES.any(Filter::always()))))
      )
      .err(),
    Some(Rejection::TooDeep { limit: 3 })
  );
  // A bare row cannot answer for others, and says so by name; without a relation it can.
  let q = gate
    .check(Issue::COMMENTS.any(Filter::always()))
    .unwrap()
    .guard(&me)
    .unwrap();
  assert_eq!(
    q.matcher().err(),
    Some(Rejection::NeedsRows {
      entity: "Issue",
      relation: "comments"
    })
  );
  assert!(
    gate
      .check(Comment::STARS.lt(3))
      .unwrap()
      .guard(&me)
      .unwrap()
      .matcher()
      .is_ok()
  );
  // Under a sign, a substitute that can be null would drop rows: refused.
  let q = gate
    .check(Issue::COMMENTS.none(Filter::always()))
    .unwrap()
    .guard(&me)
    .unwrap();
  let t = &q.relations()[0];
  assert_eq!(
    q.replace(t, Issue::PARENT_NO.eq(1)).err(),
    Some(Rejection::NullUnderNot {
      entity: "Issue",
      member: "parent_no"
    })
  );
  assert_eq!(
    q.replace(t, Issue::PROJECT.then(Project::NAME).eq("a".into()))
      .err(),
    Some(Rejection::NullUnderNot {
      entity: "Project",
      member: "name"
    })
  );
  assert_eq!(
    q.nested::<User>(t).err(),
    Some(Rejection::NotThisEntity { entity: "Comment" })
  );
  println!(
    "policy, depth, bare rows, replacement: as stated;  a path is {} bytes, a node {}, a rejection {}",
    size_of::<Steps>(),
    size_of::<Node>(),
    size_of::<Rejection>()
  );
}

/// By names, as a decoder without types walks: what the types refuse, the gate or the reading refuses.
fn names(me: &Viewer) {
  let gate = Gate::untrusted();
  let at = |p: &str| steps(Meta::of::<Issue>(), p).0;
  let far = || F::Cmp("at.country.name".into(), Op::Eq, Val::Text("a".into()));
  let test = |p: &str| {
    Filter::<Issue>(
      vec![Said::Test(at(p), Op::Lt, vec![Own::Int(3)])],
      PhantomData,
    )
  };
  let key = |p: &str| Request {
    filter: Filter::<Issue>::always(),
    order: vec![SortKey {
      at: at(p),
      desc: false,
      first: true,
      of: PhantomData,
    }],
    with: vec![],
  };
  let with = |p: &str| Request {
    with: vec![Wanted {
      at: at(p),
      of: PhantomData,
    }],
    order: vec![],
    ..key("no")
  };
  println!(
    "one value of many:                  order {:?}, {:?}\n  wanted {:?}, a test {:?}\n  an element's member {:?}",
    gate.check(key("comments.stars")).err(),
    gate.check(key("label_ids")).err(),
    gate.check(with("labels.name")).err(),
    gate.check(test("comments.stars")).err(),
    gate.check(test("ties.weight")).err()
  );
  assert_eq!(
    [
      gate.check(key("comments.stars")).err(),
      gate.check(test("comments.stars")).err()
    ],
    [Some(Rejection::NotOne {
      entity: "Issue",
      member: "comments"
    }); 2]
  );
  assert_eq!(
    [
      gate.check(key("label_ids")).err(),
      gate.check(with("label_ids")).err()
    ],
    [Some(Rejection::NotOne {
      entity: "Issue",
      member: "label_ids"
    }); 2]
  );
  assert_eq!(
    [
      gate.check(test("ties.weight")).err(),
      gate.check(key("ties.weight")).err()
    ],
    [Some(Rejection::NotOne {
      entity: "Issue",
      member: "ties"
    }); 2]
  );
  assert!(gate.check(key("project.name")).is_ok() && gate.check(with("parent.parent.no")).is_ok());
  let unit: Checked<Unit> = gate
    .check(Filter::<Unit>(
      tell(Meta::of::<Unit>(), &far()),
      PhantomData,
    ))
    .unwrap();
  assert_eq!(
    unit.matcher_with(&Loaded::default()).err(),
    Some(Rejection::NoGuard { entity: "Country" })
  );
  let ledger = gate
    .check(Filter::<Ledger>(
      tell(Meta::of::<Ledger>(), &far()),
      PhantomData,
    ))
    .unwrap();
  assert_eq!(
    ledger.clone().guard(&Clerk).err(),
    Some(Rejection::OtherContext { entity: "Country" })
  );
  assert_eq!(
    gate
      .check(Filter::<Ledger>::always())
      .unwrap()
      .guard(&Clerk)
      .unwrap()
      .narrow(Filter(tell(Meta::of::<Ledger>(), &far()), PhantomData))
      .err(),
    Some(Rejection::OtherContext { entity: "Country" })
  );
  let _ = me;
  println!(
    "  from an unguarded holder, a guarded target: NoGuard; from a holder of another context: OtherContext, by `guard` and by `narrow`"
  );
  // a query is `Clone + Send + Sync + 'static` with its context inside
  fn keeps<T: Clone + Send + Sync + 'static>(_: &T) {}
  keeps(
    &gate
      .check(Filter::<Issue>::always())
      .unwrap()
      .guard(me)
      .unwrap(),
  );
}

/// Each road by which a query may come to read one more entity, and what stands there now.
fn roads(me: &Viewer) {
  let gate = Gate::untrusted();
  let entries = |q: &Checked<Issue>| {
    q.plan
      .guards
      .iter()
      .map(|g| (g.of.name, matches!(g.by, Kept::Guard(_))))
      .collect::<Vec<_>>()
  };
  let list = || Request::<Issue>::list();
  let own = gate
    .check(Issue::TITLE.starts_with("a"))
    .unwrap()
    .guard(me)
    .unwrap();
  println!("guards of a query on issues alone: {:?}", entries(&own));
  println!(
    "  narrowed by a relation:   {:?}",
    entries(
      &own
        .clone()
        .narrow(Issue::COMMENTS.any(Filter::always()))
        .unwrap()
    )
  );
  println!(
    "  ordered by a project:     {:?}",
    entries(
      &gate
        .check(list().order([Issue::PROJECT.then(Project::NAME).asc()]))
        .unwrap()
        .guard(me)
        .unwrap()
    )
  );
  println!(
    "  a user's name wanted:     {:?}",
    entries(
      &gate
        .check(list().with(Issue::ASSIGNEE.then(User::NAME)))
        .unwrap()
        .guard(me)
        .unwrap()
    )
  );
  let q = gate
    .check(Issue::COMMENTS.any(Filter::always()))
    .unwrap()
    .guard(me)
    .unwrap();
  println!(
    "  a test replaced:          {:?}",
    entries(
      &q.replace(
        &q.relations()[0],
        Issue::ASSIGNEE.is(User::NAME.eq("a".into()))
      )
      .unwrap()
    )
  );
  let odd = |f: &dyn Fn() -> Option<Rejection>| {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
      .map_or("A PANIC".into(), |r| format!("{r:?}"))
  };
  if cfg!(fault_guards_of_the_filter_alone) {
    std::panic::set_hook(Box::new(|_| {}))
  }
  println!(
    "  another query's test:     {}, {}",
    odd(&|| own.nested::<Comment>(&q.relations()[0]).err()),
    odd(&|| own.replace(&q.relations()[0], Filter::always()).err())
  );
  println!(
    "  another query of one text: {:?}",
    q.clone().nested::<Comment>(&q.relations()[0]).err()
  );
  let open = gate
    .check(Issue::COMMENTS.any(Filter::always()))
    .unwrap()
    .without_guard("a nightly count over all tenants");
  println!(
    "  without_guard:            {:?}; narrowed after: {:?}",
    entries(&open),
    entries(&open.clone().narrow(Issue::ASSIGNEE.is_found()).unwrap())
  );
  let mut bare = q.clone();
  bare.plan.guards.remove(1);
  println!(
    "  an entry taken away:      {:?}",
    bare.matcher_with(&Loaded::default()).err()
  );
  println!(
    "a restricted owner, asked for:     {:?}\n  through the relation:            {:?}\n  from the other side:             {:?}\n  as an order:                     {:?}",
    gate.check(Desk::OWNER_ID.eq(UserId(3))).err(),
    gate
      .check(Desk::OWNER.is(User::ID.is_in(vec![UserId(3)])))
      .err(),
    gate.check(User::DESK.is(Desk::ID.is_in(vec![13]))).err(),
    gate
      .check(Request::<Desk>::list().order([Desk::OWNER.then(User::NAME).asc()]))
      .err()
  );
  if cfg!(fault_guards_of_the_filter_alone) {
    return;
  }
  let of = |l: RawLink| l.restricted();
  let deny = Link::<Issue, Label, Many>::references(
    9,
    "x",
    Issue::LABEL_IDS,
    &[pair(Issue::LABEL_IDS.item(), Label::KEY.0)],
  )
  .restricted();
  names(me);
  assert!(of(Desk::PASS.raw));
  assert_eq!(
    [
      of(Desk::OWNER.raw),
      of(User::DESK.raw),
      of(Desk::OWNER.open().raw),
      of(Desk::OWNER.open().back_to_one(9, "x").raw),
      of(User::DESK.open().raw),
      of(Issue::PROJECT.raw),
      of(deny.raw),
      of(deny.back(9, "y").raw),
      of(deny.back(9, "y").open().raw)
    ],
    [true, true, false, false, false, false, true, true, false]
  );
  // two restricted sides, as a hidden column that both tables repeat: nothing that a client may name tells the value
  assert!(!of(
    Link::<Desk, Desk, Many>::join(9, "x", &[pair(Desk::OWNER_ID, Desk::OWNER_ID)]).raw
  ));
  println!(
    "  `open` on the relation is the way out; a way back takes the reference's word; two restricted sides stay open"
  );
}

impl<E> std::fmt::Debug for Matcher<'_, '_, E> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str("Matcher")
  }
}

impl<E, G> std::fmt::Debug for Checked<E, G> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str("Checked")
  }
}

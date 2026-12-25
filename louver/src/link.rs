//! Relations: which rows of one type belong to which of another, as constants that the compiler
//! checks on both sides.
use crate::{
  guard::ReachedFrom,
  meta::{Composite, Entity, KeyPaths, Members, Meta, MetaFn, Whole},
  ops::HasEq,
  path::{Heap, Hop, Of, Path, Steps, Stored, marked},
  sealed::Sealed,
  shape::{Compared, List, Shape},
};
use core::{fmt, marker::PhantomData};
use louver_model::{MAX_PAIRS, MAX_STEPS, PolicyWord};
use std::alloc::Allocator;
use vitrina::View;

#[cfg(test)]
mod tests;

/// At most one row.
#[derive(Clone, Copy, Debug)]
pub enum One {}

/// Any number of rows.
#[derive(Clone, Copy, Debug)]
pub enum Many {}

/// The end of a relation to one row: [`One`].
#[diagnostic::on_unimplemented(
  message = "this relation leads to many rows",
  label = "ask `any`, `all`, `none`, `is_empty` or `count`"
)]
pub trait ToOne: Sealed {}

/// The end of a relation to many rows: [`Many`].
#[diagnostic::on_unimplemented(
  message = "this relation leads to at most one row",
  label = "ask `is` or `is_found`, or go on by `then`"
)]
pub trait ToMany: Sealed {}

impl Sealed for One {}

impl Sealed for Many {}

impl ToOne for One {}

impl ToMany for Many {}

/// How the two members of a pair are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum PairOp {
  /// They are equal.
  Same,
}

/// Two members that are compared, one on each side, without their types.
#[derive(Clone, Copy, Debug, View)]
#[view(get(const))]
pub struct RawPair {
  /// From the row, or the element, that holds the reference.
  mine: Steps,
  /// From the row that it names.
  its: Steps,
  /// How they are compared.
  op: PairOp,
}

/// Two members of one type, one on each side.
pub struct Pair<S, T>(RawPair, PhantomData<fn() -> (S, T)>);

marked!(Pair < S, T > 0);

/// My member and its member: the only place where louver lets two members meet. A null meets
/// nothing, one inside a composite too.
pub const fn pair<S, T, K, N: Stored, M: Stored>(
  mine: Path<S, K, N>,
  its: Path<T, K, M>,
) -> Pair<S, T>
where
  K: Compared<Ops: HasEq>,
{
  let (mine, its) = (mine.at(), its.at());
  Pair(
    RawPair {
      mine,
      its,
      op: PairOp::Same,
    },
    PhantomData,
  )
}

/// A relation without its types, as the metadata have it. A lift gives it another root and a longer
/// way.
#[derive(Clone, Copy, View)]
#[view(get(const))]
pub struct RawLink {
  /// Its name.
  name: &'static str,
  /// Its place among the relations of the type that states it.
  number: u16,
  // the type that states it
  #[view(skip(get))]
  by: MetaFn,
  #[view(skip(get))]
  root: MetaFn,
  #[view(skip(get))]
  to: MetaFn,
  /// The way to the row that holds the reference: through composites, and at most one collection.
  way: Steps,
  #[view(skip(get))]
  pairs: [RawPair; MAX_PAIRS],
  #[view(skip(get))]
  len: u8,
  /// Whether it is read against the reference's direction.
  #[view(get(rename = is_back))]
  back: bool,
  /// Whether it leads to at most one row.
  #[view(get(rename = is_one))]
  one: bool,
  /// Its own word for the policy.
  policy: PolicyWord,
}

impl RawLink {
  const fn new<S: Members, T: Entity, P>(
    number: u16,
    name: &'static str,
    way: Steps,
    said: &[Pair<P, T>],
    one: bool,
  ) -> Self {
    assert!(
      !said.is_empty() && said.len() <= MAX_PAIRS,
      "a relation has one to nine pairs: eight parts of a key, and one for a tag"
    );
    let (mut pairs, mut i) = ([said[0].0; MAX_PAIRS], 0);
    while i < said.len() {
      pairs[i] = said[i].0;
      i += 1
    }
    Self {
      name,
      number,
      by: Meta::of::<S>,
      root: Meta::of::<S>,
      to: Meta::of::<T>,
      way,
      pairs,
      len: said.len() as u8,
      back: false,
      one,
      policy: PolicyWord::Unsaid,
    }
    .short()
  }

  /// The way and a pair's member are one path, so the two have eight steps together.
  const fn short(self) -> Self {
    let mut i = 0;
    while i < self.len as usize {
      assert!(
        self.way.len() + self.pairs[i].mine.len() <= MAX_STEPS,
        "the lift and the reference's member make more than eight steps"
      );
      i += 1
    }
    self
  }

  /// A pair's member on one side, from the type there.
  const fn side(&self, theirs: bool, pair: usize) -> Steps {
    if theirs {
      self.pairs[pair].its
    } else {
      self.way.then(self.pairs[pair].mine)
    }
  }

  /// Whether each pair starts at one of so many members of the type from which it is passed.
  pub(crate) const fn starts_within(&self, members: usize) -> bool {
    let (mut all, mut i) = (true, 0);
    while i < self.len as usize {
      let first = self.side(self.back, i).get(0);
      all = all && matches!(first, Some(Hop::Member(n)) if (n as usize) < members);
      i += 1
    }
    all
  }

  /// Whether the pairs name every part of this set. A pair of two composites names every part
  /// inside them.
  const fn covers(&self, theirs: bool, set: &[Steps]) -> bool {
    let mut p = 0;
    while p < set.len() {
      let (mut i, mut found) = (0, false);
      while i < self.len as usize {
        found = found || set[p].starts_with(&self.side(theirs, i));
        i += 1
      }
      if !found {
        return false;
      }
      p += 1
    }
    !set.is_empty()
  }

  /// Whether at most one row of `E` can have the members on that side.
  const fn is_one_of<E: Entity>(&self, theirs: bool) -> bool {
    let (mut one, mut i) = (self.covers(theirs, <E::KeyPaths as KeyPaths<E>>::STEPS), 0);
    while i < E::UNIQUE.len() {
      one = one || self.covers(theirs, E::UNIQUE[i]);
      i += 1
    }
    one
  }

  /// The type from which the [`way`](Self::way) to the reference leads.
  pub fn root(&self) -> &'static Meta {
    (self.root)()
  }

  /// The type whose rows the reference names.
  pub fn to(&self) -> &'static Meta {
    (self.to)()
  }

  /// The members that are compared.
  pub fn pairs(&self) -> &[RawPair] {
    &self.pairs[..usize::from(self.len)]
  }

  /// The type to which it leads.
  pub fn far(&self) -> &'static Meta {
    if self.back { self.root() } else { self.to() }
  }

  /// Whether the policy is told that it is restricted.
  ///
  /// Its own word decides. Without one it is restricted where the type that states it is closed, and
  /// where a pair ties a restricted member to an open one: a question beyond the relation would tell
  /// the restricted one's value. Two restricted sides tell nothing that a client may name. A member
  /// that follows from a composite of more than 64 types may be either, and so restricts as well.
  pub fn is_restricted(&self) -> bool {
    let (root, to) = (self.root(), self.to());
    match self.policy {
      PolicyWord::Unsaid => {
        let differ = |p: &RawPair| {
          let sides = root.hides(self.way.then(p.mine)).zip(to.hides(p.its));
          sides.is_none_or(|(mine, its)| mine != its)
        };
        (self.by)().restricts(PolicyWord::Unsaid) || self.pairs().iter().any(differ)
      }
      word => root.restricts(word),
    }
  }
}

impl fmt::Debug for RawLink {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("RawLink")
      .field("name", &self.name)
      .field("number", &self.number)
      .finish_non_exhaustive()
  }
}

impl Meta {
  /// Whether that member is restricted: by its own word, by one on the way to it, or by one of a
  /// member that it follows from. `None` where one of those cannot be looked through.
  fn hides(&'static self, at: Steps) -> Option<bool> {
    let mut here = Some(self);
    for hop in at.iter() {
      let (Some(of), Hop::Member(n)) = (here, hop) else {
        continue;
      };
      let Some(m) = of.members().get(usize::from(n)) else {
        continue;
      };
      here = m.inside();
      if of.restricts(m.policy()) {
        return Some(true);
      }
      for from in m.derived() {
        if of.tells(*from)? {
          return Some(true);
        }
      }
    }
    Some(false)
  }

  /// Whether whoever knows that member knows something restricted: a composite has each of its own
  /// members in it. `None` where they are too many.
  fn tells(&'static self, n: u16) -> Option<bool> {
    let Some(m) = self.members().get(usize::from(n)) else {
      return Some(false);
    };
    if self.restricts(m.policy()) {
      return Some(true);
    }
    let any = |of: &'static Self| of.members().iter().any(|m| of.restricts(m.policy()));
    m.inside().map_or(Some(false), |of| of.any_within(any))
  }
}

/// A relation from `S` to rows of `T`. `M` says to how many: to [`One`] or to [`Many`]. `A` is the
/// memory of the filters that its operators make, as a path's is.
///
/// Whatever makes one panics, and so a constant does not compile, where its pairs do not name what
/// they have to, or where a way gets more than eight steps.
#[derive(View)]
#[view(view = none)]
pub struct Link<S, T, M, A = Heap> {
  /// The steps to its rows.
  #[view(get(by = copy, const, vis = pub(crate)))]
  at: Steps,
  /// The relation as [`Parts`](crate::Parts) take it.
  #[view(get(by = copy, const))]
  raw: RawLink,
  #[view(skip(get))]
  alloc: A,
  #[view(skip(get))]
  of: Of<(S, T, M)>,
}

marked!(Link < S, T, M; A > at);

impl<S, T, M, A> Link<S, T, M, A> {
  /// The same relation, whose operators make their filters in that memory, as [`Path::within`].
  pub fn within<B: Allocator + Clone>(self, alloc: B) -> Link<S, T, M, B> {
    Link {
      at: self.at,
      raw: self.raw,
      alloc,
      of: PhantomData,
    }
  }

  pub(crate) fn into_alloc(self) -> A {
    self.alloc
  }
}

impl<S, T, M> Link<S, T, M> {
  const fn over(raw: RawLink) -> Self {
    Self {
      at: Steps::one(Hop::Relation(raw.number)),
      raw,
      alloc: Heap,
      of: PhantomData,
    }
  }

  /// Its members may be asked, whatever its pairs tie.
  #[must_use]
  pub const fn open(mut self) -> Self {
    self.raw.policy = PolicyWord::Open;
    self
  }

  /// The policy is told that it is restricted.
  #[must_use]
  pub const fn restricted(mut self) -> Self {
    self.raw.policy = PolicyWord::Restricted;
    self
  }
}

const WHOLE_KEY: &str =
  "a reference names every part of its target's key, and one that is a composite as a whole";

impl<S: Members, T: Entity> Link<S, T, One> {
  /// This row holds the target's whole key. `number` is the relation's place among its type's.
  pub const fn reference(number: u16, name: &'static str, pairs: &[Pair<S, T>]) -> Self
  where
    T::Guarding: ReachedFrom<S::Guarding>,
  {
    let raw = RawLink::new::<S, T, S>(number, name, Steps::NONE, pairs, true);
    assert!(
      raw.covers(true, <T::KeyPaths as KeyPaths<T>>::STEPS),
      "{}",
      WHOLE_KEY
    );
    Self::over(raw)
  }

  /// The row whose members are equal, without a reference: the pairs cover the target's key, or a
  /// `unique` of it. A null meets nothing, so that `unique` may hold nulls.
  pub const fn join_one(number: u16, name: &'static str, pairs: &[Pair<S, T>]) -> Self
  where
    T::Guarding: ReachedFrom<S::Guarding>,
  {
    let raw = RawLink::new::<S, T, S>(number, name, Steps::NONE, pairs, true);
    assert!(
      raw.is_one_of::<T>(true),
      "to one: the pairs cover the target's key or a `unique`, or several rows may be meant"
    );
    Self::over(raw)
  }
}

impl<S: Members, T: Entity> Link<S, T, Many> {
  /// A stored list of references: each element is the target's whole key, or a composite that holds
  /// it. The pairs start at the element, `Issue::LABEL_IDS.item()`.
  pub const fn references<L: Shape, O, N: Stored>(
    number: u16,
    name: &'static str,
    list: Path<S, List<L, O>, N>,
    pairs: &[Pair<L::About, T>],
  ) -> Self
  where
    T::Guarding: ReachedFrom<S::Guarding>,
  {
    let raw = RawLink::new::<S, T, L::About>(number, name, list.at(), pairs, false);
    assert!(
      raw.covers(true, <T::KeyPaths as KeyPaths<T>>::STEPS),
      "{}",
      WHOLE_KEY
    );
    Self::over(raw)
  }

  /// The rows whose members are equal, without a reference.
  pub const fn join(number: u16, name: &'static str, pairs: &[Pair<S, T>]) -> Self
  where
    T::Guarding: ReachedFrom<S::Guarding>,
  {
    Self::over(RawLink::new::<S, T, S>(
      number,
      name,
      Steps::NONE,
      pairs,
      false,
    ))
  }
}

impl<S: Entity, T: Entity, M> Link<S, T, M> {
  const fn turned(self, number: u16, name: &'static str, one: bool) -> RawLink {
    assert!(!self.raw.back, "a way back is made from the reference");
    RawLink {
      name,
      number,
      by: self.raw.to,
      back: true,
      one,
      ..self.raw
    }
  }

  /// The reference read backward. It takes the reference's own `open` or `restricted`, unless it
  /// says otherwise.
  pub const fn back(self, number: u16, name: &'static str) -> Link<T, S, Many>
  where
    S::Guarding: ReachedFrom<T::Guarding>,
  {
    Link::over(self.turned(number, name, false))
  }

  /// The same, where at most one row can point here: the reference is a `unique`, or its own row's
  /// whole key.
  pub const fn back_to_one(self, number: u16, name: &'static str) -> Link<T, S, One>
  where
    S::Guarding: ReachedFrom<T::Guarding>,
  {
    assert!(
      self.raw.is_one_of::<S>(false),
      "back to one: mark the reference `unique`, or several rows may point here"
    );
    Link::over(self.turned(number, name, true))
  }
}

/// A composite's relation, seen from the row that has the composite `before` it.
const fn lift<R: Members, C, T, M, N>(
  before: Steps,
  link: Link<C, T, M>,
  one: bool,
) -> Link<R, T, N> {
  let raw = RawLink {
    root: Meta::of::<R>,
    way: before.then(link.raw.way),
    one,
    ..link.raw
  };
  Link {
    at: before.then(link.at),
    raw: raw.short(),
    alloc: Heap,
    of: PhantomData,
  }
}

impl<R: Members, C: Composite, N> Path<R, Whole<C>, N> {
  /// The composite's relation, seen from here.
  pub const fn to<T, M>(self, link: Link<C, T, M>) -> Link<R, T, M>
  where
    N: Stored,
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    lift(self.at(), link, link.raw.one)
  }
}

impl<R: Members, C: Composite, O, N> Path<R, List<Whole<C>, O>, N> {
  /// The references that the elements hold, seen from here: a row for each element that has one.
  pub const fn each<T>(self, link: Link<C, T, One>) -> Link<R, T, Many>
  where
    N: Stored,
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    lift(self.at(), link, false)
  }
}

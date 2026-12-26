//! What a type says of itself: its members and relations, its key, and whose guard its rows need.
use crate::{
  Cell, EnumMeta, Filter, Holds, KindName, Length, OpSet, Row, Unstorable, ValueRef,
  borrowed::Borrowed,
  enums::NO_NAME,
  filter::RawFilter,
  guard::{Anywhere, Inside, NeedsGuard, OfRows, OfWhole, ReachedFrom, Ready},
  link::RawLink,
  memory::Memory,
  ops::{HasEq, HasOrd, OpsOnWhole},
  path::{Hop, Never, NullState, Path, Steps, Stored},
  sealed::Sealed,
  shape::{Compared, Facts, ListKind, Shape},
};
use core::{
  any::{Any, TypeId},
  fmt,
  marker::PhantomData,
};
use louver_model::{MAX_KEY_PARTS, NullPlace, PolicyWord, is_name};
use std::alloc::Global;
use vitrina::View;

#[cfg(test)]
mod tests;

/// Gives a type's metadata. It is a function, so that two types can name each other.
pub type MetaFn = fn() -> &'static Meta;

/// A member, as its type's metadata have it. [`Path::named`] makes it from the member's own path.
#[derive(Clone, Copy, Debug, View)]
#[view(get(const))]
pub struct MemberMeta {
  /// Its name.
  name: &'static str,
  /// Its earlier names.
  #[view(with(type = &'static [&'static str], fn = earlier, const))]
  was: &'static [&'static str],
  #[view(skip(get))]
  number: u16,
  /// Whether it can be null.
  #[view(get(rename = is_nullable))]
  nullable: bool,
  #[view(
    get(
      rename = list,
      type = ListKind,
      fn = Facts::list,
      const,
      doc = "Whether it is a collection. Then its kind and all that follows are an element's.",
    ),
    get(
      name = kind,
      type = Option<KindName>,
      fn = Facts::kind,
      const,
      doc = "Its kind. `None`: it is a composite.",
    ),
    get(
      name = ops,
      type = OpSet,
      fn = Facts::ops,
      const,
      doc = "What can be asked of it; of a composite, as a whole.",
    ),
    get(
      name = holds,
      type = Holds,
      fn = Facts::holds,
      const,
      doc = "What its numbers can be.",
    ),
    get(
      name = length,
      type = Length,
      fn = Facts::length,
      const,
      doc = "How long its text or its bytes can be.",
    ),
    get(
      name = values,
      type = Option<&'static EnumMeta>,
      fn = Facts::values,
      const,
      doc = "The names and numbers of an enum.",
    ),
  )]
  facts: Facts,
  /// Its word for the policy.
  #[view(with(const))]
  policy: PolicyWord,
  /// Where its nulls sort in an order that names no place, if it says so.
  nulls: Option<NullPlace>,
  /// Whether a client may say where its nulls sort.
  #[view(get(rename = has_client_nulls))]
  client_nulls: bool,
  /// The members from which its value follows, by their numbers. None: it is no derived one. A
  /// derived one has a column of its own, and is no part of its composite's equality.
  #[view(with(const))]
  derived: &'static [u16],
}

impl<R, S, N> Path<R, S, N> {
  /// The member's metadata under this name.
  pub const fn named(self, name: &'static str) -> MemberMeta
  where
    S: Shape,
    N: Stored,
  {
    let (1, Some(Hop::Member(number))) = (self.at().len(), self.at().get(0)) else {
      panic!("only a member of the type itself has metadata here")
    };
    MemberMeta {
      name,
      was: &[],
      number,
      nullable: <N as NullState>::NULLABLE,
      facts: S::FACTS,
      policy: PolicyWord::Unsaid,
      nulls: None,
      client_nulls: false,
      derived: &[],
    }
  }
}

impl MemberMeta {
  /// With the longest value in bytes, at most what the type holds; of a collection, an element's.
  #[must_use]
  pub const fn with_max(mut self, max: u32) -> Self {
    assert!(
      matches!(self.kind(), Some(KindName::Text | KindName::Bytes)),
      "`max` is for text and bytes"
    );
    self.facts = self.facts.with_length(self.length().with_max(max));
    self
  }

  /// With a place for its nulls in an order that names none.
  #[must_use]
  pub const fn with_nulls(mut self, nulls: NullPlace) -> Self {
    assert!(self.nullable, "a member that is never null sorts no nulls");
    self.nulls = Some(nulls);
    self
  }

  /// A client may say where its nulls sort.
  #[must_use]
  pub const fn with_client_nulls(mut self) -> Self {
    assert!(self.nullable, "a member that is never null sorts no nulls");
    self.client_nulls = true;
    self
  }

  /// The composite's own metadata.
  pub fn inside(&self) -> Option<&'static Meta> {
    self.facts.inside().map(|of| of())
  }

  /// The enum's name, if this value of it has no form in its column.
  pub(crate) fn lacks_form(&self, v: ValueRef<'_>) -> Option<&'static str> {
    let of = self.values()?;
    if of.is_by_number() || of.holds_names() {
      return None;
    }
    matches!(v, ValueRef::Text(NO_NAME)).then_some(of.name())
  }
}

const fn earlier(was: &'static [&'static str]) -> &'static [&'static str] {
  let mut i = 0;
  while i < was.len() {
    assert!(is_name(was[i]), "this is no earlier name");
    i += 1
  }
  was
}

/// A key, or a `unique`: every part starts at a member that is here and is no collection.
const fn names(members: &[MemberMeta], set: &[Steps]) {
  assert!(!set.is_empty(), "a `unique` names no member");
  let mut i = 0;
  while i < set.len() {
    let Some(Hop::Member(n)) = set[i].get(0) else {
      panic!("a `unique` names what is no member")
    };
    assert!(
      (n as usize) < members.len(),
      "a key or a `unique` names a member that is not here"
    );
    assert!(
      matches!(members[n as usize].list(), ListKind::No),
      "a key or a `unique` names a collection"
    );
    i += 1
  }
}

const fn same(a: &str, b: &str) -> bool {
  let (a, b, mut i) = (a.as_bytes(), b.as_bytes(), 0);
  if a.len() != b.len() {
    return false;
  }
  while i < a.len() {
    if a[i] != b[i] {
      return false;
    }
    i += 1
  }
  true
}

/// A number that two names seldom share: FNV-1a.
const fn mark(name: &str) -> usize {
  let (name, mut hash, mut i) = (name.as_bytes(), 0xcbf2_9ce4_8422_2325_u64, 0);
  while i < name.len() {
    hash = (hash ^ name[i] as u64).wrapping_mul(0x100_0000_01b3);
    i += 1
  }
  hash as usize
}

/// What a derive or a hand writes of a type: names and shapes. It has no place for a guard.
#[derive(Clone, Copy, Debug, View)]
#[view(get(const, vis = pub(crate)))]
pub struct Parts {
  /// The type's name.
  name: &'static str,
  /// Its earlier names.
  #[view(with(type = &'static [&'static str], fn = earlier, const))]
  was: &'static [&'static str],
  /// Its revision, raised when only the meaning of a member changes. Page tokens of an order that
  /// passes the entity end with it.
  #[view(with(const))]
  revision: u32,
  /// Whether every member and relation is restricted that does not say `open`.
  #[view(get(rename = is_closed))]
  closed: bool,
  /// Its members, each at the place that is its number.
  members: &'static [MemberMeta],
  /// Its relations, each at the place that is its number.
  relations: &'static [RawLink],
}

impl Parts {
  /// The members and the relations, each at the place that its number says.
  ///
  /// It panics, and so a constant does not compile, where a number is not the place, where a name
  /// is none or stands twice among both, where a relation compares a member that is not there, and
  /// where a derived member's source is not there or is derived itself: whoever asks a policy for a
  /// derived member asks for its sources, one step.
  pub const fn new(
    name: &'static str,
    members: &'static [MemberMeta],
    relations: &'static [RawLink],
  ) -> Self {
    assert!(is_name(name), "this is no name for a type");
    let (all, mut i) = (members.len() + relations.len(), 0);
    let mut seen = [0u64; 512];
    while i < all {
      let (name, number, place) = Self::nth(members, relations, i);
      assert!(is_name(name), "this is no name for a member or a relation");
      assert!(
        number as usize == place,
        "the number of a member or a relation is its place here"
      );
      // a mark that nobody had belongs to a new name: only the others are compared with each before
      // them, or a type of 300 members would take the compiler longer than it lets a constant take
      let mark = mark(name) % (64 * seen.len());
      if (seen[mark / 64] >> (mark % 64)) & 1 == 1 {
        let mut k = 0;
        while k < i {
          assert!(
            !same(Self::nth(members, relations, k).0, name),
            "two members or relations have one name"
          );
          k += 1
        }
      }
      seen[mark / 64] |= 1 << (mark % 64);
      i += 1
    }
    i = 0;
    while i < members.len() {
      let (from, mut k) = (members[i].derived, 0);
      while k < from.len() {
        assert!(
          (from[k] as usize) < members.len(),
          "a derived member names a member that is not here"
        );
        assert!(
          members[from[k] as usize].derived.is_empty() && from[k] as usize != i,
          "a derived member follows from members that are not derived"
        );
        k += 1
      }
      i += 1
    }
    i = 0;
    while i < relations.len() {
      assert!(
        relations[i].starts_within(members.len()),
        "a relation compares a member that is not here"
      );
      i += 1
    }
    Self {
      name,
      was: &[],
      revision: 0,
      closed: false,
      members,
      relations,
    }
  }

  const fn nth(
    members: &[MemberMeta],
    relations: &[RawLink],
    i: usize,
  ) -> (&'static str, u16, usize) {
    if i < members.len() {
      (members[i].name, members[i].number, i)
    } else {
      let i = i - members.len();
      (relations[i].name(), relations[i].number(), i)
    }
  }

  /// Every member and relation is restricted that does not say `open`.
  #[must_use]
  pub const fn closed(mut self) -> Self {
    self.closed = true;
    self
  }
}

/// A type's metadata: [`Meta::of`] makes them, and nothing else can. Two are one type's if
/// [`id`](Self::id) says so, and are equal then; an address says nothing.
#[derive(View)]
pub struct Meta {
  #[view(
    get(
      rename = name,
      type = &'static str,
      fn = Parts::name,
      const,
      doc = "The type's name.",
    ),
    get(
      name = was,
      type = &'static [&'static str],
      fn = Parts::was,
      const,
      doc = "Its earlier names.",
    ),
    get(
      name = revision,
      type = u32,
      fn = Parts::revision,
      const,
      doc = "Its revision.",
    ),
    get(
      name = members,
      type = &'static [MemberMeta],
      fn = Parts::members,
      const,
      doc = "Its members, each at the place that is its number.",
    ),
    get(
      name = relations,
      type = &'static [RawLink],
      fn = Parts::relations,
      const,
      doc = "Its relations, each at the place that is its number.",
    ),
  )]
  parts: Parts,
  /// The one thing that tells two types apart.
  #[view(get(by = copy, const))]
  id: TypeId,
  #[view(skip(get))]
  standing: Standing,
}

/// A type's metadata as a constant, checked.
struct Made<T>(PhantomData<T>);

impl<T: Members> Made<T> {
  const META: &'static Meta = &Meta {
    parts: T::PARTS,
    id: TypeId::of::<T>(),
    standing: <T::Guarding as Stands<T>>::STANDING,
  }
  .checked();
}

impl Meta {
  /// The metadata of that type. Whoever writes a type by hand calls it in a constant,
  /// `const _: &Meta = Meta::of::<Issue>();`, and so has it checked where it stands.
  pub const fn of<T: Members>() -> &'static Self {
    Made::<T>::META
  }

  /// What neither a type nor `Parts::new` could see: that every member of the key and of a `unique`
  /// is there, and that a composite is no more than its members are.
  const fn checked(self) -> Self {
    let members = self.parts.members;
    let mut i = 0;
    match self.standing {
      Standing::Rows(RowsStanding { key, unique, .. }) => {
        names(members, key);
        while i < unique.len() {
          names(members, unique[i]);
          i += 1
        }
      }
      Standing::Whole(ops) => {
        assert!(
          self.parts.revision == 0,
          "a composite has no revision: raise the one of its holder"
        );
        assert!(
          !members.is_empty() || !(ops.eq() || ops.ord()),
          "a composite is compared as a whole, and has no member"
        );
        while i < members.len() {
          let m = &members[i];
          if m.derived.is_empty() {
            assert!(
              !ops.eq() || (m.ops().eq() && matches!(m.list(), ListKind::No)),
              "a composite is compared as a whole, and one of its members cannot be"
            );
            assert!(
              !ops.ord() || (m.facts.is_keyed() && !m.nullable),
              "a composite can be a key, and one of its members cannot be"
            );
          }
          i += 1
        }
      }
    }
    self
  }

  /// The parts of its key, in order. A composite has none.
  pub const fn key(&self) -> &'static [Steps] {
    match self.standing {
      Standing::Rows(RowsStanding { key, .. }) => key,
      Standing::Whole(_) => &[],
    }
  }

  /// The sets of members that name at most one row, beside the key.
  pub const fn unique(&self) -> &'static [&'static [Steps]] {
    match self.standing {
      Standing::Rows(RowsStanding { unique, .. }) => unique,
      Standing::Whole(_) => &[],
    }
  }

  /// Whether its rows need a guard.
  pub const fn is_guarded(&self) -> bool {
    self.guard_fn().is_some()
  }

  pub(crate) const fn guard_fn(&self) -> Option<GuardFn> {
    match self.standing {
      Standing::Rows(RowsStanding { guard, .. }) => guard,
      Standing::Whole(_) => None,
    }
  }

  /// Whether `f` holds for this type or for one of the composites in it, each asked once: one that
  /// holds itself has no end. `None` where they are more than 64 types, which are not all asked.
  pub(crate) fn any_within(&'static self, f: impl Fn(&'static Self) -> bool) -> Option<bool> {
    let (mut all, mut len, mut next) = ([self; 64], 1, 0);
    while next < len {
      if f(all[next]) {
        return Some(true);
      }
      for inside in all[next].members().iter().filter_map(MemberMeta::inside) {
        if !all[..len].contains(&inside) {
          *all.get_mut(len)? = inside;
          len += 1
        }
      }
      next += 1
    }
    Some(false)
  }

  /// The same at another address: a debug build may hold a constant in several places.
  #[cfg(test)]
  pub(crate) const fn again(&self) -> Self {
    Self { ..*self }
  }

  /// Whether a member with that word is restricted here.
  pub(crate) const fn restricts(&self, word: PolicyWord) -> bool {
    match word {
      PolicyWord::Open => false,
      PolicyWord::Unsaid => self.parts.is_closed(),
      _ => true,
    }
  }
}

impl PartialEq for Meta {
  fn eq(&self, other: &Self) -> bool {
    self.id() == other.id()
  }
}

impl Eq for Meta {}

impl fmt::Debug for Meta {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_tuple("Meta").field(&self.name()).finish()
  }
}

/// Makes an entity's guard. `None`: the value is of another type than its context.
pub(crate) type GuardFn = for<'m> fn(&dyn Any, Memory<'m>) -> Option<MadeGuard<'m>>;

/// A guard as its entity makes it.
pub enum MadeGuard<'m> {
  /// On the heap, by [`Guarded`].
  Heap(RawFilter),
  /// In the memory that was lent, by [`GuardIn`].
  Memory(RawFilter<Memory<'m>>),
}

/// What a type is, out of its guard word.
#[vitrina::variants(suffix = Standing, view(view = none, skip(get)))]
#[derive(Clone, Copy)]
pub enum Standing {
  /// An entity.
  Rows {
    /// The parts of its key.
    key: &'static [Steps],
    /// The other sets of members that name at most one row.
    unique: &'static [&'static [Steps]],
    /// Makes its guard, if it has one.
    guard: Option<GuardFn>,
  },
  /// A composite, and what can be asked of it as a whole.
  Whole(OpSet),
}

/// A guard word on the type that it fits. louver implements it.
#[diagnostic::on_unimplemented(
  message = "`{T}` cannot have this guard word",
  note = "`NeedsGuard<By>` is for an entity that has `impl Guarded` with that `By`, and `Ready` for one that has none",
  note = "`Anywhere` and `Inside<By>` are for a composite"
)]
pub trait Stands<T>: Sealed {
  #[doc(hidden)]
  const STANDING: Standing;
}

impl<T: Entity<Guarding = Ready>> Stands<T> for Ready {
  const STANDING: Standing = rows::<T>(None);
}

impl<T: Guarded<By = By>, By: Clone + Send + Sync + 'static> Stands<T> for NeedsGuard<By> {
  const STANDING: Standing = rows::<T>(Some(|by, memory| {
    by.downcast_ref().map(|by| T::made(by, memory))
  }));
}

impl<T: Composite> Stands<T> for Anywhere {
  const STANDING: Standing = Standing::Whole(<T::Ops as OpsOnWhole>::SET);
}

impl<T: Composite, By> Stands<T> for Inside<By> {
  const STANDING: Standing = Standing::Whole(<T::Ops as OpsOnWhole>::SET);
}

const fn rows<T: Entity>(guard: Option<GuardFn>) -> Standing {
  Standing::Rows(RowsStanding {
    key: <T::KeyPaths as KeyPaths<T>>::STEPS,
    unique: T::UNIQUE,
    guard,
  })
}

/// A type with members: an entity or a composite.
pub trait Members: Row<Of = Self> + Sized + 'static {
  /// Its one guard word: [`Ready`] or [`NeedsGuard`] of an entity, [`Anywhere`] or [`Inside`] of a
  /// composite.
  type Guarding: Stands<Self>;

  /// Its name, its members and its relations.
  const PARTS: Parts;
}

/// A type whose values are rows, each named by its key.
pub trait Entity: Members<Guarding: OfRows> {
  /// The key's value: its one part's own, or a tuple of them.
  type Key;

  /// The type of [`KEY`](Self::KEY): a tuple of one to eight paths.
  type KeyPaths: KeyPaths<Self, Value = Self::Key>;

  /// The parts of the key, in order. Each is never null and has an order.
  const KEY: Self::KeyPaths;

  /// The other sets of members that name at most one row, by [`Path::steps`]. A null in one names
  /// none.
  const UNIQUE: &'static [&'static [Steps]] = &[];
}

/// An entity whose rows are seen through a guard. [`GuardIn`] is for one that asks nothing of the
/// heap.
#[diagnostic::on_unimplemented(
  message = "`{Self}` says `guarded`, and has no guard",
  note = "write `impl Guarded for {Self}`, or say `#[louver(unguarded)]`"
)]
pub trait Guarded: Entity<Guarding = NeedsGuard<Self::By>> {
  /// What the guard is made from: who asks, for which tenant.
  type By: Clone + Send + Sync + 'static;

  /// The condition that every row meets which is ever seen.
  fn guard(by: &Self::By) -> Filter<Self>;

  #[doc(hidden)]
  fn made<'m>(by: &Self::By, _: Memory<'m>) -> MadeGuard<'m> {
    MadeGuard::Heap(Self::guard(by).into_raw())
  }
}

/// The same for a guard that asks nothing of the heap: it is made in memory that is lent to it, and
/// that it hands to its operators. An entity writes one of the two, and [`Guarded`] follows from
/// this one.
#[diagnostic::on_unimplemented(
  message = "`{Self}` says `guarded`, and has no guard",
  note = "write `impl Guarded for {Self}`, or say `#[louver(unguarded)]`"
)]
pub trait GuardIn: Entity<Guarding = NeedsGuard<Self::By>> {
  /// What the guard is made from: who asks, for which tenant.
  type By: Clone + Send + Sync + 'static;

  /// The condition that every row meets which is ever seen:
  /// `Issue::TEAM.within(memory).eq(by.team)`.
  fn guard_in<'m>(by: &Self::By, memory: Memory<'m>) -> Filter<Self, Memory<'m>>;
}

impl<T: GuardIn> Guarded for T {
  type By = <T as GuardIn>::By;

  fn guard(by: &Self::By) -> Filter<Self> {
    T::guard_in(by, &Global).copy_in(Global)
  }

  fn made<'m>(by: &Self::By, memory: Memory<'m>) -> MadeGuard<'m> {
    MadeGuard::Memory(T::guard_in(by, memory).into_raw())
  }
}

/// A type whose values are parts of rows, with members of their own.
pub trait Composite: Members<Guarding: OfWhole> {
  /// [`ops::Opaque`](crate::ops::Opaque): it is asked through its members alone.
  /// [`ops::Equal`](crate::ops::Equal): it is compared as a whole too.
  /// [`ops::Ordered`](crate::ops::Ordered): no member is ever null and each has an order, so it can
  /// be a key.
  type Ops: OpsOnWhole;
}

/// The parts of a key: a tuple of one to eight [`Path`]s, each never null. louver implements it.
#[diagnostic::on_unimplemented(
  message = "`{Self}` is no key of `{E}`",
  note = "a key is a tuple of one to eight paths of its entity, `(Path<Issue, i64>,)`, each never null and with an order"
)]
pub trait KeyPaths<E>: Copy + Sealed {
  /// The key's value.
  type Value;

  #[doc(hidden)]
  const STEPS: &'static [Steps];

  #[doc(hidden)]
  fn each<'a>(v: &'a Self::Value, f: &mut dyn FnMut(Cell<'a>));
}

macro_rules! keys {
  ($($K:ident $n:tt)+; $value:ty, $v:ident => $($part:expr),+) => {
    impl<E, $($K),+> Sealed for ($(Path<E, $K>,)+) {}
    impl<E: Entity<KeyPaths = Self>, $($K: Compared<Ops: HasEq + HasOrd>),+> KeyPaths<E>
      for ($(Path<E, $K>,)+)
    {
      type Value = $value;
      const STEPS: &'static [Steps] = &[$(E::KEY.$n.at()),+];
      fn each<'a>($v: &'a Self::Value, f: &mut dyn FnMut(Cell<'a>)) {
        $(f($K::as_cell($part));)+
      }
    }
  };
}

macro_rules! tuples {
  ($($($K:ident $n:tt)+;)+) => { $(
    keys!($($K $n)+; ($($K::Operand),+), v => $(&v.$n),+);
  )+ };
}

keys!(A 0; A::Operand, v => v);

tuples! {
  A 0 B 1;
  A 0 B 1 C 2;
  A 0 B 1 C 2 D 3;
  A 0 B 1 C 2 D 3 F 4;
  A 0 B 1 C 2 D 3 F 4 G 5;
  A 0 B 1 C 2 D 3 F 4 G 5 H 6;
  A 0 B 1 C 2 D 3 F 4 G 5 H 6 I 7;
}

const _: () = assert!(MAX_KEY_PARTS == 8, "the longest tuple above");

/// The shape of a composite, with its members beneath it.
pub struct Whole<C>(PhantomData<fn() -> C>);

impl<C: Composite> Shape for Whole<C> {
  type Core = Self;
  type About = C;
  type Null = Never;
  type Guarding = C::Guarding;
  type Borrowed<'t, V: ?Sized + 't> = Borrowed<'t, Self, V>;
  const FACTS: Facts = Facts::whole(<C::Ops as OpsOnWhole>::SET, Meta::of::<C>);
}

impl<C: Composite> Compared for Whole<C> {
  type Operand = C;
  type Ops = C::Ops;

  fn as_cell(v: &C) -> Cell<'_> {
    Cell::Row(v)
  }

  /// Its members are asked one by one, where the operand is taken apart.
  fn without_form(_: &C) -> Option<Unstorable> {
    None
  }
}

impl<R: Members, C: Composite, N: NullState> Path<R, Whole<C>, N> {
  /// On to a member of the composite. It can be null where either of the two can.
  ///
  /// It panics, and so a constant does not compile, where a path gets more than eight steps.
  pub const fn then<S, M: NullState>(self, to: Path<C, S, M>) -> Path<R, S, N::Or<M>>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    Path::over(self.at().then(to.at()))
  }
}

/// Goes through what a whole composite is compared by, in the order of its members, a derived one
/// left out. `f` answers whether a composite stands at a member that is one: its members are next.
///
/// Whoever writes a whole composite's values and whoever reads them again both go this way.
/// `false`: a path would have more than eight steps.
pub(crate) fn leaves(
  of: &'static Meta,
  at: Steps,
  f: &mut dyn FnMut(Steps, &'static MemberMeta) -> bool,
) -> bool {
  (0..).zip(of.members()).all(|(n, m)| {
    if !m.derived.is_empty() {
      return true;
    }
    let Some(at) = at.and(Hop::Member(n)) else {
      return false;
    };
    let stands = f(at, m);
    match m.inside() {
      Some(inside) if stands => leaves(inside, at, f),
      _ => true,
    }
  })
}

//! A model of what a member's shape and operators allow, told when a program is compiled: without a heap, and without std.
//!
//! case_double_option: E0277
//! case_guard_from_request: E0308
//! case_key_on_nullable: E0308
//! case_list_of_lists: E0080, "louver has no operators on a list of lists"
//! case_no_guard_eval: E0599
//! case_no_guard_lower: E0308
//! case_null_on_never: E0599
//! case_ops_not_on_kind: E0277, "these operators do not exist on the kind"
//! case_order_on_equal: E0277, "this type's operators do not include an order"
//! case_other_entity: E0308
//! case_outer_in_element: E0308
//! case_request_lower: E0308
//! case_scalar_and_composite: E0119
//! case_sort_on_equal: E0277, "this type's operators do not include an order"
//! case_text_on_int: E0277, "this type's operators do not include text search"
#![allow(clippy::all, unexpected_cfgs)]
#![no_std]
#![forbid(unsafe_code)]
#![allow(dead_code)]

use core::marker::PhantomData;

// ---------------------------------------------------------------- kinds

/// Nanoseconds since the Unix epoch.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Nanos(i128);

#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum ValueRef<'a> {
  Bool(bool),
  Int(i128),
  Text(&'a str),
  Time(Nanos),
}

impl From<bool> for ValueRef<'_> {
  fn from(v: bool) -> Self {
    ValueRef::Bool(v)
  }
}

impl From<i128> for ValueRef<'_> {
  fn from(v: i128) -> Self {
    ValueRef::Int(v)
  }
}

impl<'a> From<&'a str> for ValueRef<'a> {
  fn from(v: &'a str) -> Self {
    ValueRef::Text(v)
  }
}

impl From<Nanos> for ValueRef<'_> {
  fn from(v: Nanos) -> Self {
    ValueRef::Time(v)
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum KindName {
  Bool,
  Int,
  Text,
  Time,
}

mod sealed {
  pub trait Sealed {}
}

pub trait Kind: sealed::Sealed {
  type Ref<'a>: Copy + Into<ValueRef<'a>>;
  const NAME: KindName;
}

pub mod kind {
  pub struct Bool;

  pub struct Int;

  pub struct Text;

  pub struct Time;
}

impl sealed::Sealed for kind::Bool {}

impl sealed::Sealed for kind::Int {}

impl sealed::Sealed for kind::Text {}

impl sealed::Sealed for kind::Time {}

impl Kind for kind::Bool {
  type Ref<'a> = bool;
  const NAME: KindName = KindName::Bool;
}

impl Kind for kind::Int {
  type Ref<'a> = i128;
  const NAME: KindName = KindName::Int;
}

impl Kind for kind::Text {
  type Ref<'a> = &'a str;
  const NAME: KindName = KindName::Text;
}

impl Kind for kind::Time {
  type Ref<'a> = Nanos;
  const NAME: KindName = KindName::Time;
}

// ------------------------------------------------------------ operators

/// One set of flags gives both the compile-time traits and the run-time set.
pub struct Ops<const EQ: bool, const ORD: bool, const TEXT: bool>;

pub mod ops {
  pub type Opaque = super::Ops<false, false, false>;

  pub type Equal = super::Ops<true, false, false>;

  pub type Ordered = super::Ops<true, true, false>;

  pub type Textual = super::Ops<true, true, true>;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OpSet {
  eq: bool,
  ord: bool,
  text: bool,
}

pub trait OpsOf {
  const SET: OpSet;
}

impl<const E: bool, const O: bool, const T: bool> OpsOf for Ops<E, O, T> {
  const SET: OpSet = OpSet {
    eq: E,
    ord: O,
    text: T,
  };
}

#[diagnostic::on_unimplemented(
  message = "this type's operators do not include equality",
  label = "no `eq`, `ne`, `is_in` or `not_in` here"
)]
pub trait HasEq {}

#[diagnostic::on_unimplemented(
  message = "this type's operators do not include an order",
  label = "no `lt`, `le`, `gt`, `ge`, `within`, `asc` or `desc` here",
  note = "its `Scalar` impl says `type Ops = ops::Equal`; say `ops::Ordered` if an order has a meaning"
)]
pub trait HasOrd {}

#[diagnostic::on_unimplemented(message = "this type's operators do not include text search")]
pub trait HasText {}

impl<const O: bool, const T: bool> HasEq for Ops<true, O, T> {}

impl<const E: bool, const T: bool> HasOrd for Ops<E, true, T> {}

impl<const E: bool, const O: bool> HasText for Ops<E, O, true> {}

/// Which operator sets a kind may carry: text search needs text.
#[diagnostic::on_unimplemented(message = "these operators do not exist on the kind `{K}`")]
pub trait OpsOn<K>: OpsOf {}

impl<const E: bool, const O: bool, const T: bool> OpsOn<kind::Text> for Ops<E, O, T> {}

impl<const E: bool, const O: bool> OpsOn<kind::Bool> for Ops<E, O, false> {}

impl<const E: bool, const O: bool> OpsOn<kind::Int> for Ops<E, O, false> {}

impl<const E: bool, const O: bool> OpsOn<kind::Time> for Ops<E, O, false> {}

// --------------------------------------------------------------- scalar

pub trait Scalar {
  type Value;
  type Kind: Kind;
  type Ops: OpsOn<Self::Kind>;

  fn lower(value: &Self::Value) -> <Self::Kind as Kind>::Ref<'_>;
}

impl Scalar for u64 {
  type Value = u64;
  type Kind = kind::Int;
  type Ops = ops::Ordered;

  fn lower(v: &u64) -> i128 {
    *v as i128
  }
}

impl Scalar for u8 {
  type Value = u8;
  type Kind = kind::Int;
  type Ops = ops::Ordered;

  fn lower(v: &u8) -> i128 {
    *v as i128
  }
}

impl Scalar for &'static str {
  type Value = &'static str;
  type Kind = kind::Text;
  type Ops = ops::Textual;

  fn lower<'a>(v: &'a &'static str) -> &'a str {
    v
  }
}

// ------------------------------------------------- shapes and nullness

pub struct Never;

pub struct Maybe;

pub trait Nullness {
  type Or<M: Nullness>: Nullness;
  const NULLABLE: bool;
}

impl Nullness for Never {
  type Or<M: Nullness> = M;
  const NULLABLE: bool = false;
}

impl Nullness for Maybe {
  type Or<M: Nullness> = Maybe;
  const NULLABLE: bool = true;
}

pub enum Cell<'a> {
  Null,
  Value(ValueRef<'a>),
  Row(&'a dyn Row),
  List,
}

pub trait Row {
  fn cell(&self, member: u16) -> Cell<'_>;

  fn each(&self, member: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool>;
}

#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum ShapeMeta {
  Scalar {
    kind: KindName,
    ops: OpSet,
    nullable: bool,
  },
  Row {
    meta: fn() -> &'static Meta,
    nullable: bool,
  },
  List {
    item: &'static ShapeMeta,
    nullable: bool,
  },
}

impl ShapeMeta {
  pub const fn nullable(self) -> ShapeMeta {
    match self {
      ShapeMeta::Scalar { kind, ops, .. } => ShapeMeta::Scalar {
        kind,
        ops,
        nullable: true,
      },
      ShapeMeta::Row { meta, .. } => ShapeMeta::Row {
        meta,
        nullable: true,
      },
      ShapeMeta::List { item, .. } => ShapeMeta::List {
        item,
        nullable: true,
      },
    }
  }

  /// A list of lists has no operators, so it is refused while compiling.
  pub const fn item(self) -> ShapeMeta {
    assert!(
      !matches!(self, ShapeMeta::List { .. }),
      "louver has no operators on a list of lists"
    );
    self
  }
}

pub struct Member {
  pub name: &'static str,
  pub shape: ShapeMeta,
  pub restricted: bool,
}

pub struct Meta {
  pub name: &'static str,
  pub members: &'static [Member],
}

pub struct List<S>(PhantomData<fn() -> S>);

pub trait Shape {
  type Rust;
  type Core;
  type Null: Nullness;
  const META: ShapeMeta;

  fn cell(v: &Self::Rust) -> Cell<'_>;

  fn each(_: &Self::Rust, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl<K: Scalar> Shape for K {
  type Rust = K::Value;
  type Core = K;
  type Null = Never;
  const META: ShapeMeta = ShapeMeta::Scalar {
    kind: <K::Kind as Kind>::NAME,
    ops: <K::Ops as OpsOf>::SET,
    nullable: false,
  };

  fn cell(v: &K::Value) -> Cell<'_> {
    Cell::Value(K::lower(v).into())
  }
}

impl<S: Shape<Null = Never>> Shape for Option<S> {
  type Rust = Option<S::Rust>;
  type Core = S::Core;
  type Null = Maybe;
  const META: ShapeMeta = S::META.nullable();

  fn cell(v: &Option<S::Rust>) -> Cell<'_> {
    match v {
      Some(v) => S::cell(v),
      None => Cell::Null,
    }
  }

  fn each(v: &Option<S::Rust>, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    v.as_ref().and_then(|v| S::each(v, f))
  }
}

impl<S: Shape, const N: usize> Shape for [S; N] {
  type Rust = [S::Rust; N];
  type Core = List<S>;
  type Null = Never;
  const META: ShapeMeta = ShapeMeta::List {
    item: &S::META.item(),
    nullable: false,
  };

  fn cell(_: &[S::Rust; N]) -> Cell<'_> {
    Cell::List
  }

  fn each(v: &[S::Rust; N], f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    Some(v.iter().any(|item| f(S::cell(item))))
  }
}

/// A foreign collection: one local codec, the same road as a foreign scalar.
pub trait Many {
  type Value;
  type Item: Shape;

  fn visit(v: &Self::Value, f: &mut dyn FnMut(&<Self::Item as Shape>::Rust) -> bool) -> bool;
}

impl<M: Many> Shape for List<M> {
  type Rust = M::Value;
  type Core = List<M::Item>;
  type Null = Never;
  const META: ShapeMeta = ShapeMeta::List {
    item: &<M::Item as Shape>::META.item(),
    nullable: false,
  };

  fn cell(_: &M::Value) -> Cell<'_> {
    Cell::List
  }

  fn each(v: &M::Value, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    Some(M::visit(v, &mut |item| f(<M::Item as Shape>::cell(item))))
  }
}

// ---------------------------------------------------------------- paths

pub const MAX_PATH: usize = 8;

pub struct Path<R, C, N = Never> {
  seg: [u16; MAX_PATH],
  len: u8,
  _t: PhantomData<fn() -> (R, C, N)>,
}

impl<R, C, N> Clone for Path<R, C, N> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<R, C, N> Copy for Path<R, C, N> {}

/// Stands in for the owned filter, so that this file needs no heap.
pub struct Filter<R>(PhantomData<fn() -> R>);

impl<R> Filter<R> {
  const fn new() -> Self {
    Filter(PhantomData)
  }

  pub fn and(self, _: Filter<R>) -> Filter<R> {
    self
  }
}

pub struct SortKey<R>(PhantomData<fn() -> R>);

impl<R, C, N> Path<R, C, N> {
  pub const fn member(m: u16) -> Self {
    let mut seg = [0; MAX_PATH];
    seg[0] = m;
    Path {
      seg,
      len: 1,
      _t: PhantomData,
    }
  }
}

impl<R, K: Scalar, N: Nullness> Path<R, K, N> {
  pub fn eq(self, _: K::Value) -> Filter<R>
  where
    K::Ops: HasEq,
  {
    Filter::new()
  }

  pub fn lt(self, _: K::Value) -> Filter<R>
  where
    K::Ops: HasOrd,
  {
    Filter::new()
  }

  pub fn starts_with(self, _: &str) -> Filter<R>
  where
    K::Ops: HasText,
  {
    Filter::new()
  }

  pub fn desc(self) -> SortKey<R>
  where
    K::Ops: HasOrd,
  {
    SortKey(PhantomData)
  }
}

impl<R, C> Path<R, C, Maybe> {
  pub fn is_null(self) -> Filter<R> {
    Filter::new()
  }
}

impl<R, S: Shape, N: Nullness> Path<R, List<S>, N> {
  pub fn any(self, _: Filter<S::Core>) -> Filter<R> {
    Filter::new()
  }
}

impl<R, C: Composite, N: Nullness> Path<R, C, N> {
  pub fn then<D, M: Nullness>(self, to: Path<C, D, M>) -> Path<R, D, N::Or<M>> {
    let mut seg = self.seg;
    let (at, more) = (self.len as usize, to.len as usize);
    // Too long is flagged with a length past the maximum; the gate refuses it by name.
    if at + more > MAX_PATH {
      return Path {
        seg,
        len: u8::MAX,
        _t: PhantomData,
      };
    }
    seg[at..at + more].copy_from_slice(&to.seg[..more]);
    Path {
      seg,
      len: (at + more) as u8,
      _t: PhantomData,
    }
  }
}

// ------------------------------------------------------------- entities

pub trait Composite: Row {
  fn meta() -> &'static Meta;
}

pub struct NeedsGuard;

pub struct Ready;

pub trait Guarding {}

impl Guarding for NeedsGuard {}

impl Guarding for Ready {}

pub struct Key<E, V> {
  parts: [u16; 4],
  len: u8,
  lower: fn(&V, &mut dyn FnMut(ValueRef<'_>)),
  _t: PhantomData<fn() -> E>,
}

pub mod key {
  use super::*;

  fn lower_one<K: Scalar>(v: &K::Value, f: &mut dyn FnMut(ValueRef<'_>)) {
    f(K::lower(v).into())
  }

  fn lower_two<A: Scalar, B: Scalar>(v: &(A::Value, B::Value), f: &mut dyn FnMut(ValueRef<'_>)) {
    f(A::lower(&v.0).into());
    f(B::lower(&v.1).into());
  }

  pub const fn one<E, K: Scalar>(p: Path<E, K, Never>) -> Key<E, K::Value>
  where
    K::Ops: HasOrd,
  {
    Key {
      parts: [p.seg[0], 0, 0, 0],
      len: 1,
      lower: lower_one::<K>,
      _t: PhantomData,
    }
  }

  pub const fn two<E, A: Scalar, B: Scalar>(
    a: Path<E, A, Never>,
    b: Path<E, B, Never>,
  ) -> Key<E, (A::Value, B::Value)>
  where
    A::Ops: HasOrd,
    B::Ops: HasOrd,
  {
    Key {
      parts: [a.seg[0], b.seg[0], 0, 0],
      len: 2,
      lower: lower_two::<A, B>,
      _t: PhantomData,
    }
  }
}

pub trait Entity: Composite + Sized {
  type Id: 'static;
  type Guarding: Guarding;
  const KEY: Key<Self, Self::Id>;
}

// ------------------------------------------------------ request to checked

pub struct Request<E>(PhantomData<fn() -> E>);

impl<E: Entity> Request<E> {
  pub fn by_id(id: &E::Id) -> Self {
    (E::KEY.lower)(id, &mut |_value| {});
    Request(PhantomData)
  }

  pub fn list() -> Self {
    Request(PhantomData)
  }

  pub fn filter(self, _: Filter<E>) -> Self {
    self
  }

  pub fn order<const N: usize>(self, _: [SortKey<E>; N]) -> Self {
    self
  }
}

pub struct Rejection;

pub struct Guard<E>(PhantomData<fn() -> E>);

impl<E> Guard<E> {
  pub fn new(_: Filter<E>) -> Self {
    Guard(PhantomData)
  }
}

pub struct Checked<E, G = Ready>(PhantomData<fn() -> (E, G)>);

pub struct Gate;

impl Gate {
  pub fn check<E: Entity>(&self, _: Request<E>) -> Result<Checked<E, E::Guarding>, Rejection> {
    Ok(Checked(PhantomData))
  }
}

impl<E, G: Guarding> Checked<E, G> {
  pub fn guard(self, _: Guard<E>) -> Checked<E, Ready> {
    Checked(PhantomData)
  }
}

impl<E: Entity> Checked<E> {
  pub fn matches(&self, _: &E) -> bool {
    true
  }
}

/// What a backend crate looks like: it accepts only a ready plan.
pub fn lower<E: Entity>(_: &Checked<E>) -> &'static str {
  ""
}

fn assert_hand_on<T: Send + Sync + 'static>() {}

// ================================================= what a user writes

#[derive(Clone, Copy)]
pub enum State {
  Todo,
  Done,
}

impl State {
  fn as_str(&self) -> &'static str {
    match self {
      Self::Todo => "todo",
      Self::Done => "done",
    }
  }
}

impl Scalar for State {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;

  fn lower(v: &Self) -> &str {
    v.as_str()
  }
}

/// `core::time::Duration` is foreign here: a local codec speaks for it.
pub struct Millis;

impl Scalar for Millis {
  type Value = core::time::Duration;
  type Kind = kind::Int;
  type Ops = ops::Ordered;

  fn lower(v: &core::time::Duration) -> i128 {
    v.as_millis() as i128
  }
}

/// A foreign collection of a foreign scalar: again one local codec.
pub struct Stamps;

impl Many for Stamps {
  type Value = core::array::IntoIter<core::time::Duration, 4>;
  type Item = Millis;

  fn visit(v: &Self::Value, f: &mut dyn FnMut(&core::time::Duration) -> bool) -> bool {
    v.as_slice().iter().any(f)
  }
}

pub struct Issue {
  id: u64,
  name: &'static str,
  kind: Option<State>,
  spent: Option<core::time::Duration>, // as = Option<Millis>
  stamps: core::array::IntoIter<core::time::Duration, 4>, // as = List<Stamps>
  places: [Place; 2],
  first: Option<Place>,
}

pub struct Place {
  path: &'static str,
  floor: Option<u64>,
}

// ------------------------------------------------- what a derive emits

impl Place {
  pub const PATH: Path<Place, <&'static str as Shape>::Core, <&'static str as Shape>::Null> =
    Path::member(0);
  pub const FLOOR: Path<Place, <Option<u64> as Shape>::Core, <Option<u64> as Shape>::Null> =
    Path::member(1);
}

impl Row for Place {
  fn cell(&self, m: u16) -> Cell<'_> {
    match m {
      0 => <&'static str as Shape>::cell(&self.path),
      1 => <Option<u64> as Shape>::cell(&self.floor),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Composite for Place {
  fn meta() -> &'static Meta {
    const {
      &Meta {
        name: "Place",
        members: &[
          Member {
            name: "path",
            shape: <&'static str as Shape>::META,
            restricted: false,
          },
          Member {
            name: "floor",
            shape: <Option<u64> as Shape>::META,
            restricted: false,
          },
        ],
      }
    }
  }
}

impl Shape for Place {
  type Rust = Self;
  type Core = Self;
  type Null = Never;
  const META: ShapeMeta = ShapeMeta::Row {
    meta: <Self as Composite>::meta,
    nullable: false,
  };

  fn cell(v: &Self) -> Cell<'_> {
    Cell::Row(v)
  }
}

impl Issue {
  pub const ID: Path<Issue, <u64 as Shape>::Core, <u64 as Shape>::Null> = Path::member(0);
  pub const NAME: Path<Issue, <&'static str as Shape>::Core, <&'static str as Shape>::Null> =
    Path::member(1);
  pub const KIND: Path<Issue, <Option<State> as Shape>::Core, <Option<State> as Shape>::Null> =
    Path::member(2);
  pub const SPENT: Path<Issue, <Option<Millis> as Shape>::Core, <Option<Millis> as Shape>::Null> =
    Path::member(3);
  pub const STAMPS: Path<Issue, <List<Stamps> as Shape>::Core, <List<Stamps> as Shape>::Null> =
    Path::member(4);
  pub const PLACES: Path<Issue, <[Place; 2] as Shape>::Core, <[Place; 2] as Shape>::Null> =
    Path::member(5);
  pub const FIRST: Path<Issue, <Option<Place> as Shape>::Core, <Option<Place> as Shape>::Null> =
    Path::member(6);
}

impl Row for Issue {
  fn cell(&self, m: u16) -> Cell<'_> {
    match m {
      0 => <u64 as Shape>::cell(&self.id),
      1 => <&'static str as Shape>::cell(&self.name),
      2 => <Option<State> as Shape>::cell(&self.kind),
      3 => <Option<Millis> as Shape>::cell(&self.spent),
      4 => <List<Stamps> as Shape>::cell(&self.stamps),
      5 => <[Place; 2] as Shape>::cell(&self.places),
      6 => <Option<Place> as Shape>::cell(&self.first),
      _ => Cell::Null,
    }
  }

  fn each(&self, m: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    match m {
      4 => <List<Stamps> as Shape>::each(&self.stamps, f),
      5 => <[Place; 2] as Shape>::each(&self.places, f),
      _ => None,
    }
  }
}

impl Composite for Issue {
  fn meta() -> &'static Meta {
    const {
      &Meta {
        name: "Issue",
        members: &[
          Member {
            name: "id",
            shape: <u64 as Shape>::META,
            restricted: false,
          },
          Member {
            name: "places",
            shape: <[Place; 2] as Shape>::META,
            restricted: false,
          },
          Member {
            name: "stamps",
            shape: <List<Stamps> as Shape>::META,
            restricted: false,
          },
        ],
      }
    }
  }
}

impl Entity for Issue {
  type Id = u64;
  type Guarding = NeedsGuard;
  const KEY: Key<Self, u64> = key::one(Issue::ID);
}

// -------------------------------------------- a recursive entity, and a generic one

/// The derive writes this in place of `Box<S>`: `Box` is fundamental, so an impl for it would overlap others.
pub struct Boxed<S>(PhantomData<fn() -> S>);

/// Stands in for `alloc::boxed::Box`, which this heap-free file does not have.
pub struct FakeBox<T: 'static>(&'static T);

impl<S: Shape> Shape for Boxed<S>
where
  S::Rust: 'static,
{
  type Rust = FakeBox<S::Rust>;
  type Core = S::Core;
  type Null = S::Null;
  const META: ShapeMeta = S::META;

  fn cell(v: &FakeBox<S::Rust>) -> Cell<'_> {
    S::cell(v.0)
  }

  fn each(v: &FakeBox<S::Rust>, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    S::each(v.0, f)
  }
}

pub struct Comment {
  id: u64,
  parent: Option<FakeBox<Comment>>,
}

impl Comment {
  pub const ID: Path<Comment, <u64 as Shape>::Core, <u64 as Shape>::Null> = Path::member(0);
  pub const PARENT: Path<
    Comment,
    <Option<Boxed<Comment>> as Shape>::Core,
    <Option<Boxed<Comment>> as Shape>::Null,
  > = Path::member(1);
}

impl Row for Comment {
  fn cell(&self, m: u16) -> Cell<'_> {
    match m {
      0 => <u64 as Shape>::cell(&self.id),
      1 => <Option<Boxed<Comment>> as Shape>::cell(&self.parent),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Composite for Comment {
  fn meta() -> &'static Meta {
    const {
      &Meta {
        name: "Comment",
        members: &[
          Member {
            name: "id",
            shape: <u64 as Shape>::META,
            restricted: false,
          },
          Member {
            name: "parent",
            shape: <Option<Boxed<Comment>> as Shape>::META,
            restricted: false,
          },
        ],
      }
    }
  }
}

impl Shape for Comment {
  type Rust = Self;
  type Core = Self;
  type Null = Never;
  const META: ShapeMeta = ShapeMeta::Row {
    meta: <Self as Composite>::meta,
    nullable: false,
  };

  fn cell(v: &Self) -> Cell<'_> {
    Cell::Row(v)
  }
}

impl Entity for Comment {
  type Id = (u64, u64);
  type Guarding = Ready;
  const KEY: Key<Self, (u64, u64)> = key::two(Comment::ID, Comment::ID);
}

pub struct Envelope<S: Shape> {
  body: S::Rust,
}

impl<S: Shape> Envelope<S> {
  pub const BODY: Path<Envelope<S>, S::Core, S::Null> = Path::member(0);
}

impl<S: Shape> Row for Envelope<S> {
  fn cell(&self, _: u16) -> Cell<'_> {
    S::cell(&self.body)
  }

  fn each(&self, _: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    S::each(&self.body, f)
  }
}

impl<S: Shape> Composite for Envelope<S> {
  fn meta() -> &'static Meta {
    const {
      &Meta {
        name: "Envelope",
        members: &[Member {
          name: "body",
          shape: S::META,
          restricted: false,
        }],
      }
    }
  }
}

// --------------------------------------------------------------- uses

pub fn uses(row: &Issue, id: u64) -> Result<bool, Rejection> {
  let filter: Filter<Issue> = Issue::KIND
    .eq(State::Todo)
    .and(Issue::NAME.starts_with("a"))
    .and(Issue::ID.lt(5))
    .and(Issue::KIND.is_null())
    .and(Issue::SPENT.lt(core::time::Duration::from_secs(1)))
    .and(Issue::STAMPS.any(Path::<Millis, Millis>::member(0).lt(core::time::Duration::ZERO)))
    .and(Issue::PLACES.any(Place::PATH.starts_with("/").and(Place::FLOOR.is_null())))
    // a never-null member of a nullable composite is nullable
    .and(Issue::FIRST.then(Place::PATH).is_null());
  let request = Request::<Issue>::list()
    .filter(filter)
    .order([Issue::NAME.desc(), Issue::ID.desc()]);
  let owed: Checked<Issue, NeedsGuard> = Gate.check(request)?;
  let ready: Checked<Issue> = owed.guard(Guard::new(Issue::ID.eq(1)));
  let _: &str = lower(&ready);
  let one: Checked<Issue> = Gate
    .check(Request::<Issue>::by_id(&id))?
    .guard(Guard::new(Issue::ID.eq(1)));
  // an entity that needs no guard is ready at once
  let free: Checked<Comment> = Gate.check(Request::<Comment>::by_id(&(1, 2)))?;
  let _: &str = lower(&free);
  let _: Filter<Comment> = Comment::PARENT
    .then(Comment::PARENT)
    .then(Comment::ID)
    .is_null();
  assert_hand_on::<Checked<Issue>>();
  let _ = (
    Issue::meta().name,
    <Envelope<Option<u64>> as Composite>::meta().members.len(),
  );
  Ok(ready.matches(row) && one.matches(row))
}

const _: () = {
  // the metadata is usable in constants, recursion and generics included
  assert!(matches!(
    <Option<Boxed<Comment>> as Shape>::META,
    ShapeMeta::Row { nullable: true, .. }
  ));
  assert!(matches!(
    <Option<State> as Shape>::META,
    ShapeMeta::Scalar {
      ops: OpSet {
        eq: true,
        ord: false,
        ..
      },
      nullable: true,
      ..
    }
  ));
};

// ================================================= what must not compile

#[cfg(case_order_on_equal)]
pub fn case(_: ()) {
  let _ = Issue::KIND.lt(State::Todo);
}

#[cfg(case_text_on_int)]
pub fn case(_: ()) {
  let _ = Issue::ID.starts_with("1");
}

#[cfg(case_sort_on_equal)]
pub fn case(_: ()) {
  let _ = Issue::KIND.desc();
}

#[cfg(case_null_on_never)]
pub fn case(_: ()) {
  let _ = Issue::ID.is_null();
}

#[cfg(case_key_on_nullable)]
pub const CASE: Key<Issue, core::time::Duration> = key::one(Issue::SPENT);

#[cfg(case_other_entity)]
pub fn case(_: ()) {
  let _ = Issue::ID.eq(1).and(Comment::ID.eq(1));
}

#[cfg(case_outer_in_element)]
pub fn case(_: ()) {
  let _ = Issue::PLACES.any(Issue::ID.eq(1));
}

#[cfg(case_no_guard_eval)]
pub fn case(row: &Issue) {
  if let Ok(c) = Gate.check(Request::<Issue>::list()) {
    c.matches(row);
  }
}

#[cfg(case_no_guard_lower)]
pub fn case(_: ()) {
  if let Ok(c) = Gate.check(Request::<Issue>::list()) {
    lower(&c);
  }
}

#[cfg(case_request_lower)]
pub fn case(_: ()) {
  lower(&Request::<Issue>::list());
}

#[cfg(case_guard_from_request)]
pub fn case(r: Request<Issue>) {
  let _ = Guard::new(r);
}

#[cfg(case_ops_not_on_kind)]
pub struct Bad;

#[cfg(case_ops_not_on_kind)]
impl Scalar for Bad {
  type Value = u64;
  type Kind = kind::Int;
  type Ops = ops::Textual;

  fn lower(v: &u64) -> i128 {
    *v as i128
  }
}

#[cfg(case_double_option)]
pub const CASE: ShapeMeta = <Option<Option<u64>> as Shape>::META;

#[cfg(case_list_of_lists)]
pub const CASE: ShapeMeta = <[[u64; 2]; 2] as Shape>::META;

#[cfg(case_scalar_and_composite)]
impl Scalar for Place {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;

  fn lower(v: &Self) -> &str {
    v.path
  }
}

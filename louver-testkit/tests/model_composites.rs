//! A model of composites, unions, layer words and operators in one skeleton.
//!
//! case_bytes_any: E0599
//! case_flags_order: E0277
//! case_from_option: E0277
//! case_no_eq: E0599
//! case_no_regex: E0277, "this member has no regular expressions"
//! case_option: E0308
//! case_order: E0599
//! case_usize: E0277
#![allow(clippy::all, unexpected_cfgs)]
#![forbid(unsafe_code)]
#![allow(dead_code)]
use std::{marker::PhantomData, sync::Arc};

// ------------------------------------------------------------------------------------------- the layers
pub trait Layer {
  type Kind;
  type Inside: ?Sized;

  fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a Self::Inside) -> bool) -> bool;
}

pub enum AnOption {}

pub enum AList {}

pub enum APointer {}

impl<T> Layer for Option<T> {
  type Kind = AnOption;
  type Inside = T;

  fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool {
    this.iter().any(f)
  }
}

impl<T> Layer for Vec<T> {
  type Kind = AList;
  type Inside = T;

  fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool {
    this.iter().any(f)
  }
}

impl<T, const N: usize> Layer for [T; N] {
  type Kind = AList;
  type Inside = T;

  fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool {
    this.iter().any(f)
  }
}

impl<T: ?Sized> Layer for Box<T> {
  type Kind = APointer;
  type Inside = T;

  fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool {
    f(this)
  }
}

impl<T: ?Sized> Layer for Arc<T> {
  type Kind = APointer;
  type Inside = T;

  fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool {
    f(this)
  }
}

// ------------------------------------------------------------------------------------------- kinds and operators
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum ValueRef<'a> {
  Int(i128),
  Text(&'a str),
  Bytes(&'a [u8]),
}

impl From<i128> for ValueRef<'_> {
  fn from(v: i128) -> Self {
    Self::Int(v)
  }
}

impl<'a> From<&'a str> for ValueRef<'a> {
  fn from(v: &'a str) -> Self {
    Self::Text(v)
  }
}

impl<'a> From<&'a [u8]> for ValueRef<'a> {
  fn from(v: &'a [u8]) -> Self {
    Self::Bytes(v)
  }
}

pub trait Kind {
  type Ref<'a>: Copy + Into<ValueRef<'a>>;
}

pub mod kind {
  pub enum Int {}

  pub enum Text {}

  pub enum Bytes {}
}

impl Kind for kind::Int {
  type Ref<'a> = i128;
}

impl Kind for kind::Text {
  type Ref<'a> = &'a str;
}

impl Kind for kind::Bytes {
  type Ref<'a> = &'a [u8];
}

pub struct Ops<
  const EQ: bool,
  const ORD: bool,
  const TEXT: bool,
  const BITS: bool,
  const REGEX: bool,
>;

pub trait HasEq {}

pub trait HasOrd {}

pub trait HasText {}

pub trait HasBits {}

#[diagnostic::on_unimplemented(
  message = "this member has no regular expressions",
  note = "a member opts in with `#[louver(regex)]`, and the crate feature `regex` must be on"
)]
pub trait HasRegex {}

impl<const O: bool, const T: bool, const B: bool, const R: bool> HasEq for Ops<true, O, T, B, R> {}

impl<const E: bool, const T: bool, const B: bool, const R: bool> HasOrd for Ops<E, true, T, B, R> {}

impl<const E: bool, const O: bool, const B: bool, const R: bool> HasText for Ops<E, O, true, B, R> {}

impl<const E: bool, const O: bool, const T: bool, const R: bool> HasBits for Ops<E, O, T, true, R> {}

impl<const E: bool, const O: bool, const T: bool, const B: bool> HasRegex
  for Ops<E, O, T, B, true>
{
}

pub trait AddRegex {
  type Out;
}

impl<const E: bool, const O: bool, const B: bool, const R: bool> AddRegex
  for Ops<E, O, true, B, R>
{
  type Out = Ops<E, O, true, B, true>;
}

pub mod ops {
  pub type Equal = super::Ops<true, false, false, false, false>;

  pub type Ordered = super::Ops<true, true, false, false, false>;

  pub type Textual = super::Ops<true, true, true, false, false>;

  pub type Flags = super::Ops<true, false, false, true, false>;
}

pub trait Scalar {
  type Value;
  type Kind: Kind;
  type Ops;

  fn lower(v: &Self::Value) -> <Self::Kind as Kind>::Ref<'_>;
}

/// The way back, needed only where rows or inputs are read. `lift` is strict, `read` may accept more spellings.
pub trait Lift: Scalar {
  fn lift(v: ValueRef<'_>) -> Option<Self::Value>;

  fn read(v: ValueRef<'_>) -> Option<Self::Value> {
    Self::lift(v)
  }
}

impl Scalar for i64 {
  type Value = i64;
  type Kind = kind::Int;
  type Ops = ops::Ordered;

  fn lower(v: &i64) -> i128 {
    *v as i128
  }
}

impl Lift for i64 {
  fn lift(v: ValueRef<'_>) -> Option<i64> {
    if let ValueRef::Int(v) = v {
      v.try_into().ok()
    } else {
      None
    }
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

impl Scalar for char {
  type Value = char;
  type Kind = kind::Int;
  type Ops = ops::Ordered;

  fn lower(v: &char) -> i128 {
    *v as u32 as i128
  }
}

impl Scalar for String {
  type Value = String;
  type Kind = kind::Text;
  type Ops = ops::Textual;

  fn lower(v: &String) -> &str {
    v
  }
}

/// The codec of an operand that is compared with bytes. It is not the shape of a field: see `Octets`.
pub struct Blob;

impl Scalar for Blob {
  type Value = Vec<u8>;
  type Kind = kind::Bytes;
  type Ops = ops::Ordered;

  fn lower(v: &Vec<u8>) -> &[u8] {
    v
  }
}

/// What `#[louver(regex)]` puts around a member's codec: the same values, one operator more.
pub struct Regexed<K>(PhantomData<K>);

impl<K: Scalar<Kind = kind::Text>> Scalar for Regexed<K>
where
  K::Ops: AddRegex,
{
  type Value = K::Value;
  type Kind = kind::Text;
  type Ops = <K::Ops as AddRegex>::Out;

  fn lower(v: &K::Value) -> &str {
    K::lower(v)
  }
}

// ------------------------------------------------------------------------------------------- shapes, spelled by words
pub struct Never;

pub struct Maybe;

pub struct Nullable<S>(PhantomData<fn() -> S>);

pub struct List<S>(PhantomData<fn() -> S>);

pub trait Shape {
  type Core;
  type Null;
}

impl<K: Scalar> Shape for K {
  type Core = K;
  type Null = Never;
}

impl<S: Shape<Null = Never>> Shape for Nullable<S> {
  type Core = S::Core;
  type Null = Maybe;
}

impl<S: Shape> Shape for List<S> {
  type Core = List<S>;
  type Null = Never;
}

/// The word `bytes`: any run of octets (`Vec<u8>`, `[u8; N]`), read as one value. It is a shape of its own, because a field whose type is
/// also `Blob::Value` would otherwise be readable in two ways.
pub struct Octets;

impl Shape for Octets {
  type Core = Blob;
  type Null = Never;
}

/// The shape of a field that has no words: what its type says by itself. A sequence of `u8` is a list, unless the member says `bytes`.
pub trait Field {
  type Shape: Shape;
}

impl<K: Scalar<Value = K>> Field for K {
  type Shape = K;
}

impl<F: Field> Field for Option<F>
where
  F::Shape: Shape<Null = Never>,
{
  type Shape = Nullable<F::Shape>;
}

impl<F: Field> Field for Vec<F> {
  type Shape = List<F::Shape>;
}

impl<F: Field, const N: usize> Field for [F; N] {
  type Shape = List<F::Shape>;
}

impl<F: Field> Field for Arc<F> {
  type Shape = F::Shape;
}

// ------------------------------------------------------------------------------------------- reading
#[derive(Clone, Copy)]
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

pub struct Here;

pub struct Whole;

pub struct Raw;

pub struct In<H>(H);

pub struct Through<H>(H);

pub trait Read<S, How> {
  fn cell(this: &Self) -> Cell<'_>;

  fn each(_this: &Self, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl<V, K: Scalar<Value = V>> Read<K, Here> for V {
  fn cell(this: &Self) -> Cell<'_> {
    Cell::Value(K::lower(this).into())
  }
}

impl<C: Composite> Read<C, Whole> for C {
  fn cell(this: &Self) -> Cell<'_> {
    Cell::Row(this)
  }
}

impl<F: Layer<Kind = AList, Inside = u8> + AsRef<[u8]>> Read<Octets, Raw> for F {
  // `AsRef` alone would give a pointer two ways
  fn cell(this: &Self) -> Cell<'_> {
    Cell::Value(ValueRef::Bytes(this.as_ref()))
  }
}

macro_rules! step {
  ($k:ty, $s:ty, $h:ident) => {
    impl<F: Layer<Kind = $k>, S, H> Read<$s, $h<H>> for F
    where
      F::Inside: Read<S, H>,
    {
      fn cell(this: &Self) -> Cell<'_> {
        let mut out = Cell::Null;
        Layer::visit(this, &mut |v| {
          out = Read::cell(v);
          true
        });
        out
      }

      fn each(this: &Self, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
        let mut out = None;
        Layer::visit(this, &mut |v| {
          out = Read::each(v, f);
          true
        });
        out
      }
    }
  };
}

step!(AnOption, Nullable<S>, In);

step!(APointer, S, Through);

impl<F: Layer<Kind = AList>, S, H> Read<List<S>, In<H>> for F
where
  F::Inside: Read<S, H>,
{
  fn cell(_: &Self) -> Cell<'_> {
    Cell::List
  }

  fn each(this: &Self, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    Some(Layer::visit(this, &mut |v| f(Read::cell(v))))
  }
}

fn cell<S, H>(field: &impl Read<S, H>) -> Cell<'_> {
  Read::cell(field)
}

fn each<S, H>(field: &impl Read<S, H>, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
  Read::each(field, f)
}

// ------------------------------------------------------------------------------------------- paths
pub trait Composite: Row + Sized {}

/// What `eq` and `is_in` take: a scalar's value, or a whole composite.
#[diagnostic::on_unimplemented(
  message = "`{Self}` has no equality of its own",
  note = "a composite that holds a collection, or is marked `no_eq`, is asked through its members"
)]
pub trait Compared {
  type Operand;
  type Ops;
}

impl<K: Scalar> Compared for K {
  type Operand = K::Value;
  type Ops = K::Ops;
}

/// A composite that is a stretch `[start, end)`.
pub trait Ranged: Composite {
  type Point: Scalar;
}

pub enum Stretch<T> {
  At(T),
  Between(T, T),
}

pub struct Filter<R>(PhantomData<fn() -> R>);

pub struct Path<R, C, N>(PhantomData<fn() -> (R, C, N)>);

impl<R, C, N> Clone for Path<R, C, N> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<R, C, N> Copy for Path<R, C, N> {}

impl<R, C, N> Path<R, C, N> {
  const fn new() -> Self {
    Path(PhantomData)
  }
}

impl<R, C: Compared, N> Path<R, C, N> {
  pub fn eq(self, _: C::Operand) -> Filter<R>
  where
    C::Ops: HasEq,
  {
    Filter(PhantomData)
  }

  pub fn is_in(self, _: impl IntoIterator<Item = C::Operand>) -> Filter<R>
  where
    C::Ops: HasEq,
  {
    Filter(PhantomData)
  }
}

impl<R, K: Scalar, N> Path<R, K, N> {
  pub fn lt(self, _: K::Value) -> Filter<R>
  where
    K::Ops: HasOrd,
  {
    Filter(PhantomData)
  }

  pub fn contains(self, _: &str) -> Filter<R>
  where
    K::Ops: HasText,
  {
    Filter(PhantomData)
  }

  pub fn matches(self, _: &str) -> Filter<R>
  where
    K::Ops: HasRegex,
  {
    Filter(PhantomData)
  }

  pub fn has_all(self, _: K::Value) -> Filter<R>
  where
    K::Ops: HasBits,
  {
    Filter(PhantomData)
  }
}

impl<R, C: Ranged, N> Path<R, C, N> {
  pub fn overlaps(self, _: Stretch<<C::Point as Scalar>::Value>) -> Filter<R> {
    Filter(PhantomData)
  }
}

impl<R, S: Shape, N> Path<R, List<S>, N> {
  pub fn any(self, _: Filter<S::Core>) -> Filter<R> {
    Filter(PhantomData)
  }

  pub fn has(self, _: <S::Core as Compared>::Operand) -> Filter<R>
  where
    S::Core: Compared,
  {
    Filter(PhantomData)
  }

  pub fn count(self) -> Path<R, Count, N> {
    Path::new()
  }

  /// The same name as on flags: a list is never a scalar, so the two impls do not overlap.
  pub fn has_all(self, _: impl IntoIterator<Item = <S::Core as Compared>::Operand>) -> Filter<R>
  where
    S::Core: Compared,
  {
    Filter(PhantomData)
  }
}

pub struct Count; // a number that memory counts and SQL computes

impl Scalar for Count {
  type Value = u64;
  type Kind = kind::Int;
  type Ops = ops::Ordered;

  fn lower(v: &u64) -> i128 {
    *v as i128
  }
}

// ------------------------------------------------------------------------------------------- presence and the reader
/// Absent, null, or a value. There is no `From<Option<T>>`: an `Option` cannot say which of the first two it means.
#[derive(Clone, Copy)]
pub enum Presence<T> {
  Absent,
  Null,
  Value(T),
}

impl<T> Presence<T> {
  pub fn as_ref(&self) -> Presence<&T> {
    match self {
      Self::Absent => Presence::Absent,
      Self::Null => Presence::Null,
      Self::Value(v) => Presence::Value(v),
    }
  }
}

pub enum Rejection {
  Null,
  Spelling,
}

pub struct Reader<E>(PhantomData<fn() -> E>);

impl<E> Reader<E> {
  pub fn test<C: Compared, N>(
    &mut self,
    _: Path<E, C, N>,
    v: Presence<&C::Operand>,
  ) -> Result<(), Rejection>
  where
    C::Ops: HasEq,
  {
    match v {
      Presence::Absent => Ok(()),
      Presence::Null => Err(Rejection::Null),
      Presence::Value(_) => Ok(()),
    }
  }

  /// The road from a decoder: a neutral value, read wide.
  pub fn value<K: Lift, N>(
    &mut self,
    _: Path<E, K, N>,
    v: Presence<ValueRef<'_>>,
  ) -> Result<(), Rejection> {
    match v {
      Presence::Absent => Ok(()),
      Presence::Null => Err(Rejection::Null),
      Presence::Value(v) => K::read(v).map(|_| ()).ok_or(Rejection::Spelling),
    }
  }
}

// =========================================================================================== the user, derives by hand
/// An open enum: one catch-all holds a spelling that this build does not know.
#[derive(Clone, PartialEq, Debug)]
pub enum State {
  Todo,
  Done,
  Other(String),
}

impl Scalar for State {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;

  fn lower(v: &Self) -> &str {
    match v {
      Self::Todo => "todo",
      Self::Done => "done",
      Self::Other(s) => s,
    }
  }
}

impl Lift for State {
  fn lift(v: ValueRef<'_>) -> Option<Self> {
    let ValueRef::Text(s) = v else { return None };
    Some(match s {
      "todo" => Self::Todo,
      "done" => Self::Done,
      s => Self::Other(s.to_owned()),
    })
  }
  // no `read`: an open enum is read exactly, or a spelling that a later build knows could never be asked for
}

#[derive(Clone, Copy)]
pub struct Rights(u32);

impl Scalar for Rights {
  type Value = Self;
  type Kind = kind::Int;
  type Ops = ops::Flags;

  fn lower(v: &Self) -> i128 {
    v.0 as i128
  }
}

pub struct Span {
  start: i64,
  end: i64,
}

impl Row for Span {
  fn cell(&self, m: u16) -> Cell<'_> {
    match m {
      0 => cell::<i64, _>(&self.start),
      1 => cell::<i64, _>(&self.end),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Composite for Span {}

impl Shape for Span {
  type Core = Self;
  type Null = Never;
}

impl Field for Span {
  type Shape = Self;
}

impl Compared for Span {
  type Operand = Self;
  type Ops = ops::Equal;
}

impl Ranged for Span {
  type Point = i64;
}

pub struct Node {
  digest: [u8; 4],
  raw: Vec<u8>,
  marks: Vec<i64>,
  maybe: Vec<Option<i64>>,
  next: Option<Box<Node>>,
  more: Vec<Arc<Node>>,
  name: String,
  kind: Option<State>,
  rights: Rights,
  span: Span,
}

type NameShape = Regexed<<String as Field>::Shape>; // `#[louver(regex)] name: String`

type BytesShape = Octets; // `#[louver(bytes)]` on a `Vec<u8>` or a `[u8; 4]`

type NumsShape = <Vec<u8> as Field>::Shape; // no label: a list of numbers

macro_rules! paths { ($($n:ident: $s:ty),*) => { impl Node { $(pub const $n: Path<Node, <$s as Shape>::Core, <$s as Shape>::Null> = Path::new();)* } } }

paths!(DIGEST: BytesShape, RAW: BytesShape, MARKS: <Vec<i64> as Field>::Shape, MAYBE: <Vec<Option<i64>> as Field>::Shape,
    NEXT: <Option<Box<Node>> as Field>::Shape, MORE: <Vec<Arc<Node>> as Field>::Shape, NAME: NameShape, KIND: <Option<State> as Field>::Shape,
    RIGHTS: <Rights as Field>::Shape, SPAN: <Span as Field>::Shape, NUMS: NumsShape);

impl Row for Node {
  fn cell(&self, m: u16) -> Cell<'_> {
    match m {
      0 => cell::<BytesShape, _>(&self.digest),
      1 => cell::<BytesShape, _>(&self.raw),
      4 => cell::<<Option<Box<Node>> as Field>::Shape, _>(&self.next),
      6 => cell::<NameShape, _>(&self.name),
      7 => cell::<<Option<State> as Field>::Shape, _>(&self.kind),
      9 => cell::<Span, _>(&self.span),
      _ => Cell::Null,
    }
  }

  fn each(&self, m: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    match m {
      2 => each::<<Vec<i64> as Field>::Shape, _>(&self.marks, f),
      3 => each::<<Vec<Option<i64>> as Field>::Shape, _>(&self.maybe, f),
      5 => each::<<Vec<Arc<Node>> as Field>::Shape, _>(&self.more, f),
      10 => each::<NumsShape, _>(&self.raw, f),
      _ => None,
    }
  }
}

impl Composite for Node {}

impl Shape for Node {
  type Core = Self;
  type Null = Never;
}

impl Field for Node {
  type Shape = Self;
}

impl Field for Box<Node> {
  type Shape = Node;
} // allowed for the user, since `Box` is fundamental

/// A union: a composite whose members are its variants, each null unless it is the one, and a tag that never is.
pub enum Hit {
  Node(Node),
  Span(Span),
}

impl Row for Hit {
  fn cell(&self, m: u16) -> Cell<'_> {
    match (m, self) {
      (0, Self::Node(_)) => Cell::Value("Node".into()),
      (0, Self::Span(_)) => Cell::Value("Span".into()),
      (1, Self::Node(n)) => Cell::Row(n),
      (2, Self::Span(s)) => Cell::Row(s),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

#[test]
fn laws() {
  let leaf = |v| Node {
    digest: [1, 2, 3, 4],
    raw: vec![9, 8],
    marks: vec![1, 2],
    maybe: vec![Some(1), None],
    next: None,
    more: vec![],
    name: "x".into(),
    kind: Some(State::Other("waiting".into())),
    rights: Rights(v),
    span: Span { start: 1, end: 2 },
  };
  let n = Node {
    next: Some(Box::new(leaf(1))),
    more: vec![Arc::new(leaf(2))],
    ..leaf(3)
  };
  assert!(
    matches!(n.cell(0), Cell::Value(ValueRef::Bytes([1, 2, 3, 4])))
      && matches!(n.cell(1), Cell::Value(ValueRef::Bytes([9, 8])))
  ); // by the label
  let mut nums = vec![];
  n.each(10, &mut |c| {
    if let Cell::Value(ValueRef::Int(i)) = c {
      nums.push(i)
    }
    false
  });
  assert_eq!(nums, [9, 8]); // without it
  let mut nulls = 0;
  n.each(3, &mut |c| {
    nulls += matches!(c, Cell::Null) as u8;
    false
  });
  assert_eq!(nulls, 1);
  assert!(matches!(n.cell(4), Cell::Row(_)) && matches!(leaf(0).cell(4), Cell::Null));
  let mut rows = 0;
  n.each(5, &mut |c| {
    rows += matches!(c, Cell::Row(_)) as u8;
    false
  });
  assert_eq!(rows, 1); // through `Arc`
  assert!(matches!(n.cell(7), Cell::Value(ValueRef::Text("waiting"))));
  for v in [State::Todo, State::Done, State::Other("x".into())] {
    assert_eq!(State::lift(State::lower(&v).into()), Some(v));
  }
  assert_eq!(
    State::read("TODO".into()),
    Some(State::Other("TODO".into()))
  );
  assert_eq!(
    State::lift("TODO".into()),
    Some(State::Other("TODO".into()))
  );
  assert!(matches!(
    Hit::Span(Span { start: 0, end: 1 }).cell(1),
    Cell::Null
  ));
  let _ = (
    Node::DIGEST.eq(vec![1]),
    Node::MARKS.has(1),
    Node::MAYBE.count().lt(3),
    Node::MARKS.any(Path::<i64, i64, Never>::new().lt(1)),
    Node::NUMS.has(1),
    Node::NAME.matches("^a"),
    Node::NAME.contains("a"),
    Node::KIND.eq(State::Todo),
    Node::RIGHTS.has_all(Rights(1)),
    Node::MARKS.has_all([1, 2]),
    Node::SPAN.eq(Span { start: 0, end: 1 }),
    Node::SPAN.is_in([]),
    Node::SPAN.overlaps(Stretch::At(3)),
    Node::MORE.any(Node::RAW.lt(vec![])),
  );
  let mut r = Reader::<Node>(PhantomData);
  let given: Presence<State> = Presence::Null;
  assert!(
    matches!(r.test(Node::KIND, given.as_ref()), Err(Rejection::Null))
      && r.value(Node::KIND, Presence::Value("done".into())).is_ok()
  );
  println!("the shapes compile and read as they say");
}

#[cfg(case_option)]
fn case(r: &mut Reader<Node>, v: Option<State>) {
  let _ = r.test(Node::KIND, v.as_ref());
}

#[cfg(case_from_option)]
fn case(v: Option<State>) -> Presence<State> {
  v.into()
}

#[cfg(case_no_regex)]
fn case() {
  let _ = Node::KIND.matches("a");
}

#[cfg(case_order)]
fn case(s: Span) {
  let _ = Node::SPAN.lt(s);
}

#[cfg(case_flags_order)]
fn case() {
  let _ = Node::RIGHTS.lt(Rights(1));
}

#[cfg(case_bytes_any)]
fn case() {
  let _ = Node::RAW.has(1);
}

#[cfg(case_no_eq)]
fn case(n: Node) {
  let _ = Node::NEXT.eq(n);
}

#[cfg(case_usize)]
fn case() -> PhantomData<<usize as Field>::Shape> {
  PhantomData
}

//! A model of the words for a field's layers: `nullable(list(as = C))` is `Nullable<List<C>>`, and the field's type is checked and read through one trait. A
//! pointer is a layer that no word names: it is looked through at every depth. No function of the trait has a receiver, so none is found by accident.
//!
//! case_wrong_word: E0277, "the words say"
//! case_list_for_set: E0277, "the words say"
//! case_too_deep: E0277, "the words say"
//! case_too_shallow: E0277, "the words say"
#![allow(clippy::all, unexpected_cfgs)]
#![allow(dead_code)]
use std::{collections::BTreeSet, marker::PhantomData, rc::Rc, sync::Arc};

// ================================================================= the layers
pub mod layers {
  /// One layer of a field's type: its kind, what is one step inside, and a shared look at it.
  pub trait Layer {
    type Kind: layer::Kind;
    type Inside: ?Sized;

    /// Calls `f` with each value inside, in order, until it returns `true`; says whether it did.
    fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a Self::Inside) -> bool) -> bool;
  }

  pub mod layer {
    pub trait Kind: super::sealed::Sealed {}

    pub enum Nullable {}

    pub enum List {}

    pub enum Set {}

    pub enum Map {}

    pub enum Pointer {}

    impl Kind for Nullable {}

    impl Kind for List {}

    impl Kind for Set {}

    impl Kind for Map {}

    impl Kind for Pointer {}
  }

  mod sealed {
    pub trait Sealed {}

    use super::layer::*;

    impl Sealed for Nullable {}

    impl Sealed for List {}

    impl Sealed for Set {}

    impl Sealed for Map {}

    impl Sealed for Pointer {}
  }

  macro_rules! holds { ($($(#[$c:meta])? [$($g:tt)*] $t:ty, $k:ident;)*) => { $(impl<$($g)*> Layer for $t { type Kind = layer::$k; type Inside = T;
        fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool { this.iter().any(f) } })* } }

  use std::{collections::BTreeSet, rc::Rc, sync::Arc};

  holds! { [T] Option<T>, Nullable; [T] [T], List; [T, const N: usize] [T; N], List; [T] Vec<T>, List; [T] BTreeSet<T>, Set; }

  macro_rules! pointers { ($($p:ident)*) => { $(impl<T: ?Sized> Layer for $p<T> { type Kind = layer::Pointer; type Inside = T;
        fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool { f(this) } })* } }

  pointers!(Box Rc Arc);
}

use layers::{Layer, layer};

// ================================================================= louver
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Cell<'a> {
  Null,
  Int(i64),
  Text(&'a str),
  List,
}

pub trait Scalar {
  type Value;

  fn lower(v: &Self::Value) -> Cell<'_>;
}

// ---- the words, as types: each is a shape by itself; it knows its core, and whether it can be null
pub struct Never;

pub struct Maybe;

pub struct Nullable<S>(PhantomData<fn() -> S>);

pub struct List<S>(PhantomData<fn() -> S>);

pub struct Set<S>(PhantomData<fn() -> S>);

pub trait Words {
  type Core;
  type Null;
}

impl<K: Scalar> Words for K {
  type Core = K;
  type Null = Never;
}

impl<S: Words<Null = Never>> Words for Nullable<S> {
  type Core = S::Core;
  type Null = Maybe;
}

impl<S: Words> Words for List<S> {
  type Core = List<S>;
  type Null = Never;
}

impl<S: Words> Words for Set<S> {
  type Core = Set<S>;
  type Null = Never;
}

// ---- reading a field of type `Self` as the words `S` say
pub struct Here;

pub struct In<H>(PhantomData<H>);

pub struct Through<H>(PhantomData<H>);

#[diagnostic::on_unimplemented(
  message = "the words say `{S}`, and the field, or this layer of it, is `{Self}`",
  label = "the words do not fit this type",
  note = "one word for each layer: `nullable(..)` for an `Option`, `list(..)`, `set(..)`, and `as = Codec` at the end; `Box`, `Rc` and `Arc` take no word"
)]
pub trait Read<S, How> {
  fn cell(this: &Self) -> Cell<'_>;

  fn each(_this: &Self, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl<V, K: Scalar<Value = V>> Read<K, Here> for V {
  fn cell(this: &Self) -> Cell<'_> {
    K::lower(this)
  }
}

impl<F: Layer<Kind = layer::Pointer> + ?Sized, S, H> Read<S, Through<H>> for F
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

impl<F: Layer<Kind = layer::Nullable> + ?Sized, S, H> Read<Nullable<S>, In<H>> for F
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

macro_rules! many { ($($w:ident)*) => { $(impl<F: Layer<Kind = layer::$w> + ?Sized, S, H> Read<$w<S>, In<H>> for F where F::Inside: Read<S, H> {
    fn cell(_: &Self) -> Cell<'_> { Cell::List }
    fn each(this: &Self, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> { Some(Layer::visit(this, &mut |v| f(Read::cell(v)))) }
})* } }

many!(List Set);

fn read<S, H>(field: &(impl Read<S, H> + ?Sized)) -> Cell<'_> {
  Read::cell(field)
}

fn all<S, H>(field: &(impl Read<S, H> + ?Sized)) -> Option<Vec<String>> {
  let mut seen = Vec::new();
  Read::each(field, &mut |c| {
    seen.push(format!("{c:?}"));
    false
  })
  .map(|_| seen)
}

// ================================================================= the user
pub struct Stamp(i64);

pub struct UnixNanos;

impl Scalar for UnixNanos {
  type Value = Stamp;

  fn lower(v: &Stamp) -> Cell<'_> {
    Cell::Int(v.0)
  }
}

impl Scalar for u8 {
  type Value = u8;

  fn lower(v: &u8) -> Cell<'_> {
    Cell::Int(*v as i64)
  }
}

type Maybe2<T> = Option<T>;

struct Row {
  a: Option<Stamp>,                // nullable(as = UnixNanos)
  b: Maybe2<Vec<Option<Stamp>>>,   // nullable(list(nullable(as = UnixNanos)))
  c: Option<Box<Vec<Arc<Stamp>>>>, // nullable(list(as = UnixNanos)): pointers at two depths
  d: Box<Stamp>,                   // as = UnixNanos
  e: BTreeSet<Box<u8>>,            // set(as = u8)
  f: [u8; 3],                      // list(as = u8)
  g: Rc<[Stamp]>,                  // list(as = UnixNanos)
}

// the token's types come from the words alone, so nothing has to be inferred in a signature
const _: PhantomData<(
  <Nullable<List<Nullable<UnixNanos>>> as Words>::Core,
  <Nullable<List<UnixNanos>> as Words>::Null,
)> = PhantomData::<(List<Nullable<UnixNanos>>, Maybe)>;

#[test]
fn laws() {
  let r = Row {
    a: Some(Stamp(1)),
    b: Some(vec![Some(Stamp(2)), None]),
    c: Some(Box::new(vec![Arc::new(Stamp(3))])),
    d: Box::new(Stamp(4)),
    e: [Box::new(6), Box::new(5)].into(),
    f: [7, 8, 9],
    g: Rc::new([Stamp(10)]),
  };
  assert_eq!(read::<Nullable<UnixNanos>, _>(&r.a), Cell::Int(1));
  assert_eq!(
    all::<Nullable<List<Nullable<UnixNanos>>>, _>(&r.b).unwrap(),
    ["Int(2)", "Null"]
  );
  assert_eq!(
    all::<Nullable<List<UnixNanos>>, _>(&r.c).unwrap(),
    ["Int(3)"]
  );
  assert_eq!(read::<UnixNanos, _>(&r.d), Cell::Int(4));
  assert_eq!(all::<Set<u8>, _>(&r.e).unwrap(), ["Int(5)", "Int(6)"]);
  assert_eq!(
    all::<List<u8>, _>(&r.f).unwrap(),
    ["Int(7)", "Int(8)", "Int(9)"]
  );
  assert_eq!(all::<List<UnixNanos>, _>(&r.g).unwrap(), ["Int(10)"]);
  let none: Option<Box<Vec<Arc<Stamp>>>> = None;
  assert_eq!(all::<Nullable<List<UnixNanos>>, _>(&none), None); // a null collection is not an empty one
  println!("seven fields read through their words, pointers at every depth");
}

#[cfg(case_wrong_word)]
fn bad(r: &Row) {
  read::<Nullable<UnixNanos>, _>(&r.g);
} // nullable(..) on a list

#[cfg(case_list_for_set)]
fn bad(r: &Row) {
  read::<List<u8>, _>(&r.e);
} // list(..) on a set

#[cfg(case_too_deep)]
fn bad(r: &Row) {
  read::<Nullable<List<UnixNanos>>, _>(&r.a);
} // one word too many

#[cfg(case_too_shallow)]
fn bad(r: &Row) {
  read::<Nullable<List<UnixNanos>>, _>(&r.b);
} // one word too few

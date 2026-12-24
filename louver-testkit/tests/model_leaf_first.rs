//! A model of the rule that the leaf is decided before a layer is peeled. `Vec<u8>` is a list, unless the member says `bytes`; a compact vector of `u8` is
//! bytes by its type. `Field` states the shape of a type and the way to read it, so a member without words needs no inference, and a generic entity has a
//! bound to write. Two ways to read one field are an error, and never a silent choice.
//!
//! case_map_is_nested: E0277, "the words say"
//! case_map_member: E0277
//! case_open_bytes: E0283
//! case_peel_references: E0119
//! case_text_as_list: E0277, "the words say"
#![allow(clippy::all, unexpected_cfgs)]
#![forbid(unsafe_code)]
#![allow(dead_code)]
use core::marker::PhantomData;

// ===================================================================================================== the layers, by their signatures
pub mod layers {
  pub mod layer {
    mod sealed {
      pub trait Sealed {}
    }

    pub trait Kind: sealed::Sealed + 'static {}

    macro_rules! kinds { ($($k:ident)*) => { $(pub enum $k {} impl sealed::Sealed for $k {} impl Kind for $k {})* } }

    kinds!(Nullable List Set Map Pointer);
  }

  /// A container, maps included: which kind of layer the type itself is.
  pub trait Layer {
    type Kind: layer::Kind;
  }

  /// A layer with one type inside.
  pub trait Nested: Layer {
    type Inside: ?Sized;

    /// Calls `f` with each value inside, in order, until it returns `true`; says whether it did.
    /// It has no receiver: `x.visit(..)` through a pointer would find the pointer's own layer.
    fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a Self::Inside) -> bool) -> bool;
  }

  /// A map.
  pub trait Keyed: Layer<Kind = layer::Map> {
    type Key: ?Sized;
    type Value: ?Sized;

    fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a Self::Key, &'a Self::Value) -> bool)
    -> bool;
  }

  macro_rules! nested { ($($kind:ident $t:ty, $inside:ty, [$($g:tt)*], $s:ident => $visit:expr;)*) => { $(
        impl<$($g)*> Layer for $t { type Kind = layer::$kind; }
        impl<$($g)*> Nested for $t { type Inside = $inside; fn visit<'a>($s: &'a Self, f: &mut dyn FnMut(&'a $inside) -> bool) -> bool { $visit(f) } }
    )* } }

  nested! {
      Nullable Option<T>, T, [T], s => |f| s.iter().any(f);
      List [T], T, [T], s => |f| s.iter().any(f);
      List [T; N], T, [T, const N: usize], s => |f| s.iter().any(f);
      Pointer &T, T, [T: ?Sized], s => |f: &mut dyn FnMut(&'a T) -> bool| f(s);
      Pointer &mut T, T, [T: ?Sized], s => |f: &mut dyn FnMut(&'a T) -> bool| f(s);
  }

  mod heap {
    use super::{Keyed, Layer, Nested, layer};
    use std::{
      boxed::Box,
      collections::{BTreeMap, BTreeSet},
      rc::Rc,
      sync::Arc,
      vec::Vec,
    };

    nested! {
        List Vec<T>, T, [T], s => |f| s.iter().any(f);
        Set BTreeSet<T>, T, [T], s => |f| s.iter().any(f);
        Pointer Box<T>, T, [T: ?Sized], s => |f: &mut dyn FnMut(&'a T) -> bool| f(s);
        Pointer Rc<T>, T, [T: ?Sized], s => |f: &mut dyn FnMut(&'a T) -> bool| f(s);
        Pointer Arc<T>, T, [T: ?Sized], s => |f: &mut dyn FnMut(&'a T) -> bool| f(s);
    }

    impl<K, V> Layer for BTreeMap<K, V> {
      type Kind = layer::Map;
    }

    impl<K, V> Keyed for BTreeMap<K, V> {
      type Key = K;
      type Value = V;

      fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a K, &'a V) -> bool) -> bool {
        this.iter().any(|(k, v)| f(k, v))
      }
    }
  }
}

use layers::Keyed;
use layers::{Nested, layer};

/// The shapes of a crate of compact vectors: `Bytes` is only an alias, so its layer says "a list of `u8`"; `Utf8Bytes` is a type of its own.
pub mod compact {
  use super::layers::{Layer, Nested, layer};

  pub struct Vec<T, const N: usize = 3>(pub [T; N]);

  pub type Bytes = Vec<u8>;

  pub struct Utf8Bytes(pub &'static str);

  impl<T, const N: usize> AsRef<[T]> for Vec<T, N> {
    fn as_ref(&self) -> &[T] {
      &self.0
    }
  }

  impl<T, const N: usize> Layer for Vec<T, N> {
    type Kind = layer::List;
  }

  impl<T, const N: usize> Nested for Vec<T, N> {
    type Inside = T;

    fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool {
      this.0.iter().any(f)
    }
  }
}

// ===================================================================================================== louver
#[derive(Debug, PartialEq)]
pub enum Cell<'a> {
  Null,
  Int(i128),
  Text(&'a str),
  Bytes(&'a [u8]),
  List,
}

/// `Packed` says how a compact vector of this kind reads: as a list, but as bytes for the octet, since `compact::Bytes` is that type.
pub trait Kind {
  type Packed<S>;
  type PackedHow<H>;
}

pub enum Number {}

pub enum Octet {}

pub enum Text {}

pub enum Raw {}

macro_rules! plain { ($($k:ident)*) => { $(impl Kind for $k { type Packed<S> = List<S>; type PackedHow<H> = In<H>; })* } }

plain!(Number Text Raw);

impl Kind for Octet {
  type Packed<S> = Octets;
  type PackedHow<H> = Run;
}

pub trait Scalar {
  type Value;
  type Kind: Kind;

  fn lower(v: &Self::Value) -> Cell<'_>;
}

impl Scalar for i64 {
  type Value = i64;
  type Kind = Number;

  fn lower(v: &i64) -> Cell<'_> {
    Cell::Int(*v as i128)
  }
}

impl Scalar for u8 {
  type Value = u8;
  type Kind = Octet;

  fn lower(v: &u8) -> Cell<'_> {
    Cell::Int(*v as i128)
  }
}

impl<'t> Scalar for &'t str {
  type Value = &'t str;
  type Kind = Text;

  fn lower<'a>(v: &'a &'t str) -> Cell<'a> {
    Cell::Text(v)
  }
}

impl Scalar for compact::Utf8Bytes {
  type Value = Self;
  type Kind = Text;

  fn lower(v: &Self) -> Cell<'_> {
    Cell::Text(v.0)
  }
}

pub struct Blob;

impl Scalar for Blob {
  type Value = compact::Bytes;
  type Kind = Raw;

  fn lower(v: &compact::Bytes) -> Cell<'_> {
    Cell::Bytes(v.as_ref())
  }
}

pub struct Nullable<S>(PhantomData<S>);

pub struct List<S>(PhantomData<S>);

pub struct Octets; // the word `bytes`

pub struct Chars; // a run of text: `str` behind a pointer

/// Step one, without a word: what the type says by itself. No impl looks at `Layer`.
#[diagnostic::on_unimplemented(
  message = "`{Self}` has no reading of its own",
  note = "give the member words, such as `#[louver(as = Codec)]`, or `skip` it; maps have no operators yet"
)]
pub trait Field {
  type Shape;
  type How;
  type Packed;
  type PackedHow;
}

macro_rules! field { ($([$($g:tt)*] $t:ty => $shape:ty, $how:ty;)*) => { $(impl<$($g)*> Field for $t { type Shape = $shape; type How = $how; type Packed = List<Self::Shape>; type PackedHow = In<Self::How>; })* } }

impl<K: Scalar<Value = K>> Field for K {
  type Shape = K;
  type How = Here;
  type Packed = <K::Kind as Kind>::Packed<K>;
  type PackedHow = <K::Kind as Kind>::PackedHow<Here>;
}

field! {
    [F: Field] Option<F> => Nullable<F::Shape>, In<F::How>; [F: Field] [F] => List<F::Shape>, In<F::How>; [F: Field, const N: usize] [F; N] => List<F::Shape>, In<F::How>;
    [F: Field, const N: usize] compact::Vec<F, N> => F::Packed, F::PackedHow; [] str => Chars, Run;
}

#[cfg(case_peel_references)]
impl<F: Field + ?Sized> Field for &F {
  type Shape = F::Shape;
  type How = Through<F::How>;
  type Packed = F::Packed;
  type PackedHow = Through<F::PackedHow>;
}

mod heap {
  use super::*;

  field! { [F: Field] Vec<F> => List<F::Shape>, In<F::How>; [F: Field] Box<[F]> => List<F::Shape>, Through<In<F::How>>; [] Box<str> => Chars, Through<Run>; } // `Box<F>` itself: E0119

  impl<F: Field + ?Sized> Field for std::sync::Arc<F> {
    type Shape = F::Shape;
    type How = Through<F::How>;
    type Packed = F::Packed;
    type PackedHow = Through<F::PackedHow>;
  }
}

/// Step two: walk the value along a shape that is already fixed. Only here is `Layer` asked, and a type has one `Kind`, so at
/// most one way fits.
pub struct Here;

pub struct Run;

pub struct In<H>(H);

pub struct Through<H>(H);

#[diagnostic::on_unimplemented(
  message = "the words say `{S}`, and the field, or this layer of it, is `{Self}`"
)]
pub trait Read<S, How> {
  fn cell(this: &Self) -> Cell<'_>;

  fn each(_this: &Self, _: &mut dyn FnMut(Cell<'_>)) {}
}

impl<V, K: Scalar<Value = V>> Read<K, Here> for V {
  fn cell(this: &Self) -> Cell<'_> {
    K::lower(this)
  }
}

impl Read<Chars, Run> for str {
  fn cell(this: &Self) -> Cell<'_> {
    Cell::Text(this)
  }
}

#[cfg(not(case_open_bytes))]
impl<F: Nested<Kind = layer::List, Inside = u8> + AsRef<[u8]> + ?Sized> Read<Octets, Run> for F {
  fn cell(this: &Self) -> Cell<'_> {
    Cell::Bytes(this.as_ref())
  }
}

#[cfg(case_open_bytes)]
impl<F: AsRef<[u8]> + ?Sized> Read<Octets, Run> for F {
  fn cell(this: &Self) -> Cell<'_> {
    Cell::Bytes(this.as_ref())
  }
}

impl<F: Nested<Kind = layer::Nullable>, S, H> Read<Nullable<S>, In<H>> for F
where
  F::Inside: Read<S, H>,
{
  fn cell(this: &Self) -> Cell<'_> {
    let mut out = Cell::Null;
    Nested::visit(this, &mut |v| {
      out = Read::cell(v);
      true
    });
    out
  }
}

impl<F: Nested<Kind = layer::List> + ?Sized, S, H> Read<List<S>, In<H>> for F
where
  F::Inside: Read<S, H>,
{
  fn cell(_: &Self) -> Cell<'_> {
    Cell::List
  }

  fn each(this: &Self, f: &mut dyn FnMut(Cell<'_>)) {
    Nested::visit(this, &mut |v| {
      f(Read::cell(v));
      false
    });
  }
}

impl<F: Nested<Kind = layer::Pointer>, S, H> Read<S, Through<H>> for F
where
  F::Inside: Read<S, H>,
{
  fn cell(this: &Self) -> Cell<'_> {
    let mut out = Cell::Null;
    Nested::visit(this, &mut |v| {
      out = Read::cell(v);
      true
    });
    out
  }

  fn each(this: &Self, f: &mut dyn FnMut(Cell<'_>)) {
    Nested::visit(this, &mut |v| {
      Read::each(v, f);
      true
    });
  }
}

/// What the derive emits for a member with words: the shape is spelled, the way there inferred.
fn cell<S, H>(field: &(impl Read<S, H> + ?Sized)) -> Cell<'_> {
  Read::cell(field)
}

fn each<S, H>(field: &(impl Read<S, H> + ?Sized), f: &mut dyn FnMut(Cell<'_>)) {
  Read::each(field, f)
}

/// And for a member without: nothing is inferred.
fn natural<F: Field + Read<F::Shape, F::How> + ?Sized>(field: &F) -> Cell<'_> {
  <F as Read<F::Shape, F::How>>::cell(field)
}

/// A generic entity gets its `Row`: for a type parameter there would be nothing to infer `How` from.
pub trait Row {
  fn cell(&self, member: u16) -> Cell<'_>;
}

pub struct Envelope<T> {
  body: T,
  items: Vec<T>,
  packed: compact::Vec<T>,
}

impl<T> Row for Envelope<T>
where
  T: Field + Read<T::Shape, T::How>,
  compact::Vec<T>: Read<<compact::Vec<T> as Field>::Shape, <compact::Vec<T> as Field>::How>,
{
  fn cell(&self, m: u16) -> Cell<'_> {
    match m {
      0 => natural(&self.body),
      1 => natural(&self.items),
      _ => natural(&self.packed),
    }
  }
}

// without a heap: text, `compact::Bytes` by its type, and the word `bytes` on an array and behind a pointer
fn leaves<'a>(
  a: &'a &'a str,
  b: &'a compact::Utf8Bytes,
  c: &'a compact::Bytes,
  d: &'a [u8; 3],
  e: &'a &'a [u8],
) -> [Cell<'a>; 6] {
  [
    cell::<<&str as Field>::Shape, _>(a),
    cell::<<compact::Utf8Bytes as Field>::Shape, _>(b),
    cell::<<compact::Bytes as Field>::Shape, _>(c),
    cell::<Octets, _>(d),
    cell::<Octets, _>(e),
    cell::<Blob, _>(c),
  ] // the last by the word `as = Blob`
}

#[test]
fn laws() {
  use std::{collections::BTreeMap, sync::Arc};
  const B: Cell<'static> = Cell::Bytes(&[1, 2, 3]);
  assert_eq!(
    leaves(
      &"ab",
      &compact::Utf8Bytes("cd"),
      &compact::Vec([1, 2, 3]),
      &[1, 2, 3],
      &&[1u8, 2, 3][..]
    ),
    [Cell::Text("ab"), Cell::Text("cd"), B, B, B, B]
  );
  macro_rules! leak {
    ($t:ty, $v:expr) => {{
      let v: $t = $v;
      let v: &'static $t = Box::leak(Box::new(v));
      v
    }};
  }

  macro_rules! natural {
    ($t:ty, $v:expr) => {
      cell::<<$t as Field>::Shape, _>(leak!($t, $v))
    };
  }
  // no label: std's sequences of `u8` are lists of numbers, behind any pointer too
  assert_eq!(
    [
      natural!(Vec<u8>, vec![1, 2, 3]),
      natural!([u8; 3], [1, 2, 3]),
      natural!(Box<[u8]>, Box::new([1, 2, 3])),
      natural!(Arc<Vec<u8>>, Arc::new(vec![1, 2, 3]))
    ],
    [const { Cell::List }; 4]
  );
  // the label `bytes`, inside a layer word as well
  assert_eq!(
    [
      cell::<Octets, _>(leak!(Vec<u8>, vec![1, 2, 3])),
      cell::<Octets, _>(leak!(Box<[u8]>, Box::new([1, 2, 3]))),
      cell::<Octets, _>(leak!(Arc<Vec<u8>>, Arc::new(vec![1, 2, 3]))),
      cell::<Nullable<Octets>, _>(leak!(Option<Vec<u8>>, Some(vec![1, 2, 3])))
    ],
    [B; 4]
  );
  // a compact vector of octets: bytes by its type, at a generic position too, where std's stays a list
  struct Page<T> {
    std: Vec<T>,
    packed: compact::Vec<T>,
  }

  fn page<T: Field, A, C>(p: &Page<T>) -> [Cell<'_>; 2]
  where
    Vec<T>: Field + Read<<Vec<T> as Field>::Shape, A>,
    compact::Vec<T>: Field + Read<<compact::Vec<T> as Field>::Shape, C>,
  {
    [
      cell::<<Vec<T> as Field>::Shape, _>(&p.std),
      cell::<<compact::Vec<T> as Field>::Shape, _>(&p.packed),
    ]
  }
  assert_eq!(
    page(leak!(
      Page<u8>,
      Page {
        std: vec![1, 2, 3],
        packed: compact::Vec([1, 2, 3])
      }
    )),
    [Cell::List, B]
  );
  assert_eq!(
    page(leak!(
      Page<i64>,
      Page {
        std: vec![1],
        packed: compact::Vec([1, 2, 3])
      }
    )),
    [Cell::List, Cell::List]
  );
  assert_eq!(
    natural!(
      Arc<Option<Arc<compact::Bytes>>>,
      Arc::new(Some(Arc::new(compact::Vec([1, 2, 3]))))
    ),
    B
  );
  // text behind pointers is text
  assert_eq!(
    [
      natural!(Box<str>, "ab".into()),
      natural!(Arc<str>, "ab".into()),
      natural!(Arc<&'static str>, Arc::new("ab")),
      natural!(Option<&'static str>, None)
    ],
    [
      Cell::Text("ab"),
      Cell::Text("ab"),
      Cell::Text("ab"),
      Cell::Null
    ]
  );
  // a list of blobs is one list, not two; and the word `list` wins over what `compact::Bytes` is by its type
  let mut seen = vec![];
  each::<<Vec<compact::Bytes> as Field>::Shape, _>(&vec![compact::Vec([1, 2, 3])], &mut |c| {
    seen.push(format!("{c:?}"))
  });
  each::<List<Octets>, _>(&vec![vec![4u8]], &mut |c| seen.push(format!("{c:?}"))); // `list(bytes)` on a `Vec<Vec<u8>>`
  each::<List<u8>, _>(&compact::Vec([7u8, 8, 9]), &mut |c| {
    seen.push(format!("{c:?}"))
  });
  each::<<Vec<u8> as Field>::Shape, _>(&vec![5u8, 6], &mut |c| seen.push(format!("{c:?}")));
  assert_eq!(
    seen,
    [
      "Bytes([1, 2, 3])",
      "Bytes([4])",
      "Int(7)",
      "Int(8)",
      "Int(9)",
      "Int(5)",
      "Int(6)"
    ]
  );
  let mut pairs = 0;
  Keyed::visit(&BTreeMap::from([("a", 1), ("b", 2)]), &mut |_, v| {
    pairs += v;
    false
  });
  assert_eq!(pairs, 3);
  // the same table with nothing left to infer, and a generic entity: `compact::Vec<T>` is bytes for `T = u8`, a list for others
  assert_eq!(
    (
      natural(&"ab"),
      natural(&Box::<str>::from("ab")),
      natural(&Arc::new("ab")),
      natural(&Arc::new(Some(Arc::new(compact::Vec([1u8, 2, 3])))))
    ),
    (Cell::Text("ab"), Cell::Text("ab"), Cell::Text("ab"), B)
  );
  assert_eq!(
    [
      natural(&vec![1u8]),
      natural(&[1u8]),
      natural(&Box::<[u8]>::from([1u8])),
      natural(&Arc::new(vec![1u8]))
    ],
    [const { Cell::List }; 4]
  );
  let (bytes, words) = (
    Envelope {
      body: 1u8,
      items: vec![2u8],
      packed: compact::Vec([1u8, 2, 3]),
    },
    Envelope {
      body: Some("ab"),
      items: vec![None],
      packed: compact::Vec([Some("ab"), None, None]),
    },
  );
  assert_eq!(
    [
      Row::cell(&bytes, 0),
      Row::cell(&bytes, 1),
      Row::cell(&bytes, 2)
    ],
    [Cell::Int(1), Cell::List, B]
  );
  assert_eq!(
    [
      Row::cell(&words, 0),
      Row::cell(&words, 1),
      Row::cell(&words, 2)
    ],
    [Cell::Text("ab"), Cell::List, Cell::List]
  );
  let mut lent = vec![1u8, 2, 3];
  assert_eq!(cell::<Octets, _>(&&mut lent), B); // `&mut T` is a pointer too
  println!("a leaf is never peeled, a label wins, and every field has one way to be read");
}

#[cfg(case_text_as_list)]
fn case(v: &&'static str) -> Cell<'static> {
  cell::<List<u8>, _>(*v);
  Cell::Null
}

#[cfg(case_map_member)]
fn case(v: &std::collections::BTreeMap<u8, u8>) {
  cell::<<std::collections::BTreeMap<u8, u8> as Field>::Shape, _>(v);
}

#[cfg(case_map_is_nested)]
fn case(v: &std::collections::BTreeMap<u8, u8>) {
  each::<List<u8>, _>(v, &mut |_| {});
}

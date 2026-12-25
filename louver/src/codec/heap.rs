use super::*;
use crate::{LiftIn, OutOfMemory};
use core::marker::PhantomData;
use packvec::{Bytes, TryReserveError, Utf8Bytes};
use std::{
  alloc::{Allocator, Global},
  string::String,
};

#[cfg(test)]
mod tests;

impl Scalar for String {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Textual;

  fn lower(v: &Self) -> &str {
    v
  }
}

impl LiftIn<Global> for String {
  fn lift_in(v: ValueRef<'_>, _: &Global) -> Result<Self, BadValue> {
    if let ValueRef::Text(v) = v {
      let mut out = Self::new();
      out.try_reserve_exact(v.len()).map_err(|_| OutOfMemory)?;
      out.push_str(v);
      Ok(out)
    } else {
      Err(other(KindName::Text, v))
    }
  }
}

/// packvec refuses what a target cannot share, and what the memory has no room for.
fn kept<T>(v: Result<T, TryReserveError>) -> Result<T, BadValue> {
  v.map_err(|why| match why {
    TryReserveError::Bounded(_) => BadValue::Range,
    _ => BadValue::OutOfMemory,
  })
}

impl<A: Allocator> Scalar for Utf8Bytes<A> {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Textual;

  fn lower(v: &Self) -> &str {
    v.as_str()
  }
}

impl<A: Allocator + Clone> LiftIn<A> for Utf8Bytes<A> {
  /// On a target without pointer-wide atomics packvec keeps no more than lies in the handle, 30
  /// bytes where a pointer has 64 bits and 14 where it has 32, unless its feature
  /// `extra-platforms` is on. A longer text is [`BadValue::Range`] there, though nothing is wrong
  /// with it. `String` has no such limit.
  fn lift_in(v: ValueRef<'_>, alloc: &A) -> Result<Self, BadValue> {
    let ValueRef::Text(v) = v else {
      return Err(other(KindName::Text, v));
    };
    kept(Self::try_copy_from_str_in(v, alloc.clone()))
  }
}

/// Bytes as one value, kept in packvec's `Bytes`.
///
/// On a target without pointer-wide atomics packvec keeps no more than lies in the handle, 30 bytes
/// where a pointer has 64 bits and 14 where it has 32, unless its feature `extra-platforms` is on.
/// Longer ones are [`BadValue::Range`] there, though nothing is wrong with them.
pub struct Blob<A = Global>(PhantomData<fn() -> A>);

impl<A: Allocator> Scalar for Blob<A> {
  type Value = Bytes<A>;
  type Kind = kind::Bytes;
  type Ops = ops::Ordered;

  fn lower(v: &Bytes<A>) -> &[u8] {
    v.as_ref()
  }
}

impl<A: Allocator + Clone> LiftIn<A> for Blob<A> {
  /// Long bytes are [`BadValue::Range`] on some targets: see [`Blob`].
  fn lift_in(v: ValueRef<'_>, alloc: &A) -> Result<Bytes<A>, BadValue> {
    let ValueRef::Bytes(v) = v else {
      return Err(other(KindName::Bytes, v));
    };
    kept(Bytes::try_copy_from_slice_in(v, alloc.clone()))
  }
}

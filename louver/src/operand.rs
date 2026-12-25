//! A value that is kept: what a filter compares with, or what a page token held.
use crate::{Nanos, NumberBuf, OutOfMemory, ValueRef};
use core::{cmp::Ordering, fmt};
use packvec::{BytesMut, Utf8BytesMut};
use std::alloc::{Allocator, Global};

/// A short text, and a short number, lies in the value itself. A longer one is one block of `A`.
#[derive(Clone)]
pub(crate) enum Operand<A: Allocator = Global> {
  Bool(bool),
  Number(NumberBuf<A>),
  Float(f64),
  Text(Utf8BytesMut<A>),
  Bytes(BytesMut<A>),
  Time(Nanos),
}

impl Operand {
  /// How many bytes that value counts for, against the limits. It is the size of what is kept, and
  /// so is known before there is memory for it.
  pub(crate) fn len_of(v: ValueRef<'_>) -> usize {
    match v {
      ValueRef::Bool(_) => 1,
      ValueRef::Number(v) => v.len(),
      ValueRef::Float(_) => 8,
      ValueRef::Text(v) => v.len(),
      ValueRef::Bytes(v) => v.len(),
      ValueRef::Time(_) => 16,
    }
  }
}

impl<A: Allocator> Operand<A> {
  pub(crate) fn get(&self) -> ValueRef<'_> {
    match self {
      Self::Bool(v) => ValueRef::Bool(*v),
      Self::Number(v) => ValueRef::Number(v.as_number()),
      Self::Float(v) => ValueRef::Float(*v),
      Self::Text(v) => ValueRef::Text(v.as_str()),
      Self::Bytes(v) => ValueRef::Bytes(v.as_ref()),
      Self::Time(v) => ValueRef::Time(*v),
    }
  }

  /// That value, kept in `alloc`.
  pub(crate) fn keep(v: ValueRef<'_>, alloc: &A) -> Result<Self, OutOfMemory>
  where
    A: Clone,
  {
    Ok(match v {
      ValueRef::Bool(v) => Self::Bool(v),
      ValueRef::Number(v) => Self::Number(NumberBuf::copy_in(v, alloc.clone())?),
      ValueRef::Float(v) => Self::Float(v),
      ValueRef::Text(v) => {
        Self::Text(Utf8BytesMut::try_copy_from_str_in(v, alloc.clone()).map_err(|_| OutOfMemory)?)
      }
      ValueRef::Bytes(v) => {
        Self::Bytes(BytesMut::try_copy_from_slice_in(v, alloc.clone()).map_err(|_| OutOfMemory)?)
      }
      ValueRef::Time(v) => Self::Time(v),
    })
  }

  /// The same in another memory. `clone` ends the process where there is no room.
  pub(crate) fn copy_in<B: Allocator + Clone>(&self, alloc: &B) -> Result<Operand<B>, OutOfMemory> {
    Operand::keep(self.get(), alloc)
  }
}

/// Two of one member are of one kind. Others are level: nobody compares them.
impl<A: Allocator> Ord for Operand<A> {
  fn cmp(&self, other: &Self) -> Ordering {
    self
      .get()
      .partial_cmp(&other.get())
      .unwrap_or(Ordering::Equal)
  }
}

impl<A: Allocator> PartialOrd for Operand<A> {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

impl<A: Allocator> PartialEq for Operand<A> {
  fn eq(&self, other: &Self) -> bool {
    self.cmp(other) == Ordering::Equal
  }
}

impl<A: Allocator> Eq for Operand<A> {}

/// It shows no value: an operand may be a secret.
impl<A: Allocator> fmt::Debug for Operand<A> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.get().fmt(f)
  }
}

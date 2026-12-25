//! A value that is kept: what a filter compares with, or what a page token held.
use crate::{Nanos, NumberBuf, OutOfMemory, ValueRef};
use core::{cmp::Ordering, fmt};
use packvec::{BytesMut, Utf8BytesMut};

/// A short text, and a short number, lies in the value itself.
#[derive(Clone)]
pub(crate) enum Operand {
  Bool(bool),
  Number(NumberBuf),
  Float(f64),
  Text(Utf8BytesMut),
  Bytes(BytesMut),
  Time(Nanos),
}

impl Operand {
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

  /// That value, kept.
  pub(crate) fn keep(v: ValueRef<'_>) -> Result<Self, OutOfMemory> {
    Ok(match v {
      ValueRef::Bool(v) => Self::Bool(v),
      ValueRef::Number(v) => Self::Number(NumberBuf::try_from(v)?),
      ValueRef::Float(v) => Self::Float(v),
      ValueRef::Text(v) => Self::Text(Utf8BytesMut::try_copy_from_str(v).map_err(|_| OutOfMemory)?),
      ValueRef::Bytes(v) => Self::Bytes(BytesMut::try_copy_from_slice(v).map_err(|_| OutOfMemory)?),
      ValueRef::Time(v) => Self::Time(v),
    })
  }

  /// The same once more. `clone` ends the process where there is no room.
  pub(crate) fn copy(&self) -> Result<Self, OutOfMemory> {
    Self::keep(self.get())
  }
}

/// Two of one member are of one kind. Others are level: nobody compares them.
impl Ord for Operand {
  fn cmp(&self, other: &Self) -> Ordering {
    self
      .get()
      .partial_cmp(&other.get())
      .unwrap_or(Ordering::Equal)
  }
}

impl PartialOrd for Operand {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

impl PartialEq for Operand {
  fn eq(&self, other: &Self) -> bool {
    self.cmp(other) == Ordering::Equal
  }
}

impl Eq for Operand {}

/// It shows no value: an operand may be a secret.
impl fmt::Debug for Operand {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.get().fmt(f)
  }
}

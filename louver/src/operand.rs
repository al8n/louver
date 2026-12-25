//! A value that is kept: what a filter compares with, or what a page token held.
use crate::{Nanos, NumberBuf, OutOfMemory, ValueRef};
use core::{cmp::Ordering, fmt};
use packvec::{Bytes, Utf8Bytes};
use std::{
  alloc::{Layout, handle_alloc_error},
  string::String,
  vec::Vec,
};

#[derive(Clone)]
pub(crate) enum Operand {
  Bool(bool),
  Number(NumberBuf),
  Float(f64),
  Text(Utf8Bytes),
  Bytes(Bytes),
  Time(Nanos),
  /// One that packvec refuses: it is long, and the target has no pointer-wide atomics to share its
  /// storage by.
  LongText(String),
  LongBytes(Vec<u8>),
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
      Self::LongText(v) => ValueRef::Text(v),
      Self::LongBytes(v) => ValueRef::Bytes(v),
    }
  }

  /// How many bytes it counts for, against the limits.
  pub(crate) fn len(&self) -> usize {
    match self {
      Self::Bool(_) => 1,
      Self::Number(v) => v.len(),
      Self::Float(_) => 8,
      Self::Time(_) => 16,
      Self::Text(v) => v.as_str().len(),
      Self::Bytes(v) => AsRef::<[u8]>::as_ref(v).len(),
      Self::LongText(v) => v.len(),
      Self::LongBytes(v) => v.len(),
    }
  }
}

impl From<ValueRef<'_>> for Operand {
  fn from(v: ValueRef<'_>) -> Self {
    match v {
      ValueRef::Bool(v) => Self::Bool(v),
      // no room for it ends the process, as it does for the text and the bytes below
      ValueRef::Number(v) => match NumberBuf::try_from(v) {
        Ok(v) => Self::Number(v),
        Err(OutOfMemory) => handle_alloc_error(Layout::new::<NumberBuf>()),
      },
      ValueRef::Float(v) => Self::Float(v),
      ValueRef::Text(v) => match Utf8Bytes::try_copy_from_str(v) {
        Ok(v) => Self::Text(v),
        Err(_) => Self::LongText(v.into()),
      },
      ValueRef::Bytes(v) => match Bytes::try_copy_from_slice(v) {
        Ok(v) => Self::Bytes(v),
        Err(_) => Self::LongBytes(v.into()),
      },
      ValueRef::Time(v) => Self::Time(v),
    }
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

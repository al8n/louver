use super::*;
use packvec::{Bytes, Utf8Bytes};
use std::string::String;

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

impl Lift for String {
  fn lift(v: ValueRef<'_>) -> Result<Self, BadValue> {
    if let ValueRef::Text(v) = v {
      Ok(v.into())
    } else {
      Err(other(KindName::Text, v))
    }
  }
}

impl Scalar for Utf8Bytes {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Textual;

  fn lower(v: &Self) -> &str {
    v.as_str()
  }
}

impl Lift for Utf8Bytes {
  /// On a target without pointer-wide atomics packvec keeps no more than lies in the handle, 30
  /// bytes where a pointer has 64 bits and 14 where it has 32, unless its feature
  /// `extra-platforms` is on. A longer text is [`BadValue::Range`] there, though nothing is wrong
  /// with it. `String` has no such limit.
  fn lift(v: ValueRef<'_>) -> Result<Self, BadValue> {
    let ValueRef::Text(v) = v else {
      return Err(other(KindName::Text, v));
    };
    Self::try_copy_from_str(v).map_err(|_| BadValue::Range)
  }
}

/// Bytes as one value, kept in packvec's `Bytes`.
///
/// On a target without pointer-wide atomics packvec keeps no more than lies in the handle, 30 bytes
/// where a pointer has 64 bits and 14 where it has 32, unless its feature `extra-platforms` is on.
/// Longer ones are [`BadValue::Range`] there, though nothing is wrong with them.
#[derive(Clone, Copy, Debug)]
pub enum Blob {}

impl Scalar for Blob {
  type Value = Bytes;
  type Kind = kind::Bytes;
  type Ops = ops::Ordered;

  fn lower(v: &Bytes) -> &[u8] {
    v.as_ref()
  }
}

impl Lift for Blob {
  /// Long bytes are [`BadValue::Range`] on some targets: see [`Blob`].
  fn lift(v: ValueRef<'_>) -> Result<Bytes, BadValue> {
    let ValueRef::Bytes(v) = v else {
      return Err(other(KindName::Bytes, v));
    };
    Bytes::try_copy_from_slice(v).map_err(|_| BadValue::Range)
  }
}

use crate::{EnumMeta, KindName, Number};
use core::{cmp::Ordering, fmt};
use vitrina::View;

#[cfg(test)]
mod tests;

/// An instant: nanoseconds since 1970, without a zone and without leap seconds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy)]
pub struct Nanos(
  /// The nanoseconds.
  #[view(get(const, rename = get))]
  i128,
);

impl Nanos {
  /// That many nanoseconds after 1970, or before it.
  pub const fn new(v: i128) -> Self {
    Self(v)
  }
}

/// It shows no value: an operand may be a secret.
impl fmt::Debug for Nanos {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("Nanos(..)")
  }
}

/// A value as memory and every backend see it, borrowed.
///
/// Two are compared by value: numbers whatever their width and scale, -0.0 as 0.0, NaN as itself
/// and above every other float, text and bytes by their bytes. Values of two kinds are neither
/// equal nor ordered.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum ValueRef<'a> {
  /// A bool.
  Bool(bool),
  /// An integer or a decimal.
  Number(Number<'a>),
  /// A float.
  Float(f64),
  /// Text.
  Text(&'a str),
  /// Bytes.
  Bytes(&'a [u8]),
  /// An instant.
  Time(Nanos),
}

impl ValueRef<'_> {
  /// Its kind.
  pub const fn kind(&self) -> KindName {
    match self {
      Self::Bool(_) => KindName::Bool,
      Self::Number(_) => KindName::Number,
      Self::Float(_) => KindName::Float,
      Self::Text(_) => KindName::Text,
      Self::Bytes(_) => KindName::Bytes,
      Self::Time(_) => KindName::Time,
    }
  }
}

impl PartialOrd for ValueRef<'_> {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(match (self, other) {
      (Self::Bool(a), Self::Bool(b)) => a.cmp(b),
      (Self::Number(a), Self::Number(b)) => a.cmp(b),
      (Self::Float(a), Self::Float(b)) => a
        .partial_cmp(b)
        .unwrap_or_else(|| a.is_nan().cmp(&b.is_nan())),
      (Self::Text(a), Self::Text(b)) => a.cmp(b),
      (Self::Bytes(a), Self::Bytes(b)) => a.cmp(b),
      (Self::Time(a), Self::Time(b)) => a.cmp(b),
      _ => return None,
    })
  }
}

impl PartialEq for ValueRef<'_> {
  fn eq(&self, other: &Self) -> bool {
    self.partial_cmp(other) == Some(Ordering::Equal)
  }
}

impl Eq for ValueRef<'_> {}

impl fmt::Debug for ValueRef<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Bool(_) => "Bool(..)",
      Self::Number(_) => "Number(..)",
      Self::Float(_) => "Float(..)",
      Self::Text(_) => "Text(..)",
      Self::Bytes(_) => "Bytes(..)",
      Self::Time(_) => "Time(..)",
    })
  }
}

impl From<bool> for ValueRef<'_> {
  fn from(v: bool) -> Self {
    Self::Bool(v)
  }
}

impl<'a> From<Number<'a>> for ValueRef<'a> {
  fn from(v: Number<'a>) -> Self {
    Self::Number(v)
  }
}

impl From<u8> for ValueRef<'_> {
  fn from(v: u8) -> Self {
    Self::Number(Number::int(v as i128))
  }
}

impl From<f64> for ValueRef<'_> {
  fn from(v: f64) -> Self {
    Self::Float(v)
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

impl From<Nanos> for ValueRef<'_> {
  fn from(v: Nanos) -> Self {
    Self::Time(v)
  }
}

/// Why a value is none of a type's. It says what was wanted, and never the value.
#[vitrina::variants(prefix = Bad, view(view = copy, new(const), get(const)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum BadValue {
  /// Another kind than the type's.
  Kind {
    /// The type's.
    want: KindName,
    /// The value's.
    got: KindName,
  },
  /// A number, or a length, outside what the type holds.
  Range,
  /// A number finer than the type's, which would have to be rounded.
  Finer,
  /// A name or a number that a closed enum does not have.
  Unknown(&'static EnumMeta),
  /// The right kind in another form than this one.
  Form(&'static str),
  /// Nothing is wrong with it: the memory in which it was to be made had no room left.
  OutOfMemory,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<crate::OutOfMemory> for BadValue {
  fn from(_: crate::OutOfMemory) -> Self {
    Self::OutOfMemory
  }
}

impl fmt::Display for BadValue {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Kind(BadKind { want, got }) => write!(f, "{want} is wanted, and this is {got}"),
      Self::Range => f.write_str("outside what the type holds"),
      Self::Finer => f.write_str("finer than the type holds"),
      Self::Unknown(of) => {
        write!(f, "no value of `{}`, which has ", of.name())?;
        for (i, v) in of.values().iter().enumerate() {
          write!(f, "{}`{}`", if i > 0 { ", " } else { "" }, v.name())?
        }
        Ok(())
      }
      Self::Form(want) => write!(f, "{want} is wanted"),
      Self::OutOfMemory => f.write_str("no memory was left for it"),
    }
  }
}

impl core::error::Error for BadValue {}

/// A value that has no form in its column: one that an enum, stored by name, holds as a number it
/// does not know. The message names the number, and `Debug` does not.
#[derive(Clone, Copy, PartialEq, Eq, View)]
#[view(view = copy, get(const))]
pub struct Unstorable {
  /// The enum's name.
  of: &'static str,
  /// The number.
  number: u32,
}

impl Unstorable {
  /// The enum's name, and the number.
  pub const fn new(of: &'static str, number: u32) -> Self {
    Self { of, number }
  }
}

impl fmt::Debug for Unstorable {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("Unstorable")
      .field("of", &self.of)
      .finish_non_exhaustive()
  }
}

impl fmt::Display for Unstorable {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(
      f,
      "`{}` is stored by name, and its unknown value {} has none",
      self.of, self.number
    )
  }
}

impl core::error::Error for Unstorable {}

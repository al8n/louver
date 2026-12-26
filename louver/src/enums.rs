//! How an enum is stored, and what it makes of a value it does not know.
use crate::{BadKind, BadValue, KindName, Length, ValueRef};
use core::fmt;
use vitrina::View;

#[cfg(test)]
mod tests;

/// A value of an enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, View)]
#[view(view = copy, get(const))]
pub struct EnumValue {
  /// Its name.
  name: &'static str,
  /// Its earlier names.
  #[view(with(const))]
  was: &'static [&'static str],
  /// Its number.
  #[view(option, with(const), skip(ref, ref_mut))]
  number: Option<u32>,
}

impl EnumValue {
  /// A value that has a name alone.
  pub const fn new(name: &'static str) -> Self {
    Self {
      name,
      was: &[],
      number: None,
    }
  }
}

/// An enum's names and numbers, and which of them its column holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, View)]
#[view(get(const))]
pub struct EnumMeta {
  /// Its name.
  name: &'static str,
  /// Its earlier names.
  #[view(with(const))]
  was: &'static [&'static str],
  /// Whether its column holds numbers.
  #[view(get(rename = is_by_number))]
  by_number: bool,
  /// Whether it has a catch-all.
  #[view(get(rename = is_open))]
  open: bool,
  /// Whether that holds any name.
  #[view(get(rename = holds_names, vis = pub(crate), attrs(cfg(any(feature = "std", feature = "alloc")))))]
  free: bool,
  /// Its values, in the order of the type.
  values: &'static [EnumValue],
}

impl EnumMeta {
  /// Stored by name. No value is called [`NO_NAME`].
  ///
  /// The names differ, and without a catch-all they differ in more than ASCII case. Nothing here
  /// looks: that costs the square of their count in every compilation. Of two alike the first is
  /// read, and the second never.
  pub const fn by_name(name: &'static str, values: &'static [EnumValue]) -> Self {
    let mut i = 0;
    while i < values.len() {
      assert!(
        !matches!(values[i].name.as_bytes(), [0]),
        "no value may be called `NO_NAME`: it stands for one without a stored form"
      );
      i += 1
    }
    Self {
      name,
      was: &[],
      by_number: false,
      open: false,
      free: false,
      values,
    }
  }

  /// Stored by number: each value has one, and no two the same; the names differ as well. Nothing
  /// here looks for a twin: of two alike the first is read, and the second never.
  pub const fn by_number(name: &'static str, values: &'static [EnumValue]) -> Self {
    let mut i = 0;
    while i < values.len() {
      assert!(
        values[i].number.is_some(),
        "an enum that is stored by number has one for each value"
      );
      i += 1
    }
    Self {
      name,
      was: &[],
      by_number: true,
      open: false,
      free: false,
      values,
    }
  }

  /// With a catch-all, which holds a `T`, for what it does not know.
  #[must_use]
  pub const fn with_unknown<T: Unknown>(mut self) -> Self {
    self.open = true;
    self.free = T::FREE;
    self
  }

  /// How long the text in its column can be. Unstated by number, and where a catch-all holds any
  /// name.
  pub const fn length(&self) -> Length {
    if self.by_number || self.free {
      return Length::UNSTATED;
    }
    let (mut i, mut most) = (0, 0);
    while i < self.values.len() {
      let n = self.values[i].name.len();
      if n > most {
        most = n
      }
      i += 1
    }
    Length::at_most(most as u32)
  }

  /// What a stored value means: exactly, by number or by name as the enum is stored.
  pub fn lift<'a>(&'static self, v: ValueRef<'a>) -> Result<Meant<'a>, BadValue> {
    self.meant(v, false)
  }

  /// What an input means: by its name too, and that in any ASCII case.
  ///
  /// Where a catch-all holds names it is read exactly: `Done` is a name of its own there, and were it
  /// read as `done`, no input could reach the rows that hold `Done`. A catch-all of numbers holds no
  /// name, so nothing else can be meant.
  pub fn read<'a>(&'static self, v: ValueRef<'a>) -> Result<Meant<'a>, BadValue> {
    self.meant(v, true)
  }

  fn meant<'a>(&'static self, v: ValueRef<'a>, wide: bool) -> Result<Meant<'a>, BadValue> {
    let unknown = BadValue::Unknown(self);
    match v {
      ValueRef::Text(name) if wide || !self.by_number => {
        let exact = self.values.iter().position(|v| v.name == name);
        let folded = || {
          self
            .values
            .iter()
            .position(|v| wide && !self.free && v.name.eq_ignore_ascii_case(name))
        };
        match exact.or_else(folded) {
          Some(i) => Ok(Meant::Value(i)),
          None if self.free && !self.by_number => Ok(Meant::Unknown(Held::Name(name))),
          None => Err(unknown),
        }
      }
      ValueRef::Number(n) if self.by_number => {
        let number = n.whole().and_then(|n| match n {
          (false, n) => u32::try_from(n).map_err(|_| BadValue::Range),
          _ => Err(BadValue::Range),
        });
        match number {
          Ok(n) => match self.values.iter().position(|v| v.number == Some(n)) {
            Some(i) => Ok(Meant::Value(i)),
            None if self.open => Ok(Meant::Unknown(Held::Number(n))),
            None => Err(unknown),
          },
          Err(why) => Err(if self.open { why } else { unknown }),
        }
      }
      _ => {
        let want = if self.by_number {
          KindName::Number
        } else {
          KindName::Text
        };
        Err(BadValue::Kind(BadKind::new(want, v.kind())))
      }
    }
  }
}

/// What a value means to an enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meant<'a> {
  /// The value at that place.
  Value(usize),
  /// One that it does not know, of the sort that its catch-all holds.
  Unknown(Held<'a>),
}

/// What a catch-all holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Held<'a> {
  /// A number.
  Number(u32),
  /// A name.
  Name(&'a str),
}

/// It shows no value: this one may come from an input.
impl fmt::Debug for Held<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Number(_) => "Number(..)",
      Self::Name(_) => "Name(..)",
    })
  }
}

/// The text of a value without a stored form, in memory: no value has that name, so such a value
/// differs from every other. Only a number in a catch-all has no form; where a catch-all holds
/// names, this is a name like any other.
pub const NO_NAME: &str = "\0";

/// A type that a catch-all may hold.
#[diagnostic::on_unimplemented(
  message = "a catch-all cannot hold `{Self}`",
  note = "let it hold a `u32`, or a text that owns its name"
)]
pub trait Unknown: Sized {
  /// Whether it holds names, so that the enum has no longest one.
  const FREE: bool = false;

  /// What it holds.
  fn held(&self) -> Held<'_>;
}

/// A type that a catch-all may hold in an enum whose values are made in the memory of `A`.
#[diagnostic::on_unimplemented(
  message = "a catch-all of `{Self}` cannot be made in the memory of `{A}`",
  note = "`String` lives on the heap alone: an enum for an arena takes the allocator, `Kind<A>`, and holds a `packvec::Utf8Bytes<A>`"
)]
pub trait UnknownIn<A>: Unknown {
  /// One that holds this name. `None` if it holds no names.
  fn from_name_in(name: &str, alloc: &A) -> Result<Option<Self>, BadValue>;
}

/// A type that a catch-all may hold in an enum that is stored by number.
#[diagnostic::on_unimplemented(
  message = "this enum is stored by its number, and `{Self}` cannot hold an unknown one",
  note = "let the catch-all hold a `u32`, or write `#[louver(store = name)]`"
)]
pub trait UnknownNumber: Unknown {
  /// The number.
  fn number(&self) -> u32;

  /// One that holds this number.
  fn from_number(n: u32) -> Self;
}

impl Unknown for u32 {
  fn held(&self) -> Held<'_> {
    Held::Number(*self)
  }
}

impl<A> UnknownIn<A> for u32 {
  fn from_name_in(_: &str, _: &A) -> Result<Option<Self>, BadValue> {
    Ok(None)
  }
}

impl UnknownNumber for u32 {
  fn number(&self) -> u32 {
    *self
  }

  fn from_number(n: u32) -> Self {
    n
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Unknown for std::string::String {
  const FREE: bool = true;

  fn held(&self) -> Held<'_> {
    Held::Name(self)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<A: std::alloc::Allocator> Unknown for packvec::Utf8Bytes<A> {
  const FREE: bool = true;

  fn held(&self) -> Held<'_> {
    Held::Name(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl UnknownIn<std::alloc::Global> for std::string::String {
  fn from_name_in(name: &str, alloc: &std::alloc::Global) -> Result<Option<Self>, BadValue> {
    <Self as crate::LiftIn<_>>::lift_in(ValueRef::Text(name), alloc).map(Some)
  }
}

/// On a target without pointer-wide atomics packvec keeps no more than lies in the handle, 30 bytes
/// where a pointer has 64 bits and 14 where it has 32, unless its feature `extra-platforms` is on. A
/// longer name is [`BadValue::Range`] there. `String` has no such limit.
#[cfg(any(feature = "std", feature = "alloc"))]
impl<A: std::alloc::Allocator + Clone> UnknownIn<A> for packvec::Utf8Bytes<A> {
  fn from_name_in(name: &str, alloc: &A) -> Result<Option<Self>, BadValue> {
    <Self as crate::LiftIn<_>>::lift_in(ValueRef::Text(name), alloc).map(Some)
  }
}

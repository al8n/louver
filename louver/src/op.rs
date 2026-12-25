//! The words of a condition: what a test does with a value, and how a condition goes over many.
use crate::Steps;
use core::fmt;
use vitrina::View;

/// What a test does with a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Op {
  /// Whether it is null.
  Null,
  /// Whether it is one of some values. Equality is one value.
  In,
  /// Whether it lies between two ends. `starts_with` is one too.
  Range,
  /// Whether a text stands in it.
  Infix,
  /// Whether it ends with a text.
  Suffix,
  /// Whether all bits of a mask are set.
  HasAll,
  /// Whether one of them is.
  HasAny,
  /// Whether a regular expression matches it.
  Matches,
}

impl fmt::Display for Op {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Null => "a test for null",
      Self::In => "equality",
      Self::Range => "a range",
      Self::Infix => "a search inside a text",
      Self::Suffix => "a search at a text's end",
      Self::HasAll | Self::HasAny => "a test on bits",
      Self::Matches => "a regular expression",
    })
  }
}

/// How a condition goes over the rows of a relation, or over the elements of a collection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Quant {
  /// The one row is there and meets it.
  Is,
  /// The one row is there.
  Found,
  /// One of them meets it.
  Any,
  /// Each of them meets it.
  All,
  /// How many they are: the condition is on their number.
  Count,
}

impl fmt::Display for Quant {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Is => "`is`",
      Self::Found => "`is_found`",
      Self::Any => "`any`",
      Self::All => "`all`",
      Self::Count => "`count`",
    })
  }
}

/// What a test is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, View)]
#[view(view = copy, skip(is))]
#[non_exhaustive]
pub enum Subject {
  /// A member of the row at hand, or of the element. No step: the element itself.
  Member(Steps),
  /// In a seek, the key at that place of the order. It may lie beyond a reference, and then the row
  /// at hand has no value of it.
  Key(u8),
  /// Inside a [`Quant::Count`], how many they are.
  Count,
}

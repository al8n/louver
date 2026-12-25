//! What a policy is asked, and what it answers.
use crate::{Meta, Op, Quant, field::FieldPath};
use core::fmt;
use vitrina::View;

#[cfg(test)]
mod tests;

/// What a member or a relation is asked for.
#[vitrina::variants(suffix = Use, view(view = copy, get(const)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Use {
  /// A test on its value.
  Test {
    /// The test.
    op: Op,
    /// Whether it is asked for the values that fail it.
    #[view(get(rename = is_negated))]
    negated: bool,
    /// Whether `A` to `Z` are read as `a` to `z`.
    #[view(get(rename = is_folded))]
    folded: bool,
  },
  /// A condition on what a collection or a relation holds, or on whether it holds anything.
  Inside {
    /// How the condition goes over it.
    by: Quant,
    /// Whether it is asked for those that fail it.
    #[view(get(rename = is_negated))]
    negated: bool,
  },
  /// A sort key that the request names.
  Order,
  /// A key of the order: its value goes into the page tokens.
  Cursor {
    /// Whether the tokens are encrypted, so that no client can read it.
    #[view(get(rename = is_hidden))]
    hidden: bool,
  },
}

impl fmt::Display for Use {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Test(TestUse { op, folded, .. }) => {
        write!(f, "{op}{}", if *folded { " in any case" } else { "" })
      }
      Self::Inside(InsideUse { by, .. }) => by.fmt(f),
      Self::Order => f.write_str("a sort"),
      Self::Cursor(_) => f.write_str("a value in a page token"),
    }
  }
}

/// A policy's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Verdict {
  /// It may be asked so.
  Allow,
  /// It may not.
  Refuse,
}

/// A member or a relation, by the type that has it. Beyond a relation that is the target's own, so
/// one rule holds wherever its rows are reached.
///
/// Whoever makes one says which of the two it is: [`open`](Self::open), or
/// [`restricted`](Self::restricted).
#[derive(Clone, Copy, Debug, View)]
#[view(
  get(const),
  new(name = open, const, doc = "One that is not marked."),
  new(name = restricted, const, doc = "One that is marked, or lies beneath something that is."),
)]
pub struct FieldRef<'a> {
  /// The name of the type that has it.
  #[view(get(type = &'static str, fn = Meta::name))]
  of: &'static Meta,
  /// Its name.
  name: &'static str,
  /// Whether it is marked so, or lies beneath something that is.
  #[view(
    get(rename = is_restricted),
    new(ctor = open, init(value = false)),
    new(ctor = restricted, init(value = true)),
  )]
  restricted: bool,
  /// The way to it, a path for each condition inside another, the outermost first. None: it is a
  /// member of the entity that is asked for.
  via: &'a [FieldPath],
}

/// Which members and relations a client may ask, and how. It judges what is asked and never what
/// is sent back.
///
/// It is a pure function: it may be asked twice about one use. Write a list of what is allowed: a
/// list of what is not lets every later operator through.
pub trait Policy {
  /// Whether this may be asked for that. Without a body of its own it refuses what is restricted,
  /// for every use.
  fn check(&self, field: &FieldRef<'_>, usage: Use) -> Verdict {
    let _ = usage;
    if field.is_restricted() {
      Verdict::Refuse
    } else {
      Verdict::Allow
    }
  }
}

//! What a backend says of itself, and what an application brings.
use crate::{FieldPath, FieldRef, Use};
use core::fmt;
use vitrina::View;

#[cfg(test)]
mod tests;

/// Whether a backend answers a question exactly as louver does in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Answer {
  /// It does.
  Exact,
  /// It does not, for this reason.
  Refused(Reason),
}

/// Why a backend does not answer a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Reason {
  /// It does not know it.
  Unknown,
  /// The mapping has no column or table for it.
  Unmapped,
  /// It needs another table, and the backend reads one.
  Relation,
  /// The backend forgets which element of a collection it was that matched.
  Element,
  /// It cannot tell a collection that is null from an empty one.
  Presence,
  /// It is stored in a form that keeps no order.
  Order,
  /// It needs an index of the kind that the mapping does not state.
  Index,
  /// A float may be NaN or -0.0, which the backend orders otherwise.
  Float,
  /// The backend folds the case of more letters than `A` to `Z`.
  Folding,
  /// The backend has no number so wide.
  Width,
  /// Another reason, in the backend's words.
  Other(&'static str),
}

impl fmt::Display for Reason {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Unknown => "it does not know this",
      Self::Unmapped => "the mapping lacks it",
      Self::Relation => "it reads no second table",
      Self::Element => "it forgets which element matched",
      Self::Presence => {
        "it cannot tell null from empty here: name a column that says whether the collection is there"
      }
      Self::Order => "the stored form keeps no order",
      Self::Index => "the mapping states no index that serves it",
      Self::Float => "a float may be NaN or -0.0 there: declare it finite if it never is",
      Self::Folding => "it folds more letters than `A` to `Z`",
      Self::Width => "it has no number so wide",
      Self::Other(why) => why,
    })
  }
}

/// What a backend can answer of an entity. A gate that holds one refuses the rest before anything
/// runs.
///
/// `via` are the relations that lead from the request's own rows to those of the field, the nearest
/// first: empty for a field of the rows themselves.
pub trait Profile {
  /// Whether it answers this use of that member or relation.
  fn answers(&self, via: &[FieldPath], field: FieldPath, usage: Use) -> Answer;

  /// Whether an index serves that relation by equal members, on the side that is read.
  fn is_indexed(&self, via: &[FieldPath], relation: FieldPath) -> bool {
    let _ = (via, relation);
    false
  }
}

/// Which members are read and given back.
pub trait Projection<E> {
  /// Whether that one is.
  fn wants(&self, member: &FieldRef<'_>) -> bool;
}

/// Seals the page tokens. louver has none of its own: the application brings the cryptography.
pub trait Seal {
  /// Whether it encrypts, and does not only sign.
  fn hides(&self) -> bool;

  /// How many bytes it adds at most.
  fn overhead(&self) -> usize;

  /// Seals the first `len` bytes in place, and says how long they are then. Behind them lie at
  /// least [`overhead`](Self::overhead) more for it to use. `bind` is what the token belongs to, and
  /// is not in it: an AEAD's associated data.
  fn seal(&self, bind: &[u8], token: &mut [u8], len: usize) -> Result<usize, SealError>;

  /// Undoes it, in place too: what is opened is the first bytes of `token`, and so many of them. An
  /// error tells nothing of the reason.
  fn open(&self, bind: &[u8], token: &mut [u8]) -> Result<usize, SealError>;
}

/// A token could not be sealed or opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SealError;

impl fmt::Display for SealError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("the page token could not be sealed or opened")
  }
}

impl core::error::Error for SealError {}

//! Why a question is not asked, in words that may go to whoever asked.
use crate::{BadValue, FieldPath, Limit, Meta, OutOfMemory, Reason, Use, filter::Over};
use core::fmt;
use vitrina::View;

#[cfg(test)]
mod tests;

macro_rules! asks {
  ($($n:ident $wire:literal)*) => {
    /// An operator of an input, or one of its groups. It prints as it is written there.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
    #[view(view = copy, skip(is))]
    #[non_exhaustive]
    pub enum Ask {
      $(
        #[doc = concat!("`", $wire, "`.")]
        $n
      ),*
    }

    impl fmt::Display for Ask {
      fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
          $(Self::$n => $wire),*
        })
      }
    }

    #[cfg(test)]
    impl Ask {
      pub(crate) const ALL: &[Self] = &[$(Self::$n),*];
    }
  };
}

asks! {
  And "and" Or "or" Not "not"
  Eq "eq" Ne "ne" In "in" NotIn "notIn"
  Lt "lt" Le "le" Gt "gt" Ge "ge"
  StartsWith "startsWith" EndsWith "endsWith" Contains "contains" AsciiCi "asciiCi" Matches "matches"
  HasAll "hasAll" HasAny "hasAny" HasNone "hasNone"
  Overlaps "overlaps" Encloses "encloses" EnclosedBy "enclosedBy" Start "start" End "end"
  Any "any" All "all" None "none" IsEmpty "isEmpty" Count "count"
  Has "has" WithinSet "withinSet"
  Is "is" IsFound "isFound" IsNull "isNull" DiffersFrom "differsFrom"
}

/// What is wrong with a page token. A value of it for which no memory was left is no fault of the
/// token: that is [`Rejection::OutOfMemory`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum TokenFault {
  /// It is no base64url text.
  Text,
  /// Its seal is not this application's, or it was made for something else.
  Seal,
  /// Another version of louver's tokens.
  Version,
  /// It was made for another entity, another order, or an earlier revision.
  OtherOrder,
  /// It ends too early.
  Cut,
  /// A value of another kind than its key.
  Kind,
  /// A null for a key that is never null.
  Null,
  /// A second spelling of a value.
  Spelling,
  /// Bytes after its end.
  Trailing,
}

impl fmt::Display for TokenFault {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Text => "it is no base64url text",
      Self::Seal => "its seal does not open here",
      Self::Version => "it is of another version",
      Self::OtherOrder => "it was made for another list or another order: begin at the first page",
      Self::Cut => "it ends too early",
      Self::Kind => "it has a value of another kind than its key",
      Self::Null => "it has a null for a key that is never null",
      Self::Spelling => "it spells a value in a second way",
      Self::Trailing => "it goes on after its end",
    })
  }
}

/// Why a question is not asked. It names the member, what was wanted and the way out, and it may go
/// to whoever asked: it shows no value but the number of one that an enum does not know.
#[vitrina::variants(suffix = Rejection, view(get(const)))]
#[derive(Clone, Copy, Debug, PartialEq, View)]
#[non_exhaustive]
pub enum Rejection {
  /// There is no member, relation or operator of that name.
  Unknown {
    /// The type, or the member that has no such operator.
    field: FieldPath,
  },
  /// A null where a value is needed.
  #[variant(view(new(const, vis = pub(crate)), get(const)))]
  Null {
    /// The member or the relation.
    field: FieldPath,
    /// The operator, if one was used.
    ask: Option<Ask>,
  },
  /// A value that is none of the member's type.
  Operand {
    /// The member or the relation.
    field: FieldPath,
    /// The operator, if one was used.
    ask: Option<Ask>,
    /// What is wrong with the value.
    why: BadValue,
  },
  /// An enum's value that no column of its holds: it is stored by name, and has none here.
  #[variant(view(new(const, vis = pub(crate)), get(const)))]
  Unstorable {
    /// The member or the relation.
    field: FieldPath,
    /// The enum's name.
    of: &'static str,
    /// The number that the enum does not know, if it is at hand.
    number: Option<u32>,
  },
  /// `asciiCi` beside an operator that it cannot fold.
  Unfolded {
    /// The member or the relation.
    field: FieldPath,
    /// The operator.
    ask: Ask,
  },
  /// A client says where the nulls of a member sort, and may not.
  NullPlace {
    /// The member or the relation.
    field: FieldPath,
  },
  /// A bit that a set of flags does not declare.
  UndeclaredBits {
    /// The member or the relation.
    field: FieldPath,
  },
  /// A range that ends before it starts.
  ReversedRange {
    /// The member or the relation.
    field: FieldPath,
  },
  /// A text that is no regular expression, or one that is too large.
  Pattern {
    /// The member or the relation.
    field: FieldPath,
  },
  /// The policy refuses this use.
  Refused {
    /// The member or the relation.
    field: FieldPath,
    /// What it was asked for.
    usage: Use,
  },
  /// More than is allowed.
  Limit {
    /// What is limited.
    which: Limit,
    /// The most that is allowed.
    most: u32,
  },
  /// A sort by a member that can be null, where every such sort has to say where nulls go.
  UnsaidNulls {
    /// The member or the relation.
    field: FieldPath,
  },
  /// A sort key whose longest value nobody states, so that no page token has a bound.
  NoLargest {
    /// The member or the relation.
    field: FieldPath,
  },
  /// An order whose longest page token is longer than one may be.
  TooLong {
    /// The bytes that a token of this order can take.
    largest: u32,
    /// The bytes that are allowed.
    limit: u32,
  },
  /// A page that cannot be: two sizes, a position on the wrong side, a size of none or too many.
  Paging {
    /// What is wrong with it.
    why: &'static str,
  },
  /// A page token that is none here.
  Token(TokenFault),
  /// The rows of a guarded entity would be read without its guard.
  #[variant(view(new(const, vis = pub(crate)), get(const)))]
  NoGuard {
    /// The entity.
    of: &'static Meta,
  },
  /// The entity is guarded by a context of another type than this query's.
  OtherContext {
    /// The entity.
    of: &'static Meta,
  },
  /// A part of another query.
  OtherQuery,
  /// A nested question about another entity than the relation leads to.
  NotThisEntity {
    /// The entity to which the relation leads.
    want: &'static Meta,
    /// The entity of the question.
    got: &'static Meta,
  },
  /// A condition that takes the place of a test under `not`, and can be null.
  NullUnderNot {
    /// The member or the relation.
    field: FieldPath,
  },
  /// The rows of this relation are needed, and are not at hand.
  NeedsRows {
    /// The member or the relation.
    field: FieldPath,
  },
  /// One value is wanted, and this leads to many.
  #[variant(view(new(const, vis = pub(crate)), get(const)))]
  NotOne {
    /// The member or the relation.
    field: FieldPath,
  },
  /// The backend does not answer this.
  Unanswered {
    /// The member or the relation.
    field: FieldPath,
    /// What it was asked for.
    usage: Use,
    /// Why the backend does not answer it.
    reason: Reason,
  },
  /// The memory in which it was asked had no room left. It says nothing of what was asked.
  OutOfMemory,
  /// This version of louver does not answer it yet.
  NotYet {
    /// What it does not answer.
    what: &'static str,
  },
}

const _: () = assert!(
  size_of::<Rejection>() <= 72,
  "every answer of a check carries one"
);

impl Rejection {
  /// Past what nobody passes, trusted code included.
  pub(crate) const fn over(which: Limit) -> Self {
    Self::Limit(LimitRejection {
      which,
      most: which.cap(),
    })
  }

  /// An operand that is no value of its member's type. Where only the memory had no room for it, that
  /// is said: it is no fault of whoever asked.
  #[cfg(test)]
  pub(crate) fn operand(field: FieldPath, ask: Option<Ask>, why: BadValue) -> Self {
    match why {
      BadValue::OutOfMemory => Self::OutOfMemory,
      why => Self::Operand(OperandRejection { field, ask, why }),
    }
  }
}

impl From<OutOfMemory> for Rejection {
  fn from(_: OutOfMemory) -> Self {
    Self::OutOfMemory
  }
}

impl From<Over> for Rejection {
  fn from(over: Over) -> Self {
    match over {
      Over::Limit(which) => Self::over(which),
      Over::Memory => Self::OutOfMemory,
    }
  }
}

impl fmt::Display for Rejection {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::OutOfMemory => f.write_str("no memory was left for it"),
      Self::Unknown(UnknownRejection { field }) if field.at().is_empty() => {
        write!(f, "`{field}` has no member or relation of that name")
      }
      Self::Unknown(UnknownRejection { field }) => {
        write!(f, "`{field}` has no operator of that name")
      }
      Self::Null(NullRejection { field, ask }) => write!(
        f,
        "{}: no null here. Leave it out for no condition; write `isNull: true` to ask for null",
        Named(field, *ask)
      ),
      Self::Operand(OperandRejection { field, ask, why }) => {
        write!(f, "{}: {why}", Named(field, *ask))
      }
      Self::Unstorable(UnstorableRejection { field, of, number }) => {
        write!(
          f,
          "`{field}`: `{of}` is stored by name, and its unknown value "
        )?;
        match number {
          Some(n) => write!(f, "{n} has none"),
          None => f.write_str("has none"),
        }
      }
      Self::Unfolded(UnfoldedRejection { field, ask }) => {
        write!(f, "`{field}`: `asciiCi` cannot stand beside `{ask}`")
      }
      Self::NullPlace(NullPlaceRejection { field }) => {
        write!(f, "`{field}`: a client does not say where its nulls sort")
      }
      Self::UndeclaredBits(UndeclaredBitsRejection { field }) => {
        write!(f, "`{field}`: a bit that its type does not declare")
      }
      Self::ReversedRange(ReversedRangeRejection { field }) => {
        write!(f, "`{field}`: the range ends before it starts")
      }
      Self::Pattern(PatternRejection { field }) => {
        write!(f, "`{field}`: no regular expression, or one too large")
      }
      Self::Refused(RefusedRejection { field, usage }) => {
        write!(f, "`{field}` may not be asked for {usage}")
      }
      Self::Limit(LimitRejection { which, most }) => write!(f, "more than {most} {which}"),
      Self::UnsaidNulls(UnsaidNullsRejection { field }) => write!(
        f,
        "`{field}` can be null: say `nulls_first()` or `nulls_last()` to sort by it"
      ),
      Self::NoLargest(NoLargestRejection { field }) => write!(
        f,
        "`{field}` states no longest value, which a page token needs: give the member a `max`"
      ),
      Self::TooLong(TooLongRejection { largest, limit }) => write!(
        f,
        "a page token of this order can take {largest} bytes, and {limit} are allowed: sort by a shorter member, or state a smaller `max`"
      ),
      Self::Paging(PagingRejection { why }) => write!(f, "no such page: {why}"),
      Self::Token(fault) => write!(f, "the page token is refused: {fault}"),
      Self::NoGuard(NoGuardRejection { of }) => write!(
        f,
        "`{}` is guarded, and this query has no guard for it: give it one by `guard(&by)`",
        of.name()
      ),
      Self::OtherContext(OtherContextRejection { of }) => write!(
        f,
        "the guard of `{}` is made from a context of another type than this query's",
        of.name()
      ),
      Self::OtherQuery => f.write_str("this is a part of another query"),
      Self::NotThisEntity(NotThisEntityRejection { want, got }) => {
        write!(
          f,
          "this leads to `{}` and not to `{}`",
          want.name(),
          got.name()
        )
      }
      Self::NullUnderNot(NullUnderNotRejection { field }) => write!(
        f,
        "`{field}` can be null, and rows would be lost under `not`: add `is_present()` or `is_null()`"
      ),
      Self::NeedsRows(NeedsRowsRejection { field }) => {
        write!(f, "the rows of `{field}` are needed, and are not here")
      }
      Self::NotOne(NotOneRejection { field }) => write!(
        f,
        "`{field}` leads to many values, and one is wanted: ask through `any`, `all` or `count`"
      ),
      Self::Unanswered(UnansweredRejection {
        field,
        usage,
        reason,
      }) => write!(
        f,
        "the backend does not answer {usage} on `{field}`: {reason}"
      ),
      Self::NotYet(NotYetRejection { what }) => {
        write!(f, "this version of louver does not answer {what} yet")
      }
    }
  }
}

struct Named<'a>(&'a FieldPath, Option<Ask>);

impl fmt::Display for Named<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "`{}`", self.0)?;
    match self.1 {
      Some(ask) => write!(f, ", `{ask}`"),
      None => Ok(()),
    }
  }
}

impl core::error::Error for Rejection {}

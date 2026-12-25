//! What a model or an option got wrong.
use crate::{MAX_KEY_PARTS, MAX_STEPS};
use core::fmt;
use std::string::String;
use vitrina::View;

/// What a model or an option got wrong. Each names the definition.
#[vitrina::variants(suffix = Error)]
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[non_exhaustive]
pub enum ModelError {
  /// An entity says nothing about a guard, or a composite says something.
  GuardWord {
    /// The definition.
    definition: String,
  },
  /// The sort counts another number of key parts than the key has.
  KeyParts {
    /// The definition.
    definition: String,
    /// What the sort counts.
    said: u8,
    /// The parts that the key has.
    has: usize,
  },
  /// A key has no part, or more than eight.
  KeySize {
    /// The definition.
    definition: String,
    /// The parts that the key has.
    has: usize,
  },
  /// A word stands on the sort of definition that does not have it.
  Misplaced {
    /// The definition.
    definition: String,
    /// The word.
    word: &'static str,
  },
  /// A name is empty, or has a control character.
  Name {
    /// The definition.
    definition: String,
    /// The name, as it was given.
    name: String,
  },
  /// Two members, relations or values have one name, or two values one variant.
  Twice {
    /// The definition.
    definition: String,
    /// The name.
    name: String,
  },
  /// A field is skipped, and is a member too.
  Skipped {
    /// The definition.
    definition: String,
    /// The field.
    field: String,
  },
  /// Two members are read by one field.
  OneField {
    /// The definition.
    definition: String,
    /// The field.
    field: String,
  },
  /// A part of the key may be null.
  NullKey {
    /// The definition.
    definition: String,
    /// The part of the key.
    member: String,
  },
  /// A `unique` names no member.
  EmptyUnique {
    /// The definition.
    definition: String,
  },
  /// A word names a member that is not there.
  NoMember {
    /// The definition.
    definition: String,
    /// The name that no member has.
    member: String,
  },
  /// A word names one member twice.
  Repeated {
    /// The definition.
    definition: String,
    /// The word.
    word: &'static str,
    /// The member.
    member: String,
  },
  /// A member is derived from one that is derived itself.
  Derived {
    /// The definition.
    definition: String,
    /// The member.
    member: String,
    /// What it is derived from.
    source: String,
  },
  /// A relation has no pair, or more than its sort allows.
  Pairs {
    /// The definition.
    definition: String,
    /// The relation.
    relation: String,
    /// The most pairs that it can have.
    most: usize,
    /// The pairs that it has.
    has: usize,
  },
  /// No client can sort by a path.
  SortPath {
    /// The definition.
    definition: String,
    /// The path, its steps joined by a point.
    path: String,
  },
  /// A relation leads to a definition without a filter.
  NoFilter {
    /// The definition.
    definition: String,
    /// The relation.
    relation: String,
    /// The target's definition.
    to: String,
  },
  /// An open enum does not say how it is stored.
  Unstored {
    /// The definition.
    definition: String,
  },
  /// An enum has no value.
  NoValue {
    /// The definition.
    definition: String,
  },
  /// Two names of a closed enum differ in case alone.
  Folded {
    /// The definition.
    definition: String,
    /// The name that came first.
    first: String,
    /// The other name.
    second: String,
  },
  /// A value has no number, and its enum is stored by number.
  NoNumber {
    /// The definition.
    definition: String,
    /// The value.
    value: String,
  },
  /// Two values have one number.
  SameNumber {
    /// The definition.
    definition: String,
    /// The number.
    number: u32,
  },
}

impl fmt::Display for ModelError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::GuardWord(GuardWordError { definition: d }) => write!(
        f,
        "`{d}`: an entity says `guarded` or `unguarded`, a composite says neither"
      ),
      Self::KeyParts(KeyPartsError {
        definition: d,
        said,
        has,
      }) => write!(
        f,
        "`{d}`: its sort counts {said} parts of a key, and its key has {has}"
      ),
      Self::KeySize(KeySizeError { definition: d, has }) => {
        write!(
          f,
          "`{d}`: a key has 1 to {MAX_KEY_PARTS} parts, and this one has {has}"
        )
      }
      Self::Misplaced(MisplacedError {
        definition: d,
        word,
      }) => {
        let (only, this) = if *word == "range" {
          ("a composite", "an entity")
        } else {
          ("an entity", "a composite")
        };
        write!(f, "`{d}`: only {only} has `{word}`, and this is {this}")
      }
      Self::Name(NameError {
        definition: d,
        name,
      }) => write!(
        f,
        "`{d}`: {name:?} is no name: a name is not empty and has no control character"
      ),
      Self::Twice(TwiceError {
        definition: d,
        name,
      }) => write!(f, "`{d}.{name}` is there twice"),
      Self::Skipped(SkippedError {
        definition: d,
        field,
      }) => write!(
        f,
        "`{d}`: the field `{field}` is skipped, and is a member too"
      ),
      Self::OneField(OneFieldError {
        definition: d,
        field,
      }) => write!(f, "`{d}`: two members are read by the field `{field}`"),
      Self::NullKey(NullKeyError {
        definition: d,
        member,
      }) => write!(f, "`{d}.{member}` is a part of the key, and may be null"),
      Self::EmptyUnique(EmptyUniqueError { definition: d }) => {
        write!(f, "`{d}`: a `unique` names at least one member")
      }
      Self::NoMember(NoMemberError {
        definition: d,
        member,
      }) => write!(f, "`{d}` has no member `{member}`"),
      Self::Repeated(RepeatedError {
        definition: d,
        word,
        member,
      }) => write!(f, "`{d}`: `{word}` names `{member}` twice"),
      Self::Derived(DerivedError {
        definition: d,
        member,
        source,
      }) => write!(
        f,
        "`{d}.{member}` is derived from `{source}`, which is derived itself: name what that one follows from"
      ),
      Self::Pairs(PairsError {
        definition: d,
        relation,
        most,
        has,
      }) => write!(
        f,
        "`{d}.{relation}`: this relation has 1 to {most} pairs, and here are {has}"
      ),
      Self::SortPath(SortPathError {
        definition: d,
        path,
      }) => write!(
        f,
        "`{d}`: no client can sort by `{path}`: such a path has 2 to {MAX_STEPS} steps, and starts at a composite or at a relation to one"
      ),
      Self::NoFilter(NoFilterError {
        definition: d,
        relation,
        to,
      }) => write!(
        f,
        "`{d}.{relation}` leads to `{to}`, which has no filter: ask for one there, or leave the relation out"
      ),
      Self::Unstored(UnstoredError { definition: d }) => write!(
        f,
        "`{d}` is open and does not say how it is stored. Write one of:\n  \
         #[louver(store = number)]  an unknown value is stored, read and found; the column holds numbers, and every variant states its own\n  \
         #[louver(store = name)]    the column holds names; an unknown value that has only a number cannot be written, and an unknown name cannot be read\n\
         Changing it later converts the column. `number` is the safer start for an enum that may grow."
      ),
      Self::NoValue(NoValueError { definition: d }) => write!(f, "`{d}` has no value"),
      Self::Folded(FoldedError {
        definition: d,
        first,
        second,
      }) => write!(
        f,
        "`{d}`: `{first}` and `{second}` differ in case alone, and an input may write a name in any case"
      ),
      Self::NoNumber(NoNumberError {
        definition: d,
        value,
      }) => write!(
        f,
        "`{d}.{value}` has no number, and `{d}` is stored by number"
      ),
      Self::SameNumber(SameNumberError {
        definition: d,
        number,
      }) => write!(f, "`{d}` gives the number {number} twice"),
    }
  }
}

impl core::error::Error for ModelError {}

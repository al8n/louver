//! The words and rules of louver: operators, the neutral model of an entity, the names it gives, and louver's inputs as plain facts.
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), not(test), feature = "alloc"))]
extern crate alloc as std;

#[cfg(any(feature = "std", test))]
extern crate std;

#[cfg(any(feature = "std", feature = "alloc"))]
mod error;
mod facts;
#[cfg(all(test, any(feature = "std", feature = "alloc")))]
mod fixture;
#[cfg(any(feature = "std", feature = "alloc"))]
mod model;
#[cfg(any(feature = "std", feature = "alloc"))]
mod names;
mod words;

pub use facts::{Input, InputEnum, InputField, Of, SharedOf, WORDS, inputs};
pub use words::{
  CompositeSort, EntitySort, MAX_KEY_PARTS, MAX_PAIRS, MAX_STEPS, NullPlace, Ops, Place,
  PolicyWord, Role, Skip, Sort, Store, is_name,
};

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use {
  error::{
    DerivedError, EmptyUniqueError, FoldedError, GuardWordError, KeyPartsError, KeySizeError,
    MisplacedError, ModelError, NameError, NoFilterError, NoMemberError, NoNumberError,
    NoValueError, NullKeyError, OneFieldError, PairsError, RepeatedError, SameNumberError,
    SkippedError, SortPathError, TwiceError, UnstoredError,
  },
  model::{
    Access, AskedAs, BackTie, CatchAll, CompositeShape, Definition, EnumModel, EnumValue, Guarding,
    JoinTie, ManyShape, Member, MethodsAccess, Model, Pair, ReferenceTie, ReferencesTie, Relation,
    Shape, Tie, Words,
  },
  names::{Names, Options, Pick, SharedPick, key_type, names, pick, pick_relation, snake},
};

//! Typed queries over your own structs: filter, order and page, in memory or in a database.
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), not(test), feature = "alloc"))]
extern crate alloc as std;

#[cfg(any(feature = "std", test))]
extern crate std;

// A crate that no line names is not loaded, and a link without a heap would not see it.
use packvec as _;

mod codec;
pub mod enums;
#[cfg(test)]
mod fixture;
pub mod guard;
mod holds;
pub mod kind;
mod limit;
mod number;
pub mod ops;
pub mod path;
mod row;
mod scalar;
mod settings;
mod shape;
pub mod stored;
mod value;

pub use enums::EnumMeta;
pub use holds::{DecimalForm, FlagsForm, Holds, HoldsForm, IntegerForm, Length};
pub use kind::{Kind, KindName};
pub use limit::{Limit, Limits};
pub use louver_model::{NullPlace, PolicyWord};
pub use number::{Limbs, Number};
pub use ops::OpSet;
pub use path::{Path, Steps};
pub use row::{Cell, Row};
pub use scalar::{Lift, LiftIn, Scalar};
pub use settings::{NullOrder, Settings};
pub use shape::{Compared, Item, List, ListKind, ListOf, Nullable, Set, SetOf, Shape};
pub use value::{BadKind, BadValue, Nanos, Unstorable, ValueRef};

#[cfg(any(feature = "std", feature = "alloc"))]
mod backend;
#[cfg(any(feature = "std", feature = "alloc"))]
mod borrowed;
#[cfg(any(feature = "std", feature = "alloc"))]
mod field;
#[cfg(any(feature = "std", feature = "alloc"))]
mod filter;
#[cfg(any(feature = "std", feature = "alloc"))]
mod link;
#[cfg(any(feature = "std", feature = "alloc"))]
mod memory;
#[cfg(any(feature = "std", feature = "alloc"))]
mod meta;
#[cfg(any(feature = "std", feature = "alloc"))]
mod op;
#[cfg(any(feature = "std", feature = "alloc"))]
mod operand;
#[cfg(any(feature = "std", feature = "alloc"))]
#[doc(hidden)]
pub mod plan;
#[cfg(any(feature = "std", feature = "alloc"))]
mod policy;
#[cfg(any(feature = "std", feature = "alloc"))]
mod reach;
#[cfg(any(feature = "std", feature = "alloc"))]
mod rejection;
#[cfg(any(feature = "std", feature = "alloc"))]
mod request;

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use {
  backend::{Answer, Profile, Projection, Reason, Seal, SealError},
  borrowed::{Borrowed, Borrows},
  codec::Blob,
  field::FieldPath,
  filter::{AsciiCi, Count, Filter, Ranged},
  link::{Link, Many, One, Pair, PairOp, RawLink, RawPair, ToMany, ToOne, pair},
  memory::{Memory, OutOfMemory},
  meta::{
    Composite, Entity, GuardIn, Guarded, KeyPaths, MemberMeta, Members, Meta, MetaFn, Parts, Whole,
  },
  number::{BadNumber, Fit, NumberBuf},
  op::{Op, Quant},
  policy::{CursorUse, FieldRef, InsideUse, Policy, TestUse, Use, Verdict},
  rejection::{
    Ask, LimitRejection, NeedsRowsRejection, NoGuardRejection, NoLargestRejection, NotOneRejection,
    NotThisEntityRejection, NotYetRejection, NullPlaceRejection, NullRejection,
    NullUnderNotRejection, OperandRejection, OtherContextRejection, PagingRejection,
    PatternRejection, RefusedRejection, Rejection, ReversedRangeRejection, TokenFault,
    TooLongRejection, UnansweredRejection, UndeclaredBitsRejection, UnfoldedRejection,
    UnknownRejection, UnsaidNullsRejection, UnstorableRejection,
  },
  request::{RawSortKey, Request, SortKey, Take, Wanted},
};

mod sealed {
  /// Only this crate says what is one.
  pub trait Sealed {}
}

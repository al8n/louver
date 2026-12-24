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
use {louver_model as _, packvec as _};

mod codec;
pub mod enums;
#[cfg(test)]
mod fixture;
mod holds;
pub mod kind;
mod number;
pub mod ops;
mod scalar;
pub mod stored;
mod value;

pub use enums::EnumMeta;
pub use holds::{DecimalForm, FlagsForm, Holds, HoldsForm, IntegerForm, Length};
pub use kind::{Kind, KindName};
pub use number::{Limbs, Number};
pub use ops::OpSet;
pub use scalar::{Lift, Scalar};
pub use value::{BadKind, BadValue, Nanos, Unstorable, ValueRef};

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use {
  codec::Blob,
  number::{BadNumber, Fit, NumberBuf},
};

mod sealed {
  /// Only this crate says what is one.
  pub trait Sealed {}
}

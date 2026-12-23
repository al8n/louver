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
use {louver_model as _, packvec as _, vitrina as _};

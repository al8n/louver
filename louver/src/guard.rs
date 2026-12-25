//! Whose guard a type's rows need. A type says it once, by one word.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use crate::meta::Stands;
use crate::sealed::Sealed;
use core::marker::PhantomData;

#[cfg(test)]
mod tests;

/// The word of an entity that has no guard: `unguarded`.
#[derive(Clone, Copy, Debug)]
pub enum Ready {}

/// The word of an entity whose guard is made from a `By`: `guarded`.
pub struct NeedsGuard<By>(PhantomData<fn() -> By>);

/// The word of a composite that may stand in every type.
#[derive(Clone, Copy, Debug)]
pub enum Anywhere {}

/// The word of a composite whose references lead to entities that are guarded by a `By`.
pub struct Inside<By>(PhantomData<fn() -> By>);

impl Sealed for Ready {}

impl<By> Sealed for NeedsGuard<By> {}

impl Sealed for Anywhere {}

impl<By> Sealed for Inside<By> {}

/// Which rows may be reached from which: one context guards both, or the target needs none.
#[diagnostic::on_unimplemented(
  message = "a relation would reach rows that need a guard this side cannot give",
  note = "guard both entities by one context; `fn guard(_) -> Filter::always()` is a guard that lets every row pass",
  note = "a composite that holds a reference to a guarded entity says whose: `#[louver(context = Viewer)]`"
)]
pub trait ReachedFrom<S>: Sealed {}

impl<S> ReachedFrom<S> for Ready {}

impl<S> ReachedFrom<S> for Anywhere {}

impl<By> ReachedFrom<NeedsGuard<By>> for NeedsGuard<By> {}

impl<By> ReachedFrom<Inside<By>> for NeedsGuard<By> {}

impl<By> ReachedFrom<NeedsGuard<By>> for Inside<By> {}

impl<By> ReachedFrom<Inside<By>> for Inside<By> {}

/// A guard word for entities.
#[diagnostic::on_unimplemented(message = "an entity says `guarded` or `unguarded`")]
pub trait OfRows: Sealed {}

impl OfRows for Ready {}

impl<By> OfRows for NeedsGuard<By> {}

/// A guard word for composites.
#[diagnostic::on_unimplemented(
  message = "a composite has no guard of its own: it says `Anywhere`, or `Inside<By>`"
)]
pub trait OfWhole: Sealed {}

impl OfWhole for Anywhere {}

impl<By> OfWhole for Inside<By> {}

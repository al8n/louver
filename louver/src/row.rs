use crate::ValueRef;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::path::{Hop, Steps};

/// What stands at a member of a row, or what an element of a collection is.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum Cell<'a> {
  /// Nothing.
  Null,
  /// A scalar, as its codec lends it.
  Value(ValueRef<'a>),
  /// A composite.
  Row(&'a dyn Row),
  /// A collection that is there. [`Row::each`] goes through it.
  List,
}

/// How one evaluator reads every type: a member by its number, which is its place in the metadata.
///
/// It lends and never makes, since it runs for each row.
///
/// Rows of one entity may be of several types: `Issue<A>` for every allocator `A`, or a view that
/// only borrows. Each names the one type that has the metadata.
pub trait Row {
  /// Whose metadata say which number is which member. A type without a parameter names itself.
  type Entity
  where
    Self: Sized;

  /// What stands at that member. A number that is no member's gives [`Cell::Null`].
  fn cell(&self, member: u16) -> Cell<'_>;

  /// Shows `f` each element of that collection, in order, until it returns true, and says whether
  /// it did. `None`: the collection is null, or the member is none.
  fn each(&self, member: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool>;
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Cell<'_> {
  /// What stands at the end of that way from here, through composites alone. No step: this.
  pub(crate) fn at(self, way: Steps) -> Self {
    way.iter().fold(self, |cell, hop| match (cell, hop) {
      (Self::Row(row), Hop::Member(n)) => row.cell(n),
      _ => Self::Null,
    })
  }
}

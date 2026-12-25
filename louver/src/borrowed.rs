//! Operands that are only borrowed, and take no memory to be passed.
use crate::{
  Blob, Cell, Composite, EnumMeta, Filter, Holds, Kind, Length, Members, Path, Ranged, Row, Scalar,
  Unstorable, Whole,
  guard::ReachedFrom,
  path::NullState,
  shape::{Compared, Facts, Shape},
};
use core::{marker::PhantomData, ops::Range};
use packvec::{Bytes, Utf8Bytes};
use std::{alloc::Allocator, string::String, vec::Vec};

#[cfg(test)]
mod tests;

/// A scalar that borrows an operand: a `&V` stands for a value of it, and takes no memory to be
/// passed.
///
/// - A text borrows a `str`, a `String`, and packvec's `Utf8Bytes` of any memory. Bytes borrow a
///   `[u8]`, an array, a `Vec`, and packvec's `Bytes` of any memory. Both borrow a reference to one.
/// - A scalar over an allocator borrows its own values from any memory: a `Status` a
///   `Status<&Arena>`.
/// - A codec by hand says for itself what stands for a value of it. One that is a text as it stands
///   borrows whatever `String` does: `impl<V: ?Sized> Borrows<V> for Slug where String: Borrows<V>`.
///
/// What is only spelled alike is refused. An enum borrows no `str`, since a word that is none of
/// its names would find nothing, and in silence; and so would a text that a newtype's constructor
/// folds or refuses.
#[diagnostic::on_unimplemented(
  message = "this operand cannot be borrowed for `{Self}`",
  label = "it stands for no value of it",
  note = "a text borrows any text, bytes any bytes, and a scalar over an allocator its own values from any memory",
  note = "a newtype borrows what its inner type does if every such value is one of its own, and it says so: `#[louver(borrows = inner)]`",
  note = "a value that owns no memory is passed as it is, without `borrowed`"
)]
pub trait Borrows<V: ?Sized>: Scalar {
  /// What [`lower`](Scalar::lower) gives for the value that this one stands for.
  fn lower_borrowed(v: &V) -> <Self::Kind as Kind>::Ref<'_>;

  /// What [`storable`](Scalar::storable) says of it. It has no default: left out, a value without a
  /// stored form would be asked for in silence.
  fn storable_borrowed(v: &V) -> Result<(), Unstorable>;
}

/// A text stands for itself, whatever it lies in, and so do bytes.
macro_rules! as_it_stands {
  ($($v:ty [$($of:tt)*] => $codec:ty as $lent:ty;)*) => { $(
    impl<$($of)*> Borrows<$v> for $codec {
      fn lower_borrowed(v: &$v) -> &$lent {
        v
      }

      fn storable_borrowed(_: &$v) -> Result<(), Unstorable> {
        Ok(())
      }
    }
  )* };
}

as_it_stands! {
  str [] => String as str;
  String [] => String as str;
  Utf8Bytes<B> [B: Allocator] => String as str;
  str [A: Allocator] => Utf8Bytes<A> as str;
  String [A: Allocator] => Utf8Bytes<A> as str;
  Utf8Bytes<B> [A: Allocator, B: Allocator] => Utf8Bytes<A> as str;
  [u8] [A: Allocator] => Blob<A> as [u8];
  [u8; N] [A: Allocator, const N: usize] => Blob<A> as [u8];
  Vec<u8, B> [A: Allocator, B: Allocator] => Blob<A> as [u8];
  Bytes<B> [A: Allocator, B: Allocator] => Blob<A> as [u8];
}

/// A reference stands for what the value behind it stands for.
macro_rules! by_reference {
  ($($codec:ty [$($of:tt)*];)*) => { $(
    impl<$($of)* V: ?Sized> Borrows<&V> for $codec
    where
      Self: Borrows<V>,
    {
      fn lower_borrowed<'v>(v: &'v &V) -> <Self::Kind as Kind>::Ref<'v> {
        <Self as Borrows<V>>::lower_borrowed(v)
      }

      fn storable_borrowed(v: &&V) -> Result<(), Unstorable> {
        <Self as Borrows<V>>::storable_borrowed(v)
      }
    }
  )* };
}

by_reference! {
  String [];
  Utf8Bytes<A> [A: Allocator,];
  Blob<A> [A: Allocator,];
}

/// What stands at a path whose operands are only borrowed: [`Path::borrowed`] makes it.
pub struct Borrowed<'t, S, V: ?Sized>(PhantomData<fn() -> (S, &'t V)>);

impl<'t, K: Borrows<V>, V: ?Sized> Scalar for Borrowed<'t, K, V> {
  type Value = &'t V;
  type Kind = K::Kind;
  type Ops = K::Ops;
  const HOLDS: Holds = K::HOLDS;
  const LENGTH: Length = K::LENGTH;
  const ENUM: Option<&'static EnumMeta> = K::ENUM;

  fn lower<'v>(v: &'v &'t V) -> <K::Kind as Kind>::Ref<'v> {
    K::lower_borrowed(v)
  }

  fn storable(v: &&'t V) -> Result<(), Unstorable> {
    K::storable_borrowed(v)
  }
}

/// A composite borrows any row of it.
impl<C: Composite, V: Row<Entity = C>> Shape for Borrowed<'_, Whole<C>, V> {
  type Core = Self;
  type About = C;
  type Null = <Whole<C> as Shape>::Null;
  type Guarding = C::Guarding;
  type Borrowed<'u, W: ?Sized + 'u> = Borrowed<'u, Whole<C>, W>;
  const FACTS: Facts = <Whole<C> as Shape>::FACTS;
}

impl<'t, C: Composite, V: Row<Entity = C>> Compared for Borrowed<'t, Whole<C>, V> {
  type Operand = &'t V;
  type Ops = C::Ops;

  fn as_cell<'v>(v: &'v &'t V) -> Cell<'v> {
    Cell::Row(*v)
  }

  /// Its members are asked one by one, as those of a whole composite are.
  fn without_form(_: &&'t V) -> Option<Unstorable> {
    None
  }
}

/// The ends of a stretch are borrowed as its points are.
impl<'t, R, C, V, N, A> Path<R, Borrowed<'t, Whole<C>, V>, N, A>
where
  R: Members,
  C: Ranged<Point: Borrows<V>, Guarding: ReachedFrom<R::Guarding>>,
  V: ?Sized,
  N: NullState,
  A: Allocator + Clone,
{
  /// They share an instant.
  pub fn overlaps(self, with: Range<&'t V>) -> Filter<R, A> {
    self.overlapping::<C, Borrowed<'t, C::Point, V>>(&with)
  }

  /// It has all of that range in it.
  pub fn encloses(self, other: Range<&'t V>) -> Filter<R, A> {
    self.enclosing::<C, Borrowed<'t, C::Point, V>>(&other)
  }

  /// That range has all of it.
  pub fn enclosed_by(self, other: Range<&'t V>) -> Filter<R, A> {
    self.enclosed::<C, Borrowed<'t, C::Point, V>>(&other)
  }
}

impl<R, S: Shape, N, A> Path<R, S, N, A> {
  /// The same path, whose operators take operands that are only borrowed:
  /// `Issue::TITLE.within(&arena).borrowed().eq("a text of any length")`. A scalar takes what it
  /// [`Borrows`]; a list what an element takes,
  /// `Issue::TAGS.within(&arena).borrowed().has("a tag of any length")`; and a composite any row of
  /// it that gives all its members, or what its points take where it is a stretch.
  pub fn borrowed<'t, V: ?Sized + 't>(self) -> Path<R, S::Borrowed<'t, V>, N, A> {
    Path::over_in(self.at(), self.into_alloc())
  }
}

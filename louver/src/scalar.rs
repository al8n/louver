use crate::{
  BadValue, EnumMeta, Holds, Kind, Length, Unstorable, ValueRef, ops::OpsOn, path::Heap,
};

/// A type that speaks for one value of a column: often the value's own type, else a local type that
/// speaks for a foreign one.
///
/// Equal values lower alike, unequal ones do not, and an order is kept.
#[diagnostic::on_unimplemented(
  message = "`{Self}` is no scalar",
  note = "derive `Scalar` for your own type; for a foreign one write a codec, a type of your own that implements `Scalar`",
  note = "a collection is asked through its elements: `any`, `all`, `has`"
)]
pub trait Scalar {
  /// What a row holds and a caller passes.
  type Value;

  /// What it is to every backend.
  type Kind: Kind;

  /// What can be asked of it: one of [`ops`](crate::ops).
  type Ops: OpsOn<Self::Kind>;

  /// What its numbers can be.
  const HOLDS: Holds = Holds::UNSTATED;

  /// How long its text or its bytes can be.
  const LENGTH: Length = Length::UNSTATED;

  /// The names and numbers of an enum.
  const ENUM: Option<&'static EnumMeta> = None;

  /// Lends the neutral form. It lends and never makes: it runs for each row.
  fn lower(value: &Self::Value) -> <Self::Kind as Kind>::Ref<'_>;

  /// Asked before a value is written, sent or used as an operand. Only an enum with a catch-all can
  /// refuse.
  fn storable(_: &Self::Value) -> Result<(), Unstorable> {
    Ok(())
  }
}

/// The way back, where rows or inputs are read.
///
/// A codec has this one or [`LiftIn`], and whoever has that has this one too.
#[diagnostic::on_unimplemented(
  message = "a value of `{Self}` cannot be made from what is stored",
  note = "write `impl Lift for {Self}`"
)]
pub trait Lift: Scalar {
  /// Undoes `lower`, and takes nothing else.
  fn lift(v: ValueRef<'_>) -> Result<Self::Value, BadValue>;

  /// For an input: more spellings, each of them exact.
  fn read(v: ValueRef<'_>) -> Result<Self::Value, BadValue> {
    Self::lift(v)
  }
}

/// The same for rows whose values lie in the memory of `A`: a value that owns memory takes it from
/// there, and one that owns none is made for every `A`.
#[diagnostic::on_unimplemented(
  message = "`{Self}` cannot be made in the memory of `{A}`",
  note = "a type that owns no memory implements `LiftIn<A>` for every `A`, in place of `Lift`",
  note = "`String` lives on the heap alone: elsewhere a text is `packvec::Utf8Bytes<{A}>`"
)]
pub trait LiftIn<A>: Scalar {
  /// Undoes `lower`, and takes nothing else. Where `alloc` has no room left, it says
  /// [`BadValue::OutOfMemory`].
  fn lift_in(v: ValueRef<'_>, alloc: &A) -> Result<Self::Value, BadValue>;

  /// For an input: more spellings, each of them exact.
  fn read_in(v: ValueRef<'_>, alloc: &A) -> Result<Self::Value, BadValue> {
    Self::lift_in(v, alloc)
  }
}

impl<K: LiftIn<Heap>> Lift for K {
  fn lift(v: ValueRef<'_>) -> Result<Self::Value, BadValue> {
    K::lift_in(v, &Heap)
  }

  fn read(v: ValueRef<'_>) -> Result<Self::Value, BadValue> {
    K::read_in(v, &Heap)
  }
}

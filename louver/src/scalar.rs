use crate::{BadValue, EnumMeta, Holds, Kind, Length, Unstorable, ValueRef, ops::OpsOn};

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
pub trait Lift: Scalar {
  /// Undoes `lower`, and takes nothing else.
  fn lift(v: ValueRef<'_>) -> Result<Self::Value, BadValue>;

  /// For an input: more spellings, each of them exact.
  fn read(v: ValueRef<'_>) -> Result<Self::Value, BadValue> {
    Self::lift(v)
  }
}

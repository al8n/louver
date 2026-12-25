//! What a service sets once.
use crate::Limits;
use vitrina::View;

#[cfg(test)]
mod tests;

/// Where a null sorts when neither the sort key nor the member says so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum NullOrder {
  /// Below every value: first ascending, last descending. One index serves both directions.
  #[default]
  Smallest,
  /// Above every value.
  Largest,
  /// First, in both directions.
  First,
  /// Last, in both directions.
  Last,
  /// Nowhere: a sort on a member that may be null has to say.
  Explicit,
}

/// What a service sets once, for its gate and for its wanted schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    doc = "The limits for a client, [`NullOrder::Smallest`], and 50 rows in a page."
  ),
  default,
  get(const),
  with(const)
)]
pub struct Settings {
  /// How much a client may ask.
  #[view(default(value = Limits::untrusted()))]
  limits: Limits,
  /// Where a null sorts when neither the sort key nor the member says so.
  #[view(default(value = NullOrder::Smallest))]
  null_order: NullOrder,
  /// How many rows a page has where nobody asked a size.
  #[view(default(value = 50))]
  page_size: u32,
}

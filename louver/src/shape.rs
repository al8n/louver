//! What a path can lead to: a codec's value, a whole composite, or a collection of either.
use crate::{
  Cell, EnumMeta, Holds, KindName, Length, OpSet, Scalar, Unstorable,
  guard::Anywhere,
  kind::Kind,
  ops::OpsOn,
  path::{Maybe, Never, NullState, Path, Steps, Stored},
  sealed::Sealed,
};
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{borrowed::Borrowed, meta::MetaFn};
use core::marker::PhantomData;
use vitrina::View;

#[cfg(test)]
mod tests;

/// The shape of a collection. `S` is an element's own shape, `O` says whether it has an order.
pub struct List<S, O = InOrder>(PhantomData<fn() -> (S, O)>);

/// The shape of a collection whose elements are all different and have no order.
pub type Set<S> = List<S, Distinct>;

/// The shape of an element that may be null.
pub struct Nullable<S>(PhantomData<fn() -> S>);

/// An element that is a codec's value, as a condition on it sees it: it has no members. Such a
/// condition begins at [`Path::item`]: `Issue::TAGS.any(Issue::TAGS.item().starts_with("ui"))`.
pub struct Item<K>(PhantomData<fn() -> K>);

/// The elements have an order, and may repeat.
#[derive(Clone, Copy, Debug)]
pub enum InOrder {}

/// The elements are all different, and have no order.
#[derive(Clone, Copy, Debug)]
pub enum Distinct {}

/// How a collection keeps its elements: [`InOrder`] or [`Distinct`].
pub trait Keeping: Sealed {
  /// Whether they are all different.
  const DISTINCT: bool;
}

impl Sealed for InOrder {}

impl Keeping for InOrder {
  const DISTINCT: bool = false;
}

impl Sealed for Distinct {}

impl Keeping for Distinct {
  const DISTINCT: bool = true;
}

/// Whether a member is a collection.
#[vitrina::variants(suffix = Of, view(view = copy, new(const, vis = pub(crate)), get(const)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum ListKind {
  /// It is none.
  No,
  /// One in order.
  List {
    /// Whether an element may be null.
    #[view(get(rename = is_nullable))]
    nullable: bool,
  },
  /// One of different elements.
  Set {
    /// Whether an element may be null.
    #[view(get(rename = is_nullable))]
    nullable: bool,
  },
}

/// What a member's type says of itself, for the metadata. Of a collection it is what an element
/// says.
#[derive(Clone, Copy, Debug, View)]
#[view(view = none, get(const))]
pub struct Facts {
  /// Whether it is a collection. Then its kind and all that follows are an element's.
  list: ListKind,
  /// Its kind. `None`: it is a composite.
  kind: Option<KindName>,
  /// What can be asked of it; of a composite, as a whole.
  ops: OpSet,
  /// Whether it can be a part of a key.
  #[view(get(rename = is_keyed))]
  keyed: bool,
  /// What its numbers can be.
  holds: Holds,
  /// How long its text or its bytes can be.
  #[view(with(const))]
  length: Length,
  /// The names and numbers of an enum.
  values: Option<&'static EnumMeta>,
  /// Gives the composite's own metadata.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[view(get(by = copy))]
  inside: Option<MetaFn>,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Facts {
  /// A composite, by what can be asked of it as a whole.
  pub(crate) const fn whole(ops: OpSet, inside: MetaFn) -> Self {
    Self {
      list: ListKind::No,
      kind: None,
      ops,
      keyed: ops.eq() && ops.ord(),
      holds: Holds::UNSTATED,
      length: Length::UNSTATED,
      values: None,
      inside: Some(inside),
    }
  }
}

/// What a path can lead to, and what an element can be. louver implements it: for every codec, and
/// for `Whole`, [`List`] and [`Nullable`].
#[diagnostic::on_unimplemented(
  message = "`{Self}` is no shape",
  note = "a codec implements `Scalar`; a composite stands in a path as `Whole<Place>`, and a collection of them as `List<Whole<Place>>`"
)]
pub trait Shape {
  /// What is asked of it, without a layer that says no more than that a null may be there.
  type Core;

  /// Whose members a condition on it names: the composite, or an [`Item`], which has none.
  type About;

  /// Whether it may be null.
  type Null: Stored;

  /// The word of the composite in it.
  type Guarding;

  /// The same shape, whose operands are only borrowed: [`Path::borrowed`] leads to it.
  #[cfg(any(feature = "std", feature = "alloc"))]
  type Borrowed<'t, V: ?Sized + 't>;

  /// For the metadata.
  #[doc(hidden)]
  const FACTS: Facts;
}

impl<K: Scalar> Shape for K {
  type Core = K;
  type About = Item<K>;
  type Null = Never;
  type Guarding = Anywhere;
  #[cfg(any(feature = "std", feature = "alloc"))]
  type Borrowed<'t, V: ?Sized + 't> = Borrowed<'t, K, V>;
  const FACTS: Facts = {
    let ops = <K::Ops as OpsOn<K::Kind>>::SET;
    Facts {
      list: ListKind::No,
      kind: Some(<K::Kind as Kind>::NAME),
      ops,
      keyed: ops.eq() && ops.ord(),
      holds: K::HOLDS,
      length: K::LENGTH,
      values: K::ENUM,
      #[cfg(any(feature = "std", feature = "alloc"))]
      inside: None,
    }
  };
}

impl<S: Shape<Null = Never>> Shape for Nullable<S> {
  type Core = S::Core;
  type About = S::About;
  type Null = Maybe;
  type Guarding = S::Guarding;
  #[cfg(any(feature = "std", feature = "alloc"))]
  type Borrowed<'t, V: ?Sized + 't> = Nullable<S::Borrowed<'t, V>>;
  const FACTS: Facts = S::FACTS;
}

impl<S: Shape, O: Keeping> Shape for List<S, O> {
  type Core = Self;
  type About = S::About;
  type Null = Never;
  type Guarding = S::Guarding;
  #[cfg(any(feature = "std", feature = "alloc"))]
  type Borrowed<'t, V: ?Sized + 't> = List<S::Borrowed<'t, V>, O>;
  const FACTS: Facts = {
    assert!(
      matches!(S::FACTS.list, ListKind::No),
      "louver has no operators on a list of lists"
    );
    let nullable = <S::Null as NullState>::NULLABLE;
    Facts {
      list: if O::DISTINCT {
        ListKind::Set(SetOf::new(nullable))
      } else {
        ListKind::List(ListOf::new(nullable))
      },
      keyed: false,
      ..S::FACTS
    }
  };
}

/// What `eq` and `is_in` take: a codec's value, or a whole composite. louver implements it.
pub trait Compared: Shape {
  /// The value.
  type Operand;

  /// Which operators there are.
  type Ops;

  /// The value as a row would give it.
  #[doc(hidden)]
  fn as_cell(v: &Self::Operand) -> Cell<'_>;

  /// Why it has no form in its column, if it has none.
  #[doc(hidden)]
  fn without_form(v: &Self::Operand) -> Option<Unstorable>;
}

impl<K: Scalar> Compared for K {
  type Operand = K::Value;
  type Ops = K::Ops;

  fn as_cell(v: &K::Value) -> Cell<'_> {
    Cell::Value(K::lower(v).into())
  }

  fn without_form(v: &K::Value) -> Option<Unstorable> {
    K::storable(v).err()
  }
}

impl<R, S: Shape, O, N> Path<R, List<S, O>, N> {
  /// An element's own path, for a condition on it:
  /// `Issue::TAGS.any(Issue::TAGS.item().starts_with("ui"))`.
  pub const fn item(self) -> Path<S::About, S::Core, S::Null> {
    Path::over(Steps::NONE)
  }
}

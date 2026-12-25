//! The closed words: plain, `Copy`, and without a heap.
use core::fmt;
use vitrina::View;

/// What a member may be asked. It decides the input a member takes, and never a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Ops {
  /// Nothing.
  Opaque,
  /// `eq`, `ne`, `in`, `notIn`.
  Equal,
  /// Those, and `lt` to `ge`.
  Ordered,
  /// Those, and the tests on text.
  Textual,
  /// Those of `Equal`, and the tests on bits.
  Flags,
}

/// A member's or a relation's word for the policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum PolicyWord {
  /// Nothing was said.
  #[default]
  Unsaid,
  /// `open`.
  Open,
  /// `restricted`.
  Restricted,
}

/// Where nulls sort.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum NullPlace {
  /// Before every value.
  First,
  /// After every value.
  Last,
}

/// What a name of louver's is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Role {
  /// The filter's input.
  Filter,
  /// One key of an order.
  Order,
  /// The enum of what can be sorted by.
  OrderField,
  /// A composite's value, compared as a whole.
  Operand,
  /// A key of several parts.
  Key,
  /// The constants, where they do not stand on the type.
  Fields,
}

impl Role {
  /// What stands behind the definition's name.
  pub const fn suffix(self) -> &'static str {
    match self {
      Self::Filter => "Filter",
      Self::Order => "Order",
      Self::OrderField => "OrderField",
      Self::Operand => "Operand",
      Self::Key => "Key",
      Self::Fields => "Fields",
    }
  }
}

/// The sort of a definition. There is no third: what a schema calls an interface or a union is a composite with a tag.
#[vitrina::variants(suffix = Sort, view(view = copy, new(const), get(const)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Sort {
  /// Rows with a key.
  Entity {
    /// How many members the key has, one to eight.
    key_parts: u8,
  },
  /// A value with members, which is not compared as a whole unless it says so.
  #[variant(view(new(const), default, get(const)))]
  Composite {
    /// Whether it is compared as a whole.
    #[view(default(value = false), with(const))]
    operand: bool,
  },
}

/// Where a type's constants stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Place {
  /// On the type, `Issue::STATE`: only in the type's own crate.
  OnType,
  /// On a type of their own, `IssueFields::STATE`.
  #[default]
  Beside,
}

/// How an enum is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Store {
  /// By its values' names.
  Name,
  /// By its values' numbers.
  Number,
}

/// Why a member takes no input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Skip {
  /// The model says nothing for an input.
  Unsaid,
  /// The value has no operator.
  NoOperator,
  /// The composite asked for no filter.
  NoFilter,
  /// The options leave filters out.
  FiltersLeftOut,
  /// A list of lists has no operators.
  ListOfLists,
  /// A map has no operators.
  Map,
}

impl fmt::Display for Skip {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Unsaid => "its model says nothing for an input",
      Self::NoOperator => "a value without an operator",
      Self::NoFilter => "a composite without a filter of its own",
      Self::FiltersLeftOut => "filters are left out",
      Self::ListOfLists => "a list of lists",
      Self::Map => "a map",
    })
  }
}

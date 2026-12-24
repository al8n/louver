//! The shipped inputs as plain facts, without a heap.
use vitrina::View;

#[cfg(test)]
mod tests;

/// What a field holds, over the parameters of its input. A parameter is never null in a field, wherever it stands.
#[vitrina::variants(suffix = Of, view(new(const, vis = pub(crate)), get(const)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Of {
  /// The parameter of that place.
  Param(u8),
  /// A list of it, without nulls.
  List(u8),
  /// Text.
  Text,
  /// A bool.
  Flag,
  /// An `i32`.
  Int,
  /// Another shipped input.
  Shared {
    /// Its name, one of `inputs()`.
    name: &'static str,
    /// What stands for its parameters, in order.
    args: &'static [Of],
  },
}

/// A field of a shipped input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputField {
  rust: &'static str,
  wire: &'static str,
  of: Of,
  needed: bool,
}

impl InputField {
  const fn may(rust: &'static str, wire: &'static str, of: Of) -> Self {
    Self {
      rust,
      wire,
      of,
      needed: false,
    }
  }

  const fn needs(rust: &'static str, wire: &'static str, of: Of) -> Self {
    Self {
      rust,
      wire,
      of,
      needed: true,
    }
  }

  /// Its name in Rust.
  pub const fn rust(&self) -> &'static str {
    self.rust
  }

  /// Its name on the wire: the Rust name in camel case, but `in` for `is_in`.
  pub const fn wire(&self) -> &'static str {
    self.wire
  }

  /// What it holds.
  pub const fn of(&self) -> Of {
    self.of
  }

  /// Whether it is always there. Any other field may be absent, and is refused if it is null.
  pub const fn needed(&self) -> bool {
    self.needed
  }
}

/// A shipped input: a generic struct of `louver::input`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
  name: &'static str,
  params: &'static [&'static str],
  groups: &'static [&'static [InputField]],
}

impl Input {
  const fn new(
    name: &'static str,
    params: &'static [&'static str],
    groups: &'static [&'static [InputField]],
  ) -> Self {
    Self {
      name,
      params,
      groups,
    }
  }

  /// Its name.
  pub const fn name(&self) -> &'static str {
    self.name
  }

  /// The names of its parameters, in order.
  pub const fn params(&self) -> &'static [&'static str] {
    self.params
  }

  /// Its fields, in the order of the Rust item.
  pub fn fields(&self) -> impl Iterator<Item = &'static InputField> + Clone + use<> {
    self.groups.iter().copied().flatten()
  }
}

/// One of the two enums that an order takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputEnum {
  name: &'static str,
  values: &'static [(&'static str, &'static str)],
}

impl InputEnum {
  /// Its name.
  pub const fn name(&self) -> &'static str {
    self.name
  }

  /// Each variant with its word on the wire.
  pub const fn values(&self) -> &'static [(&'static str, &'static str)] {
    self.values
  }
}

/// `Direction` and `Nulls`.
pub const WORDS: &[InputEnum] = &[
  InputEnum {
    name: "Direction",
    values: &[("Asc", "ASC"), ("Desc", "DESC")],
  },
  InputEnum {
    name: "Nulls",
    values: &[("First", "FIRST"), ("Last", "LAST")],
  },
];

type Fields = &'static [InputField];

const T: Of = Of::Param(0);

const SPAN: Of = Of::Shared(SharedOf::new("Span", &[T]));

const NULL: Fields = &[InputField::may("is_null", "isNull", Of::Flag)];

const DIFFERS: Fields = &[InputField::may("differs_from", "differsFrom", T)];

const EQUAL: Fields = &[
  InputField::may("eq", "eq", T),
  InputField::may("ne", "ne", T),
  InputField::may("is_in", "in", Of::List(0)),
  InputField::may("not_in", "notIn", Of::List(0)),
];

const ORDER: Fields = &[
  InputField::may("lt", "lt", T),
  InputField::may("le", "le", T),
  InputField::may("gt", "gt", T),
  InputField::may("ge", "ge", T),
];

const TEXT: Fields = &[
  InputField::may("starts_with", "startsWith", Of::Text),
  InputField::may("ends_with", "endsWith", Of::Text),
  InputField::may("contains", "contains", Of::Text),
  InputField::may("ascii_ci", "asciiCi", Of::Flag),
];

const PATTERN: Fields = &[InputField::may("matches", "matches", Of::Text)];

const BITS: Fields = &[
  InputField::may("has_all", "hasAll", T),
  InputField::may("has_any", "hasAny", T),
  InputField::may("has_none", "hasNone", T),
];

const STRETCH: Fields = &[
  InputField::may("overlaps", "overlaps", SPAN),
  InputField::may("encloses", "encloses", SPAN),
  InputField::may("enclosed_by", "enclosedBy", SPAN),
];

const MEMBERSHIP: Fields = &[
  InputField::may("has", "has", T),
  InputField::may("has_all", "hasAll", Of::List(0)),
  InputField::may("has_any", "hasAny", Of::List(0)),
  InputField::may("within_set", "withinSet", Of::List(0)),
];

/// The quantifiers, over the parameter that is an element's own input.
const fn quantifiers(f: u8) -> [InputField; 5] {
  [
    InputField::may("any", "any", Of::Param(f)),
    InputField::may("all", "all", Of::Param(f)),
    InputField::may("none", "none", Of::Param(f)),
    InputField::may("is_empty", "isEmpty", Of::Flag),
    InputField::may(
      "count",
      "count",
      Of::Shared(SharedOf::new("Ordered", &[Of::Int])),
    ),
  ]
}

const EACH: Fields = &quantifiers(0);

const EACH_ITEM: Fields = &quantifiers(1);

const TO: Fields = &[
  InputField::may("is", "is", T),
  InputField::may("is_found", "isFound", Of::Flag),
];

const ENDS: Fields = &[
  InputField::needs("start", "start", T),
  InputField::needs("end", "end", T),
];

static INPUTS: [Input; 18] = [
  Input::new("Each", &["F"], &[EACH]),
  Input::new("EachOrNull", &["F"], &[NULL, EACH]),
  Input::new("Equal", &["T"], &[EQUAL]),
  Input::new("EqualOrNull", &["T"], &[NULL, DIFFERS, EQUAL]),
  Input::new("Flags", &["T"], &[EQUAL, BITS]),
  Input::new("FlagsOrNull", &["T"], &[NULL, DIFFERS, EQUAL, BITS]),
  Input::new("Items", &["T", "F"], &[MEMBERSHIP, EACH_ITEM]),
  Input::new("ItemsOrNull", &["T", "F"], &[NULL, MEMBERSHIP, EACH_ITEM]),
  Input::new("Matching", &["T"], &[EQUAL, ORDER, TEXT, PATTERN]),
  Input::new(
    "MatchingOrNull",
    &["T"],
    &[NULL, DIFFERS, EQUAL, ORDER, TEXT, PATTERN],
  ),
  Input::new("Ordered", &["T"], &[EQUAL, ORDER]),
  Input::new("OrderedOrNull", &["T"], &[NULL, DIFFERS, EQUAL, ORDER]),
  Input::new("Span", &["T"], &[ENDS]),
  Input::new("Stretch", &["T"], &[STRETCH]),
  Input::new("StretchOrNull", &["T"], &[NULL, STRETCH]),
  Input::new("Textual", &["T"], &[EQUAL, ORDER, TEXT]),
  Input::new(
    "TextualOrNull",
    &["T"],
    &[NULL, DIFFERS, EQUAL, ORDER, TEXT],
  ),
  Input::new("To", &["F"], &[TO]),
];

/// Every shipped input, by name.
pub fn inputs() -> &'static [Input] {
  &INPUTS
}

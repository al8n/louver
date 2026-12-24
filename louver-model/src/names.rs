//! The names that a definition gives, and the input that a member takes.
use crate::{
  AskedAs, Definition, Member, Model, ModelError, NoFilterError, Ops, Place, Relation, Role, Shape,
  Skip, Sort,
};
use core::fmt;
use std::{
  borrow::ToOwned,
  collections::{BTreeMap, BTreeSet},
  format,
  string::{String, ToString},
  vec,
  vec::Vec,
};
use vitrina::View;

#[cfg(test)]
mod tests;

/// What a generator may change of louver's names. What is not said stays as [`Options::new`] has it.
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[view(new, default)]
pub struct Options {
  #[view(default, skip(get))]
  rename: BTreeMap<(String, Role), String>,
  #[view(default, skip(get))]
  without: BTreeSet<Role>,
  /// Where the constants stand.
  #[view(default, with)]
  constants: Place,
  /// Whether what is made is `pub(crate)`.
  #[view(default, with)]
  private: bool,
  /// The path at which the user's crate finds louver.
  #[view(default(value = "::louver".to_owned()), with(into))]
  louver: String,
}

impl Options {
  /// Gives one definition's name for a role.
  #[must_use]
  pub fn with_rename(
    mut self,
    definition: impl Into<String>,
    role: Role,
    name: impl Into<String>,
  ) -> Self {
    self.rename.insert((definition.into(), role), name.into());
    self
  }

  /// Leaves a role out: no definition gets a name for it.
  #[must_use]
  pub fn with_left_out(mut self, role: Role) -> Self {
    self.without.insert(role);
    self
  }

  /// The name that one definition was given for a role.
  pub fn renamed(&self, definition: &str, role: Role) -> Option<&str> {
    self
      .rename
      .get(&(definition.to_owned(), role))
      .map(|n| &**n)
  }

  /// Whether a role is left out.
  pub fn is_left_out(&self, role: Role) -> bool {
    self.without.contains(&role)
  }
}

/// The names that a definition gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names(BTreeMap<Role, String>);

impl Names {
  /// The name for a role, if it is made.
  pub fn get(&self, role: Role) -> Option<&str> {
    self.0.get(&role).map(|n| &**n)
  }

  /// The filter's.
  pub fn filter(&self) -> Option<&str> {
    self.get(Role::Filter)
  }

  /// Each role that is made, with its name.
  pub fn iter(&self) -> impl Iterator<Item = (Role, &str)> {
    self.0.iter().map(|(r, n)| (*r, &**n))
  }
}

/// One name, from the definition's own and the options alone: a use of it needs no more.
fn name(of: &str, role: Role, options: &Options) -> Option<String> {
  if options.is_left_out(role) {
    return None;
  }
  let renamed = options.renamed(of, role).map(ToOwned::to_owned);
  Some(renamed.unwrap_or_else(|| format!("{of}{}", role.suffix())))
}

/// Step one: the names a definition gives, from its name and its sort.
pub fn names(definition: &Definition, options: &Options) -> Names {
  let mut roles = vec![Role::Filter];
  match definition.sort() {
    Sort::Entity(entity) => {
      roles.extend([Role::Order, Role::OrderField]);
      if entity.key_parts() > 1 {
        roles.push(Role::Key);
      }
    }
    Sort::Composite(composite) => {
      if composite.operand() {
        roles.push(Role::Operand);
      }
    }
  }
  if options.constants == Place::Beside {
    roles.push(Role::Fields);
  }
  Names(
    roles
      .into_iter()
      .filter_map(|r| Some((r, name(definition.name(), r, options)?)))
      .collect(),
  )
}

/// Step two: the input that a member or a relation takes. It adds no name.
#[vitrina::variants(suffix = Pick)]
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[non_exhaustive]
pub enum Pick {
  /// A shipped input.
  Shared {
    /// Its name, one of `inputs()`.
    of: &'static str,
    /// Its arguments.
    args: Vec<Pick>,
  },
  /// A scalar, as it was said.
  Scalar(String),
  /// A definition's own filter.
  Own(String),
  /// None, and why.
  Skipped(Skip),
}

impl fmt::Display for Pick {
  /// `Ordered<Int>`: an argument stands as its name alone, so one instance has one form.
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Shared(SharedPick { of, args }) => {
        write!(f, "{of}<")?;
        for (i, a) in args.iter().enumerate() {
          write!(f, "{}{a}", if i > 0 { ", " } else { "" })?;
        }
        f.write_str(">")
      }
      Self::Scalar(n) | Self::Own(n) => f.write_str(n),
      Self::Skipped(why) => write!(f, "(skipped: {why})"),
    }
  }
}

fn shared(null: bool, one: &'static str, twin: &'static str, args: Vec<Pick>) -> Pick {
  Pick::Shared(SharedPick::new(if null { twin } else { one }, args))
}

/// The input that a member takes.
pub fn pick(member: &Member, options: &Options) -> Pick {
  match member.asked() {
    None => Pick::Skipped(Skip::Unsaid),
    Some(asked) => pick_shape(
      asked.shape(),
      asked,
      member.regex(),
      asked.nullable(),
      options,
    ),
  }
}

fn pick_shape(shape: &Shape, asked: &AskedAs, regex: bool, null: bool, options: &Options) -> Pick {
  let said = || Pick::Scalar(asked.said().to_owned());
  match shape {
    Shape::One(ops) => {
      let (one, twin) = match ops {
        Ops::Opaque => return Pick::Skipped(Skip::NoOperator),
        Ops::Equal => ("Equal", "EqualOrNull"),
        Ops::Ordered => ("Ordered", "OrderedOrNull"),
        Ops::Textual if regex => ("Matching", "MatchingOrNull"),
        Ops::Textual => ("Textual", "TextualOrNull"),
        Ops::Flags => ("Flags", "FlagsOrNull"),
      };
      shared(null, one, twin, vec![said()])
    }
    Shape::Composite(composite) if !composite.asked() => Pick::Skipped(Skip::NoFilter),
    Shape::Composite(composite) => name(composite.name(), Role::Filter, options)
      .map_or(Pick::Skipped(Skip::FiltersLeftOut), Pick::Own),
    Shape::Many(many) => match (
      many.inside(),
      pick_shape(many.inside(), asked, regex, many.null(), options),
    ) {
      (Shape::Many(_), _) => Pick::Skipped(Skip::ListOfLists),
      (_, Pick::Skipped(why)) => Pick::Skipped(why),
      (_, Pick::Own(filter)) => shared(null, "Each", "EachOrNull", vec![Pick::Own(filter)]),
      (_, element) => shared(null, "Items", "ItemsOrNull", vec![said(), element]),
    },
    Shape::Map => Pick::Skipped(Skip::Map),
  }
}

/// The input that a relation of this definition takes. A target without a filter is an error at the relation.
pub fn pick_relation(
  of: &Definition,
  relation: &Relation,
  options: &Options,
) -> Result<Pick, ModelError> {
  match name(relation.to(), Role::Filter, options) {
    Some(filter) if relation.asked() => Ok(shared(
      relation.many(),
      "To",
      "Each",
      vec![Pick::Own(filter)],
    )),
    _ => Err(ModelError::NoFilter(NoFilterError::new(
      of.name().to_owned(),
      relation.name().to_owned(),
      relation.to().to_owned(),
    ))),
  }
}

/// The type that holds an entity's key: its one member's own; `XKey` for several, or the tuple of their types where that name is left out.
/// `None` for a composite, and for a key that names no member.
pub fn key_type(model: &Model, options: &Options) -> Option<String> {
  let parts = || {
    model
      .key()
      .iter()
      .map(|k| {
        let member = model.members().iter().find(|m| m.name() == k);
        member.map(Member::rust)
      })
      .collect::<Option<Vec<_>>>()
  };
  match (model.definition().sort(), &*parts()?) {
    (Sort::Composite(_), _) | (_, []) => None,
    (_, [one]) => Some((*one).to_string()),
    (_, several) => Some(
      name(model.definition().name(), Role::Key, options)
        .unwrap_or_else(|| format!("({})", several.join(", "))),
    ),
  }
}

/// From a Rust name to the neutral one: `HTTPLog` is `http_log`.
pub fn snake(rust: &str) -> String {
  let c: Vec<char> = rust.chars().collect();
  let mut out = String::with_capacity(rust.len() + 4);
  for (i, x) in c.iter().enumerate() {
    let begins = i > 0 && x.is_ascii_uppercase() && c[i - 1] != '_';
    if begins
      && (!c[i - 1].is_ascii_uppercase() || c.get(i + 1).is_some_and(char::is_ascii_lowercase))
    {
      out.push('_');
    }
    out.push(x.to_ascii_lowercase());
  }
  out
}

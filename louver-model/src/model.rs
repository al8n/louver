//! The model of an entity, a composite and an enum, and what is wrong with one.
use crate::{
  CompositeSort, EntitySort, ModelError, NullPlace, Ops, PolicyWord, Sort, Store,
  error::{
    DerivedError, EmptyUniqueError, FoldedError, GuardWordError, KeyPartsError, KeySizeError,
    MisplacedError, NameError, NoMemberError, NoNumberError, NoValueError, NullKeyError,
    OneFieldError, PairsError, RepeatedError, SameNumberError, SkippedError, SortPathError,
    TwiceError, UnstoredError,
  },
  snake,
};
use std::{
  borrow::ToOwned,
  boxed::Box,
  collections::{BTreeMap, BTreeSet},
  format,
  string::String,
  vec,
  vec::Vec,
};
use vitrina::View;

#[cfg(test)]
mod tests;

/// The shape of a member, as an input needs to know it.
#[vitrina::variants(suffix = Shape, view(new))]
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[non_exhaustive]
pub enum Shape {
  /// A scalar, by what it may be asked.
  One(Ops),
  /// A composite.
  Composite {
    /// Its definition's name.
    #[view(new(into))]
    name: String,
    /// Whether it asked for a filter.
    #[view(default, with)]
    asked: bool,
  },
  /// A collection.
  Many {
    /// An element.
    #[view(new(type = Shape, fn = Box::new))]
    inside: Box<Shape>,
    /// Whether an element may be null.
    #[view(default, with)]
    null: bool,
  },
  /// A map.
  Map,
}

impl Shape {
  /// A collection whose elements are never null.
  pub fn many(inside: Shape) -> Self {
    Self::Many(ManyShape::new(inside))
  }

  /// A collection whose elements may be null.
  pub fn many_or_null(inside: Shape) -> Self {
    Self::Many(ManyShape::new(inside).with_null(true))
  }
}

/// The words for the layers of a foreign type: `nullable(list(as = Codec))`.
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[non_exhaustive]
pub enum Words {
  /// `as = Path`: the type that speaks for a foreign one.
  As(String),
  /// `bytes`.
  Bytes,
  /// `list(..)`.
  List(Box<Words>),
  /// `set(..)`.
  Set(Box<Words>),
  /// `nullable(..)`.
  Nullable(Box<Words>),
}

/// How generated code reads and sets a member.
#[vitrina::variants(suffix = Access, view(new))]
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[non_exhaustive]
pub enum Access {
  /// By the field of that Rust name.
  Field(String),
  /// By the owner's methods.
  Methods {
    /// `fn(&self) -> &T`.
    #[view(new(into))]
    get: String,
    /// `fn(&mut self, T)`. Only what builds a row needs it.
    #[view(default, option, with(into), skip(ref, ref_mut))]
    set: Option<String>,
  },
}

/// What an input needs to know of a member.
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[view(new)]
pub struct AskedAs {
  /// The scalar as a schema or a caller says it: the argument of a shipped input.
  #[view(new(into))]
  said: String,
  /// Its shape.
  shape: Shape,
  /// Whether the member may be null.
  #[view(default)]
  nullable: bool,
}

impl AskedAs {
  /// What an input needs to know of a member that may be null.
  pub fn or_null(said: impl Into<String>, shape: Shape) -> Self {
    Self {
      nullable: true,
      ..Self::new(said, shape)
    }
  }
}

/// A member of an entity or of a composite.
#[derive(Clone, Debug, PartialEq, Eq, View)]
pub struct Member {
  /// The neutral name.
  name: String,
  /// The final Rust type, layers and all.
  rust: String,
  /// How it is read and set.
  #[view(with)]
  access: Access,
  /// The words for a foreign type's layers.
  #[view(option, with, skip(ref, ref_mut))]
  words: Option<Words>,
  /// Earlier names.
  #[view(with)]
  was: Vec<String>,
  /// `open` or `restricted`.
  #[view(with)]
  policy: PolicyWord,
  /// The longest value in bytes.
  #[view(option, with, skip(ref, ref_mut))]
  max: Option<u32>,
  /// Where nulls sort.
  #[view(option, with, skip(ref, ref_mut))]
  nulls: Option<NullPlace>,
  /// Whether a client may say where nulls sort.
  #[view(with)]
  client_nulls: bool,
  /// The members that its value follows from.
  #[view(with)]
  derived: Vec<String>,
  /// Whether it takes regular expressions.
  #[view(with)]
  regex: bool,
  /// What an input needs to know. Whoever makes no inputs leaves it out.
  #[view(option, with, skip(ref, ref_mut))]
  asked: Option<AskedAs>,
}

impl Member {
  /// A member that is read by the field of its own name, and says nothing else.
  pub fn new(name: impl Into<String>, rust: impl Into<String>) -> Self {
    let name = name.into();
    Self {
      access: Access::Field(name.clone()),
      name,
      rust: rust.into(),
      words: None,
      was: vec![],
      policy: PolicyWord::Unsaid,
      max: None,
      nulls: None,
      client_nulls: false,
      derived: vec![],
      regex: false,
      asked: None,
    }
  }

  /// Adds an earlier name.
  #[must_use]
  pub fn with_earlier_name(mut self, name: impl Into<String>) -> Self {
    self.was.push(name.into());
    self
  }

  /// Adds a member that its value follows from.
  #[must_use]
  pub fn with_derived_from(mut self, member: impl Into<String>) -> Self {
    self.derived.push(member.into());
    self
  }
}

/// Two members that are equal, one on each side of a join.
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[view(new)]
pub struct Pair {
  /// A member of this side.
  #[view(new(into))]
  mine: String,
  /// The other side's constant, as the user's crate writes it.
  #[view(new(into))]
  its: String,
}

/// What ties a relation's two sides.
#[vitrina::variants(suffix = Tie, view(new))]
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[non_exhaustive]
pub enum Tie {
  /// `ref`: members that hold the target's key, part by part.
  Reference {
    /// The members, in the order of the key.
    by: Vec<String>,
  },
  /// `ref` on a collection: a stored list of keys.
  References {
    /// The collection.
    #[view(new(into))]
    list: String,
  },
  /// `backref`: a reference read backward.
  Back {
    /// The reference's constant, as the user's crate writes it.
    #[view(new(into))]
    of: String,
    /// Whether at most one row holds it.
    #[view(default, with)]
    one: bool,
  },
  /// `join`: equal members.
  Join {
    /// The pairs.
    on: Vec<Pair>,
    /// Whether at most one row matches.
    #[view(default, with)]
    one: bool,
  },
}

/// A relation. A new one says nothing for the policy, and its target has no filter.
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[view(new)]
pub struct Relation {
  /// Its name.
  #[view(new(into))]
  name: String,
  /// The target's definition.
  #[view(new(into))]
  to: String,
  /// The target's Rust type.
  #[view(new(into))]
  target: String,
  /// What ties the two.
  tie: Tie,
  /// `open` or `restricted`.
  #[view(default, with)]
  policy: PolicyWord,
  /// Whether the target has a filter.
  #[view(default, with)]
  asked: bool,
}

impl Relation {
  /// Whether it leads to many rows.
  pub fn many(&self) -> bool {
    match &self.tie {
      Tie::Reference(_) => false,
      Tie::References(_) => true,
      Tie::Back(back) => !back.one,
      Tie::Join(join) => !join.one,
    }
  }
}

/// A definition as its names need it: no member.
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[view(new)]
pub struct Definition {
  /// The neutral name.
  #[view(new(into))]
  name: String,
  /// Its sort.
  sort: Sort,
}

/// The type's one word about a guard.
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[non_exhaustive]
pub enum Guarding {
  /// An entity whose rows need a guard.
  Guarded,
  /// An entity whose rows need none.
  Unguarded,
  /// A composite that leads to no guarded entity.
  Anywhere,
  /// A composite whose references need this context.
  Inside(String),
}

/// An entity or a composite, whole.
#[derive(Clone, Debug, PartialEq, Eq, View)]
pub struct Model {
  /// The neutral name and the sort.
  definition: Definition,
  /// The module that holds the Rust type. Empty: the items stand beside it.
  module: String,
  /// The Rust type's own name, where it is not the neutral one.
  #[view(option, with(into), skip(ref, ref_mut))]
  rust: Option<String>,
  /// Its word about a guard.
  #[view(with)]
  guarding: Guarding,
  /// The members of the key, in order.
  key: Vec<String>,
  /// Earlier names.
  #[view(with)]
  was: Vec<String>,
  /// Raised when only the meaning changes.
  #[view(with)]
  revision: u32,
  /// Whether every member is restricted that does not say `open`.
  #[view(with)]
  closed: bool,
  /// Members that name at most one row, each time.
  #[view(with)]
  unique: Vec<Vec<String>>,
  /// The start and the end of a range.
  #[view(get(type = Option<(&str, &str)>, fn = ends))]
  range: Option<(String, String)>,
  /// The members.
  #[view(with)]
  members: Vec<Member>,
  /// The relations.
  #[view(with)]
  relations: Vec<Relation>,
  /// The owner's fields that are no members.
  #[view(with)]
  skipped: Vec<String>,
  /// Paths through references that a client may sort by.
  #[view(with)]
  sort_by: Vec<Vec<String>>,
}

impl Model {
  fn of(definition: Definition, module: String, guarding: Guarding, key: &[&str]) -> Self {
    Self {
      definition,
      module,
      rust: None,
      guarding,
      key: key.iter().map(|k| (*k).to_owned()).collect(),
      was: vec![],
      revision: 0,
      closed: false,
      unique: vec![],
      range: None,
      members: vec![],
      relations: vec![],
      skipped: vec![],
      sort_by: vec![],
    }
  }

  /// An entity: what it has to say stands here.
  pub fn entity(
    name: impl Into<String>,
    module: impl Into<String>,
    key: &[&str],
    guarding: Guarding,
  ) -> Self {
    let key_parts = u8::try_from(key.len()).unwrap_or(u8::MAX);
    Self::of(
      Definition::new(name, Sort::Entity(EntitySort::new(key_parts))),
      module.into(),
      guarding,
      key,
    )
  }

  /// A composite that is not compared as a whole.
  pub fn composite(name: impl Into<String>, module: impl Into<String>) -> Self {
    Self::of_composite(name.into(), module.into(), CompositeSort::new())
  }

  /// A composite that is compared as a whole.
  pub fn composite_operand(name: impl Into<String>, module: impl Into<String>) -> Self {
    Self::of_composite(
      name.into(),
      module.into(),
      CompositeSort::new().with_operand(true),
    )
  }

  fn of_composite(name: String, module: String, sort: CompositeSort) -> Self {
    Self::of(
      Definition::new(name, Sort::Composite(sort)),
      module,
      Guarding::Anywhere,
      &[],
    )
  }

  /// Adds an earlier name.
  #[must_use]
  pub fn with_earlier_name(mut self, name: impl Into<String>) -> Self {
    self.was.push(name.into());
    self
  }

  /// Adds members that name at most one row together.
  #[must_use]
  pub fn with_unique_members(mut self, members: Vec<String>) -> Self {
    self.unique.push(members);
    self
  }

  /// Names the start and the end of a range.
  #[must_use]
  pub fn with_range(mut self, start: impl Into<String>, end: impl Into<String>) -> Self {
    self.range = Some((start.into(), end.into()));
    self
  }

  /// Adds a member.
  #[must_use]
  pub fn with_member(mut self, member: Member) -> Self {
    self.members.push(member);
    self
  }

  /// Adds a relation.
  #[must_use]
  pub fn with_relation(mut self, relation: Relation) -> Self {
    self.relations.push(relation);
    self
  }

  /// Adds a field of the owner's that is no member.
  #[must_use]
  pub fn with_skipped_field(mut self, field: impl Into<String>) -> Self {
    self.skipped.push(field.into());
    self
  }

  /// Adds a path that a client may sort by.
  #[must_use]
  pub fn with_sort_path(mut self, path: Vec<String>) -> Self {
    self.sort_by.push(path);
    self
  }

  /// The path of the Rust type.
  pub fn path(&self) -> String {
    path(
      &self.module,
      self.rust.as_deref().unwrap_or(&self.definition.name),
    )
  }

  /// What can be told without the Rust type. The compiler tells the rest, on the emitted items.
  pub fn check(&self) -> Result<(), ModelError> {
    let definition = || self.definition.name.clone();
    let known = |name: &str| self.members.iter().find(|m| m.name == name);
    let member = |name: &String| {
      known(name)
        .map(|_| ())
        .ok_or_else(|| ModelError::NoMember(NoMemberError::new(definition(), name.clone())))
    };
    let once = |word: &'static str, names: &[String]| match repeated(names.iter()) {
      Some(m) => Err(ModelError::Repeated(RepeatedError::new(
        definition(),
        word,
        m.clone(),
      ))),
      None => Ok(()),
    };
    // the sort's own words
    let entity = match self.definition.sort {
      Sort::Entity(entity) => {
        let key_parts = entity.key_parts();
        if usize::from(key_parts) != self.key.len() {
          return Err(ModelError::KeyParts(KeyPartsError::new(
            definition(),
            key_parts,
            self.key.len(),
          )));
        }
        if !(1..=8).contains(&key_parts) {
          return Err(ModelError::KeySize(KeySizeError::new(
            definition(),
            self.key.len(),
          )));
        }
        true
      }
      Sort::Composite(_) => false,
    };
    if entity != matches!(self.guarding, Guarding::Guarded | Guarding::Unguarded) {
      return Err(ModelError::GuardWord(GuardWordError::new(definition())));
    }
    let misplaced = [
      ("key", !entity && !self.key.is_empty()),
      ("unique", !entity && !self.unique.is_empty()),
      ("revision", !entity && self.revision > 0),
      ("sort_by", !entity && !self.sort_by.is_empty()),
      ("range", entity && self.range.is_some()),
    ];
    if let Some((word, _)) = misplaced.into_iter().find(|w| w.1) {
      return Err(ModelError::Misplaced(MisplacedError::new(
        definition(),
        word,
      )));
    }
    // the names
    let names = || {
      self
        .members
        .iter()
        .map(|m| &m.name)
        .chain(self.relations.iter().map(|r| &r.name))
    };
    let earlier = self
      .was
      .iter()
      .chain(self.members.iter().flat_map(|m| &m.was));
    // those of other definitions, and of what an input is made over: they are printed too
    let asked = || self.members.iter().filter_map(|m| m.asked.as_ref());
    let others = self
      .relations
      .iter()
      .map(|r| &r.to)
      .chain(asked().map(|a| &a.said))
      .chain(asked().filter_map(|a| composite(&a.shape)))
      .chain(self.sort_by.iter().flatten());
    if let Some(name) = core::iter::once(&self.definition.name)
      .chain(names())
      .chain(earlier)
      .chain(others)
      .find(|n| !is_name(n))
    {
      return Err(ModelError::Name(NameError::new(definition(), name.clone())));
    }
    if let Some(name) = repeated(names()) {
      return Err(ModelError::Twice(TwiceError::new(
        definition(),
        name.clone(),
      )));
    }
    if let Some(field) = self.skipped.iter().find(|s| {
      self
        .members
        .iter()
        .any(|m| m.access == Access::Field((*s).clone()))
    }) {
      return Err(ModelError::Skipped(SkippedError::new(
        definition(),
        field.clone(),
      )));
    }
    let fields = self.members.iter().filter_map(|m| match &m.access {
      Access::Field(f) => Some(f),
      Access::Methods(_) => None,
    });
    if let Some(field) = repeated(fields) {
      return Err(ModelError::OneField(OneFieldError::new(
        definition(),
        field.clone(),
      )));
    }
    // what the words name
    self.key.iter().try_for_each(member)?;
    once("key", &self.key)?;
    let null = |m: &Member| {
      m.asked.as_ref().is_some_and(|a| a.nullable) || matches!(m.words, Some(Words::Nullable(_)))
    };
    if let Some(part) = self.key.iter().find(|k| known(k).is_some_and(null)) {
      return Err(ModelError::NullKey(NullKeyError::new(
        definition(),
        part.clone(),
      )));
    }
    for unique in &self.unique {
      if unique.is_empty() {
        return Err(ModelError::EmptyUnique(EmptyUniqueError::new(definition())));
      }
      unique.iter().try_for_each(member)?;
      once("unique", unique)?;
    }
    if let Some((start, end)) = &self.range {
      [start, end].into_iter().try_for_each(member)?;
      once("range", &[start.clone(), end.clone()])?;
    }
    for m in &self.members {
      m.derived.iter().try_for_each(member)?;
      once("derived", &m.derived)?;
      if let Some(source) = m
        .derived
        .iter()
        .find(|s| known(s).is_some_and(|s| !s.derived.is_empty() || s.name == m.name))
      {
        return Err(ModelError::Derived(DerivedError::new(
          definition(),
          m.name.clone(),
          source.clone(),
        )));
      }
    }
    for r in &self.relations {
      let (mine, most): (Vec<&String>, usize) = match &r.tie {
        Tie::Reference(tie) => (tie.by.iter().collect(), 8),
        Tie::References(tie) => (vec![&tie.list], 1),
        Tie::Join(tie) => (tie.on.iter().map(|p| &p.mine).collect(), 9),
        Tie::Back(_) => continue,
      };
      if mine.is_empty() || mine.len() > most {
        return Err(ModelError::Pairs(PairsError::new(
          definition(),
          r.name.clone(),
          most,
          mine.len(),
        )));
      }
      mine.into_iter().try_for_each(member)?;
    }
    for p in &self.sort_by {
      let starts = p.first().is_some_and(|s| {
        known(s).is_some() || self.relations.iter().any(|r| r.name == *s && !r.many())
      });
      if !starts || !(2..=8).contains(&p.len()) {
        return Err(ModelError::SortPath(SortPathError::new(
          definition(),
          p.join("."),
        )));
      }
    }
    Ok(())
  }
}

fn ends(range: &Option<(String, String)>) -> Option<(&str, &str)> {
  range
    .as_ref()
    .map(|(start, end)| (start.as_str(), end.as_str()))
}

fn path(module: &str, name: &str) -> String {
  if module.is_empty() {
    name.to_owned()
  } else {
    format!("{module}::{name}")
  }
}

/// Not empty, and no control character: a name goes into messages, tokens and snapshots.
fn is_name(name: &str) -> bool {
  !name.is_empty() && !name.chars().any(char::is_control)
}

/// The composite that a shape ends in.
fn composite(shape: &Shape) -> Option<&String> {
  match shape {
    Shape::Composite(of) => Some(&of.name),
    Shape::Many(many) => composite(&many.inside),
    Shape::One(_) | Shape::Map => None,
  }
}

fn repeated<'a, T: Ord>(mut all: impl Iterator<Item = &'a T>) -> Option<&'a T> {
  let mut seen = BTreeSet::new();
  all.find(|x| !seen.insert(*x))
}

/// A value of an enum.
#[derive(Clone, Debug, PartialEq, Eq, View)]
pub struct EnumValue {
  /// The neutral name.
  #[view(with(into))]
  name: String,
  /// The Rust variant.
  variant: String,
  /// Earlier names.
  #[view(with)]
  was: Vec<String>,
  /// Its number.
  #[view(option, with, skip(ref, ref_mut))]
  number: Option<u32>,
}

impl EnumValue {
  /// A value whose name is the variant's, in snake case.
  pub fn new(variant: impl Into<String>) -> Self {
    let variant = variant.into();
    Self {
      name: snake(&variant),
      variant,
      was: vec![],
      number: None,
    }
  }

  /// Adds an earlier name.
  #[must_use]
  pub fn with_earlier_name(mut self, name: impl Into<String>) -> Self {
    self.was.push(name.into());
    self
  }
}

/// The variant that holds what an enum does not know.
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[view(new)]
pub struct CatchAll {
  /// The Rust variant.
  #[view(new(into))]
  variant: String,
  /// The Rust type inside it: of a number, or of a name.
  #[view(new(into))]
  rust: String,
}

/// An enum. A new one is closed, and stored by name.
#[derive(Clone, Debug, PartialEq, Eq, View)]
#[view(new)]
pub struct EnumModel {
  /// The neutral name.
  #[view(new(into))]
  name: String,
  /// The module that holds the Rust type. Empty: the items stand beside it.
  #[view(new(into))]
  module: String,
  /// The Rust type's own name, where it is not the neutral one.
  #[view(default, option, with(into), skip(ref, ref_mut))]
  rust: Option<String>,
  /// Earlier names.
  #[view(default, with)]
  was: Vec<String>,
  /// How it is stored. Unsaid is by name, and an enum with a catch-all has to say.
  #[view(default, option, with, skip(ref, ref_mut))]
  store: Option<Store>,
  /// The catch-all.
  #[view(default, option, with, skip(ref, ref_mut))]
  unknown: Option<CatchAll>,
  /// The values.
  values: Vec<EnumValue>,
}

impl EnumModel {
  /// Adds an earlier name.
  #[must_use]
  pub fn with_earlier_name(mut self, name: impl Into<String>) -> Self {
    self.was.push(name.into());
    self
  }

  /// The path of the Rust type.
  pub fn path(&self) -> String {
    path(&self.module, self.rust.as_deref().unwrap_or(&self.name))
  }

  /// What can be told without the Rust type.
  pub fn check(&self) -> Result<(), ModelError> {
    let definition = || self.name.clone();
    if self.unknown.is_some() && self.store.is_none() {
      return Err(ModelError::Unstored(UnstoredError::new(definition())));
    }
    if self.values.is_empty() {
      return Err(ModelError::NoValue(NoValueError::new(definition())));
    }
    let names = || self.values.iter().map(|v| &v.name);
    let earlier = self
      .was
      .iter()
      .chain(self.values.iter().flat_map(|v| &v.was));
    if let Some(name) = core::iter::once(&self.name)
      .chain(names())
      .chain(earlier)
      .find(|n| !is_name(n))
    {
      return Err(ModelError::Name(NameError::new(definition(), name.clone())));
    }
    let variants = || {
      self
        .values
        .iter()
        .map(|v| &v.variant)
        .chain(self.unknown.as_ref().map(|u| &u.variant))
    };
    if let Some(name) = repeated(names()).or_else(|| repeated(variants())) {
      return Err(ModelError::Twice(TwiceError::new(
        definition(),
        name.clone(),
      )));
    }
    if self.unknown.is_none() {
      let mut seen = BTreeMap::new();
      for name in names() {
        if let Some(first) = seen.insert(name.to_ascii_lowercase(), name) {
          return Err(ModelError::Folded(FoldedError::new(
            definition(),
            first.clone(),
            name.clone(),
          )));
        }
      }
    }
    if self.store == Some(Store::Number)
      && let Some(v) = self.values.iter().find(|v| v.number.is_none())
    {
      return Err(ModelError::NoNumber(NoNumberError::new(
        definition(),
        v.name.clone(),
      )));
    }
    let numbers: Vec<u32> = self.values.iter().filter_map(|v| v.number).collect();
    match repeated(numbers.iter()) {
      Some(n) => Err(ModelError::SameNumber(SameNumberError::new(
        definition(),
        *n,
      ))),
      None => Ok(()),
    }
  }
}

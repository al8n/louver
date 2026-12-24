//! A model of a generator of another crate that builds on this one's. (1) It makes a model of an entity for a struct that other code owns; (2) it adds items
//! beside the emitted ones, whose names it gets from functions and never spells itself, the type of a key among them; (3) it renames or hides them by options,
//! which it makes and passes on; (4) a clash of two names is an error that names both owners. A model is made by a constructor and then by its public fields,
//! never by a literal, so a later field breaks nobody. The emitted items need nothing on the owner's struct: no attribute, no derive, no public field.
#![allow(clippy::all, unexpected_cfgs)]
#![forbid(unsafe_code)]
#![allow(dead_code)]
use std::{
  collections::{BTreeMap, BTreeSet},
  fmt::Write,
};

type S = String;

// ================================================================================= louver-model: no dependency, no syntax tree
/// What a member may be asked. It decides the input type, and never a name.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Ops {
  Opaque,
  Equal,
  Ordered,
  Textual,
  Flags,
}

#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Shape {
  One(Ops),
  Composite { name: S, asked: bool },
  Many(Box<Shape>),
  Map,
}

/// The words for the layers of a foreign type, as the attributes have them: `nullable(list(as = Codec))`.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Words {
  As(S),
  Bytes,
  List(Box<Words>),
  Set(Box<Words>),
  Nullable(Box<Words>),
}

/// How generated code reads and sets a member: by its field, whose Rust name need not be the member's, or by the owner's methods.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Access {
  Field(S),
  Methods { get: S, set: Option<S> },
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Word {
  #[default]
  Unsaid,
  Open,
  Restricted,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NullPlace {
  First,
  Last,
}

/// `rust`: the member's final type, layers and all. `asked`: what an input needs to know of it; whoever makes no inputs leaves it out.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Member {
  pub name: S,
  pub rust: S,
  pub access: Access,
  pub words: Option<Words>,
  pub was: Vec<S>,
  pub policy: Word,
  pub max: Option<u32>,
  pub nulls: Option<NullPlace>,
  pub client_nulls: bool,
  pub derived: Vec<S>,
  pub regex: bool,
  pub asked: Option<AskedAs>,
}

/// `said`: the scalar as a schema or a caller says it, the argument of a shipped input.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct AskedAs {
  pub said: S,
  pub shape: Shape,
  pub nullable: bool,
}

impl AskedAs {
  pub fn new(said: &str, shape: Shape, nullable: bool) -> Self {
    AskedAs {
      said: said.into(),
      shape,
      nullable,
    }
  }
}

impl Member {
  pub fn new(name: &str, rust: &str) -> Self {
    Member {
      name: name.into(),
      rust: rust.into(),
      access: Access::Field(name.into()),
      words: None,
      was: vec![],
      policy: Word::Unsaid,
      max: None,
      nulls: None,
      client_nulls: false,
      derived: vec![],
      regex: false,
      asked: None,
    }
  }
}

/// How a relation is tied: `ref`, `ref` on a collection, `backref`, `join`. A constant of another type stands as the user's crate writes it, since that type may keep its constants elsewhere.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Tie {
  Reference { by: Vec<S> },
  References { list: S },
  Back { of: S, one: bool },
  Join { on: Vec<(S, S)>, one: bool },
}

/// `to`: the target's definition; `target`: its Rust type; `asked`: whether it has a filter.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Relation {
  pub name: S,
  pub to: S,
  pub target: S,
  pub tie: Tie,
  pub policy: Word,
  pub asked: bool,
}

impl Relation {
  pub fn new(name: &str, to: &str, target: &str, tie: Tie) -> Self {
    Relation {
      name: name.into(),
      to: to.into(),
      target: target.into(),
      tie,
      policy: Word::Unsaid,
      asked: false,
    }
  }

  pub fn many(&self) -> bool {
    match &self.tie {
      Tie::Reference { .. } => false,
      Tie::References { .. } => true,
      Tie::Back { one, .. } | Tie::Join { one, .. } => !one,
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Role {
  Filter,
  Order,
  OrderField,
  Operand,
  Key,
  Fields,
}

/// Two sorts, and no third: what a schema calls an interface or a union is a composite with a tag, and its generator's way to use one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sort {
  Entity { key_parts: u8 },
  Composite { operand: bool },
}

/// A definition as step one sees it: its name and its sort. No member.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Definition {
  pub name: S,
  pub sort: Sort,
}

impl Definition {
  pub fn new(name: &str, sort: Sort) -> Self {
    Definition {
      name: name.into(),
      sort,
    }
  }
}

/// The type's one word about a guard: an entity's two, and a composite's two, of which the second names the context that its references need.
#[derive(Clone, Debug, PartialEq)]
pub enum Guarding {
  Guarded,
  Unguarded,
  Anywhere,
  Inside(S),
}

/// A whole definition. `skipped`: fields of the owner's that are no members. `sort_by`: paths through references by which a client may sort.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Model {
  pub definition: Definition,
  pub module: S,
  pub guarding: Guarding,
  pub key: Vec<S>,
  pub was: Vec<S>,
  pub revision: u32,
  pub closed: bool,
  pub unique: Vec<Vec<S>>,
  pub range: Option<(S, S)>,
  pub members: Vec<Member>,
  pub relations: Vec<Relation>,
  pub skipped: Vec<S>,
  pub sort_by: Vec<Vec<S>>,
}

impl Model {
  fn of(definition: Definition, module: &str, guarding: Guarding, key: &[&str]) -> Self {
    Model {
      definition,
      module: module.into(),
      guarding,
      key: key.iter().map(|k| (*k).into()).collect(),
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

  /// The two things that an entity has to say stand in the constructor: its key and its word about a guard.
  pub fn entity(name: &str, module: &str, key: &[&str], guarding: Guarding) -> Self {
    Self::of(
      Definition::new(
        name,
        Sort::Entity {
          key_parts: key.len() as u8,
        },
      ),
      module,
      guarding,
      key,
    )
  }

  pub fn composite(name: &str, module: &str, operand: bool) -> Self {
    Self::of(
      Definition::new(name, Sort::Composite { operand }),
      module,
      Guarding::Anywhere,
      &[],
    )
  }

  /// What can be told without a Rust type. The rest is the compiler's, on the emitted items.
  pub fn check(&self) -> Result<(), S> {
    let n = &self.definition.name;
    let entity = matches!(self.definition.sort, Sort::Entity { .. });
    let known = |m: &S| self.members.iter().any(|x| x.name == *m);
    if entity != matches!(self.guarding, Guarding::Guarded | Guarding::Unguarded) {
      return Err(format!(
        "`{n}`: an entity says `guarded` or `unguarded`, a composite says neither"
      ));
    }
    if let Sort::Entity { key_parts } = self.definition.sort
      && (key_parts == 0 || key_parts as usize != self.key.len())
    {
      return Err(format!(
        "`{n}`: its sort counts {key_parts} parts of a key, and its key has {}",
        self.key.len()
      ));
    }
    let by = self.relations.iter().flat_map(|r| match &r.tie {
      Tie::Reference { by } => by.clone(),
      Tie::References { list } => vec![list.clone()],
      Tie::Join { on, .. } => on.iter().map(|o| o.0.clone()).collect(),
      _ => vec![],
    });
    if let Some(m) = self
      .key
      .iter()
      .chain(self.unique.iter().flatten())
      .cloned()
      .chain(by)
      .chain(self.members.iter().flat_map(|m| m.derived.clone()))
      .find(|m| !known(m))
    {
      return Err(format!("`{n}` has no member `{m}`"));
    }
    let mut seen = BTreeSet::new();
    if let Some(x) = self
      .members
      .iter()
      .map(|m| &m.name)
      .chain(self.relations.iter().map(|r| &r.name))
      .find(|x| !seen.insert(*x))
    {
      return Err(format!("`{n}.{x}` is there twice"));
    }
    Ok(())
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Place {
  /** `Issue::STATE`, on the type itself, which must be the same crate's */
  OnType,
  #[default]
  /** `IssueFields::STATE` */
  Beside,
}

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Options {
  pub rename: BTreeMap<(S, Role), S>,
  pub without: BTreeSet<Role>,
  pub constants: Place,
  pub private: bool,
  pub louver: S,
}

impl Default for Options {
  fn default() -> Self {
    Options {
      rename: BTreeMap::new(),
      without: BTreeSet::new(),
      constants: Place::Beside,
      private: false,
      louver: "louver".into(),
    }
  }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Names(BTreeMap<Role, S>);

impl Names {
  pub fn get(&self, r: Role) -> Option<&str> {
    self.0.get(&r).map(|s| &**s)
  }

  pub fn filter(&self) -> Option<&str> {
    self.get(Role::Filter)
  }

  pub fn iter(&self) -> impl Iterator<Item = &str> {
    self.0.values().map(|s| &**s)
  }
}

/// One name, from the definition's own and from the options alone: so a use of it needs no more than the definition's name.
fn name(of: &str, r: Role, o: &Options) -> Option<S> {
  (!o.without.contains(&r)).then(|| {
    o.rename
      .get(&(of.into(), r))
      .cloned()
      .unwrap_or_else(|| format!("{of}{r:?}"))
  })
}

/// Step one. Every generator that wants one of louver's names calls this, louver's own included: the rule is written once.
pub fn names(d: &Definition, o: &Options) -> Names {
  let mut roles = vec![Role::Filter];
  match d.sort {
    Sort::Entity { key_parts } => {
      roles.extend([Role::Order, Role::OrderField]);
      if key_parts > 1 {
        roles.push(Role::Key)
      }
    }
    Sort::Composite { operand: true } => roles.push(Role::Operand),
    _ => {}
  }
  if o.constants == Place::Beside {
    roles.push(Role::Fields)
  }
  Names(
    roles
      .into_iter()
      .filter_map(|r| Some((r, name(&d.name, r, o)?)))
      .collect(),
  )
}

/// Step two: which input a member takes. One of the shared generics, or the filter of a definition that asked for one itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
  Shared { of: S, args: Vec<Pick> },
  Scalar(S),
  Own(S),
  Skipped(&'static str),
}

fn shared(of: &str, null: bool, args: Vec<Pick>) -> Pick {
  Pick::Shared {
    of: format!("{of}{}", if null { "OrNull" } else { "" }),
    args,
  }
}

pub fn pick(m: &Member, o: &Options) -> Pick {
  let own =
    |of: &str| name(of, Role::Filter, o).map_or(Pick::Skipped("filters are left out"), Pick::Own);
  fn go(s: &Shape, a: &AskedAs, regex: bool, null: bool, own: &dyn Fn(&str) -> Pick) -> Pick {
    let said = || Pick::Scalar(a.said.clone());
    match s {
      Shape::One(ops) => shared(
        match ops {
          Ops::Opaque => return Pick::Skipped("a value without an operator"),
          Ops::Equal => "Equal",
          Ops::Ordered => "Ordered",
          Ops::Textual if regex => "Matching",
          Ops::Textual => "Textual",
          Ops::Flags => "Flags",
        },
        null,
        vec![said()],
      ),
      Shape::Composite { name, asked: true } => own(name),
      Shape::Composite { asked: false, .. } => {
        Pick::Skipped("a composite without a filter of its own")
      }
      Shape::Many(inner) => match go(inner, a, regex, false, own) {
        Pick::Skipped(w) => Pick::Skipped(w),
        Pick::Own(f) => shared("Each", null, vec![Pick::Own(f)]),
        element if matches!(**inner, Shape::One(_)) => shared("Items", null, vec![said(), element]),
        _ => Pick::Skipped("a list of lists"),
      },
      Shape::Map => Pick::Skipped("a map"),
    }
  }
  m.asked
    .as_ref()
    .map_or(Pick::Skipped("its model says nothing for an input"), |a| {
      go(&a.shape, a, m.regex, a.nullable, &own)
    })
}

/// A relation to a definition without a filter is an error at the relation.
pub fn pick_relation(r: &Relation, o: &Options) -> Result<Pick, S> {
  match name(&r.to, Role::Filter, o) {
    Some(f) if r.asked => Ok(shared(
      if r.many() { "Each" } else { "To" },
      false,
      vec![Pick::Own(f)],
    )),
    _ => Err(format!(
      "`{}` leads to `{}`, which has no filter: ask for one there, or leave the relation out",
      r.name, r.to
    )),
  }
}

/// The argument stands as its name alone, without a mark that it is never null: so an instance has one form.
impl Pick {
  fn text(&self) -> S {
    match self {
      Pick::Shared { of, args } => format!(
        "{of}<{}>",
        args.iter().map(|a| a.text()).collect::<Vec<_>>().join(", ")
      ),
      Pick::Scalar(s) | Pick::Own(s) => s.clone(),
      Pick::Skipped(w) => format!("(skipped: {w})"),
    }
  }
}

// ================================================================================= louver-codegen: items from a model, whoever built it
/// The type that holds this definition's key: `XKey` for several parts, or the tuple of their types where that name is left out, else the one member's own. A generator asks, and never repeats the rule.
pub fn key_type(m: &Model, o: &Options) -> Option<S> {
  let parts: Vec<&str> = m
    .key
    .iter()
    .filter_map(|k| m.members.iter().find(|x| x.name == *k))
    .map(|x| &*x.rust)
    .collect();
  match &parts[..] {
    [] => None,
    [one] => Some((*one).into()),
    _ => Some(
      names(&m.definition, o)
        .get(Role::Key)
        .map_or_else(|| format!("({})", parts.join(", ")), Into::into),
    ),
  }
}

fn list(v: &[S]) -> S {
  v.iter()
    .map(|x| format!("{x:?}"))
    .collect::<Vec<_>>()
    .join(", ")
}

/// The impls and the constants. No name of an input is asked for here, so a member may be called `not`.
pub fn entity(m: &Model, o: &Options) -> Result<S, S> {
  m.check()?;
  let (mut s, n, lv) = (S::new(), &m.definition.name, &o.louver);
  let names = names(&m.definition, o);
  let vis = if o.private { "pub(crate)" } else { "pub" };
  let ty = format!("{}::{n}", m.module);
  let place = names.get(Role::Fields).map_or(ty.clone(), Into::into);
  let at = |x: &S| m.members.iter().position(|y| y.name == *x).unwrap();
  let mine = |x: &S| format!("{place}::{}", x.to_uppercase());
  let _ = match names.get(Role::Fields) {
    Some(p) => writeln!(s, "{vis} struct {p};\nimpl {p} {{"),
    None => writeln!(s, "impl {ty} {{"),
  };
  for (i, x) in m.members.iter().enumerate() {
    let _ = writeln!(
      s,
      "    {vis} const {}: {lv}::Path<{ty}, {}> = {lv}::Path::new({i});",
      x.name.to_uppercase(),
      x.rust
    );
  }
  // a relation is a constant too. The target's key is asked of the target's type, so nobody has to know where its constants are
  for (i, r) in m.relations.iter().enumerate() {
    let (t, name) = (&r.target, &r.name);
    let key = |by: &[S]| {
      by.iter()
        .enumerate()
        .map(|(k, x)| format!("{lv}::pair({}, <{t} as {lv}::Entity>::KEY.{k})", mine(x)))
        .collect::<Vec<_>>()
        .join(", ")
    };
    let word = match r.policy {
      Word::Unsaid => "",
      Word::Open => ".open()",
      Word::Restricted => ".restricted()",
    };
    let made = match &r.tie {
      Tie::Reference { by } => format!("{lv}::Link::reference({i}, {name:?}, &[{}])", key(by)),
      Tie::References { list } => format!(
        "{lv}::Link::references({i}, {name:?}, {0}, &[{lv}::pair({0}.item(), <{t} as {lv}::Entity>::KEY.0)])",
        mine(list)
      ),
      Tie::Back { of, one } => format!(
        "{of}.{}({i}, {name:?})",
        if *one { "back_to_one" } else { "back" }
      ),
      Tie::Join { on, one } => format!(
        "{lv}::Link::{}({i}, {name:?}, &[{}])",
        if *one { "join_one" } else { "join" },
        on.iter()
          .map(|(x, y)| format!("{lv}::pair({}, {y})", mine(x)))
          .collect::<Vec<_>>()
          .join(", ")
      ),
    };
    let _ = writeln!(
      s,
      "    {vis} const {}: {lv}::Link<{ty}, {t}, {lv}::{}> = {made}{word};",
      name.to_uppercase(),
      if r.many() { "Many" } else { "One" }
    );
  }
  s.push_str("}\n");
  let member = |x: &Member| {
    let mut t = format!("{lv}::MemberMeta::of::<{}>({:?})", x.rust, x.name);
    if !x.was.is_empty() {
      let _ = write!(t, ".was(&[{}])", list(&x.was));
    }
    t += match x.policy {
      Word::Unsaid => "",
      Word::Open => ".open()",
      Word::Restricted => ".restricted()",
    };
    if let Some(n) = x.max {
      let _ = write!(t, ".max({n})");
    }
    if let Some(p) = x.nulls {
      let _ = write!(t, ".nulls({lv}::NullPlace::{p:?})");
    }
    if x.client_nulls {
      t += ".client_nulls()"
    }
    if !x.derived.is_empty() {
      let _ = write!(
        t,
        ".derived(&{:?})",
        x.derived.iter().map(at).collect::<Vec<_>>()
      );
    }
    if x.regex {
      t += ".regex()"
    }
    t
  };
  let guarding = match &m.guarding {
    Guarding::Guarded => format!("NeedsGuard<<{ty} as {lv}::Guarded>::By>"),
    Guarding::Unguarded => "Ready".into(),
    Guarding::Anywhere => "Anywhere".into(),
    Guarding::Inside(by) => format!("Inside<{by}>"),
  };
  let keys = if m.key.is_empty() {
    vec![]
  } else {
    std::iter::once(&m.key)
      .chain(&m.unique)
      .map(|k| format!("&{:?}", k.iter().map(at).collect::<Vec<_>>()))
      .collect()
  };
  let mut parts = format!(
    "{lv}::Parts::new({n:?}, &[{}], &[{}], &[{}])",
    m.members.iter().map(member).collect::<Vec<_>>().join(", "),
    keys.join(", "),
    m.relations
      .iter()
      .map(|r| format!("{place}::{}.raw()", r.name.to_uppercase()))
      .collect::<Vec<_>>()
      .join(", ")
  );
  if !m.was.is_empty() {
    let _ = write!(parts, ".was(&[{}])", list(&m.was));
  }
  if m.revision > 0 {
    let _ = write!(parts, ".revision({})", m.revision);
  }
  if m.closed {
    parts += ".closed()"
  }
  let _ = writeln!(
    s,
    "impl {lv}::Members for {ty} {{ type Guarding = {lv}::{guarding}; const PARTS: {lv}::Parts = {parts}; }}"
  );
  let _ = if m.key.is_empty() {
    writeln!(s, "impl {lv}::Composite for {ty} {{}}")
  } else {
    let k = |f: &dyn Fn(&Member) -> S| {
      m.key
        .iter()
        .map(|k| f(&m.members[at(k)]) + ",")
        .collect::<S>()
    };
    writeln!(
      s,
      "impl {lv}::Entity for {ty} {{ type KeyPaths = ({}); const KEY: Self::KeyPaths = ({}); }}",
      k(&|x| format!("{lv}::Path<{ty}, {}>", x.rust)),
      k(&|x| mine(&x.name))
    )
  };
  let get = |x: &Member| match &x.access {
    Access::Field(f) => format!("&self.{f}"),
    Access::Methods { get, .. } => format!("self.{get}()"),
  };
  let _ = writeln!(
    s,
    "impl {lv}::Row for {ty} {{ fn cell(&self, member: u16) -> {lv}::Cell<'_> {{ match member {{ {} _ => {lv}::Cell::Null }} }} }}",
    m.members
      .iter()
      .enumerate()
      .map(|(i, x)| format!("{i} => {lv}::cell({}),", get(x)))
      .collect::<S>()
  );
  if !m.relations.is_empty() {
    let _ = writeln!(
      s,
      "const _: () = {{ {} }};",
      m.relations
        .iter()
        .map(|r| format!("let _ = {place}::{};", r.name.to_uppercase()))
        .collect::<S>()
    );
  } // else nobody runs their checks
  Ok(s)
}

/// Rows back, for whoever reads them. An owner whose fields are private is built from its default, by its own setters.
pub fn build(m: &Model, o: &Options) -> Result<S, S> {
  let lv = &o.louver;
  let set = m
    .members
    .iter()
    .enumerate()
    .map(|(i, x)| match &x.access {
      Access::Field(f) => Ok(format!("it.{f} = {lv}::lift(row[{i}]);")),
      Access::Methods { set: Some(set), .. } => Ok(format!("it.{set}({lv}::lift(row[{i}]));")),
      _ => Err(format!(
        "`{}.{}` can be read and not set",
        m.definition.name, x.name
      )),
    })
    .collect::<Result<S, S>>()?;
  Ok(format!(
    "impl {lv}::Build for {0}::{1} {{ fn build(row: &[&str]) -> Self {{ let mut it = <Self as Default>::default(); {set} it }} }}\n",
    m.module, m.definition.name
  ))
}

/// Words that stand beside the members in a filter. An entity's has the groups; a composite's is asked as a whole too, so its operators stand there.
fn taken(s: Sort) -> &'static [&'static str] {
  match s {
    Sort::Entity { .. } => &["and", "or", "not"],
    Sort::Composite { .. } => &[
      "and",
      "or",
      "not",
      "eq",
      "ne",
      "in",
      "notIn",
      "isNull",
      "differsFrom",
    ],
  }
}

/// A filter's fields. Here, where an input is made, and nowhere earlier, a member's name can meet an operator's.
pub fn filter_fields(m: &Model, o: &Options) -> Result<Vec<(S, S)>, S> {
  let mut out = vec![];
  for x in &m.members {
    if taken(m.definition.sort).contains(&&*x.name) {
      return Err(format!(
        "`{}.{}` has the name of an operator of its filter; give it another with `name = \"..\"`",
        m.definition.name, x.name
      ));
    }
    match pick(x, o) {
      Pick::Skipped(_) => {}
      p => out.push((x.name.clone(), p.text())),
    }
  }
  for r in &m.relations {
    out.push((r.name.clone(), pick_relation(r, o)?.text()))
  }
  Ok(out)
}

/// The variants of the order's enum: the entity's own members that have an order, then the paths its author named, their steps joined.
pub fn order_fields(m: &Model) -> Result<Vec<S>, S> {
  let mut out: Vec<(S, S)> = m
    .members
    .iter()
    .filter(|x| {
      x.asked
        .as_ref()
        .is_some_and(|a| matches!(a.shape, Shape::One(Ops::Ordered | Ops::Textual)))
    })
    .map(|x| (x.name.to_uppercase(), format!("the member `{}`", x.name)))
    .collect();
  for p in &m.sort_by {
    let v = p.join("_").to_uppercase();
    if let Some(o) = out.iter().find(|o| o.0 == v) {
      return Err(format!("`{v}` is {} and the path `{}`", o.1, p.join(".")));
    }
    out.push((v, format!("the path `{}`", p.join("."))))
  }
  Ok(out.into_iter().map(|o| o.0).collect())
}

/// How many names two lists hold, or the name that is given twice, with both that give it.
fn together(one: (&str, Vec<S>), other: (&str, Vec<S>)) -> Result<usize, S> {
  let mut seen = BTreeMap::new();
  for (owner, names) in [one, other] {
    for n in names {
      if let Some(first) = seen.insert(n.clone(), owner) {
        return Err(format!("`{n}` is given by {first} and by {owner}"));
      }
    }
  }
  Ok(seen.len())
}

// ================================================================================= the other crate's own generator
mod house {
  use super::*;

  /// The names that it gives, beside louver's.
  pub fn adds(d: &Definition) -> Vec<S> {
    if matches!(d.sort, Sort::Entity { .. }) {
      vec![format!("{}Audit", d.name)]
    } else {
      vec![]
    }
  }

  /// An item beside louver's. It names louver's filter and the entity's key by louver's functions, so a renamed one is still found.
  pub fn audit(m: &Model, o: &Options) -> S {
    let filter = names(&m.definition, o).filter().unwrap().to_string();
    format!(
      "/// Writes down who asked what, and for which row.\npub struct {0}Audit {{ pub filter: &'static str, pub last: Option<{1}> }}\nimpl {0}Audit {{ pub const ASKS: &'static str = \"{filter}\"; }}\n",
      m.definition.name,
      key_type(m, o).expect("an entity has a key")
    )
  }
}

/// A model as another crate writes it: a constructor, then fields. Every member here is reached by the owner's methods.
fn member(name: &str, rust: &str, said: &str, ops: Ops, nullable: bool) -> Member {
  let mut m = Member::new(name, rust);
  m.access = Access::Methods {
    get: name.into(),
    set: Some(format!("set_{name}")),
  };
  m.asked = Some(AskedAs::new(said, Shape::One(ops), nullable));
  m
}

fn issue() -> Model {
  let mut m = Model::entity("Issue", "owner", &["id"], Guarding::Guarded);
  m.revision = 2;
  m.was = vec!["Ticket".into()];
  m.unique = vec![vec!["project_id".into(), "title".into()]];
  m.sort_by = vec![vec!["project".into(), "name".into()]];
  m.members = vec![
    member("id", "i64", "Int", Ops::Ordered, false),
    member("title", "String", "String", Ops::Textual, false),
    member("not", "i64", "Int", Ops::Equal, false),
    member("project_id", "Option<i64>", "Int", Ops::Ordered, true),
  ];
  m.members[1].max = Some(200);
  m.members[1].was = vec!["name".into()];
  m.members[2].policy = Word::Restricted;
  m.members[3].nulls = Some(NullPlace::Last);
  let mut project = Relation::new(
    "project",
    "Project",
    "owner::Project",
    Tie::Reference {
      by: vec!["project_id".into()],
    },
  );
  project.asked = true;
  m.relations = vec![
    project,
    Relation::new(
      "beside",
      "Issue",
      "owner::Issue",
      Tie::Join {
        on: vec![("project_id".into(), "IssueFields::PROJECT_ID".into())],
        one: false,
      },
    ),
  ];
  m
}

fn project() -> Model {
  let mut m = Model::entity("Project", "owner", &["id"], Guarding::Unguarded);
  m.members = vec![
    member("id", "i64", "Int", Ops::Ordered, false),
    member("name", "String", "String", Ops::Textual, false),
  ];
  m.relations = vec![Relation::new(
    "issues",
    "Issue",
    "owner::Issue",
    Tie::Back {
      of: "IssueFields::PROJECT".into(),
      one: false,
    },
  )];
  m
}

fn with(f: impl FnOnce(&mut Options)) -> Options {
  let mut o = Options::default();
  f(&mut o);
  o
}

const LOUVER: &str = r#"mod louver { use std::marker::PhantomData as P; pub enum Cell<'a> { Null, Int(i64), Text(&'a str) }
    pub trait Field { const NULLABLE: bool = false; fn as_cell(&self) -> Cell<'_>; fn read(s: &str) -> Self; } impl Field for i64 { fn as_cell(&self) -> Cell<'_> { Cell::Int(*self) } fn read(s: &str) -> Self { s.parse().unwrap() } } impl Field for String { fn as_cell(&self) -> Cell<'_> { Cell::Text(self) } fn read(s: &str) -> Self { s.into() } }
    impl Field for Option<i64> { const NULLABLE: bool = true; fn as_cell(&self) -> Cell<'_> { self.map_or(Cell::Null, Cell::Int) } fn read(s: &str) -> Self { s.parse().ok() } }
    pub fn cell<T: Field>(v: &T) -> Cell<'_> { v.as_cell() } pub trait Row { fn cell(&self, member: u16) -> Cell<'_>; } pub trait Build { fn build(row: &[&str]) -> Self; } pub fn lift<T: Field>(s: &str) -> T { T::read(s) }
    pub struct Path<E, T> { pub at: u16, of: P<fn() -> (E, T)> } impl<E, T> Path<E, T> { pub const fn new(at: u16) -> Self { Path { at, of: P } } }
    pub struct One; pub struct Many; #[derive(Clone, Copy)] pub struct RawLink { pub name: &'static str, pub to: fn() -> &'static Parts, pub pairs: [(u16, u16); 2], pub len: usize, pub one: bool } pub struct Link<S, T, A>(RawLink, P<fn() -> (S, T, A)>); pub struct Pair<S, T>(u16, u16, P<fn() -> (S, T)>);
    pub trait Same<K> {} impl Same<i64> for i64 {} impl Same<i64> for Option<i64> {} impl Same<Option<i64>> for Option<i64> {} pub const fn pair<S, T, A: Same<B>, B>(mine: Path<S, A>, its: Path<T, B>) -> Pair<S, T> { Pair(mine.at, its.at, P) }
    pub const fn parts<T: Members>() -> &'static Parts { const { &T::PARTS } } const fn make<S, T: Members, A>(name: &'static str, p: &[Pair<S, T>], one: bool) -> Link<S, T, A> { let mut pairs = [(0, 0); 2]; let mut i = 0; while i < p.len() { pairs[i] = (p[i].0, p[i].1); i += 1 } Link(RawLink { name, to: parts::<T>, pairs, len: p.len(), one }, P) }
    impl<S, T: Members> Link<S, T, One> { pub const fn reference(_: u16, name: &'static str, p: &[Pair<S, T>]) -> Self { make(name, p, true) } } impl<S, T: Members> Link<S, T, Many> { pub const fn join(_: u16, name: &'static str, p: &[Pair<S, T>]) -> Self { make(name, p, false) } }
    impl<S: Members, T, A> Link<S, T, A> { pub const fn back(self, _: u16, name: &'static str) -> Link<T, S, Many> { let mut r = self.0; r.name = name; r.to = parts::<S>; r.one = false; let mut i = 0; while i < r.len { r.pairs[i] = (r.pairs[i].1, r.pairs[i].0); i += 1 } Link(r, P) } } impl<S, T, A> Link<S, T, A> { pub const fn raw(self) -> RawLink { self.0 } }
    #[derive(Debug, PartialEq)] pub enum NullPlace { First, Last } pub struct MemberMeta { pub name: &'static str, pub nullable: bool, pub was: &'static [&'static str], pub restricted: bool, pub max: Option<u32>, pub nulls: Option<NullPlace> }
    impl MemberMeta { pub const fn of<T: Field>(name: &'static str) -> Self { MemberMeta { name, nullable: T::NULLABLE, was: &[], restricted: false, max: None, nulls: None } } pub const fn was(mut self, v: &'static [&'static str]) -> Self { self.was = v; self } pub const fn restricted(mut self) -> Self { self.restricted = true; self } pub const fn max(mut self, n: u32) -> Self { self.max = Some(n); self } pub const fn nulls(mut self, p: NullPlace) -> Self { self.nulls = Some(p); self } }
    pub struct Parts { pub name: &'static str, pub members: &'static [MemberMeta], pub keys: &'static [&'static [u16]], pub links: &'static [RawLink], pub was: &'static [&'static str], pub revision: u32 }
    impl Parts { pub const fn new(name: &'static str, members: &'static [MemberMeta], keys: &'static [&'static [u16]], links: &'static [RawLink]) -> Self { Parts { name, members, keys, links, was: &[], revision: 0 } } pub const fn was(mut self, v: &'static [&'static str]) -> Self { self.was = v; self } pub const fn revision(mut self, n: u32) -> Self { self.revision = n; self } }
    pub struct Ready; pub struct NeedsGuard<By>(P<fn() -> By>); pub trait Stands<T> { const GUARDED: bool; } impl<T> Stands<T> for Ready { const GUARDED: bool = false; } impl<By, T: Guarded<By = By>> Stands<T> for NeedsGuard<By> { const GUARDED: bool = true; }
    pub trait Members: Sized + 'static { type Guarding: Stands<Self>; const PARTS: Parts; } pub trait Entity: Members { type KeyPaths; const KEY: Self::KeyPaths; } pub trait Guarded: Entity<Guarding = NeedsGuard<Self::By>> { type By; fn guard(by: &Self::By) -> (u16, i64); } }
/// The owner's structs, as another generator wrote them: private fields, nothing of louver's on them.
mod owner { #[derive(Default)] pub struct Issue { id: i64, title: String, not: i64, project_id: Option<i64> } impl Issue { pub fn id(&self) -> &i64 { &self.id } pub fn title(&self) -> &String { &self.title } pub fn not(&self) -> &i64 { &self.not } pub fn project_id(&self) -> &Option<i64> { &self.project_id }
        pub fn set_id(&mut self, v: i64) { self.id = v } pub fn set_title(&mut self, v: String) { self.title = v } pub fn set_not(&mut self, v: i64) { self.not = v } pub fn set_project_id(&mut self, v: Option<i64>) { self.project_id = v } }
    #[derive(Default)] pub struct Project { id: i64, name: String } impl Project { pub fn id(&self) -> &i64 { &self.id } pub fn name(&self) -> &String { &self.name } } }
/// The application's own, beside the generated items.
impl louver::Guarded for owner::Issue { type By = i64; fn guard(by: &i64) -> (u16, i64) { (IssueFields::NOT.at, *by) } }"#;

const USES: &str = r#"fn main() { use louver::{Build, Cell, Guarded, Members, Row, Stands}; let i = owner::Issue::build(&["7", "late", "1", ""]); assert!(matches!((i.cell(IssueFields::ID.at), i.cell(IssueFields::TITLE.at), i.cell(IssueFields::NOT.at), i.cell(3)), (Cell::Int(7), Cell::Text("late"), Cell::Int(1), Cell::Null)));
    let a = IssueAudit { filter: IssueAudit::ASKS, last: Some(*i.id()) }; assert_eq!((a.filter, a.last), ("IssueFilter", Some(7)));
    let (p, q) = (&owner::Issue::PARTS, &owner::Project::PARTS); assert_eq!((p.name, p.was, p.revision, p.keys), ("Issue", &["Ticket"][..], 2, &[&[0][..], &[3, 1]][..])); assert_eq!(p.members.iter().map(|m| (m.name, m.nullable, m.restricted, m.max)).collect::<Vec<_>>(), [("id", false, false, None), ("title", false, false, Some(200)), ("not", false, true, None), ("project_id", true, false, None)]); assert_eq!((p.members[1].was, &p.members[3].nulls), (&["name"][..], &Some(louver::NullPlace::Last)));
    let shown = |l: &louver::RawLink| (l.name, (l.to)().name, l.pairs[..l.len].to_vec(), l.one); assert_eq!((shown(&p.links[0]), shown(&p.links[1]), shown(&q.links[0])), (("project", "Project", vec![(3, 0)], true), ("beside", "Issue", vec![(3, 3)], false), ("issues", "Issue", vec![(0, 3)], false)));
    fn guarded<T: Members>() -> bool { <T::Guarding as Stands<T>>::GUARDED } assert!(guarded::<owner::Issue>() && !guarded::<owner::Project>() && owner::Issue::guard(&4) == (2, 4)); println!("the owner's structs have louver's items, their metadata say what the models said, and nothing of louver's is on them") }"#;

#[test]
fn laws() {
  let o = Options::default();
  let entity_ = |name, key_parts| Definition::new(name, Sort::Entity { key_parts });
  let all = |d: &Definition, o: &Options| names(d, o).iter().collect::<Vec<_>>().join(" ");
  assert_eq!(
    (all(&entity_("Issue", 1), &o), all(&entity_("Line", 2), &o)),
    (
      "IssueFilter IssueOrder IssueOrderField IssueFields".into(),
      "LineFilter LineOrder LineOrderField LineKey LineFields".into()
    )
  );
  let on_type = with(|o| o.constants = Place::OnType);
  assert_eq!(
    (
      all(
        &Definition::new("Money", Sort::Composite { operand: true }),
        &o
      ),
      all(
        &Definition::new("Owner", Sort::Composite { operand: false }),
        &on_type
      )
    ),
    (
      "MoneyFilter MoneyOperand MoneyFields".into(),
      "OwnerFilter".into()
    )
  );
  // step two picks, and adds no name; the argument has one form, so a target without generics gets one name for one instance
  let m = |shape, nullable, regex| {
    let mut m = Member::new("m", "i64");
    m.regex = regex;
    m.asked = Some(AskedAs::new("Int", shape, nullable));
    pick(&m, &o).text()
  };
  let int = || Shape::One(Ops::Ordered);
  let money = |asked| Shape::Composite {
    name: "Money".into(),
    asked,
  };
  assert_eq!(
    [
      m(int(), false, false),
      m(int(), true, false),
      m(Shape::Many(Box::new(int())), true, false),
      m(Shape::Many(Box::new(money(true))), false, false),
      m(money(false), false, false),
      m(Shape::Map, false, false),
      m(Shape::One(Ops::Textual), false, true),
      pick(&Member::new("m", "i64"), &o).text()
    ],
    [
      "Ordered<Int>",
      "OrderedOrNull<Int>",
      "ItemsOrNull<Int, Ordered<Int>>",
      "Each<MoneyFilter>",
      "(skipped: a composite without a filter of its own)",
      "(skipped: a map)",
      "Matching<Int>",
      "(skipped: its model says nothing for an input)"
    ]
  );
  let to = |one, asked, o: &Options| {
    let mut r = Relation::new(
      "project",
      "Project",
      "owner::Project",
      Tie::Back {
        of: String::new(),
        one,
      },
    );
    r.asked = asked;
    pick_relation(&r, o).map(|p| p.text())
  };
  assert_eq!(
    (to(true, true, &o), to(false, true, &o)),
    (
      Ok("To<ProjectFilter>".into()),
      Ok("Each<ProjectFilter>".into())
    )
  );
  assert!(
    to(true, false, &o)
      .unwrap_err()
      .contains("`Project`, which has no filter")
  );
  let renamed = with(|o| {
    o.rename
      .insert(("Project".into(), Role::Filter), "FindProjects".into());
  });
  assert_eq!(to(true, true, &renamed), Ok("To<FindProjects>".into())); // a renamed filter is renamed wherever it is used
  // a member's name meets an operator's where an input is made, and not before: `entity` takes `not`, a filter names the fault
  let mut plain = issue();
  plain.relations.truncate(1);
  assert!(
    entity(&plain, &o).is_ok()
      && filter_fields(&plain, &o)
        .unwrap_err()
        .contains("`Issue.not` has the name of an operator")
  );
  let called = |name: &str, sort| {
    let mut m = plain.clone();
    m.definition.sort = sort;
    m.members[2].name = name.into();
    filter_fields(&m, &o)
  };
  assert_eq!(
    called("eq", Sort::Entity { key_parts: 1 })
      .unwrap()
      .iter()
      .map(|f| (&*f.0, &*f.1))
      .collect::<Vec<_>>(),
    [
      ("id", "Ordered<Int>"),
      ("title", "Textual<String>"),
      ("eq", "Equal<Int>"),
      ("project_id", "OrderedOrNull<Int>"),
      ("project", "To<ProjectFilter>")
    ]
  );
  assert!(called("eq", Sort::Composite { operand: true }).is_err());
  // an order sorts by its own members and by the paths its author named; two of one name are an error that names both
  assert_eq!(
    order_fields(&issue()).unwrap(),
    ["ID", "TITLE", "PROJECT_ID", "PROJECT_NAME"]
  );
  let mut twice = issue();
  twice.members[0].name = "project_name".into();
  assert_eq!(
    order_fields(&twice).unwrap_err(),
    "`PROJECT_NAME` is the member `project_name` and the path `project.name`"
  );
  // the type of a key, for whoever holds one: of one part, of two, renamed, left out; and none without a key
  let mut two = Model::entity("Issue", "owner", &["project_id", "id"], Guarding::Guarded);
  two.members = issue().members;
  let named = with(|o| {
    o.rename
      .insert(("Issue".into(), Role::Key), "IssueRef".into());
  });
  let without = with(|o| {
    o.without.insert(Role::Key);
  });
  assert_eq!(
    [
      key_type(&issue(), &o),
      key_type(&two, &o),
      key_type(&two, &named),
      key_type(&two, &without)
    ]
    .map(Option::unwrap),
    ["i64", "IssueKey", "IssueRef", "(Option<i64>, i64)"]
  );
  two.key.clear();
  assert_eq!(key_type(&two, &o), None);
  // what a model by hand can get wrong is told by name
  let wrong = |f: &dyn Fn(&mut Model)| {
    let mut m = issue();
    f(&mut m);
    m.check().unwrap_err()
  };
  assert_eq!(
    [
      wrong(&|m| m.guarding = Guarding::Anywhere),
      wrong(&|m| m.key.push("title".into())),
      wrong(&|m| m.unique[0][0] = "nobody".into()),
      wrong(&|m| m.relations[1].name = "title".into())
    ],
    [
      "`Issue`: an entity says `guarded` or `unguarded`, a composite says neither",
      "`Issue`: its sort counts 1 parts of a key, and its key has 2",
      "`Issue` has no member `nobody`",
      "`Issue.title` is there twice"
    ]
  );
  // two generators, one set of options; a clash names both; a rename moves louver's name for everyone who asked for it by `names`
  let ds = [entity_("Issue", 1), entity_("User", 1)];
  let louvers = |o: &Options| {
    (
      "louver",
      ds.iter()
        .flat_map(|d| names(d, o).iter().map(S::from).collect::<Vec<_>>())
        .collect::<Vec<_>>(),
    )
  };
  let run = |o: &Options| {
    together(
      louvers(o),
      ("the audit", ds.iter().flat_map(house::adds).collect()),
    )
  };
  assert_eq!(run(&o), Ok(10));
  assert_eq!(
    together(("a type", vec!["IssueFilter".into()]), louvers(&o)),
    Err("`IssueFilter` is given by a type and by louver".into())
  );
  let called = |filter: &str| {
    with(|o| {
      o.rename
        .insert(("Issue".into(), Role::Filter), filter.into());
    })
  };
  assert_eq!(
    run(&called("IssueAudit")),
    Err("`IssueAudit` is given by louver and by the audit".into())
  );
  assert!(
    run(&called("FindIssues")).is_ok()
      && house::audit(&issue(), &called("FindIssues")).contains("\"FindIssues\"")
  );
  assert!(
    entity(&issue(), &with(|o| o.private = true))
      .unwrap()
      .contains("pub(crate) struct IssueFields")
      && entity(&issue(), &on_type)
        .unwrap()
        .starts_with("impl owner::Issue {")
  );
  println!(
    "names from one function, a key's type from another, picks without names, two generators with one set of options, clashes that name both"
  );
}

#[test]
#[ignore = "calls rustc"]
fn what_is_emitted_compiles_and_runs() {
  use std::process::Command;
  let o = Options::default();
  let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
  let (text, program) = (folder.join("made.rs"), folder.join("made"));
  std::fs::write(
    &text,
    format!(
      "{LOUVER}\n{}{}\n{}{}\n{USES}",
      entity(&issue(), &o).unwrap(),
      build(&issue(), &o).unwrap(),
      entity(&project(), &o).unwrap(),
      house::audit(&issue(), &o)
    ),
  )
  .unwrap();
  let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
  assert!(
    Command::new(rustc)
      .args(["--edition", "2024", "-o"])
      .arg(&program)
      .arg(&text)
      .status()
      .unwrap()
      .success()
  );
  assert!(Command::new(&program).status().unwrap().success());
}

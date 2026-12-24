//! A model of the reader, and of the shipped inputs as plain generic structs, whether a hand or a generator writes the rest. It states that a filter is one line
//! for a member; that two entities which refer to each other nest through a box, wherever it stands; that the policy speaks before an operand's fault, so a
//! refused member tells nothing about its values; that a null is refused and names its place; that a member which can be null takes the twin with `isNull`
//! and no other; that a limit on depth ends a cycle. No struct has a bound, `Debug` shows no operand, and an enum can key a B-tree map. The same items are
//! there as plain facts, and one test holds the two together.
//!
//! case_bare_operand: E0308
//! case_null_item: E0308
//! case_one_as_many: E0277, "does not hold the operators of this member"
//! case_other_entity: E0277, "does not hold the operators of this member"
//! case_wrong_twin: E0277, "does not hold the operators of this member"
//! case_order_on_state: E0277
//! case_text_on_number: E0277
//! case_wrong_target: E0271
//! case_wrong_value: E0271
#![allow(clippy::all, unexpected_cfgs)]
#![forbid(unsafe_code)]
#![allow(dead_code)]
use std::{collections::BTreeMap, fmt, marker::PhantomData};

// ================================================================================= what an input says about a field
pub mod presence {
  #[derive(Clone, Copy, Debug, Default, PartialEq)]
  pub enum Presence<T> {
    #[default]
    Absent,
    Null,
    Value(T),
  }
}

pub use presence::Presence;

// ================================================================================= louver-model: every shipped input as plain facts
pub mod model {
  /// What a field holds, over the input's own parameters. A parameter is never null here, wherever it stands: so an argument has one form.
  #[derive(Clone, Debug, PartialEq)]
  pub enum Of {
    Param(u8),
    List(u8),
    Text,
    Flag,
    Int,
    Shared(&'static str, Vec<Of>),
  }

  /// `needed`: the field is always there and never null. Else it may be absent, and a null in it is refused by louver, not by the type.
  #[derive(Clone, Debug, PartialEq)]
  pub struct Field {
    pub rust: &'static str,
    pub wire: String,
    pub of: Of,
    pub needed: bool,
  }

  #[derive(Clone, Debug, PartialEq)]
  pub struct Input {
    pub name: String,
    pub params: Vec<&'static str>,
    pub fields: Vec<Field>,
  }

  pub struct Words {
    pub name: &'static str,
    pub values: &'static [(&'static str, &'static str)],
  } // the variant, and its word

  /// A field's name on the wire: its Rust name in camel case, but for the one that Rust reserves.
  pub fn wire(rust: &str) -> String {
    if rust == "is_in" {
      return "in".into();
    }
    let mut up = false;
    rust
      .chars()
      .filter_map(|c| {
        if c == '_' {
          up = true;
          return None;
        }
        let c = if up { c.to_ascii_uppercase() } else { c };
        up = false;
        Some(c)
      })
      .collect()
  }

  pub fn inputs() -> Vec<Input> {
    use Of::*;
    const T: Of = Param(0);
    let field = |(rust, of)| Field {
      rust,
      wire: wire(rust),
      of,
      needed: false,
    };
    let input = |name: &str, params: &[&'static str], fs: Vec<(&'static str, Of)>| Input {
      name: name.into(),
      params: params.into(),
      fields: fs.into_iter().map(field).collect(),
    };
    let equal = || {
      vec![
        ("eq", T),
        ("ne", T),
        ("is_in", List(0)),
        ("not_in", List(0)),
      ]
    };
    let with = |mut a: Vec<_>, b: Vec<_>| {
      a.extend(b);
      a
    };
    let ordered = || with(equal(), vec![("lt", T), ("le", T), ("gt", T), ("ge", T)]);
    let textual = || {
      with(
        ordered(),
        vec![
          ("starts_with", Text),
          ("ends_with", Text),
          ("contains", Text),
          ("ascii_ci", Flag),
        ],
      )
    };
    let span = || Shared("Span", vec![T]);
    let count = || Shared("Ordered", vec![Int]);
    let each = |f| {
      vec![
        ("any", Param(f)),
        ("all", Param(f)),
        ("none", Param(f)),
        ("is_empty", Flag),
        ("count", count()),
      ]
    };
    let twins = [
      input("Equal", &["T"], equal()),
      input("Ordered", &["T"], ordered()),
      input("Textual", &["T"], textual()),
      input("Matching", &["T"], with(textual(), vec![("matches", Text)])),
      input(
        "Flags",
        &["T"],
        with(
          equal(),
          vec![("has_all", T), ("has_any", T), ("has_none", T)],
        ),
      ),
      input(
        "Stretch",
        &["T"],
        vec![
          ("overlaps", span()),
          ("encloses", span()),
          ("enclosed_by", span()),
        ],
      ),
      input("Each", &["F"], each(0)),
      input(
        "Items",
        &["T", "F"],
        with(
          vec![
            ("has", T),
            ("has_all", List(0)),
            ("has_any", List(0)),
            ("within_set", List(0)),
          ],
          each(1),
        ),
      ),
    ];
    let differs = |i: &Input| i.fields.iter().any(|f| f.rust == "eq");
    let mut out: Vec<Input> = twins
      .iter()
      .map(|i| Input {
        name: format!("{}OrNull", i.name),
        params: i.params.clone(),
        fields: [("is_null", Flag)]
          .into_iter()
          .chain(differs(i).then_some(("differs_from", T)))
          .map(field)
          .chain(i.fields.iter().cloned())
          .collect(),
      })
      .collect();
    out.extend(twins);
    out.push(input("To", &["F"], vec![("is", T), ("is_found", Flag)]));
    out.push(Input {
      name: "Span".into(),
      params: vec!["T"],
      fields: [("start", T), ("end", T)]
        .map(|(rust, of)| Field {
          rust,
          wire: rust.into(),
          of,
          needed: true,
        })
        .into(),
    });
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
  }

  pub const WORDS: [Words; 2] = [
    Words {
      name: "Direction",
      values: &[("Asc", "ASC"), ("Desc", "DESC")],
    },
    Words {
      name: "Nulls",
      values: &[("First", "FIRST"), ("Last", "LAST")],
    },
  ];
}

// ================================================================================= louver: kinds, paths, links, the gate
pub struct Never;

pub struct Maybe;

pub struct One;

pub struct Many;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
  Eq,
  Ne,
  In,
  NotIn,
  Lt,
  Le,
  Gt,
  Ge,
  StartsWith,
  EndsWith,
  Contains,
  Matches,
  HasAll,
  HasAny,
  HasNone,
  Overlaps,
  Encloses,
  EnclosedBy,
  IsNull,
  DiffersFrom,
  IsFound,
  Is,
  Any,
  All,
  None,
  IsEmpty,
  Count,
  Has,
  WithinSet,
  AsciiCi,
}

impl Ask {
  fn wire(self) -> String {
    let s = format!("{self:?}");
    s[..1].to_ascii_lowercase() + &s[1..]
  }
}

pub trait HasOrd {}

pub trait HasText {}

pub trait HasBits {}

pub trait HasRegex {}

pub mod ops {
  use super::*;

  pub struct Equal;

  pub struct Ordered;

  pub struct Textual;

  pub struct Patterned;

  pub struct Flags;

  impl HasOrd for Ordered {}

  impl HasOrd for Textual {}

  impl HasText for Textual {}

  impl HasOrd for Patterned {}

  impl HasText for Patterned {}

  impl HasRegex for Patterned {}

  impl HasBits for Flags {}
}

/// A scalar's value, or the operand of a composite.
pub trait Scalar {
  type Value: 'static;
  type Ops;

  fn read(v: &Self::Value) -> Result<String, &'static str>;
}

macro_rules! scalar { ($($t:ty: $ops:ident;)*) => { $(impl Scalar for $t { type Value = $t; type Ops = ops::$ops; fn read(v: &$t) -> Result<String, &'static str> { Ok(v.to_string()) } })* } }

scalar! { i64: Ordered; String: Textual; u8: Flags; }

#[derive(Clone, Debug, PartialEq)]
pub struct State(pub &'static str);

impl Scalar for State {
  type Value = State;
  type Ops = ops::Equal;

  fn read(v: &State) -> Result<String, &'static str> {
    if ["todo", "done"].contains(&v.0) {
      Ok(v.0.into())
    } else {
      Err("one of todo, done")
    }
  }
}

/// A text that is checked when it is made: `startsWith: "ada"` is no address, so a needle is plain text and never a value of the member's type.
#[derive(Clone, PartialEq)]
pub struct Email(String);

impl Scalar for Email {
  type Value = Email;
  type Ops = ops::Textual;

  fn read(v: &Email) -> Result<String, &'static str> {
    if v.0.contains('@') {
      Ok(v.0.clone())
    } else {
      Err("an address")
    }
  }
}

pub trait Entity {
  const NAME: &'static str;
  type Key;
}

pub struct Path<E, K, N> {
  name: &'static str,
  restricted: bool,
  nullable: bool,
  client_nulls: bool,
  of: PhantomData<fn() -> (E, K, N)>,
}

impl<E, K, N> Clone for Path<E, K, N> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<E, K, N> Copy for Path<E, K, N> {}

/// A relation, or a list of scalars.
pub struct Link<S, T, A> {
  name: &'static str,
  of: PhantomData<fn() -> (S, T, A)>,
}

pub struct List<S, K, N> {
  name: &'static str,
  of: PhantomData<fn() -> (S, K, N)>,
}

impl<S, T, A> Clone for Link<S, T, A> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<S, T, A> Copy for Link<S, T, A> {}

impl<S, T, A> Clone for List<S, T, A> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<S, T, A> Copy for List<S, T, A> {}

const fn path<E, K, N>(name: &'static str) -> Path<E, K, N> {
  Path {
    name,
    restricted: false,
    nullable: false,
    client_nulls: false,
    of: PhantomData,
  }
}

impl<E, K> Path<E, K, Maybe> {
  const fn client_nulls(mut self) -> Self {
    self.client_nulls = true;
    self
  }
}

const fn link<S, T, A>(name: &'static str) -> Link<S, T, A> {
  Link {
    name,
    of: PhantomData,
  }
}

#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum Rejection {
  Refused {
    entity: &'static str,
    member: &'static str,
  },
  Null {
    member: &'static str,
    op: String,
  },
  Operand {
    member: &'static str,
    known: &'static str,
  },
  TooDeep {
    limit: u8,
  },
  /// `asciiCi` beside a test that never folds. A client's `nulls` on a member that is not marked for it.
  Unfolded {
    member: &'static str,
    op: String,
  },
  NullPlace {
    member: &'static str,
  },
  TooManyKeys {
    limit: usize,
  },
  Paging {
    why: &'static str,
  },
  PageSize {
    most: u32,
  },
  TokenBytes {
    most: usize,
  },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Use {
  Filter,
  Order,
}

pub trait Policy {
  fn allows(&self, entity: &'static str, member: &'static str, restricted: bool, _: Use) -> bool {
    let _ = (entity, member);
    !restricted
  }
}

pub struct AsMarked;

impl Policy for AsMarked {}

/// The gate's settings, as far as a reader needs them.
pub struct Gate<'p> {
  pub policy: &'p dyn Policy,
  pub depth: u8,
  pub keys: usize,
  pub page: (u32, u32),
  pub token: usize,
}

pub struct Request<E> {
  nodes: Vec<String>,
  of: PhantomData<fn() -> E>,
}

#[derive(Debug, PartialEq)]
pub enum Take {
  First(u32, Option<String>),
  Last(u32, Option<String>),
}

impl Gate<'_> {
  fn reader<'r, E>(&'r self, nodes: &'r mut Vec<String>) -> Reader<'r, E> {
    Reader {
      gate: self,
      nodes,
      depth: 0,
      silent: false,
      keys: 0,
      of: PhantomData,
    }
  }

  /// The reader is the gate's, so that the policy is asked for a member before anything is said about its operand.
  pub fn read<F: FilterInput>(&self, input: &F) -> Result<Request<F::Entity>, Rejection> {
    let mut nodes = vec![];
    input.read(&mut self.reader(&mut nodes))?;
    Ok(Request {
      nodes,
      of: PhantomData,
    })
  }

  pub fn read_order<O: OrderInput>(&self, keys: &[O]) -> Result<Request<O::Entity>, Rejection> {
    let mut nodes = vec![];
    let mut r = self.reader(&mut nodes);
    for k in keys {
      k.read(&mut r)?
    }
    Ok(Request {
      nodes,
      of: PhantomData,
    })
  }

  /// Forward or backward, and never both. A null here means absent: it can mean nothing else, and common clients send `after: null` for the first page.
  pub fn read_page(&self, p: &input::Paging) -> Result<Take, Rejection> {
    fn given<T: Clone>(v: &Presence<T>) -> Option<T> {
      if let Presence::Value(v) = v {
        Some(v.clone())
      } else {
        None
      }
    }
    let no = |why| Err(Rejection::Paging { why });
    let (first, after, last, before) = (
      given(&p.first),
      given(&p.after),
      given(&p.last),
      given(&p.before),
    );
    let size = |n: Option<i32>| match n {
      None => Ok(self.page.0),
      Some(n) if n >= 1 && n as u32 <= self.page.1 => Ok(n as u32),
      _ => Err(Rejection::PageSize { most: self.page.1 }),
    };
    if first.is_some() && last.is_some() {
      return no("`first` and `last` go opposite ways");
    }
    if after.is_some() && before.is_some() {
      return no("`after` and `before` go opposite ways");
    }
    if first.is_some() && before.is_some() {
      return no("`first` goes with `after`");
    }
    if last.is_some() && after.is_some() {
      return no("`last` goes with `before`");
    }
    if after.iter().chain(&before).any(|t| t.len() > self.token) {
      return Err(Rejection::TokenBytes { most: self.token });
    }
    Ok(if last.is_some() || before.is_some() {
      Take::Last(size(last)?, before)
    } else {
      Take::First(size(first)?, after)
    })
  }
}

pub struct Reader<'r, E> {
  gate: &'r Gate<'r>,
  nodes: &'r mut Vec<String>,
  depth: u8,
  silent: bool,
  keys: usize,
  of: PhantomData<fn() -> E>,
}

impl<E: Entity> Reader<'_, E> {
  fn ask(&self, member: &'static str, restricted: bool, u: Use) -> Result<(), Rejection> {
    if self.silent || self.gate.policy.allows(E::NAME, member, restricted, u) {
      Ok(())
    } else {
      Err(Rejection::Refused {
        entity: E::NAME,
        member,
      })
    }
  }

  fn put(&mut self, s: String) {
    self
      .nodes
      .push(format!("{}{s}", "  ".repeat(self.depth as usize)))
  }

  /// One operand: absent is no condition; a null is refused, with its place, and after the policy.
  fn operand<'v, T>(
    &self,
    name: &'static str,
    restricted: bool,
    ask: Ask,
    v: &'v Presence<T>,
  ) -> Result<Option<&'v T>, Rejection> {
    match v {
      Presence::Absent => Ok(None),
      Presence::Null => {
        self.ask(name, restricted, Use::Filter)?;
        Err(Rejection::Null {
          member: name,
          op: ask.wire(),
        })
      }
      Presence::Value(v) => {
        self.ask(name, restricted, Use::Filter)?;
        Ok(Some(v))
      }
    }
  }

  pub fn test<K: Scalar, N>(
    &mut self,
    at: Path<E, K, N>,
    ask: Ask,
    v: &Presence<K::Value>,
  ) -> Result<(), Rejection> {
    let Some(v) = self.operand(at.name, at.restricted, ask, v)? else {
      return Ok(());
    };
    let v = K::read(v).map_err(|known| Rejection::Operand {
      member: at.name,
      known,
    })?;
    self.put(format!("{} {ask:?} {v}", at.name));
    Ok(())
  }

  pub fn list<K: Scalar, N>(
    &mut self,
    at: Path<E, K, N>,
    ask: Ask,
    v: &Presence<Vec<K::Value>>,
  ) -> Result<(), Rejection> {
    let Some(vs) = self.operand(at.name, at.restricted, ask, v)? else {
      return Ok(());
    };
    let mut out = vec![];
    for v in vs {
      out.push(K::read(v).map_err(|known| Rejection::Operand {
        member: at.name,
        known,
      })?)
    }
    self.put(format!("{} {ask:?} {out:?}", at.name));
    Ok(())
  }

  /// For a decoder without types, whose list may hold a null.
  pub fn values<K, N>(
    &mut self,
    at: Path<E, K, N>,
    ask: Ask,
    v: &Presence<Vec<Option<&str>>>,
  ) -> Result<(), Rejection> {
    let Some(vs) = self.operand(at.name, at.restricted, ask, v)? else {
      return Ok(());
    };
    if vs.contains(&None) {
      return Err(Rejection::Null {
        member: at.name,
        op: ask.wire(),
      });
    }
    self.put(format!("{} {ask:?} {vs:?}", at.name));
    Ok(())
  }

  pub fn needle<K: Scalar<Ops: HasText>, N>(
    &mut self,
    at: Path<E, K, N>,
    ask: Ask,
    v: &Presence<String>,
  ) -> Result<(), Rejection> {
    let Some(v) = self.operand(at.name, at.restricted, ask, v)? else {
      return Ok(());
    };
    self.put(format!("{} {ask:?} {v:?}", at.name));
    Ok(())
  }

  pub fn flag(
    &mut self,
    name: &'static str,
    restricted: bool,
    ask: Ask,
    v: &Presence<bool>,
  ) -> Result<Option<bool>, Rejection> {
    let v = self.operand(name, restricted, ask, v)?.copied();
    if let Some(v) = v {
      self.put(format!("{name} {ask:?} {v}"))
    }
    Ok(v)
  }

  pub fn span<K: Scalar<Ops: HasOrd>, N>(
    &mut self,
    at: Path<E, K, N>,
    ask: Ask,
    v: &Presence<input::Span<K::Value>>,
  ) -> Result<(), Rejection> {
    let Some(v) = self.operand(at.name, at.restricted, ask, v)? else {
      return Ok(());
    };
    let bad = |known| Rejection::Operand {
      member: at.name,
      known,
    };
    let s = format!(
      "{} {ask:?} {}..{}",
      at.name,
      K::read(&v.start).map_err(bad)?,
      K::read(&v.end).map_err(bad)?
    );
    self.put(s);
    Ok(())
  }

  /// The operators of one member, whichever input type says them.
  pub fn member<At: Named, I: Operators<E, At>>(
    &mut self,
    at: At,
    v: &Presence<I>,
  ) -> Result<(), Rejection> {
    match v {
      Presence::Absent => Ok(()),
      Presence::Null => {
        self.ask(at.name(), at.restricted(), Use::Filter)?;
        Err(Rejection::Null {
          member: at.name(),
          op: String::new(),
        })
      }
      Presence::Value(i) => i.read(at, self),
    }
  }

  /// A condition on related rows: the relation is asked for, even where nothing is asked inside.
  pub fn related<T: Entity, A, F: FilterInput<Entity = T>>(
    &mut self,
    at: Link<E, T, A>,
    q: Ask,
    f: &Presence<F>,
  ) -> Result<(), Rejection> {
    let Some(f) = self.operand(at.name, false, q, f)? else {
      return Ok(());
    };
    if self.depth == self.gate.depth {
      return Err(Rejection::TooDeep {
        limit: self.gate.depth,
      });
    }
    self.put(format!("{} {q:?}", at.name));
    f.read(&mut Reader {
      gate: self.gate,
      nodes: self.nodes,
      depth: self.depth + 1,
      silent: false,
      keys: 0,
      of: PhantomData,
    })
  }

  /// A condition on each element of a list of scalars. The policy was asked for the list; an element is no member of its own.
  pub fn elements<K: Scalar, N, F: Operators<E, Path<E, K, N>>>(
    &mut self,
    at: List<E, K, N>,
    q: Ask,
    f: &Presence<F>,
  ) -> Result<(), Rejection> {
    let Some(f) = self.operand(at.name, false, q, f)? else {
      return Ok(());
    };
    self.put(format!("{} {q:?}", at.name));
    f.read(
      path("it"),
      &mut Reader {
        gate: self.gate,
        nodes: self.nodes,
        depth: self.depth + 1,
        silent: true,
        keys: 0,
        of: PhantomData,
      },
    )
  }

  pub fn groups<F: FilterInput<Entity = E>, B: FilterInput<Entity = E>>(
    &mut self,
    and: &Presence<Vec<F>>,
    or: &Presence<Vec<F>>,
    not: &Presence<B>,
  ) -> Result<(), Rejection> {
    let null = |member| {
      Err(Rejection::Null {
        member,
        op: String::new(),
      })
    };
    for (name, g) in [("and", and), ("or", or)] {
      match g {
        Presence::Absent => {}
        Presence::Null => return null(name),
        Presence::Value(v) => {
          self.put(format!("{name} {}", v.len()));
          for f in v {
            f.read(self)?
          }
        }
      }
    }
    match not {
      Presence::Absent => Ok(()),
      Presence::Null => null("not"),
      Presence::Value(f) => {
        self.put("not".into());
        f.read(self)
      }
    }
  }

  /// One sort key. The member is asked for as `Use::Order`; `check` asks for `Use::Cursor`, for every key of the order it resolves.
  pub fn key<K: Scalar<Ops: HasOrd>, N>(
    &mut self,
    at: Path<E, K, N>,
    d: &Presence<input::Direction>,
    n: &Presence<input::Nulls>,
  ) -> Result<(), Rejection> {
    self.ask(at.name, at.restricted, Use::Order)?;
    self.keys += 1;
    if self.keys > self.gate.keys {
      return Err(Rejection::TooManyKeys {
        limit: self.gate.keys,
      });
    }
    let null = |op: &str| {
      Err(Rejection::Null {
        member: at.name,
        op: op.into(),
      })
    };
    let d = match d {
      Presence::Absent => input::Direction::Asc,
      Presence::Null => return null("direction"),
      Presence::Value(d) => *d,
    };
    let n = match n {
      Presence::Absent => "as set".to_string(),
      Presence::Null => return null("nulls"),
      Presence::Value(_) if !at.client_nulls => {
        return Err(Rejection::NullPlace { member: at.name });
      }
      Presence::Value(n) => format!("{n:?}"),
    };
    self.put(format!("{} {d:?} {n}", at.name));
    Ok(())
  }
}

pub trait Named {
  fn name(&self) -> &'static str;

  fn restricted(&self) -> bool;
}

impl<E, K, N> Named for Path<E, K, N> {
  fn name(&self) -> &'static str {
    self.name
  }

  fn restricted(&self) -> bool {
    self.restricted
  }
}

impl<S, T, A> Named for Link<S, T, A> {
  fn name(&self) -> &'static str {
    self.name
  }

  fn restricted(&self) -> bool {
    false
  }
}

impl<S, T, A> Named for List<S, T, A> {
  fn name(&self) -> &'static str {
    self.name
  }

  fn restricted(&self) -> bool {
    false
  }
}

/// What a filter input implements, what an order input does, and what a key input does: written by hand, by louver's generator, or by any other.
pub trait FilterInput {
  type Entity: Entity;

  fn read(&self, r: &mut Reader<'_, Self::Entity>) -> Result<(), Rejection>;
}

pub trait OrderInput {
  type Entity: Entity;

  fn read(&self, r: &mut Reader<'_, Self::Entity>) -> Result<(), Rejection>;
}

pub trait KeyInput {
  type Entity: Entity;

  fn key(self) -> <Self::Entity as Entity>::Key;
}

/// What an operator input implements, for each thing it can stand beside.
#[diagnostic::on_unimplemented(
  message = "`{Self}` does not hold the operators of this member",
  note = "a member that can be null takes the twin `..OrNull`; a relation to many takes `Each`, one to a single row `To`"
)]
pub trait Operators<E, At> {
  fn read(&self, at: At, r: &mut Reader<'_, E>) -> Result<(), Rejection>;
}

// A generator boxes the field that closes a cycle, and which one that is depends on the order of the definitions. So a box says what its inside says.
impl<F: FilterInput> FilterInput for Box<F> {
  type Entity = F::Entity;

  fn read(&self, r: &mut Reader<'_, F::Entity>) -> Result<(), Rejection> {
    F::read(self, r)
  }
}

impl<E, At, I: Operators<E, At>> Operators<E, At> for Box<I> {
  fn read(&self, at: At, r: &mut Reader<'_, E>) -> Result<(), Rejection> {
    I::read(self, at, r)
  }
}

/// The shipped input types. With serde: `#[serde(default, deny_unknown_fields, rename_all = "camelCase")]` on each, and `rename = "in"` on `is_in`.
pub mod input {
  use super::{
    model::{Field, Input, Of},
    *,
  };

  /// What a field's own type says about itself: so the facts are read off the items, and are written nowhere twice.
  pub trait Said {
    fn of() -> Of;
  }

  pub struct P0;

  pub struct P1;

  impl Said for P0 {
    fn of() -> Of {
      Of::Param(0)
    }
  }

  impl Said for P1 {
    fn of() -> Of {
      Of::Param(1)
    }
  }

  impl Said for bool {
    fn of() -> Of {
      Of::Flag
    }
  }

  impl Said for i32 {
    fn of() -> Of {
      Of::Int
    }
  }

  impl Said for String {
    fn of() -> Of {
      Of::Text
    }
  }

  impl<T: Said> Said for Vec<T> {
    fn of() -> Of {
      let Of::Param(i) = T::of() else {
        panic!("a list of a parameter alone")
      };
      Of::List(i)
    }
  }

  impl<T: Said> Said for Span<T> {
    fn of() -> Of {
      Of::Shared("Span", vec![T::of()])
    }
  }

  impl<T: Said> Said for Ordered<T> {
    fn of() -> Of {
      Of::Shared("Ordered", vec![T::of()])
    }
  }

  pub trait Facts {
    fn facts() -> Input;
  }

  /// A name, and whether something is there: `Debug` never shows an operand, and asks nothing of `T`.
  fn shown<T>(d: &mut fmt::DebugStruct<'_, '_>, name: &str, v: &Presence<T>) {
    match v {
      Presence::Absent => {}
      Presence::Null => {
        d.field(name, &format_args!("null"));
      }
      Presence::Value(_) => {
        d.field(name, &format_args!(".."));
      }
    }
  }

  macro_rules! item { ($name:ident [$($g:ident)*] { $($f:ident: $t:ty,)* }) => {
        #[derive(Clone, PartialEq)] pub struct $name<$($g),*> { $(pub $f: Presence<$t>),* }
        impl<$($g),*> Default for $name<$($g),*> { fn default() -> Self { $name { $($f: Presence::Absent),* } } }
        impl<$($g),*> fmt::Debug for $name<$($g),*> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { let mut d = f.debug_struct(stringify!($name)); $(shown(&mut d, stringify!($f), &self.$f);)* d.finish() } }
        impl<$($g: Said),*> Facts for $name<$($g),*> { fn facts() -> Input { Input { name: stringify!($name).into(), params: vec![$(stringify!($g)),*], fields: vec![$(Field { rust: stringify!($f), wire: model::wire(stringify!($f)), of: <$t as Said>::of(), needed: false }),*] } } }
    } }

  // the operators of a scalar member, for one that is never null and for one that can be; `eq` brings `differs_from` with it
  macro_rules! twins { ($name:ident $twin:ident [$($bound:tt)*] { $($f:ident: $t:ty => $ask:ident $how:ident,)* } $({ $($g:ident)* })?) => {
        item!($name [T] { $($f: $t,)* }); item!($twin [T] { is_null: bool, differs_from: T, $($f: $t,)* });
        impl<E: Entity, T, K: Scalar<Value = T, Ops: $($bound)*>> Operators<E, Path<E, K, Never>> for $name<T> { fn read(&self, at: Path<E, K, Never>, r: &mut Reader<'_, E>) -> Result<(), Rejection> { $(twins!(fold self at r $($g)*);)? $(r.$how(at, Ask::$ask, &self.$f)?;)* Ok(()) } }
        impl<E: Entity, T, K: Scalar<Value = T, Ops: $($bound)*>> Operators<E, Path<E, K, Maybe>> for $twin<T> { fn read(&self, at: Path<E, K, Maybe>, r: &mut Reader<'_, E>) -> Result<(), Rejection> { $(twins!(fold self at r $($g)*);)? r.flag(at.name, at.restricted, Ask::IsNull, &self.is_null)?; r.test(at, Ask::DiffersFrom, &self.differs_from)?; $(r.$how(at, Ask::$ask, &self.$f)?;)* Ok(()) } }
    }; (fold $s:ident $at:ident $r:ident $($g:ident)*) => { if $r.flag($at.name, $at.restricted, Ask::AsciiCi, &$s.ascii_ci)? == Some(true) { $(if !matches!($s.$g, Presence::Absent) { return Err(Rejection::Unfolded { member: $at.name, op: model::wire(stringify!($g)) }) })* } } }

  twins!(Equal EqualOrNull [Sized] { eq: T => Eq test, ne: T => Ne test, is_in: Vec<T> => In list, not_in: Vec<T> => NotIn list, });

  twins!(Ordered OrderedOrNull [HasOrd] { eq: T => Eq test, ne: T => Ne test, is_in: Vec<T> => In list, not_in: Vec<T> => NotIn list, lt: T => Lt test, le: T => Le test, gt: T => Gt test, ge: T => Ge test, });

  // `ascii_ci` is read first: it folds equality and the text tests, and beside an order or a pattern it is refused
  macro_rules! text { ($name:ident $twin:ident [$($bound:tt)*] { $($more:ident: $t:ty => $ask:ident $how:ident,)* }) => {
        twins!($name $twin [$($bound)*] { eq: T => Eq test, ne: T => Ne test, is_in: Vec<T> => In list, not_in: Vec<T> => NotIn list, lt: T => Lt test, le: T => Le test, gt: T => Gt test, ge: T => Ge test,
            starts_with: String => StartsWith needle, ends_with: String => EndsWith needle, contains: String => Contains needle, ascii_ci: bool => AsciiCi said, $($more: $t => $ask $how,)* } { lt le gt ge $($more)* }); } }

  text!(Textual TextualOrNull [HasText] {});

  text!(Matching MatchingOrNull [HasText + HasRegex] { matches: String => Matches needle, });

  twins!(Flags FlagsOrNull [HasBits] { eq: T => Eq test, ne: T => Ne test, is_in: Vec<T> => In list, not_in: Vec<T> => NotIn list, has_all: T => HasAll test, has_any: T => HasAny test, has_none: T => HasNone test, });

  impl<E: Entity> Reader<'_, E> {
    fn said<K, N>(
      &mut self,
      _: Path<E, K, N>,
      _: Ask,
      _: &Presence<bool>,
    ) -> Result<(), Rejection> {
      Ok(())
    }
  }

  /// `[start, end)`; equal ends are an instant.
  #[derive(Clone, Copy, PartialEq)]
  pub struct Span<T> {
    pub start: T,
    pub end: T,
  }

  impl<T> fmt::Debug for Span<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
      f.write_str("Span { .. }")
    }
  }

  impl<T: Said> Facts for Span<T> {
    fn facts() -> Input {
      Input {
        name: "Span".into(),
        params: vec!["T"],
        fields: vec![
          Field {
            rust: "start",
            wire: "start".into(),
            of: T::of(),
            needed: true,
          },
          Field {
            rust: "end",
            wire: "end".into(),
            of: T::of(),
            needed: true,
          },
        ],
      }
    }
  }

  item!(Stretch [T] { overlaps: Span<T>, encloses: Span<T>, enclosed_by: Span<T>, });

  item!(StretchOrNull [T] { is_null: bool, overlaps: Span<T>, encloses: Span<T>, enclosed_by: Span<T>, });

  // the related rows of a relation to many, or the elements of a collection of composites; of a collection of scalars; the one related row
  item!(Each [F] { any: F, all: F, none: F, is_empty: bool, count: Ordered<i32>, });

  item!(EachOrNull [F] { is_null: bool, any: F, all: F, none: F, is_empty: bool, count: Ordered<i32>, });

  item!(Items [T F] { has: T, has_all: Vec<T>, has_any: Vec<T>, within_set: Vec<T>, any: F, all: F, none: F, is_empty: bool, count: Ordered<i32>, });

  item!(ItemsOrNull [T F] { is_null: bool, has: T, has_all: Vec<T>, has_any: Vec<T>, within_set: Vec<T>, any: F, all: F, none: F, is_empty: bool, count: Ordered<i32>, });

  item!(To [F] { is: F, is_found: bool, });

  fn count<E: Entity>(
    r: &mut Reader<'_, E>,
    name: &'static str,
    v: &Presence<Ordered<i32>>,
  ) -> Result<(), Rejection> {
    if let Some(c) = r.operand(name, false, Ask::Count, v)? {
      r.put(format!("{name} Count {c:?}"))
    }
    Ok(())
  }

  impl<E: Entity, F: FilterInput> Operators<E, Link<E, F::Entity, Many>> for Each<F> {
    fn read(&self, at: Link<E, F::Entity, Many>, r: &mut Reader<'_, E>) -> Result<(), Rejection> {
      r.related(at, Ask::Any, &self.any)?;
      r.related(at, Ask::All, &self.all)?;
      r.related(at, Ask::None, &self.none)?;
      r.flag(at.name, false, Ask::IsEmpty, &self.is_empty)?;
      count(r, at.name, &self.count)
    }
  }

  impl<E: Entity, F: FilterInput> Operators<E, Link<E, F::Entity, One>> for To<F> {
    fn read(&self, at: Link<E, F::Entity, One>, r: &mut Reader<'_, E>) -> Result<(), Rejection> {
      r.related(at, Ask::Is, &self.is)?;
      r.flag(at.name, false, Ask::IsFound, &self.is_found)
        .map(drop)
    }
  }

  impl<E: Entity, T, N, K: Scalar<Value = T>, F: Operators<E, Path<E, K, N>>>
    Operators<E, List<E, K, N>> for Items<T, F>
  {
    fn read(&self, at: List<E, K, N>, r: &mut Reader<'_, E>) -> Result<(), Rejection> {
      r.test::<K, N>(path(at.name), Ask::Has, &self.has)?;
      for (a, v) in [
        (Ask::HasAll, &self.has_all),
        (Ask::HasAny, &self.has_any),
        (Ask::WithinSet, &self.within_set),
      ] {
        r.list::<K, N>(path(at.name), a, v)?
      }
      r.elements(at, Ask::Any, &self.any)?;
      r.elements(at, Ask::All, &self.all)?;
      r.elements(at, Ask::None, &self.none)?;
      r.flag(at.name, false, Ask::IsEmpty, &self.is_empty)?;
      count(r, at.name, &self.count)
    }
  }

  #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
  pub enum Direction {
    Asc,
    Desc,
  }

  #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
  pub enum Nulls {
    First,
    Last,
  }

  /// The four arguments of a page, for whoever takes them in one value.
  #[derive(Clone, Default, PartialEq)]
  pub struct Paging {
    pub first: Presence<i32>,
    pub after: Presence<String>,
    pub last: Presence<i32>,
    pub before: Presence<String>,
  }

  pub fn facts() -> Vec<Input> {
    let mut v = vec![
      Equal::<P0>::facts(),
      EqualOrNull::<P0>::facts(),
      Ordered::<P0>::facts(),
      OrderedOrNull::<P0>::facts(),
      Textual::<P0>::facts(),
      TextualOrNull::<P0>::facts(),
      Matching::<P0>::facts(),
      MatchingOrNull::<P0>::facts(),
      Flags::<P0>::facts(),
      FlagsOrNull::<P0>::facts(),
      Stretch::<P0>::facts(),
      StretchOrNull::<P0>::facts(),
      Span::<P0>::facts(),
      Each::<P0>::facts(),
      EachOrNull::<P0>::facts(),
      Items::<P0, P1>::facts(),
      ItemsOrNull::<P0, P1>::facts(),
      To::<P0>::facts(),
    ];
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
  }
}

use input::*;

// ================================================================================= somebody's bridge to a schema language: its text, from the facts alone
fn schema_text(i: &model::Input) -> String {
  fn of(o: &model::Of, ps: &[&str]) -> String {
    match o {
      model::Of::Param(p) => ps[*p as usize].into(),
      model::Of::List(p) => format!("[{}!]", ps[*p as usize]),
      model::Of::Text => "String".into(),
      model::Of::Flag => "Boolean".into(),
      model::Of::Int => "Int".into(),
      model::Of::Shared(n, a) => format!(
        "{n}<{}>",
        a.iter().map(|a| of(a, ps)).collect::<Vec<_>>().join(", ")
      ),
    }
  }
  let plain = |w: &str| {
    w.chars().fold(String::new(), |mut s, c| {
      if c.is_ascii_uppercase() {
        s.push('_')
      }
      s.push(c.to_ascii_lowercase());
      s
    })
  };
  format!(
    "input {}<{}> {{ {} }}",
    i.name,
    i.params.join(", "),
    i.fields
      .iter()
      .map(|f| format!(
        "{}: {}{}{}",
        f.wire,
        of(&f.of, &i.params),
        if f.needed { "!" } else { "" },
        if plain(&f.wire) == f.rust {
          String::new()
        } else {
          format!(" @named(rust: \"{}\")", f.rust)
        }
      ))
      .collect::<Vec<_>>()
      .join(", ")
  )
}

// ================================================================================= a service: two entities that refer to each other
pub struct Issue;

impl Entity for Issue {
  const NAME: &'static str = "Issue";
  type Key = (i64, i64);
}

pub struct User;

impl Entity for User {
  const NAME: &'static str = "User";
  type Key = i64;
}

impl Issue {
  pub const NO: Path<Issue, i64, Never> = path("no");
  pub const TITLE: Path<Issue, String, Maybe> = path("title").client_nulls();
  pub const STATE: Path<Issue, State, Never> = path("state");
  pub const ASSIGNEE: Link<Issue, User, One> = link("assignee");
  pub const FLAGS: Path<Issue, u8, Never> = path("flags");
  pub const RANK: Path<Issue, State, Never> = Path {
    restricted: true,
    ..path("rank")
  };
  pub const SCORE: Path<Issue, i64, Never> = Path {
    restricted: true,
    ..path("score")
  };
  pub const TAGS: List<Issue, String, Never> = List {
    name: "tags",
    of: PhantomData,
  };
}

impl User {
  pub const NAME_: Path<User, String, Never> = path("name");
  pub const EMAIL: Path<User, Email, Never> = path("email");
  pub const ISSUES: Link<User, Issue, Many> = link("issues");
}

#[derive(Clone, Default, Debug)]
pub struct IssueFilter {
  and: Presence<Vec<IssueFilter>>,
  or: Presence<Vec<IssueFilter>>,
  not: Presence<Box<IssueFilter>>,
  no: Presence<Ordered<i64>>,
  title: Presence<TextualOrNull<String>>,
  state: Presence<Equal<State>>,
  rank: Presence<Equal<State>>,
  flags: Presence<Flags<u8>>,
  tags: Presence<Items<String, Textual<String>>>,
  assignee: Presence<Box<To<UserFilter>>>,
}

#[derive(Clone, Default, Debug)]
pub struct UserFilter {
  name: Presence<Textual<String>>,
  email: Presence<Textual<Email>>,
  issues: Presence<Each<IssueFilter>>,
} // no box here: the other side closes the cycle

impl FilterInput for IssueFilter {
  type Entity = Issue;

  fn read(&self, r: &mut Reader<'_, Issue>) -> Result<(), Rejection> {
    r.groups(&self.and, &self.or, &self.not)?;
    r.member(Issue::NO, &self.no)?;
    r.member(Issue::TITLE, &self.title)?;
    r.member(Issue::STATE, &self.state)?;
    r.member(Issue::RANK, &self.rank)?;
    r.member(Issue::FLAGS, &self.flags)?;
    r.member(Issue::TAGS, &self.tags)?;
    r.member(Issue::ASSIGNEE, &self.assignee)
  }
}

impl FilterInput for UserFilter {
  type Entity = User;

  fn read(&self, r: &mut Reader<'_, User>) -> Result<(), Rejection> {
    r.member(User::NAME_, &self.name)?;
    r.member(User::EMAIL, &self.email)?;
    r.member(User::ISSUES, &self.issues)
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum IssueOrderField {
  No,
  Title,
  Score,
}

pub struct IssueOrder {
  field: IssueOrderField,
  direction: Presence<Direction>,
  nulls: Presence<Nulls>,
}

impl OrderInput for IssueOrder {
  type Entity = Issue;

  fn read(&self, r: &mut Reader<'_, Issue>) -> Result<(), Rejection> {
    let (d, n) = (&self.direction, &self.nulls);
    match self.field {
      IssueOrderField::No => r.key(Issue::NO, d, n),
      IssueOrderField::Title => r.key(Issue::TITLE, d, n),
      IssueOrderField::Score => r.key(Issue::SCORE, d, n),
    }
  }
}

pub struct IssueKey {
  project: i64,
  no: i64,
}

impl KeyInput for IssueKey {
  type Entity = Issue;

  fn key(self) -> (i64, i64) {
    (self.project, self.no)
  }
}

#[cfg(case_wrong_twin)]
fn x(r: &mut Reader<Issue>, v: Presence<Textual<String>>) {
  let _ = r.member(Issue::TITLE, &v);
} // `title` can be null

#[cfg(case_wrong_value)]
fn x(r: &mut Reader<Issue>, v: Presence<Ordered<String>>) {
  let _ = r.member(Issue::NO, &v);
}

#[cfg(case_wrong_target)]
fn x(r: &mut Reader<Issue>, v: Presence<To<IssueFilter>>) {
  let _ = r.member(Issue::ASSIGNEE, &v);
}

#[cfg(case_one_as_many)]
fn x(r: &mut Reader<Issue>, v: Presence<Each<UserFilter>>) {
  let _ = r.member(Issue::ASSIGNEE, &v);
}

#[cfg(case_text_on_number)]
fn x(r: &mut Reader<Issue>, v: Presence<Textual<i64>>) {
  let _ = r.member(Issue::NO, &v);
}

#[cfg(case_order_on_state)]
fn x(r: &mut Reader<Issue>, v: Presence<Ordered<State>>) {
  let _ = r.member(Issue::STATE, &v);
}

#[cfg(case_other_entity)]
fn x(r: &mut Reader<User>, v: Presence<Ordered<i64>>) {
  let _ = r.member(Issue::NO, &v);
}

#[cfg(case_null_item)]
fn x() -> Equal<i64> {
  Equal {
    is_in: Presence::Value(vec![Some(1), None]),
    ..Default::default()
  }
}

#[cfg(case_bare_operand)]
fn x() -> Equal<i64> {
  Equal {
    eq: Some(1),
    ..Default::default()
  }
}

#[test]
fn laws() {
  use Presence::*;
  let gate = Gate {
    policy: &AsMarked,
    depth: 3,
    keys: 3,
    page: (50, 100),
    token: 1024,
  };
  let asked = IssueFilter {
    or: Value(vec![
      IssueFilter {
        no: Value(Ordered {
          lt: Value(9),
          ..Default::default()
        }),
        ..Default::default()
      },
      IssueFilter {
        title: Value(TextualOrNull {
          is_null: Value(true),
          ..Default::default()
        }),
        ..Default::default()
      },
    ]),
    state: Value(Equal {
      is_in: Value(vec![State("todo")]),
      ..Default::default()
    }),
    flags: Value(Flags {
      has_any: Value(6),
      ..Default::default()
    }),
    tags: Value(Items {
      has: Value("ui".into()),
      none: Value(Textual {
        starts_with: Value("x-".into()),
        ..Default::default()
      }),
      ..Default::default()
    }),
    assignee: Value(Box::new(To {
      is: Value(UserFilter {
        name: Value(Textual {
          starts_with: Value("a".into()),
          ascii_ci: Value(true),
          ..Default::default()
        }),
        issues: Value(Each {
          none: Value(IssueFilter {
            state: Value(Equal {
              eq: Value(State("done")),
              ..Default::default()
            }),
            ..Default::default()
          }),
          ..Default::default()
        }),
        ..Default::default()
      }),
      ..Default::default()
    })),
    ..Default::default()
  };
  assert_eq!(
    gate.read(&asked).unwrap().nodes,
    [
      "or 2",
      "no Lt 9",
      "title IsNull true",
      "state In [\"todo\"]",
      "flags HasAny 6",
      "tags Has ui",
      "tags None",
      "  it StartsWith \"x-\"",
      "assignee Is",
      "  name AsciiCi true",
      "  name StartsWith \"a\"",
      "  issues None",
      "    state Eq done"
    ]
  );
  let state = |s: Equal<State>| {
    gate
      .read(&IssueFilter {
        state: Value(s),
        ..Default::default()
      })
      .err()
  };
  let rank = |s: Equal<State>| {
    gate
      .read(&IssueFilter {
        rank: Value(s),
        ..Default::default()
      })
      .err()
  };
  // a wrong operand names what is known; on a refused member the policy answers first, and the answer is the same for every operand
  assert_eq!(
    state(Equal {
      eq: Value(State("x")),
      ..Default::default()
    }),
    Some(Rejection::Operand {
      member: "state",
      known: "one of todo, done"
    })
  );
  let same = Some(Rejection::Refused {
    entity: "Issue",
    member: "rank",
  });
  assert_eq!(
    [
      rank(Equal {
        eq: Value(State("x")),
        ..Default::default()
      }),
      rank(Equal {
        eq: Value(State("todo")),
        ..Default::default()
      }),
      rank(Equal {
        eq: Null,
        ..Default::default()
      }),
      rank(Equal {
        is_in: Null,
        ..Default::default()
      }),
      gate
        .read(&IssueFilter {
          rank: Null,
          ..Default::default()
        })
        .err()
    ],
    [const { None }; 5].map(|_: Option<()>| same.clone())
  );
  // null is refused everywhere, and says where; in a list without types too
  let null = |member, op: &str| {
    Some(Rejection::Null {
      member,
      op: op.into(),
    })
  };
  assert_eq!(
    (
      state(Equal {
        eq: Null,
        ..Default::default()
      }),
      state(Equal {
        is_in: Null,
        ..Default::default()
      })
    ),
    (null("state", "eq"), null("state", "in"))
  );
  assert_eq!(
    gate
      .read(&IssueFilter {
        assignee: Value(Box::new(To {
          is: Null,
          ..Default::default()
        })),
        ..Default::default()
      })
      .err(),
    null("assignee", "is")
  );
  assert_eq!(
    gate
      .read(&IssueFilter {
        not: Null,
        ..Default::default()
      })
      .err(),
    null("not", "")
  );
  let mut nodes = vec![];
  assert_eq!(
    gate
      .reader::<Issue>(&mut nodes)
      .values(Issue::STATE, Ask::In, &Value(vec![Some("todo"), None]))
      .err(),
    null("state", "in")
  );
  // a needle is text, and no value of the member's type; what never folds is refused beside `asciiCi`
  let email = |t: Textual<Email>| {
    gate
      .read(&UserFilter {
        email: Value(t),
        ..Default::default()
      })
      .map(|r| r.nodes)
  };
  assert_eq!(
    email(Textual {
      starts_with: Value("ada".into()),
      ..Default::default()
    })
    .unwrap(),
    ["email StartsWith \"ada\""]
  );
  assert!(
    email(Textual {
      eq: Value(Email("ada".into())),
      ..Default::default()
    })
    .is_err()
  );
  assert_eq!(
    email(Textual {
      ge: Value(Email("a@b".into())),
      ascii_ci: Value(true),
      ..Default::default()
    })
    .err(),
    Some(Rejection::Unfolded {
      member: "email",
      op: "ge".into()
    })
  );
  assert!(
    email(Textual {
      ge: Value(Email("a@b".into())),
      ascii_ci: Value(false),
      ..Default::default()
    })
    .is_ok()
  );
  // the cycle ends at the limit, and an empty input is no condition
  let mut f = IssueFilter::default();
  for _ in 0..4 {
    f = IssueFilter {
      assignee: Value(Box::new(To {
        is: Value(UserFilter {
          issues: Value(Each {
            any: Value(f),
            ..Default::default()
          }),
          ..Default::default()
        }),
        ..Default::default()
      })),
      ..Default::default()
    }
  }
  assert_eq!(gate.read(&f).err(), Some(Rejection::TooDeep { limit: 3 }));
  assert!(gate.read(&IssueFilter::default()).unwrap().nodes.is_empty());
  // a policy of its own that closes one relation, asked before what is inside
  struct NoIssues;
  impl Policy for NoIssues {
    fn allows(&self, e: &'static str, m: &'static str, r: bool, _: Use) -> bool {
      !r && (e, m) != ("User", "issues")
    }
  }
  assert_eq!(
    Gate {
      policy: &NoIssues,
      ..gate
    }
    .read(&UserFilter {
      issues: Value(Each {
        any: Value(IssueFilter::default()),
        ..Default::default()
      }),
      ..Default::default()
    })
    .err(),
    Some(Rejection::Refused {
      entity: "User",
      member: "issues"
    })
  );
  // orders, pages, keys
  let by = |f: IssueOrderField, d, n| IssueOrder {
    field: f,
    direction: d,
    nulls: n,
  };
  use IssueOrderField::*;
  assert_eq!(
    gate
      .read_order(&[
        by(Title, Value(Direction::Desc), Value(Nulls::Last)),
        by(No, Absent, Absent)
      ])
      .unwrap()
      .nodes,
    ["title Desc Last", "no Asc as set"]
  );
  assert_eq!(
    [
      gate.read_order(&[by(No, Absent, Value(Nulls::Last))]).err(),
      gate.read_order(&[by(No, Null, Absent)]).err(),
      gate.read_order(&[by(Score, Null, Absent)]).err(),
      gate
        .read_order(&[
          by(No, Absent, Absent),
          by(No, Absent, Absent),
          by(No, Absent, Absent),
          by(No, Absent, Absent)
        ])
        .err()
    ],
    [
      Some(Rejection::NullPlace { member: "no" }),
      null("no", "direction"),
      Some(Rejection::Refused {
        entity: "Issue",
        member: "score"
      }),
      Some(Rejection::TooManyKeys { limit: 3 })
    ]
  );
  let page = |first, after: Presence<&str>, last, before: Presence<&str>| {
    let t = |p| match p {
      Value(s) => Value(String::from(s)),
      Null => Null,
      Absent => Absent,
    };
    gate.read_page(&Paging {
      first,
      after: t(after),
      last,
      before: t(before),
    })
  };
  assert_eq!(
    [
      page(Absent, Absent, Absent, Absent),
      page(Value(20), Null, Null, Null),
      page(Absent, Value("t"), Absent, Absent),
      page(Value(1), Value("t"), Absent, Absent),
      page(Value(100), Absent, Absent, Absent),
      page(Absent, Absent, Value(5), Absent),
      page(Absent, Absent, Absent, Value("t"))
    ]
    .map(Result::unwrap),
    [
      Take::First(50, None),
      Take::First(20, None),
      Take::First(50, Some("t".into())),
      Take::First(1, Some("t".into())),
      Take::First(100, None),
      Take::Last(5, None),
      Take::Last(50, Some("t".into()))
    ]
  );
  assert!(
    [
      page(Value(1), Absent, Value(1), Absent),
      page(Absent, Value("a"), Absent, Value("b")),
      page(Value(1), Absent, Absent, Value("b")),
      page(Absent, Value("a"), Value(1), Absent)
    ]
    .iter()
    .all(|r| matches!(r, Err(Rejection::Paging { .. })))
  );
  assert!(
    [0, -1, 101]
      .iter()
      .all(|n| page(Value(*n), Absent, Absent, Absent) == Err(Rejection::PageSize { most: 100 }))
  );
  assert_eq!(
    page(Absent, Value(&"x".repeat(1025)), Absent, Absent),
    Err(Rejection::TokenBytes { most: 1024 })
  );
  assert_eq!(IssueKey { project: 4, no: 7 }.key(), (4, 7));
  // the items are what the model says, field by field: names, wire names, types, nullness; and every parameter stands in a field
  let (items, table) = (input::facts(), model::inputs());
  assert_eq!(items, table);
  fn holds(o: &model::Of, p: u8) -> bool {
    match o {
      model::Of::Param(q) | model::Of::List(q) => *q == p,
      model::Of::Shared(_, a) => a.iter().any(|a| holds(a, p)),
      _ => false,
    }
  }
  assert!(
    table
      .iter()
      .all(|i| (0..i.params.len() as u8).all(|p| i.fields.iter().any(|f| holds(&f.of, p))))
  );
  let words = |i: usize| {
    model::WORDS[i]
      .values
      .iter()
      .map(|v| v.0.to_string())
      .collect::<Vec<_>>()
  };
  assert_eq!(
    (words(0), words(1)),
    (
      [Direction::Asc, Direction::Desc]
        .map(|v| format!("{v:?}"))
        .to_vec(),
      [Nulls::First, Nulls::Last]
        .map(|v| format!("{v:?}"))
        .to_vec()
    )
  );
  let text: BTreeMap<_, _> = table
    .iter()
    .map(|i| (i.name.as_str(), schema_text(i)))
    .collect();
  for n in ["EqualOrNull", "Textual", "Stretch", "Span", "Items", "To"] {
    println!("  {}", text[n])
  }
  assert_eq!(
    (&*text["Equal"], &*text["Each"], &*text["Span"]),
    (
      "input Equal<T> { eq: T, ne: T, in: [T!] @named(rust: \"is_in\"), notIn: [T!] }",
      "input Each<F> { any: F, all: F, none: F, isEmpty: Boolean, count: Ordered<Int> }",
      "input Span<T> { start: T!, end: T! }"
    )
  );
  // no bound on an item, for a type that has no trait at all; `Debug` shows what is there and never a value; an enum keys a B-tree map
  struct Bare;
  let bare = [Ordered::<Bare> {
    lt: Value(Bare),
    eq: Null,
    ..Default::default()
  }];
  assert_eq!(format!("{bare:?}"), "[Ordered { eq: null, lt: .. }]");
  assert!(
    !format!(
      "{:?}",
      IssueFilter {
        no: Value(Ordered {
          eq: Value(123_456),
          ..Default::default()
        }),
        ..Default::default()
      }
    )
    .contains("123456")
  );
  assert_eq!(
    BTreeMap::from([
      ((Direction::Desc, Nulls::First), 1),
      ((Direction::Asc, Nulls::Last), 2)
    ])
    .into_values()
    .collect::<Vec<_>>(),
    [2, 1]
  );
  // a value nested as deep as a decoder lets it be is dropped on a small stack
  std::thread::Builder::new()
    .stack_size(256 * 1024)
    .spawn(|| {
      let mut f = IssueFilter::default();
      for _ in 0..128 {
        f = IssueFilter {
          not: Value(Box::new(f)),
          ..Default::default()
        }
      }
      drop(f)
    })
    .unwrap()
    .join()
    .unwrap();
  println!(
    "{} shipped inputs as the model says; one line for a member, cycles through a box, the policy first, null refused by name",
    items.len()
  );
}

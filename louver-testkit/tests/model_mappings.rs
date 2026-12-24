//! A model of mappings, and of the key of a statement. One entity may have several mappings, over a table and over a view; the caller names the one that a
//! query starts from, and each mapping says, relation by relation, which mapping of the target its rows are read from. It states that
//!   - the guard is the entity's, whichever mapping is read. One function alone writes an entity's table, and gives its guard with it: it takes the guard from
//!     the plan's entry and has no other way to one, so a missing entry is a refusal, and never a text without a guard;
//!   - a guard may use a relation, whose rows it takes as they are, so two guards that name each other end;
//!   - a set of mappings is judged when it is put together, so no request can meet its faults;
//!   - the key holds everything that the text depends on, and no operand: equal keys, equal text, over many viewers, whose guards differ in shape. A key of the
//!     filter's tree alone gives one viewer another's guard;
//!   - what a mapping promises about speed chooses between two texts of one relation, so the key holds these promises, and which indexes it declares.
//! `fault_short_print` leaves them out: one key has two texts.
//!
//! case_reads_another: E0308
//! fault_short_print: fails when run
#![allow(clippy::all, unexpected_cfgs)]
#![forbid(unsafe_code)]
#![allow(dead_code)]
use std::{
  any::TypeId,
  collections::{BTreeMap, BTreeSet},
  marker::PhantomData,
};

// ================================================================================= the library, as far as this needs it
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
  Int,
  Text,
  Bytes,
}

type Members = &'static [(&'static str, Kind, bool)];

pub struct Meta {
  id: fn() -> TypeId,
  name: &'static str,
  revision: u32,
  members: Members,
  key: &'static [usize],
  links: &'static [RawLink],
  lists: &'static [(&'static str, Members)],
  guard: Option<fn(&Viewer) -> Cond>,
}

impl Meta {
  fn is(&self, o: &Meta) -> bool {
    (self.id)() == (o.id)()
  }
}

pub trait Entity: 'static {
  const META: &'static Meta;
}

#[derive(Clone, Copy)]
pub struct RawLink {
  name: &'static str,
  to: fn() -> &'static Meta,
  pairs: &'static [(usize, usize)],
}

pub struct Path<E> {
  at: usize,
  of: PhantomData<fn() -> E>,
}

pub struct Link<S, T> {
  at: usize,
  of: PhantomData<fn() -> (S, T)>,
}

fn meta<E: Entity>() -> &'static Meta {
  E::META
}

/// `Below`: less than. An operand that no column can hold is folded, so the text depends on how it fitted. `Any(relation, inside, negated)`; `Item`: an element of a list.
#[derive(Clone, Debug)]
pub enum Cond {
  Always,
  Eq(usize, i64),
  Below(usize, i64),
  In(usize, Vec<i64>),
  And(Vec<Cond>),
  Or(Vec<Cond>),
  Any(usize, Box<Cond>, bool),
  Item(usize, usize, i64),
}

#[derive(Clone, Debug)]
pub enum Kept {
  Guard(Cond),
  Waived(&'static str),
}

pub struct Plan {
  meta: &'static Meta,
  guards: Vec<(&'static Meta, Kept)>,
  scope: Cond,
  filter: Cond,
  order: Vec<(usize, bool)>,
  seek: Option<Vec<i64>>,
  wanted: Vec<usize>,
  keys: Option<Vec<i64>>,
}

/// What a backend prints and what the key is made of: one list, so neither can forget a part.
pub enum Part<'p> {
  Guard(&'static Meta, &'p Kept),
  Scope(&'p Cond),
  Filter(&'p Cond),
  Seek(&'p [i64]),
  Keys(&'p [i64]),
  Order(&'p [(usize, bool)]),
  Wanted(&'p [usize]),
}

impl Plan {
  pub fn new(meta: &'static Meta, scope: Cond, filter: Cond) -> Self {
    Plan {
      meta,
      guards: vec![],
      scope,
      filter,
      order: meta.key.iter().map(|k| (*k, false)).collect(),
      seek: None,
      wanted: meta.key.to_vec(),
      keys: None,
    }
  }

  /// One entry for each guarded entity that the plan reads.
  pub fn guard(mut self, by: &Viewer) -> Self {
    fn reach(m: &'static Meta, c: &Cond, out: &mut Vec<&'static Meta>) {
      match c {
        Cond::And(v) | Cond::Or(v) => v.iter().for_each(|c| reach(m, c, out)),
        Cond::Any(l, c, _) => {
          let far = (m.links[*l].to)();
          if !out.iter().any(|o| o.is(far)) {
            out.push(far)
          }
          reach(far, c, out)
        }
        _ => {}
      }
    }
    let mut all = vec![self.meta];
    reach(self.meta, &self.scope, &mut all);
    reach(self.meta, &self.filter, &mut all);
    self.guards = all
      .into_iter()
      .filter_map(|m| m.guard.map(|g| (m, Kept::Guard(g(by)))))
      .collect();
    self
  }

  pub fn without_guard(self, why: &'static str) -> Self {
    let mut p = self.guard(&Viewer::Admin);
    for g in &mut p.guards {
      g.1 = Kept::Waived(why)
    }
    p
  }

  pub fn parts(&self) -> impl Iterator<Item = Part<'_>> {
    self
      .guards
      .iter()
      .map(|g| Part::Guard(g.0, &g.1))
      .chain([
        Part::Scope(&self.scope),
        Part::Filter(&self.filter),
        Part::Order(&self.order),
        Part::Wanted(&self.wanted),
      ])
      .chain(self.seek.as_deref().map(Part::Seek))
      .chain(self.keys.as_deref().map(Part::Keys))
  }
}

// ================================================================================= louver-sql
/// A mapping's name, typed by its entity: `const OPEN: Name<Issue> = Name::new("open_issue")`. It may say which schema the table is in.
pub struct Name<E> {
  schema: Option<&'static str>,
  name: &'static str,
  of: PhantomData<fn() -> E>,
}

impl<E> Clone for Name<E> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<E> Copy for Name<E> {}

impl<E: Entity> Name<E> {
  pub const fn new(name: &'static str) -> Self {
    Name {
      schema: None,
      name,
      of: PhantomData,
    }
  }

  pub const fn within(schema: &'static str, name: &'static str) -> Self {
    Name {
      schema: Some(schema),
      name,
      of: PhantomData,
    }
  }

  fn full(&self) -> String {
    full(self.schema, self.name)
  }
}

fn quote(s: &str) -> String {
  format!("\"{}\"", s.replace('"', "\"\""))
}

fn full(schema: Option<&str>, name: &str) -> String {
  schema.map_or(quote(name), |s| format!("{}.{}", quote(s), quote(name)))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Storage {
  Natural,
  UnixMs,
}

struct Raw {
  meta: &'static Meta,
  name: String,
  view: bool,
  columns: Vec<Option<(String, Storage)>>,
  links: BTreeMap<usize, Option<String>>,
  lists: BTreeMap<usize, String>,
  with_parent: Vec<usize>,
  large: bool,
  indexes: Vec<(Vec<usize>, bool)>,
}

pub struct Table<E> {
  raw: Raw,
  of: PhantomData<fn() -> E>,
}

/// What a mapping may lack: a stored member, or a relation.
pub trait Part_<E> {
  fn lack(&self, m: &mut Lacking<'_>);
}

pub struct Lacking<'a>(&'a mut Raw);

impl<E> Part_<E> for Path<E> {
  fn lack(&self, m: &mut Lacking<'_>) {
    m.0.columns[self.at] = None
  }
}

impl<E, T> Part_<E> for Link<E, T> {
  fn lack(&self, m: &mut Lacking<'_>) {
    m.0.links.insert(self.at, None);
  }
}

impl<E: Entity> Table<E> {
  /// A list's table is named by the entity, not by the mapping: so a view of issues finds the elements where the table does.
  pub fn new(name: Name<E>) -> Self {
    let m = E::META;
    Table {
      raw: Raw {
        meta: m,
        name: name.full(),
        view: false,
        columns: m
          .members
          .iter()
          .map(|c| Some((c.0.to_string(), Storage::Natural)))
          .collect(),
        links: BTreeMap::new(),
        lists: m
          .lists
          .iter()
          .enumerate()
          .map(|(i, e)| {
            (
              i,
              full(name.schema, &format!("{}_{}", m.name.to_lowercase(), e.0)),
            )
          })
          .collect(),
        with_parent: vec![],
        large: false,
        indexes: vec![],
      },
      of: PhantomData,
    }
  }

  /// Too large to be read whole for one question.
  pub fn large(mut self) -> Self {
    self.raw.large = true;
    self
  }

  /// The members that an index pins. For a table it is asked for; for a view it is a promise about the tables beneath. `selective`: one value names few rows.
  pub fn index<const N: usize>(mut self, pins: [Path<E>; N], selective: bool) -> Self {
    self
      .raw
      .indexes
      .push((pins.iter().map(|p| p.at).collect(), selective));
    self
  }

  /// Reads a view: louver asks for no table and no index, and no index is promised but those that the mapping declares.
  pub fn view(name: Name<E>) -> Self {
    let mut t = Self::new(name);
    t.raw.view = true;
    t
  }

  pub fn stored(mut self, member: Path<E>, s: Storage) -> Self {
    if let Some(c) = &mut self.raw.columns[member.at] {
      c.1 = s
    }
    self
  }

  /// Where this mapping reads the rows of a relation. Unsaid, it is the one mapping that the target has.
  pub fn reads<T: Entity>(mut self, link: Link<E, T>, from: Name<T>) -> Self {
    self.raw.links.insert(link.at, Some(from.full()));
    self
  }

  /// This mapping has no such column, or does not serve that relation: a request that needs it is refused by name.
  pub fn lacks(mut self, what: impl Part_<E>) -> Self {
    what.lack(&mut Lacking(&mut self.raw));
    self
  }

  /// The elements of a collection, which may lie in a table that is an entity's own too.
  pub fn elements<T: Entity>(mut self, list: usize, table: Name<T>) -> Self {
    self.raw.lists.insert(list, table.full());
    self
  }

  /// An element is seen with its parent. Where its table is a guarded entity's, that guard does not apply, and the mapping must say that this is meant.
  pub fn seen_with_parent(mut self, list: usize, _why: &'static str) -> Self {
    self.raw.with_parent.push(list);
    self
  }
}

#[derive(Debug, PartialEq, Clone)]
#[non_exhaustive]
pub enum MapError {
  NoMapping {
    from: String,
    link: &'static str,
    wanted: String,
  },
  Which {
    from: String,
    link: &'static str,
    of: Vec<String>,
  },
  Stored {
    from: String,
    link: &'static str,
    member: &'static str,
  },
  Disagree {
    table: String,
    column: String,
  },
  Twice {
    name: String,
  },
  Guarded {
    from: String,
    list: &'static str,
    entity: &'static str,
  },
}

#[derive(Default)]
pub struct Set {
  tables: Vec<Raw>,
}

pub struct Tables {
  tables: Vec<Raw>,
  print: u64,
}

impl Set {
  pub fn add<E: Entity>(mut self, t: Table<E>) -> Self {
    self.tables.push(t.raw);
    self
  }

  pub fn build(mut self) -> Result<Tables, MapError> {
    let mut seen: BTreeMap<String, BTreeMap<String, (Kind, bool, Storage)>> = BTreeMap::new();
    for (i, t) in self.tables.iter().enumerate() {
      if self.tables[..i].iter().any(|o| o.name == t.name) {
        return Err(MapError::Twice {
          name: t.name.clone(),
        });
      }
      // one table, described from two sides: the columns they share must be the same
      let own = seen.entry(t.name.clone()).or_default();
      for (c, m) in t.columns.iter().zip(t.meta.members) {
        if let Some((c, s)) = c
          && own
            .insert(c.clone(), (m.1, m.2, *s))
            .is_some_and(|o| o != (m.1, m.2, *s))
        {
          return Err(MapError::Disagree {
            table: t.name.clone(),
            column: c.clone(),
          });
        }
      }
      for (e, table) in &t.lists {
        let side = seen.entry(table.clone()).or_default();
        for (c, k, n) in t.meta.lists[*e].1 {
          if side
            .insert((*c).into(), (*k, *n, Storage::Natural))
            .is_some_and(|o| o != (*k, *n, Storage::Natural))
          {
            return Err(MapError::Disagree {
              table: table.clone(),
              column: (*c).into(),
            });
          }
        }
      }
    }
    for t in &self.tables {
      for (e, table) in &t.lists {
        if let Some(o) = self
          .tables
          .iter()
          .find(|o| o.name == *table && o.meta.guard.is_some())
          && !t.with_parent.contains(e)
        {
          return Err(MapError::Guarded {
            from: t.name.clone(),
            list: t.meta.lists[*e].0,
            entity: o.meta.name,
          });
        }
      }
    }
    let known: Vec<(&'static str, String)> = self
      .tables
      .iter()
      .map(|t| (t.meta.name, t.name.clone()))
      .collect();
    let mut ends = vec![];
    for t in &self.tables {
      let mut mine = BTreeMap::new();
      for (i, l) in t.meta.links.iter().enumerate() {
        let target = (l.to)().name;
        let of: Vec<String> = known
          .iter()
          .filter(|k| k.0 == target)
          .map(|k| k.1.clone())
          .collect();
        let end = match t.links.get(&i) {
          Some(None) => None,
          Some(Some(n)) if of.contains(n) => Some(n.clone()),
          Some(Some(n)) => {
            return Err(MapError::NoMapping {
              from: t.name.clone(),
              link: l.name,
              wanted: n.clone(),
            });
          }
          None if of.len() == 1 => Some(of[0].clone()),
          None if of.is_empty() => {
            return Err(MapError::NoMapping {
              from: t.name.clone(),
              link: l.name,
              wanted: target.into(),
            });
          }
          None => {
            return Err(MapError::Which {
              from: t.name.clone(),
              link: l.name,
              of,
            });
          }
        };
        if let Some(end) = &end {
          let to = self.tables.iter().find(|x| x.name == *end).unwrap();
          for (mine, its) in l.pairs {
            if t.columns[*mine].as_ref().map(|c| c.1) != to.columns[*its].as_ref().map(|c| c.1) {
              return Err(MapError::Stored {
                from: t.name.clone(),
                link: l.name,
                member: t.meta.members[*mine].0,
              });
            }
          }
        }
        mine.insert(i, end);
      }
      ends.push(mine)
    }
    for (t, e) in self.tables.iter_mut().zip(ends) {
      t.links = e
    }
    // a fingerprint of all that a text can depend on, made once; a key holds it with its length of eight bytes
    let print = self
      .tables
      .iter()
      .flat_map(|t| {
        let mut s = format!("{}|{:?}|{:?}|{:?};", t.name, t.columns, t.links, t.lists);
        if cfg!(not(fault_short_print)) {
          s += &format!("{}|{}|{:?};", t.view, t.large, t.indexes)
        }
        s.into_bytes()
      })
      .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
      });
    Ok(Tables {
      tables: self.tables,
      print,
    })
  }
}

#[derive(Debug, PartialEq, Clone)]
#[non_exhaustive]
pub enum Refused {
  Unmapped { name: String },
  Relation { from: String, link: &'static str },
  Lacks { from: String, member: &'static str },
  NoGuard { entity: &'static str },
}

/// `Filter`: the condition alone, for a statement of the caller's, under its alias and from its parameter on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask<'a> {
  Page,
  Count,
  Filter { alias: &'a str, first: usize },
}

struct Printer<'a> {
  tables: &'a Tables,
  plan: &'a Plan,
  alias: usize,
  first: usize,
  params: Vec<i64>,
}

type Out<T> = Result<T, Refused>;

fn pad(n: usize) -> usize {
  n.next_power_of_two()
}

/// The members that a condition fixes to values: a positive `=` or `in` at its top level, joined by `and`.
fn pins(c: &Cond) -> BTreeSet<usize> {
  match c {
    Cond::Eq(m, _) => [*m].into(),
    Cond::In(m, vs) if !vs.is_empty() => [*m].into(),
    Cond::And(cs) => cs.iter().flat_map(pins).collect(),
    _ => BTreeSet::new(),
  }
}

/// Which text for a positive test of a relation: a set, or EXISTS, and whether the guard is hidden from the planner. A plan and no meaning: any answer gives the same rows.
fn choose(
  to: &Raw,
  link: &RawLink,
  guard: Option<&Cond>,
  inner: &Cond,
  own_rows: bool,
) -> (bool, bool) {
  let has = pins(inner);
  let more: BTreeSet<usize> = has
    .iter()
    .copied()
    .chain(guard.map(pins).unwrap_or_default())
    .collect();
  let served = |by: &BTreeSet<usize>| {
    to.meta.key.iter().all(|k| by.contains(k))
      || to
        .indexes
        .iter()
        .any(|(i, selective)| *selective && i.iter().all(|m| by.contains(m)))
  };
  if served(&has) {
    return (true, true);
  }
  if served(&more) {
    return (true, false);
  }
  if to
    .meta
    .key
    .iter()
    .all(|k| link.pairs.iter().any(|p| p.1 == *k))
  {
    return if own_rows || to.large {
      (false, true)
    } else {
      (true, false)
    };
  }
  let pair: Vec<usize> = link.pairs.iter().map(|p| p.1).collect();
  if !to.view || to.indexes.iter().any(|(i, _)| i.starts_with(&pair)) {
    (false, true)
  } else {
    (true, false)
  }
}

fn fit(v: i64) -> i8 {
  if v > 999 {
    1
  } else if v < 0 {
    -1
  } else {
    0
  }
} // the column holds 0 to 999

impl Printer<'_> {
  fn bind(&mut self, v: i64) -> String {
    self.params.push(v);
    format!("?{}", self.first + self.params.len() - 1)
  }

  /// The only place where an entity's table is written. Whoever takes the table takes the guard; only a guard reads rows as they are.
  fn rows(&mut self, at: usize, inside: bool) -> Out<(String, String, String)> {
    let a = format!("\"lv{}\"", self.alias);
    self.alias += 1;
    let guard = self.guard(at, &a, inside)?;
    Ok((format!("{} AS {a}", self.tables.tables[at].name), a, guard))
  }

  fn guard(&mut self, at: usize, a: &str, inside: bool) -> Out<String> {
    let m = self.tables.tables[at].meta;
    if inside || m.guard.is_none() {
      return Ok("1".into());
    }
    let plan = self.plan;
    match plan.guards.iter().find(|g| g.0.is(m)) {
      Some((_, Kept::Guard(g))) => self.cond(at, a, g, true),
      Some((_, Kept::Waived(_))) => Ok("1".into()),
      None => Err(Refused::NoGuard { entity: m.name }),
    }
  }

  fn column(&self, at: usize, a: &str, m: usize) -> Out<String> {
    let t = &self.tables.tables[at];
    t.columns[m]
      .as_ref()
      .map(|c| format!("{a}.{}", quote(&c.0)))
      .ok_or(Refused::Lacks {
        from: t.name.clone(),
        member: t.meta.members[m].0,
      })
  }

  fn cond(&mut self, at: usize, a: &str, c: &Cond, inside: bool) -> Out<String> {
    Ok(match c {
      Cond::Always => "1".into(),
      Cond::Eq(m, v) => {
        let x = self.column(at, a, *m)?;
        format!("{x} = {}", self.bind(*v))
      }
      Cond::Below(m, v) => {
        let x = self.column(at, a, *m)?;
        match fit(*v) {
          1 => format!("{x} IS NOT NULL"),
          -1 => "0".into(),
          _ => format!("{x} < {}", self.bind(*v)),
        }
      }
      Cond::In(m, vs) => {
        let x = self.column(at, a, *m)?;
        if vs.is_empty() {
          return Ok("0".into());
        }
        let ps: Vec<String> = (0..pad(vs.len()))
          .map(|i| self.bind(vs[i.min(vs.len() - 1)]))
          .collect();
        format!("{x} IN ({})", ps.join(", "))
      }
      Cond::And(cs) | Cond::Or(cs) => {
        let and = matches!(c, Cond::And(_));
        if cs.is_empty() {
          return Ok(if and { "1" } else { "0" }.into());
        }
        cs.iter()
          .map(|c| self.cond(at, a, c, inside).map(|c| format!("({c})")))
          .collect::<Out<Vec<_>>>()?
          .join(if and { " AND " } else { " OR " })
      }
      Cond::Any(l, inner, negated) => {
        let (t, link) = (
          &self.tables.tables[at],
          self.tables.tables[at].meta.links[*l],
        );
        let end = t.links[l].clone().ok_or(Refused::Relation {
          from: t.name.clone(),
          link: link.name,
        })?;
        let to = self
          .tables
          .tables
          .iter()
          .position(|x| x.name == end)
          .unwrap();
        let (from, b, guard) = self.rows(to, inside)?;
        let sides = link
          .pairs
          .iter()
          .map(|(mine, its)| Ok((self.column(at, a, *mine)?, self.column(to, &b, *its)?)))
          .collect::<Out<Vec<_>>>()?;
        let entry = self
          .plan
          .guards
          .iter()
          .find(|g| g.0.is(self.tables.tables[to].meta))
          .and_then(|g| {
            if let Kept::Guard(g) = &g.1 {
              Some(g)
            } else {
              None
            }
          });
        let (set, hide) = choose(
          &self.tables.tables[to],
          &link,
          entry.filter(|_| !inside),
          inner,
          inside || self.plan.keys.is_some(),
        );
        let inner = self.cond(to, &b, inner, inside)?;
        let both: Vec<String> = [&guard, &inner]
          .iter()
          .filter(|x| **x != "1")
          .map(|x| format!("({x})"))
          .collect();
        if set && !negated {
          let mut all: Vec<String> = vec![];
          if guard != "1" {
            all.push(format!("({guard}){}", if hide { " IS TRUE" } else { "" }))
          }
          if inner != "1" {
            all.push(format!("({inner})"))
          }
          if all.is_empty() {
            all.push("1".into())
          }
          format!(
            "({}) IN (SELECT {} FROM {from} WHERE {})",
            sides.iter().map(|s| &*s.0).collect::<Vec<_>>().join(", "),
            sides.iter().map(|s| &*s.1).collect::<Vec<_>>().join(", "),
            all.join(" AND ")
          )
        } else {
          let on = sides
            .iter()
            .map(|(mine, its)| format!("{its} = {mine}"))
            .collect::<Vec<_>>()
            .join(" AND ");
          let beside = if both.is_empty() {
            String::new()
          } else {
            format!(" AND ({}) IS TRUE", both.join(" AND "))
          };
          format!(
            "{}EXISTS (SELECT 1 FROM {from} WHERE {on}{beside})",
            if *negated { "NOT " } else { "" }
          )
        }
      }
      Cond::Item(e, column, v) => {
        let t = &self.tables.tables[at];
        let b = format!("\"lv{}\"", self.alias);
        self.alias += 1;
        let cs = t.meta.lists[*e].1;
        let table = t.lists[e].clone(); // an element has no guard of its own: it is a part of its parent
        let on = t
          .meta
          .key
          .iter()
          .enumerate()
          .map(|(i, k)| {
            Ok(format!(
              "{b}.{} = {}",
              quote(cs[i].0),
              self.column(at, a, *k)?
            ))
          })
          .collect::<Out<Vec<_>>>()?
          .join(" AND ");
        format!(
          "EXISTS (SELECT 1 FROM {table} AS {b} WHERE {on} AND ({b}.{} = {}) IS TRUE)",
          quote(cs[*column].0),
          self.bind(*v)
        )
      }
    })
  }
}

/// What a statement's text depends on, and no operand. Compared byte by byte: a hash alone could be made to collide, and give a text with another guard.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Key(Vec<u8>);

impl Tables {
  fn at(&self, name: &str) -> Out<usize> {
    self
      .tables
      .iter()
      .position(|t| t.name == name)
      .ok_or(Refused::Unmapped { name: name.into() })
  }

  pub fn text<E: Entity>(
    &self,
    plan: &Plan,
    from: Name<E>,
    ask: Ask<'_>,
  ) -> Out<(String, Vec<i64>)> {
    let at = self.at(&from.full())?;
    let (first, own) = if let Ask::Filter { alias, first } = ask {
      (first, Some(quote(alias)))
    } else {
      (1, None)
    };
    let mut p = Printer {
      tables: self,
      plan,
      alias: 0,
      first,
      params: vec![],
    };
    let (table, a, guard) = match own {
      Some(a) => {
        let g = p.guard(at, &a, false)?;
        (String::new(), a, g)
      }
      None => p.rows(at, false)?,
    };
    let (mut place, mut tail, mut wanted) = (vec![], String::new(), String::new());
    if guard != "1" {
      place.push(format!("({guard})"))
    }
    for part in plan.parts() {
      match part {
        Part::Guard(..) => {} // printed with its table, by `rows`
        Part::Scope(c) | Part::Filter(c) => place.push(format!("({})", p.cond(at, &a, c, false)?)),
        Part::Seek(_) | Part::Order(_) | Part::Wanted(_) if ask != Ask::Page => {}
        Part::Keys(ks) => {
          let c = Cond::In(plan.meta.key[0], ks.to_vec());
          place.push(format!("({})", p.cond(at, &a, &c, false)?))
        }
        Part::Seek(vs) => {
          let one = plan.order.iter().all(|k| k.1 == plan.order[0].1);
          let ks = plan
            .order
            .iter()
            .map(|k| p.column(at, &a, k.0))
            .collect::<Out<Vec<_>>>()?;
          if one {
            let vs: Vec<String> = vs.iter().map(|v| p.bind(*v)).collect();
            place.push(format!(
              "(({}) {} ({}))",
              ks.join(", "),
              if plan.order[0].1 { "<" } else { ">" },
              vs.join(", ")
            ))
          } else {
            let mut s = String::new();
            for ((k, v), o) in ks.iter().zip(vs).zip(&plan.order).rev() {
              let sign = if o.1 { '<' } else { '>' };
              let (x, y) = (p.bind(*v), p.bind(*v));
              s = if s.is_empty() {
                format!("{k} {sign} {x}")
              } else {
                format!("{k} {sign} {x} OR ({k} = {y} AND ({s}))")
              }
            }
            place.push(format!("({s})"))
          }
        }
        Part::Order(ks) => {
          tail = format!(
            " ORDER BY {}",
            ks.iter()
              .map(|k| Ok(format!(
                "{}{}",
                p.column(at, &a, k.0)?,
                if k.1 { " DESC" } else { "" }
              )))
              .collect::<Out<Vec<_>>>()?
              .join(", ")
          )
        }
        Part::Wanted(ms) => {
          wanted = ms
            .iter()
            .map(|m| p.column(at, &a, *m))
            .collect::<Out<Vec<_>>>()?
            .join(", ")
        }
      }
    }
    place.retain(|p| p != "(1)");
    if place.is_empty() {
      place.push("1".into())
    }
    let place = place.join(" AND ");
    Ok((
      match ask {
        Ask::Page => format!("SELECT {wanted} FROM {table} WHERE {place}{tail}"),
        Ask::Count => format!("SELECT count(*) FROM {table} WHERE {place}"),
        Ask::Filter { .. } => place,
      },
      p.params,
    ))
  }

  pub fn key<E: Entity>(&self, plan: &Plan, from: Name<E>, ask: Ask<'_>) -> Key {
    fn name(s: &str, b: &mut Vec<u8>) {
      b.extend((s.len() as u32).to_be_bytes());
      b.extend(s.as_bytes())
    }

    fn n(v: usize, b: &mut Vec<u8>) {
      b.extend((v as u32).to_be_bytes())
    }

    fn tree(c: &Cond, b: &mut Vec<u8>) {
      match c {
        Cond::Always => b.push(0),
        Cond::Eq(m, _) => {
          b.push(1);
          n(*m, b)
        }
        Cond::Below(m, v) => {
          b.push(2);
          n(*m, b);
          b.push(fit(*v) as u8)
        }
        Cond::In(m, vs) => {
          b.push(3);
          n(*m, b);
          n(if vs.is_empty() { 0 } else { pad(vs.len()) }, b)
        }
        Cond::And(cs) | Cond::Or(cs) => {
          b.push(if matches!(c, Cond::And(_)) { 4 } else { 5 });
          n(cs.len(), b);
          cs.iter().for_each(|c| tree(c, b))
        }
        Cond::Any(l, c, neg) => {
          b.push(6 + *neg as u8);
          n(*l, b);
          tree(c, b)
        }
        Cond::Item(e, c, _) => {
          b.push(8);
          n(*e, b);
          n(*c, b)
        }
      }
    }
    let mut b = vec![1];
    b.extend(self.print.to_be_bytes());
    name(plan.meta.name, &mut b);
    n(plan.meta.revision as usize, &mut b);
    name(&from.full(), &mut b); // the 1 in front: the dialect
    match ask {
      Ask::Page => b.push(0),
      Ask::Count => b.push(1),
      Ask::Filter { alias, first } => {
        b.push(2);
        name(alias, &mut b);
        n(first, &mut b)
      }
    }
    for p in plan.parts() {
      match p {
        Part::Guard(m, g) => {
          b.push(10);
          name(m.name, &mut b);
          match g {
            Kept::Guard(g) => tree(g, &mut b),
            Kept::Waived(_) => b.push(255),
          }
        }
        Part::Scope(c) => {
          b.push(11);
          tree(c, &mut b)
        }
        Part::Filter(c) => {
          b.push(12);
          tree(c, &mut b)
        }
        Part::Order(ks) => {
          b.push(13);
          n(ks.len(), &mut b);
          for k in ks {
            n(k.0, &mut b);
            b.push(k.1 as u8)
          }
        }
        Part::Wanted(ms) => {
          b.push(14);
          n(ms.len(), &mut b);
          for m in ms {
            n(*m, &mut b)
          }
        }
        Part::Seek(_) => b.push(15),
        Part::Keys(ks) => {
          b.push(16);
          n(if ks.is_empty() { 0 } else { pad(ks.len()) }, &mut b)
        }
      }
    }
    Key(b)
  }
}

// ================================================================================= a service: issues, a view of the open ones, comments that are elements and an entity
/// Who asks, and so what shape a guard has.
#[derive(Clone, Debug)]
pub enum Viewer {
  Member(i64),
  Auditor(Vec<i64>),
  Admin,
}

pub struct Issue;

pub struct Comment;

const ID: usize = 0;

const TENANT: usize = 1;

const STATE: usize = 2;

const ISSUE_ID: usize = 2;

const AUTHOR: usize = 3;

fn issue_guard(by: &Viewer) -> Cond {
  match by {
    Viewer::Member(t) => Cond::Eq(TENANT, *t),
    Viewer::Auditor(ts) => Cond::Or(vec![
      Cond::In(TENANT, ts.clone()),
      Cond::Any(0, Box::new(Cond::Eq(AUTHOR, 0)), false),
    ]),
    Viewer::Admin => Cond::Always,
  }
} // an auditor's two guards name each other

fn comment_guard(by: &Viewer) -> Cond {
  match by {
    Viewer::Member(t) => Cond::Eq(TENANT, *t),
    Viewer::Auditor(ts) => Cond::Any(0, Box::new(Cond::In(TENANT, ts.clone())), false),
    Viewer::Admin => Cond::Always,
  }
}

const INT: Kind = Kind::Int;

impl Entity for Issue {
  const META: &'static Meta = &Meta {
    id: TypeId::of::<Issue>,
    name: "Issue",
    revision: 1,
    members: &[
      ("id", INT, false),
      ("tenant", INT, false),
      ("state", INT, false),
    ],
    key: &[0],
    links: &[RawLink {
      name: "comments",
      to: meta::<Comment>,
      pairs: &[(0, 2)],
    }],
    lists: &[(
      "thread",
      &[("issue_id", INT, false), ("author", INT, false)],
    )],
    guard: Some(issue_guard),
  };
}

impl Entity for Comment {
  const META: &'static Meta = &Meta {
    id: TypeId::of::<Comment>,
    name: "Comment",
    revision: 1,
    members: &[
      ("id", INT, false),
      ("tenant", INT, false),
      ("issue_id", INT, false),
      ("author", INT, false),
    ],
    key: &[0],
    links: &[RawLink {
      name: "issue",
      to: meta::<Issue>,
      pairs: &[(2, 0)],
    }],
    lists: &[],
    guard: Some(comment_guard),
  };
}

impl Issue {
  pub const STATE: Path<Issue> = Path {
    at: STATE,
    of: PhantomData,
  };
  pub const COMMENTS: Link<Issue, Comment> = Link {
    at: 0,
    of: PhantomData,
  };
  pub const THREAD: usize = 0;
}

impl Comment {
  pub const ISSUE_ID: Path<Comment> = Path {
    at: ISSUE_ID,
    of: PhantomData,
  };
  pub const AUTHOR: Path<Comment> = Path {
    at: AUTHOR,
    of: PhantomData,
  };
  pub const ISSUE: Link<Comment, Issue> = Link {
    at: 0,
    of: PhantomData,
  };
}

const ISSUES: Name<Issue> = Name::new("issue");

const OPEN: Name<Issue> = Name::new("open_issue");

const COMMENTS: Name<Comment> = Name::within("main", "comment");

const HERE: Name<Comment> = Name::new("open_comment");

fn full_set() -> Set {
  promised(false, false, false)
}

/// The same mappings, and what they promise: few comments by one author, issues too many to read whole, an index beneath the view of comments.
fn promised(author: bool, large: bool, beneath: bool) -> Set {
  let issue = |t: Table<Issue>| {
    if large { t.large() } else { t }
      .elements(Issue::THREAD, COMMENTS)
      .seen_with_parent(Issue::THREAD, "a comment has its issue's tenant")
  };
  Set::default()
    .add(issue(Table::new(ISSUES)).reads(Issue::COMMENTS, COMMENTS))
    .add(issue(Table::view(OPEN)).reads(Issue::COMMENTS, HERE))
    .add(
      if author {
        Table::new(COMMENTS).index([Comment::AUTHOR], true)
      } else {
        Table::new(COMMENTS)
      }
      .reads(Comment::ISSUE, ISSUES),
    )
    .add(
      if beneath {
        Table::view(HERE).index([Comment::ISSUE_ID], false)
      } else {
        Table::view(HERE)
      }
      .reads(Comment::ISSUE, OPEN),
    )
}

#[cfg(case_reads_another)]
fn x() {
  let _ = Table::new(ISSUES).reads(Issue::COMMENTS, OPEN);
}

fn any(l: usize, c: Cond) -> Cond {
  Cond::Any(l, Box::new(c), false)
}

fn none(l: usize, c: Cond) -> Cond {
  Cond::Any(l, Box::new(c), true)
}

struct Rng(u64);

impl Rng {
  fn below(&mut self, n: usize) -> usize {
    self.0 ^= self.0 << 13;
    self.0 ^= self.0 >> 7;
    self.0 ^= self.0 << 17;
    (self.0 % n as u64) as usize
  }
}

fn random(g: &mut Rng, m: &Meta, depth: u8) -> Cond {
  let v = |g: &mut Rng| [-5, 3, 7, 5000][g.below(4)];
  match g.below(if depth == 0 { 4 } else { 8 }) {
    0 => Cond::Always,
    1 => Cond::Eq(g.below(m.members.len()), v(g)),
    2 => Cond::Below(g.below(m.members.len()), v(g)),
    3 => Cond::In(
      g.below(m.members.len()),
      (0..g.below(5)).map(|i| i as i64).collect(),
    ),
    4 | 5 => {
      let cs = (0..g.below(3)).map(|_| random(g, m, depth - 1)).collect();
      if g.below(2) == 0 {
        Cond::And(cs)
      } else {
        Cond::Or(cs)
      }
    }
    _ => {
      let far = (m.links[0].to)();
      Cond::Any(0, Box::new(random(g, far, depth - 1)), g.below(2) == 0)
    }
  }
}

#[test]
fn laws() {
  run(None)
}

#[test]
#[ignore = "needs the sqlite3 command line, 3.41 or later"]
fn the_engine_gives_the_same_rows() {
  let mut sql = String::new();
  run(Some(&mut sql));
  let said = sqlite(&sql);
  assert!(
    said.lines().count() == 15 && said.lines().all(|l| l.ends_with(": as wanted")),
    "{said}"
  );
}

fn run(out: Option<&mut String>) {
  let t = full_set().build().unwrap();
  let me = Viewer::Member(1);
  // "issues with a comment by 7 whose issue is in state 0", asked of the table and of the view: each stays among its own mappings
  let f = any(
    0,
    Cond::And(vec![Cond::Eq(AUTHOR, 7), any(0, Cond::Eq(STATE, 0))]),
  );
  let plan = |c: &Cond, by: &Viewer| Plan::new(Issue::META, Cond::Always, c.clone()).guard(by);
  let text = |p: &Plan, from| t.text(p, from, Ask::Page).unwrap().0;
  if let Some(out) = out {
    use std::fmt::Write as _;
    macro_rules! say { ($($t:tt)*) => { writeln!(out, $($t)*).unwrap() } }
    say!("CREATE TABLE issue(id INTEGER PRIMARY KEY, tenant INTEGER, state INTEGER); CREATE TABLE comment(id INTEGER PRIMARY KEY, tenant INTEGER, issue_id INTEGER, author INTEGER);
CREATE VIEW open_issue AS SELECT * FROM issue WHERE state = 0; CREATE VIEW open_comment AS SELECT c.* FROM comment c JOIN open_issue i ON i.id = c.issue_id;
INSERT INTO issue VALUES (1,1,0),(2,1,1),(3,2,0),(4,1,0),(5,3,0); INSERT INTO comment VALUES (1,1,1,7),(2,1,2,7),(3,2,3,7),(4,2,4,7),(5,1,4,8),(6,3,5,0);");
    let hidden = |t: &Tables, p: &Plan| {
      let (s, ps) = t.text(p, ISSUES, Ask::Page).unwrap();
      ps.iter().enumerate().rev().fold(s, |s, (i, v)| {
        s.replace(&format!("?{}", i + 1), &v.to_string())
      })
    }; // for the command line alone; louver never writes a value into its text
    for (what, p, want) in [
      ("a member", plan(&f, &me), "1"),
      (
        "a member: none by 7",
        plan(&none(0, Cond::Eq(AUTHOR, 7)), &me),
        "4",
      ),
      (
        "an element, which has no guard of its own",
        plan(&Cond::Item(0, 1, 7), &me),
        "1,2,4",
      ),
      (
        "an auditor of tenant 2",
        plan(&Cond::Always, &Viewer::Auditor(vec![2])),
        "3,5",
      ),
      (
        "an administrator",
        plan(&any(0, Cond::Always), &Viewer::Admin),
        "1,2,3,4,5",
      ),
    ] {
      for (how, t) in [
        ("", promised(false, false, false)),
        (", author selective", promised(true, false, false)),
        (", issues large", promised(false, true, false)),
      ] {
        say!(
          "SELECT '  {what}{how}: ' || CASE WHEN (SELECT group_concat(id) FROM ({})) IS '{want}' THEN 'as wanted' ELSE 'WRONG' END;",
          hidden(&t.build().unwrap(), &p)
        )
      }
    }
    return;
  }
  let (a, b) = (text(&plan(&f, &me), ISSUES), text(&plan(&f, &me), OPEN));
  assert_eq!(
    a,
    r#"SELECT "lv0"."id" FROM "issue" AS "lv0" WHERE ("lv0"."tenant" = ?1) AND (EXISTS (SELECT 1 FROM "main"."comment" AS "lv1" WHERE "lv1"."issue_id" = "lv0"."id" AND (("lv1"."tenant" = ?2) AND (("lv1"."author" = ?3) AND (("lv1"."issue_id") IN (SELECT "lv2"."id" FROM "issue" AS "lv2" WHERE ("lv2"."tenant" = ?4) AND ("lv2"."state" = ?5))))) IS TRUE)) ORDER BY "lv0"."id""#
  );
  assert_eq!(
    b,
    r#"SELECT "lv0"."id" FROM "open_issue" AS "lv0" WHERE ("lv0"."tenant" = ?1) AND (("lv0"."id") IN (SELECT "lv1"."issue_id" FROM "open_comment" AS "lv1" WHERE ("lv1"."tenant" = ?2) AND (("lv1"."author" = ?3) AND (("lv1"."issue_id") IN (SELECT "lv2"."id" FROM "open_issue" AS "lv2" WHERE ("lv2"."tenant" = ?4) AND ("lv2"."state" = ?5)))))) ORDER BY "lv0"."id""#
  );
  for s in [&a, &b] {
    assert_eq!(
      (
        s.matches(" AS \"lv").count(),
        s.matches("\"tenant\" = ?").count()
      ),
      (3, 3)
    )
  } // a guard for each table
  // what a mapping promises chooses the text, and never the rows
  let by_seven = plan(&any(0, Cond::Eq(AUTHOR, 7)), &me);
  let shape = |t: &Tables, p: &Plan, from| {
    let s = t.text(p, from, Ask::Page).unwrap().0;
    let s = s.split_once(" WHERE ").unwrap().1;
    (
      if s.contains(" IN (SELECT ") {
        "a set"
      } else {
        "EXISTS"
      },
      s.contains(") IS TRUE"),
    )
  };
  let sets = [
    promised(false, false, false),
    promised(true, false, false),
    promised(false, true, false),
    promised(false, false, true),
  ]
  .map(|s| s.build().unwrap());
  let in_open = plan(&any(0, any(0, Cond::Eq(STATE, 0))), &me);
  assert_eq!(
    [
      shape(&sets[0], &by_seven, ISSUES),
      shape(&sets[1], &by_seven, ISSUES),
      shape(&sets[0], &by_seven, OPEN),
      shape(&sets[3], &by_seven, OPEN)
    ],
    [
      ("EXISTS", true),
      ("a set", true),
      ("a set", false),
      ("EXISTS", true)
    ]
  );
  assert_eq!(
    [
      shape(&sets[0], &in_open, ISSUES),
      shape(&sets[2], &in_open, ISSUES)
    ],
    [("a set", true), ("EXISTS", true)]
  );
  let mut one = plan(&any(0, any(0, Cond::Eq(STATE, 0))), &me);
  one.keys = Some(vec![3]);
  assert_eq!(shape(&sets[0], &one, ISSUES), ("EXISTS", true));
  if cfg!(not(fault_short_print)) {
    for (i, a) in sets.iter().enumerate() {
      for b in &sets[..i] {
        assert_ne!(
          a.key(&by_seven, ISSUES, Ask::Page),
          b.key(&by_seven, ISSUES, Ask::Page)
        )
      }
    }
  }
  // guards that name each other: each table of the question has its guard, and inside a guard rows are taken as they are
  let two = text(
    &plan(&any(0, Cond::Eq(AUTHOR, 7)), &Viewer::Auditor(vec![2, 3])),
    ISSUES,
  );
  assert_eq!(
    (
      two.matches("FROM \"issue\"").count(),
      two.matches("\"comment\"").count()
    ),
    (2, 2)
  );
  // a table without its entry is refused, whichever way the entry was lost; a waiver is an entry
  let mut gone = plan(&f, &me);
  gone.guards.remove(1);
  assert_eq!(
    t.text(&gone, ISSUES, Ask::Page),
    Err(Refused::NoGuard { entity: "Comment" })
  );
  let bare = Plan::new(Issue::META, Cond::Always, Cond::Always);
  assert_eq!(
    t.text(&bare, ISSUES, Ask::Count),
    Err(Refused::NoGuard { entity: "Issue" })
  );
  assert!(
    !text(
      &Plan::new(Issue::META, Cond::Always, f.clone()).without_guard("a nightly count"),
      ISSUES
    )
    .contains("tenant")
  );

  // the statement's key. Equal keys, equal text and equal parameters, over viewers, mappings, kinds of statement, orders and positions
  let mut g = Rng(0x9E37_79B9_7F4A_7C15);
  let (mut texts, mut old): (
    BTreeMap<Key, (String, usize)>,
    BTreeMap<Vec<u8>, BTreeMap<String, usize>>,
  ) = Default::default();
  let mut n = 0;
  for _ in 0..200_000 {
    let by = match g.below(5) {
      0 | 1 => Viewer::Member(g.below(9) as i64),
      2 | 3 => Viewer::Auditor((0..1 + g.below(5)).map(|i| i as i64).collect()),
      _ => Viewer::Admin,
    };
    let m = Issue::META;
    let mut p = Plan::new(
      m,
      if g.below(3) == 0 {
        random(&mut g, m, 1)
      } else {
        Cond::Always
      },
      random(&mut g, m, 2),
    );
    p = if g.below(9) == 0 {
      p.without_guard("why")
    } else {
      p.guard(&by)
    };
    p.order = match g.below(3) {
      0 => vec![(ID, false)],
      1 => vec![(STATE, true), (ID, true)],
      _ => vec![(STATE, true), (ID, false)],
    };
    if g.below(2) == 0 {
      p.seek = Some(vec![1; p.order.len()])
    }
    if g.below(2) == 0 {
      p.wanted.push(STATE)
    }
    let from = [ISSUES, OPEN][g.below(2)];
    let ask = match g.below(4) {
      0 => Ask::Count,
      1 => Ask::Filter {
        alias: ["i", "j"][g.below(2)],
        first: 1 + g.below(2),
      },
      _ => Ask::Page,
    };
    if g.below(5) == 0 {
      p.keys = Some((0..g.below(4)).map(|i| i as i64).collect())
    }
    let t = &sets[g.below(4)];
    let (s, ps) = t.text(&p, from, ask).unwrap();
    let k = t.key(&p, from, ask);
    let had = texts
      .entry(k.clone())
      .or_insert_with(|| (s.clone(), ps.len()));
    assert_eq!((&had.0, had.1), (&s, ps.len()), "one key, two texts");
    n += 1;
    // a key of the filter's tree alone
    p.guards.clear();
    p.scope = Cond::Always;
    old
      .entry(t.key(&p, from, ask).0)
      .or_default()
      .insert(s, ps.len());
  }
  let mixed = old.values().filter(|v| v.len() > 1).count();
  let silent = old
    .values()
    .filter(|v| {
      let mut c: Vec<usize> = v.values().copied().collect();
      c.sort();
      c.windows(2).any(|w| w[0] == w[1])
    })
    .count();
  println!(
    "keys: {n} statements, {} keys, one text for each; the filter's tree alone gives {} keys, {mixed} of them with several texts, {silent} with several that take equally many parameters",
    texts.len(),
    old.len()
  );
  assert!(silent > 0);
  let (one, all) = (
    plan(&Cond::Always, &me),
    plan(&Cond::Always, &Viewer::Admin),
  );
  assert_ne!(
    t.key(&one, ISSUES, Ask::Page),
    t.key(&all, ISSUES, Ask::Page)
  );
  assert_ne!(t.key(&one, ISSUES, Ask::Page), t.key(&one, OPEN, Ask::Page));

  // faults of the set, each found when it is put together
  let err = |s: Set| s.build().err().unwrap();
  let set = Set::default;
  assert_eq!(
    err(set().add(Table::new(ISSUES))),
    MapError::NoMapping {
      from: "\"issue\"".into(),
      link: "comments",
      wanted: "Comment".into()
    }
  );
  assert_eq!(
    err(
      set()
        .add(Table::new(ISSUES).reads(Issue::COMMENTS, HERE))
        .add(Table::new(COMMENTS))
    ),
    MapError::NoMapping {
      from: "\"issue\"".into(),
      link: "comments",
      wanted: "\"open_comment\"".into()
    }
  );
  assert_eq!(
    err(
      set()
        .add(Table::new(ISSUES))
        .add(Table::view(OPEN))
        .add(Table::new(COMMENTS))
    ),
    MapError::Which {
      from: "\"main\".\"comment\"".into(),
      link: "issue",
      of: vec!["\"issue\"".into(), "\"open_issue\"".into()]
    }
  );
  assert_eq!(
    err(
      set()
        .add(Table::new(ISSUES))
        .add(Table::new(COMMENTS).stored(Comment::ISSUE_ID, Storage::UnixMs))
    ),
    MapError::Stored {
      from: "\"issue\"".into(),
      link: "comments",
      member: "id"
    }
  );
  assert_eq!(
    err(
      set()
        .add(Table::new(ISSUES).elements(Issue::THREAD, COMMENTS))
        .add(Table::new(COMMENTS).stored(Comment::AUTHOR, Storage::UnixMs))
    ),
    MapError::Disagree {
      table: "\"main\".\"comment\"".into(),
      column: "author".into()
    }
  );
  assert_eq!(
    err(
      set()
        .add(Table::new(ISSUES).elements(Issue::THREAD, COMMENTS))
        .add(Table::new(COMMENTS))
    ),
    MapError::Guarded {
      from: "\"issue\"".into(),
      list: "thread",
      entity: "Comment"
    }
  );
  assert_eq!(
    err(
      set()
        .add(Table::new(ISSUES))
        .add(Table::new(ISSUES))
        .add(Table::new(COMMENTS))
    ),
    MapError::Twice {
      name: "\"issue\"".into()
    }
  );
  // a relation or a member that a mapping lacks is refused by name; a mapping by itself is enough where nothing is read beyond it
  let alone = set()
    .add(Table::new(ISSUES).lacks(Issue::COMMENTS))
    .build()
    .unwrap();
  assert_eq!(
    alone.text(&plan(&f, &me), ISSUES, Ask::Page),
    Err(Refused::Relation {
      from: "\"issue\"".into(),
      link: "comments"
    })
  );
  assert!(
    alone
      .text(&plan(&Cond::Eq(STATE, 0), &me), ISSUES, Ask::Page)
      .is_ok()
  );
  let less = set()
    .add(
      Table::new(ISSUES)
        .lacks(Issue::COMMENTS)
        .lacks(Issue::STATE),
    )
    .build()
    .unwrap();
  assert_eq!(
    less.text(&plan(&Cond::Eq(STATE, 0), &me), ISSUES, Ask::Page),
    Err(Refused::Lacks {
      from: "\"issue\"".into(),
      member: "state"
    })
  );
  assert_eq!(
    alone.text(&plan(&Cond::Always, &me), OPEN, Ask::Page),
    Err(Refused::Unmapped {
      name: "\"open_issue\"".into()
    })
  );
  println!(
    "two mappings of one entity, each with its own ends; a guard for each table; every fault of the set found when it is built"
  );
}

/// What the sqlite3 command line answers.
fn sqlite(sql: &str) -> String {
  use std::{
    io::Write as _,
    process::{Command, Stdio},
  };
  let mut engine = Command::new("sqlite3")
    .args(["-bail", ":memory:"])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .spawn()
    .unwrap();
  let (mut to, sql) = (engine.stdin.take().unwrap(), sql.to_owned());
  let writer = std::thread::spawn(move || to.write_all(sql.as_bytes()));
  let out = engine.wait_with_output().unwrap();
  writer.join().unwrap().unwrap();
  assert!(out.status.success());
  String::from_utf8(out.stdout).unwrap()
}

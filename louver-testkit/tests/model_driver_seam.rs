//! A model of the seam between SQL text and a driver that nobody names. A read is a small machine: `next` gives the statement to run, `push` takes its rows,
//! `finish` gives the answer. One loop serves a page, a page whose collections need a statement of their own, a page for each of many parents, a count.
//! Two stand-ins have the shapes of a driver that blocks (rows that are lent, one at a time) and of one that does not (a connection that a pool or a
//! transaction lends, a stream, raw values). It states that pages, hidden key columns and tokens come from the driver's rows alone; that nothing is silently
//! empty; that several statements run in one transaction; that the futures are `Send` with a wide number among the parameters; that `Debug` shows no operand.
//!
//! case_limbs_not_sync: "future cannot be sent between threads safely"
#![allow(clippy::all, unexpected_cfgs)]
#![forbid(unsafe_code)]
#![allow(dead_code)]

// =================================================================================================== louver
/// An integer of any width, read where it lies. `Sync`, since a statement that borrows one is held across an `.await`.
#[cfg(not(case_limbs_not_sync))]
pub trait Limbs: Sync {
  fn limbs(&self) -> usize;

  fn limb(&self, i: usize) -> u64;
}

#[cfg(case_limbs_not_sync)]
pub trait Limbs {
  fn limbs(&self) -> usize;

  fn limb(&self, i: usize) -> u64;
}

impl Limbs for [u64; 4] {
  fn limbs(&self) -> usize {
    4
  }

  fn limb(&self, i: usize) -> u64 {
    self[i]
  }
}

// =================================================================================================== louver-sql
pub mod louver_sql {
  use super::Limbs;

  /// What a driver binds. Neutral and borrowed; a dialect uses only its own part of it. `Debug` shows the kind and never the value.
  #[derive(Clone, Copy)]
  #[non_exhaustive]
  pub enum Param<'a> {
    Null,
    I64(i64),
    Text(&'a str),
    Bytes(&'a [u8]),
    Number(&'a dyn Limbs),
    Keys(&'a [Vec<u8>]),
  }

  impl std::fmt::Debug for Param<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
      f.write_str(match self {
        Self::Null => "Null",
        Self::I64(_) => "I64(..)",
        Self::Text(_) => "Text(..)",
        Self::Bytes(_) => "Bytes(..)",
        Self::Number(_) => "Number(..)",
        Self::Keys(_) => "Keys(..)",
      })
    }
  }

  /// What a driver hands back for one column.
  #[derive(Clone, Copy, PartialEq)]
  #[non_exhaustive]
  pub enum Raw<'a> {
    Null,
    I64(i64),
    Text(&'a str),
    Bytes(&'a [u8]),
    /** Postgres's binary form */
    Wire(&'a [u8]),
  }

  /// A driver's row, read by position. This is all that an adapter has to implement for reading.
  pub trait RowSource {
    fn raw(&self, column: usize) -> Result<Raw<'_>, SourceError>;
  }

  #[derive(Debug, PartialEq)]
  pub enum SourceError {
    Driver,
    Null { column: &'static str },
    Kind { column: &'static str },
    NoSuchParent { number: i64 },
    Unfinished,
    TooManyElements { member: &'static str, limit: usize },
  }

  /// An operand of the query, or a set of keys that the read itself gathered.
  #[derive(Clone, Debug)]
  pub enum Arg<'q> {
    Of(Param<'q>),
    Keys(Vec<Vec<u8>>),
  }

  /// One statement to run, with its parameters, lent by the read.
  pub struct Run<'r> {
    text: &'r str,
    args: &'r [Arg<'r>],
  }

  pub(crate) struct Statement<'q> {
    text: std::sync::Arc<str>,
    args: Vec<Arg<'q>>,
    of: Of,
  }

  #[derive(Clone, Copy, PartialEq)]
  pub(crate) enum Of {
    Rows { parent: Option<u32> },
    Collection(u16),
  }

  impl Run<'_> {
    pub fn text(&self) -> &str {
      self.text
    }

    pub fn params(&self) -> impl ExactSizeIterator<Item = Param<'_>> {
      self.args.iter().map(|a| match a {
        Arg::Of(p) => *p,
        Arg::Keys(k) => Param::Keys(k),
      })
    }
  }

  #[derive(PartialEq)]
  pub enum Step {
    More,
    Full,
  }

  /// Without a lifetime of its own: with `Reading<'q>` the future below is not `Send` ("implementation is not general enough").
  pub trait Reading {
    type Out;

    /// The statement to run next, or none. Whoever gets one runs it and pushes its rows, until the rows end or the read is full.
    fn next(&mut self) -> Option<Run<'_>>;

    fn push(&mut self, row: &dyn RowSource) -> Result<Step, SourceError>;

    /// An error while a statement is still owed: a collection that was not read must not look like an empty one.
    fn finish(self) -> Result<Self::Out, SourceError>;

    /// Several statements see one state of the database only inside one transaction.
    fn several(&self) -> bool;
  }

  /// Emitted by a derive of its own: an entity from its columns, and one element of a collection from a row of its child table.
  pub trait Build: Sized {
    const COLLECTIONS: &'static [(u16, &'static str)];

    fn build(row: &mut Columns<'_>) -> Result<Self, SourceError>;

    fn element(&mut self, member: u16, row: &mut Columns<'_>) -> Result<(), SourceError>;
  }

  pub trait Lift {
    type Value;

    fn lift(raw: Raw<'_>) -> Option<Self::Value>;
  }

  pub struct Columns<'r> {
    row: &'r dyn RowSource,
    names: &'static [&'static str],
    at: usize,
  }

  impl Columns<'_> {
    pub fn next<K: Lift>(&mut self) -> Result<K::Value, SourceError> {
      let column = self.names[self.at];
      self.opt::<K>()?.ok_or(SourceError::Null { column })
    }

    pub fn opt<K: Lift>(&mut self) -> Result<Option<K::Value>, SourceError> {
      let (raw, column) = (self.row.raw(self.at)?, self.names[self.at]);
      self.at += 1;
      if raw == Raw::Null {
        return Ok(None);
      }
      K::lift(raw).map(Some).ok_or(SourceError::Kind { column })
    }
  }

  /// What the printer decided once for the statement: the columns, which of them are the token's, and the page.
  #[derive(Clone, Copy)]
  pub struct Plan {
    pub columns: &'static [&'static str],
    pub element: &'static [&'static str],
    pub key: usize,
    pub token: &'static [usize],
    pub size: usize,
    pub backward: bool,
    pub most: usize,
  }

  #[derive(Debug, PartialEq, Clone, Copy)]
  pub enum More {
    No,
    Yes,
    Perhaps,
  }

  #[derive(Debug, PartialEq)]
  pub struct Page<E> {
    pub items: Vec<E>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub before: More,
    pub after: More,
  }

  struct Part<E> {
    items: Vec<E>,
    keys: Vec<Vec<u8>>,
    tokens: Vec<String>,
    more: bool,
  }

  /// A page for each parent; one page is the case of one.
  pub struct Pages<'q, E> {
    runs: std::collections::VecDeque<Statement<'q>>,
    plan: Plan,
    seeks: bool,
    parts: Vec<Part<E>>,
    now: Option<Statement<'q>>,
    owed: std::collections::VecDeque<(u16, &'static str, &'static str)>,
    seen: usize,
    several: bool,
  }

  pub struct One<'q, E>(pub Pages<'q, E>);

  impl<'q, E: Build> Pages<'q, E> {
    /// `each`: SQLite runs one text for each parent, Postgres one text for all, whose rows carry the parent's number first.
    pub fn new(
      plan: Plan,
      seeks: bool,
      parents: usize,
      each: bool,
      text: &str,
      args: impl Fn(Option<u32>) -> Vec<Arg<'q>>,
      owed: &[(u16, &'static str, &'static str)],
    ) -> Self {
      let text: std::sync::Arc<str> = text.into();
      let runs: std::collections::VecDeque<_> = if each {
        (0..parents as u32)
          .map(|p| Statement {
            text: text.clone(),
            args: args(Some(p)),
            of: Of::Rows { parent: Some(p) },
          })
          .collect()
      } else {
        [Statement {
          text,
          args: args(None),
          of: Of::Rows { parent: None },
        }]
        .into()
      };
      let several = runs.len() + owed.len() > 1;
      Pages {
        runs,
        plan,
        seeks,
        parts: (0..parents)
          .map(|_| Part {
            items: vec![],
            keys: vec![],
            tokens: vec![],
            more: false,
          })
          .collect(),
        now: None,
        owed: owed.iter().copied().collect(),
        seen: 0,
        several,
      }
    }
  }

  impl<E: Build> Reading for Pages<'_, E> {
    type Out = Vec<Page<E>>;

    fn several(&self) -> bool {
      self.several
    }

    fn next(&mut self) -> Option<Run<'_>> {
      self.now = self.runs.pop_front().or_else(|| {
        let (member, _, text) = *self.owed.front()?;
        self.owed.pop_front();
        self.seen = 0;
        let keys: Vec<Vec<u8>> = self
          .parts
          .iter()
          .flat_map(|p| p.keys.iter().cloned())
          .collect();
        Some(Statement {
          text: text.into(),
          args: vec![Arg::Keys(keys)],
          of: Of::Collection(member),
        })
      });
      self.now.as_ref().map(|s| Run {
        text: &s.text,
        args: &s.args,
      })
    }

    fn push(&mut self, row: &dyn RowSource) -> Result<Step, SourceError> {
      let number = |c| match row.raw(c)? {
        Raw::I64(n) => Ok(n),
        Raw::Wire(b) if b.len() == 8 => Ok(i64::from_be_bytes(b.try_into().unwrap())),
        _ => Err(SourceError::Kind {
          column: "the parent's number",
        }),
      };
      match self.now.as_ref().ok_or(SourceError::Unfinished)?.of {
        Of::Rows { parent } => {
          let (n, shift) = match parent {
            Some(p) => (p as i64, 0),
            None if self.parts.len() > 1 => (number(0)?, 1),
            None => (0, 0),
          };
          let part = usize::try_from(n)
            .ok()
            .and_then(|n| self.parts.get_mut(n))
            .ok_or(SourceError::NoSuchParent { number: n })?;
          if part.items.len() == self.plan.size {
            part.more = true;
            return Ok(if shift == 0 { Step::Full } else { Step::More });
          } // the row beyond the page: seen, not read
          let moved = Shifted { row, by: shift };
          let token = self
            .plan
            .token
            .iter()
            .map(|k| {
              moved.raw(*k).map(|v| match v {
                Raw::Null => "null".into(),
                Raw::I64(v) => v.to_string(),
                Raw::Text(v) => v.into(),
                Raw::Bytes(v) | Raw::Wire(v) => format!("{v:?}"),
              })
            })
            .collect::<Result<Vec<String>, _>>()?
            .join("|");
          part.keys.push(match moved.raw(self.plan.key)? {
            Raw::Bytes(b) | Raw::Wire(b) => b.to_vec(),
            _ => {
              return Err(SourceError::Kind {
                column: self.plan.columns[self.plan.key],
              });
            }
          });
          part.items.push(E::build(&mut Columns {
            row: &moved,
            names: self.plan.columns,
            at: 0,
          })?);
          part.tokens.push(token);
        }
        Of::Collection(member) => {
          let n = number(0)?;
          let mut left = usize::try_from(n).map_err(|_| SourceError::NoSuchParent { number: n })?;
          self.seen += 1;
          if self.seen > self.plan.most {
            return Err(SourceError::TooManyElements {
              member: E::COLLECTIONS.iter().find(|c| c.0 == member).unwrap().1,
              limit: self.plan.most,
            });
          } // never cut
          let item = self
            .parts
            .iter_mut()
            .find_map(|p| {
              if left < p.items.len() {
                Some(&mut p.items[left])
              } else {
                left -= p.items.len();
                None
              }
            })
            .ok_or(SourceError::NoSuchParent { number: n })?;
          item.element(
            member,
            &mut Columns {
              row: &Shifted { row, by: 1 },
              names: self.plan.element,
              at: 0,
            },
          )?;
        }
      }
      Ok(Step::More)
    }

    fn finish(self) -> Result<Vec<Page<E>>, SourceError> {
      if !self.runs.is_empty() || !self.owed.is_empty() {
        return Err(SourceError::Unfinished);
      }
      let (seeks, backward) = (self.seeks, self.plan.backward);
      Ok(
        self
          .parts
          .into_iter()
          .map(|mut p| {
            if backward {
              p.items.reverse();
              p.tokens.reverse()
            }
            let (ahead, behind) = (
              if p.more { More::Yes } else { More::No },
              if seeks { More::Perhaps } else { More::No },
            ); // exact in the direction walked
            let end = p.tokens.pop();
            let start = if p.tokens.is_empty() {
              end.clone()
            } else {
              Some(p.tokens.swap_remove(0))
            };
            Page {
              items: p.items,
              start,
              end,
              before: if backward { ahead } else { behind },
              after: if backward { behind } else { ahead },
            }
          })
          .collect(),
      )
    }
  }

  impl<E: Build> Reading for One<'_, E> {
    type Out = Page<E>;

    fn several(&self) -> bool {
      self.0.several()
    }

    fn next(&mut self) -> Option<Run<'_>> {
      self.0.next()
    }

    fn push(&mut self, r: &dyn RowSource) -> Result<Step, SourceError> {
      self.0.push(r)
    }

    fn finish(self) -> Result<Page<E>, SourceError> {
      Ok(self.0.finish()?.pop().unwrap())
    }
  }

  pub struct Count<'q>(Statement<'q>, bool, Option<i64>);

  impl Reading for Count<'_> {
    type Out = i64;

    fn several(&self) -> bool {
      false
    }

    fn next(&mut self) -> Option<Run<'_>> {
      if std::mem::replace(&mut self.1, true) {
        None
      } else {
        Some(Run {
          text: &self.0.text,
          args: &self.0.args,
        })
      }
    }

    fn push(&mut self, r: &dyn RowSource) -> Result<Step, SourceError> {
      if let Raw::I64(n) = r.raw(0)? {
        self.2 = Some(n)
      }
      Ok(Step::Full)
    }

    fn finish(self) -> Result<i64, SourceError> {
      self.2.ok_or(SourceError::Unfinished)
    }
  }

  pub fn count<'q>(text: &str, args: Vec<Arg<'q>>) -> Count<'q> {
    Count(
      Statement {
        text: text.into(),
        args,
        of: Of::Rows { parent: None },
      },
      false,
      None,
    )
  }

  struct Shifted<'a> {
    row: &'a dyn RowSource,
    by: usize,
  }

  impl RowSource for Shifted<'_> {
    fn raw(&self, c: usize) -> Result<Raw<'_>, SourceError> {
      self.row.raw(c + self.by)
    }
  }
}

use louver_sql::*;

// =================================================================================================== the user's entity
#[derive(Debug, PartialEq, Clone)]
pub struct Issue {
  id: Vec<u8>,
  title: Option<String>,
  tags: Vec<String>,
}

pub struct Blob;

impl Lift for Blob {
  type Value = Vec<u8>;

  fn lift(r: Raw<'_>) -> Option<Vec<u8>> {
    if let Raw::Bytes(b) | Raw::Wire(b) = r {
      Some(b.to_vec())
    } else {
      None
    }
  }
}

pub struct Text;

impl Lift for Text {
  type Value = String;

  fn lift(r: Raw<'_>) -> Option<String> {
    match r {
      Raw::Text(t) => Some(t.into()),
      Raw::Wire(b) => std::str::from_utf8(b).ok().map(Into::into),
      _ => None,
    }
  }
}

impl Build for Issue {
  const COLLECTIONS: &'static [(u16, &'static str)] = &[(2, "tags")];

  fn build(c: &mut Columns<'_>) -> Result<Self, SourceError> {
    Ok(Issue {
      id: c.next::<Blob>()?,
      title: c.opt::<Text>()?,
      tags: Default::default(),
    })
  }

  fn element(&mut self, member: u16, c: &mut Columns<'_>) -> Result<(), SourceError> {
    match member {
      2 => Extend::extend(&mut self.tags, [c.next::<Text>()?]),
      _ => unreachable!(),
    }
    Ok(())
  }
}

/// `opened` is not a member the caller wanted: the order and the token need it, so it is selected as a hidden column.
const PLAN: Plan = Plan {
  columns: &["id", "title", "opened"],
  element: &["value"],
  key: 0,
  token: &[2, 0],
  size: 2,
  backward: false,
  most: 100,
};

// =================================================================================================== a driver that blocks: rows by the text's first word
pub mod blocking {
  #[derive(Debug)]
  pub struct Error;

  #[derive(Clone, Copy)]
  pub enum ValueRef<'a> {
    Null,
    Integer(i64),
    Text(&'a [u8]),
    Blob(&'a [u8]),
  }

  #[derive(Clone, Debug, PartialEq)]
  pub enum Value {
    Null,
    Integer(i64),
    Text(String),
    Blob(Vec<u8>),
  }

  pub trait ToSql {
    fn to_sql(&self) -> Result<Value, Error>;
  }

  pub type Answer = Box<dyn Fn(&str, &[Value]) -> Vec<Vec<Value>>>;

  pub struct Connection {
    pub answer: Answer,
    pub inside: std::cell::Cell<bool>,
    pub log: std::cell::RefCell<Vec<String>>,
  }

  pub struct Transaction<'c>(&'c Connection);

  impl std::ops::Deref for Transaction<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
      self.0
    }
  }

  impl Drop for Transaction<'_> {
    fn drop(&mut self) {
      self.0.inside.set(false);
      self.0.log.borrow_mut().push("END".into())
    }
  }

  pub struct CachedStatement<'c> {
    conn: &'c Connection,
    text: String,
    bound: Vec<Value>,
  }

  pub struct Row {
    cells: Vec<Value>,
  }

  pub struct Rows {
    rows: std::vec::IntoIter<Vec<Value>>,
    row: Option<Row>,
  }

  impl Connection {
    pub fn is_autocommit(&self) -> bool {
      !self.inside.get()
    }

    pub fn unchecked_transaction(&self) -> Result<Transaction<'_>, Error> {
      if self.inside.replace(true) {
        return Err(Error);
      }
      self.log.borrow_mut().push("BEGIN".into());
      Ok(Transaction(self))
    }

    pub fn prepare_cached(&self, text: &str) -> Result<CachedStatement<'_>, Error> {
      Ok(CachedStatement {
        conn: self,
        text: text.into(),
        bound: vec![],
      })
    }
  }

  impl CachedStatement<'_> {
    pub fn raw_bind_parameter<T: ToSql>(&mut self, one_based: usize, v: T) -> Result<(), Error> {
      assert_eq!(one_based, self.bound.len() + 1);
      self.bound.push(v.to_sql()?);
      Ok(())
    }

    pub fn raw_query(&mut self) -> Rows {
      self.conn.log.borrow_mut().push(self.text.clone());
      Rows {
        rows: (self.conn.answer)(&self.text, &self.bound).into_iter(),
        row: None,
      }
    }
  }

  impl Rows {
    pub fn next(&mut self) -> Result<Option<&Row>, Error> {
      self.row = self.rows.next().map(|cells| Row { cells });
      Ok(self.row.as_ref())
    }
  }

  impl Row {
    pub fn get_ref(&self, i: usize) -> Result<ValueRef<'_>, Error> {
      Ok(match self.cells.get(i).ok_or(Error)? {
        Value::Null => ValueRef::Null,
        Value::Integer(v) => ValueRef::Integer(*v),
        Value::Text(v) => ValueRef::Text(v.as_bytes()),
        Value::Blob(v) => ValueRef::Blob(v),
      })
    }
  }
}

// =================================================================================================== the adapter for it, whole
pub mod over_blocking {
  use super::{
    blocking::{self, Connection, ToSql, Value, ValueRef},
    louver_sql::*,
  };

  #[derive(Debug)]
  pub enum Error {
    Driver(blocking::Error),
    Row(SourceError),
  }

  impl From<blocking::Error> for Error {
    fn from(e: blocking::Error) -> Self {
      Error::Driver(e)
    }
  }

  impl From<SourceError> for Error {
    fn from(e: SourceError) -> Self {
      Error::Row(e)
    }
  }

  pub struct Bind<'a>(pub Param<'a>);

  impl ToSql for Bind<'_> {
    fn to_sql(&self) -> Result<Value, blocking::Error> {
      Ok(match self.0 {
        Param::Null => Value::Null,
        Param::I64(v) => Value::Integer(v),
        Param::Text(v) => Value::Text(v.to_owned()),
        Param::Bytes(v) => Value::Blob(v.to_vec()),
        Param::Keys(k) => Value::Text(format!(
          "[{}]",
          k.iter()
            .map(|k| format!(
              "\"{}\"",
              k.iter().map(|b| format!("{b:02x}")).collect::<String>()
            ))
            .collect::<Vec<_>>()
            .join(",")
        )), // one JSON text
        _ => return Err(blocking::Error),
      })
    }
  } // a parameter this adapter does not know is refused

  pub struct Source<'a>(pub &'a blocking::Row);

  impl RowSource for Source<'_> {
    fn raw(&self, i: usize) -> Result<Raw<'_>, SourceError> {
      Ok(match self.0.get_ref(i).map_err(|_| SourceError::Driver)? {
        ValueRef::Null => Raw::Null,
        ValueRef::Integer(v) => Raw::I64(v),
        ValueRef::Blob(v) => Raw::Bytes(v),
        ValueRef::Text(v) => Raw::Text(std::str::from_utf8(v).map_err(|_| SourceError::Driver)?),
      })
    }
  }

  /// Every read, through one loop. The transaction is the caller's if one is open, or else this function's own, where the read needs one.
  pub fn read<R: Reading>(conn: &Connection, mut read: R) -> Result<R::Out, Error> {
    let _own = if read.several() && conn.is_autocommit() {
      Some(conn.unchecked_transaction()?)
    } else {
      None
    };
    while let Some(run) = read.next() {
      let mut prepared = conn.prepare_cached(run.text())?; // the driver's own cache, by text
      for (i, p) in run.params().enumerate() {
        prepared.raw_bind_parameter(i + 1, Bind(p))?;
      }
      let mut rows = prepared.raw_query();
      while let Some(row) = rows.next()? {
        if read.push(&Source(row))? == Step::Full {
          break;
        }
      }
    }
    Ok(read.finish()?)
  }
}

// =================================================================================================== a driver that does not block
pub mod waiting {
  #[derive(Debug)]
  pub struct Error;

  #[derive(Default)]
  pub struct PgArguments(pub Vec<Vec<u8>>);

  pub trait Encode {
    fn encode(&self, buf: &mut Vec<u8>);
  }

  impl PgArguments {
    pub fn add<T: Encode>(&mut self, v: T) -> Result<(), Error> {
      let mut b = vec![];
      v.encode(&mut b);
      self.0.push(b);
      Ok(())
    }
  }

  #[derive(Clone)]
  pub struct PgRow(pub Vec<Option<Vec<u8>>>);

  impl PgRow {
    pub fn try_get_raw(&self, i: usize) -> Result<Option<&[u8]>, Error> {
      Ok(self.0.get(i).ok_or(Error)?.as_deref())
    }
  }

  pub struct PgConnection(pub fn(&str) -> Vec<PgRow>);

  pub struct PgPool(pub fn(&str) -> Vec<PgRow>);

  pub struct PoolConnection(PgConnection);

  pub struct Transaction(pub PgConnection);

  impl PgPool {
    pub async fn acquire(&self) -> Result<PoolConnection, Error> {
      Ok(PoolConnection(PgConnection(self.0)))
    }
  }

  macro_rules! lends { ($($t:ty)*) => { $(impl std::ops::Deref for $t { type Target = PgConnection; fn deref(&self) -> &PgConnection { &self.0 } } impl std::ops::DerefMut for $t { fn deref_mut(&mut self) -> &mut PgConnection { &mut self.0 } })* } }

  lends!(Transaction PoolConnection);

  pub struct RowStream<'c>(
    std::vec::IntoIter<PgRow>,
    std::marker::PhantomData<&'c mut PgConnection>,
  );

  impl RowStream<'_> {
    pub async fn try_next(&mut self) -> Result<Option<PgRow>, Error> {
      std::future::ready(()).await;
      Ok(self.0.next())
    }
  }

  pub struct AssertSqlSafe<T>(pub T);

  pub struct Query {
    sql: String,
    _args: PgArguments,
  }

  pub fn query_with(sql: AssertSqlSafe<String>, args: PgArguments) -> Query {
    Query {
      sql: sql.0,
      _args: args,
    }
  }

  impl Query {
    pub fn fetch(self, e: &mut PgConnection) -> RowStream<'_> {
      RowStream((e.0)(&self.sql).into_iter(), std::marker::PhantomData)
    }
  }
}

// =================================================================================================== the adapter for it, whole
pub mod over_waiting {
  use super::{
    louver_sql::*,
    waiting::{self, AssertSqlSafe, Encode, PgArguments, PgConnection, PgRow},
  };

  #[derive(Debug)]
  pub enum Error {
    Driver(waiting::Error),
    Row(SourceError),
  }

  impl From<waiting::Error> for Error {
    fn from(e: waiting::Error) -> Self {
      Error::Driver(e)
    }
  }

  impl From<SourceError> for Error {
    fn from(e: SourceError) -> Self {
      Error::Row(e)
    }
  }

  pub struct Bind<'a>(pub Param<'a>);

  impl Encode for Bind<'_> {
    fn encode(&self, buf: &mut Vec<u8>) {
      match self.0 {
        // Postgres's binary form
        Param::I64(v) => buf.extend(v.to_be_bytes()),
        Param::Text(v) => buf.extend(v.as_bytes()),
        Param::Bytes(v) => buf.extend(v),
        Param::Number(v) => (0..v.limbs())
          .rev()
          .for_each(|i| buf.extend(v.limb(i).to_be_bytes())),
        Param::Keys(k) => k.iter().for_each(|k| buf.extend(k)),
        _ => {}
      }
    }
  }

  pub struct Source<'a>(pub &'a PgRow);

  impl RowSource for Source<'_> {
    fn raw(&self, i: usize) -> Result<Raw<'_>, SourceError> {
      Ok(
        self
          .0
          .try_get_raw(i)
          .map_err(|_| SourceError::Driver)?
          .map_or(Raw::Null, Raw::Wire),
      )
    }
  }

  /// `&mut *tx`, or a connection that a pool lends. Several statements agree only in a transaction of `REPEATABLE READ`: the caller opens it.
  pub async fn read<R: Reading>(conn: &mut PgConnection, mut read: R) -> Result<R::Out, Error> {
    while let Some(run) = read.next() {
      let mut args = PgArguments::default();
      for p in run.params() {
        args.add(Bind(p))?;
      }
      let mut rows = waiting::query_with(AssertSqlSafe(run.text().to_owned()), args).fetch(conn);
      while let Some(row) = rows.try_next().await? {
        if read.push(&Source(&row))? == Step::Full {
          break;
        }
      }
    }
    Ok(read.finish()?)
  }
}

fn block_on<F: Future>(f: F) -> F::Output {
  let (mut f, mut cx) = (
    Box::pin(f),
    std::task::Context::from_waker(std::task::Waker::noop()),
  );
  loop {
    if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
      return v;
    }
  }
}

fn is_send<T: Send>(t: T) -> T {
  t
}

#[test]
fn laws() {
  use blocking::Value::*;
  let row = |id: u8, title: Option<&str>, opened: i64| {
    vec![
      Blob(vec![id]),
      title.map_or(Null, |k| Text(k.into())),
      Integer(opened),
    ]
  };
  let tag = |parent: i64, t: &str| vec![Integer(parent), Text(t.into())];
  let answer = move |text: &str, bound: &[blocking::Value]| match text {
    "PAGE" => vec![
      row(9, Some("c"), 30),
      row(8, None, 20),
      row(7, Some("a"), 20),
    ],
    "TAGS" => {
      assert_eq!(bound, [Text("[\"09\",\"08\"]".into())]);
      vec![tag(0, "x"), tag(0, "y"), tag(1, "z")]
    } // for two parents, by their numbers
    "UNDER" => match bound[0] {
      Integer(1) => vec![row(1, None, 5), row(2, None, 4), row(3, None, 3)],
      Integer(2) => vec![],
      _ => vec![row(4, None, 1)],
    },
    "NONE" => vec![],
    "COUNT" => vec![vec![Integer(7)]],
    "BAD" => vec![vec![Null, Null, Integer(1)]],
    "LOST" => vec![tag(5, "x")],
    _ => unreachable!("{text}"),
  };
  let conn = blocking::Connection {
    answer: Box::new(answer),
    inside: false.into(),
    log: Default::default(),
  };
  let args = |_| vec![Arg::Of(Param::Bytes(b"lib")), Arg::Of(Param::I64(3))];
  let owed: &[(u16, &str, &str)] = &[(2, "tags", "TAGS")];
  let page = |text: &str, plan: Plan, seeks, owed: &[(u16, &'static str, &'static str)]| {
    One(Pages::<Issue>::new(plan, seeks, 1, false, text, args, owed))
  };

  // one page, with a collection that has a statement of its own; both inside one transaction, which this read opened
  let p = over_blocking::read(&conn, page("PAGE", PLAN, false, owed)).unwrap();
  assert_eq!(
    p.items,
    [
      Issue {
        id: vec![9],
        title: Some("c".into()),
        tags: vec!["x".into(), "y".into()]
      },
      Issue {
        id: vec![8],
        title: None,
        tags: vec!["z".into()]
      }
    ]
  );
  assert_eq!(
    (p.end.as_deref(), p.before, p.after),
    (Some("20|[8]"), More::No, More::Yes)
  ); // the hidden `opened`, and the key
  assert_eq!(conn.log.take(), ["BEGIN", "PAGE", "TAGS", "END"]);
  // the caller's transaction, if there is one; and none for one statement
  {
    let tx = conn.unchecked_transaction().unwrap();
    over_blocking::read(&tx, page("PAGE", PLAN, false, owed)).unwrap();
  }
  assert_eq!(conn.log.take(), ["BEGIN", "PAGE", "TAGS", "END"]);
  let back = over_blocking::read(
    &conn,
    page(
      "PAGE",
      Plan {
        backward: true,
        ..PLAN
      },
      true,
      &[],
    ),
  )
  .unwrap();
  assert_eq!(conn.log.take(), ["PAGE"]);
  assert_eq!(
    (
      back.items[0].id[0],
      back.start.as_deref(),
      back.end.as_deref(),
      back.before,
      back.after
    ),
    (8, Some("20|[8]"), Some("30|[9]"), More::Yes, More::Perhaps)
  ); // turned round, tokens too
  // a page for each of three parents: one text, run three times; each has its own tokens and its own "more"
  let each = Pages::<Issue>::new(
    PLAN,
    false,
    3,
    true,
    "UNDER",
    |p| vec![Arg::Of(Param::I64(p.unwrap() as i64 + 1))],
    &[],
  );
  let pages = over_blocking::read(&conn, each).unwrap();
  assert_eq!(conn.log.take(), ["BEGIN", "UNDER", "UNDER", "UNDER", "END"]);
  assert_eq!(
    pages
      .iter()
      .map(|p| (p.items.len(), p.after, p.end.as_deref()))
      .collect::<Vec<_>>(),
    [
      (2, More::Yes, Some("4|[2]")),
      (0, More::No, None),
      (1, More::No, Some("1|[4]"))
    ]
  );
  assert_eq!(
    over_blocking::read(&conn, count("COUNT", vec![])).unwrap(),
    7
  );

  // asynchronous: a pool's connection, a transaction, and a future that can move between threads, with a wide number among the operands
  let wire =
    |id: u8, n: i64| waiting::PgRow(vec![Some(vec![id]), None, Some(n.to_be_bytes().to_vec())]);
  let _ = wire;
  fn pg(text: &str) -> Vec<waiting::PgRow> {
    let n = |n: i64| Some(n.to_be_bytes().to_vec());
    match text {
      "PAGE" => vec![waiting::PgRow(vec![
        Some(vec![9]),
        Some(b"c".to_vec()),
        n(30),
      ])],
      "TAGS" => vec![waiting::PgRow(vec![n(0), Some(b"x".to_vec())])],
      // all parents in one statement, the parent's number first; one row more than the page for the first parent
      _ => vec![
        waiting::PgRow(vec![n(0), Some(vec![1]), None, n(5)]),
        waiting::PgRow(vec![n(0), Some(vec![2]), None, n(4)]),
        waiting::PgRow(vec![n(0), Some(vec![3]), None, n(3)]),
        waiting::PgRow(vec![n(2), Some(vec![4]), None, n(1)]),
      ],
    }
  }
  let wide = [1u64, 2, 3, 4];
  let number = || {
    One(Pages::<Issue>::new(
      PLAN,
      false,
      1,
      false,
      "PAGE",
      |_| vec![Arg::Of(Param::Number(&wide))],
      owed,
    ))
  };
  let (pool, mut tx) = (
    waiting::PgPool(pg),
    waiting::Transaction(waiting::PgConnection(pg)),
  );
  let a = block_on(is_send(async {
    let mut c = pool.acquire().await.unwrap();
    over_waiting::read(&mut c, number()).await
  }))
  .unwrap();
  let b = block_on(is_send(over_waiting::read(&mut tx, number()))).unwrap();
  assert_eq!((&a, &a.items[0].tags[..]), (&b, &["x".to_string()][..]));
  let all = block_on(over_waiting::read(
    &mut tx,
    Pages::<Issue>::new(PLAN, false, 3, false, "UNDER", |_| vec![], &[]),
  ))
  .unwrap();
  assert_eq!(
    all
      .iter()
      .map(|p| (p.items.len(), p.after))
      .collect::<Vec<_>>(),
    [(2, More::Yes), (0, More::No), (1, More::No)]
  );

  // errors, each by name: a null where the entity has no place for it, a row of no parent, a collection that nobody read, one that is too long
  let err = |r: Result<Page<Issue>, over_blocking::Error>| match r {
    Err(over_blocking::Error::Row(e)) => e,
    _ => panic!(),
  };
  assert_eq!(
    err(over_blocking::read(&conn, page("BAD", PLAN, false, &[]))),
    SourceError::Kind { column: "id" }
  );
  assert_eq!(
    err(over_blocking::read(
      &conn,
      page("PAGE", PLAN, false, &[(2, "tags", "LOST")])
    )),
    SourceError::NoSuchParent { number: 5 }
  );
  assert_eq!(
    err(over_blocking::read(
      &conn,
      page("PAGE", Plan { most: 2, ..PLAN }, false, owed)
    )),
    SourceError::TooManyElements {
      member: "tags",
      limit: 2
    }
  );
  let mut half = page("NONE", PLAN, false, owed);
  half.next();
  assert_eq!(half.finish().unwrap_err(), SourceError::Unfinished);
  // and no operand in anything that is printed
  assert_eq!(
    format!(
      "{:?}",
      [
        Param::Text("canary"),
        Param::Bytes(b"canary"),
        Param::I64(1234567),
        Param::Number(&wide)
      ]
    ),
    "[Text(..), Bytes(..), I64(..), Number(..)]"
  );
  println!(
    "one loop for a page, its collections, a page for each parent and a count; sync and async, in one transaction"
  );
}

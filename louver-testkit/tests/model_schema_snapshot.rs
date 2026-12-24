//! A model of the wanted schema as plain data, of the grammar of its snapshot, and of the steps between two of them. It states that a snapshot reads back to
//! the same value, names that hold blanks, quotes or the grammar's own words included; that a line which is unknown or malformed is an error with its number;
//! that no text makes the reader panic, and that it writes what it accepts; that each storage form has one word and one spelling; and that a column whose SQL
//! type does not say its form has a check that is named by its words, so that `i128` and `u128`, or two units of one INTEGER, are told apart in a database
//! that exists: `the_engine_tells_the_forms_apart` asks one.
#![allow(clippy::all, unexpected_cfgs)]
use std::{collections::BTreeMap, fmt::Write};

// ------------------------------------------------------------------ the wanted schema and its snapshot
type S = String;

/// How a column holds a value: every form that SQLite's mappings have, with what a database cannot tell later: unit, scale, width.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Storage {
  Bool,
  I64,
  Wide {
    signed: bool,
    bits: u32,
  },
  Decimal {
    digits: Option<u32>,
    scale: u16,
  },
  Coefficient {
    scale: u16,
  },
  F64,
  #[default]
  Text,
  TextNumber,
  Blob {
    len: Option<u32>,
  },
  UnixS,
  UnixMs,
  UnixUs,
  UnixNs,
}

impl Storage {
  pub fn word(&self) -> S {
    match self {
      Self::Bool => "bool".into(),
      Self::I64 => "i64".into(),
      Self::Wide { signed, bits } => format!("{}{bits}", if *signed { 'i' } else { 'u' }),
      Self::Decimal {
        digits: Some(p),
        scale,
      } => format!("decimal({p},{scale})"),
      Self::Decimal {
        digits: None,
        scale,
      } => format!("decimal(*,{scale})"),
      Self::Coefficient { scale } => format!("coefficient({scale})"),
      Self::F64 => "f64".into(),
      Self::Text => "text".into(),
      Self::TextNumber => "text-number".into(),
      Self::Blob { len: None } => "blob".into(),
      Self::Blob { len: Some(n) } => format!("blob({n})"),
      Self::UnixS => "unix-s".into(),
      Self::UnixMs => "unix-ms".into(),
      Self::UnixUs => "unix-us".into(),
      Self::UnixNs => "unix-ns".into(),
    }
  }

  /// A word it does not know is refused, and so is a second spelling: `u064`, `decimal(018,8)`, or `u63`, which is an `i64`.
  pub fn parse(w: &str) -> Option<Self> {
    let inside = |head: &str| w.strip_prefix(head)?.strip_prefix('(')?.strip_suffix(')');
    let n = |s: &str| s.parse::<u32>().ok();
    let it = match w {
      "bool" => Self::Bool,
      "i64" => Self::I64,
      "f64" => Self::F64,
      "text" => Self::Text,
      "text-number" => Self::TextNumber,
      "blob" => Self::Blob { len: None },
      "unix-s" => Self::UnixS,
      "unix-ms" => Self::UnixMs,
      "unix-us" => Self::UnixUs,
      "unix-ns" => Self::UnixNs,
      _ => {
        if let Some(x) = inside("decimal") {
          let (p, s) = x.split_once(',')?;
          Self::Decimal {
            digits: if p == "*" { None } else { Some(n(p)?) },
            scale: s.parse().ok()?,
          }
        } else if let Some(x) = inside("coefficient") {
          Self::Coefficient {
            scale: x.parse().ok()?,
          }
        } else if let Some(x) = inside("blob") {
          Self::Blob { len: Some(n(x)?) }
        } else {
          let (signed, bits) = if let Some(b) = w.strip_prefix('u') {
            (false, n(b)?)
          } else {
            (true, n(w.strip_prefix('i')?)?)
          };
          if bits < 64 + signed as u32 {
            return None;
          }
          Self::Wide { signed, bits }
        }
      }
    };
    (it.word() == w).then_some(it)
  }

  /// What SQLite's column is. Postgres's differ for the same word: `numeric`, `timestamptz`, `uuid`.
  pub fn sqlite(&self) -> &'static str {
    match self {
      Self::F64 => "REAL",
      Self::Text | Self::TextNumber => "TEXT",
      Self::Wide { .. } | Self::Decimal { .. } | Self::Blob { .. } => "BLOB",
      _ => "INTEGER",
    }
  }
}

/// ±(10^p - 1) and the like, as big-endian bytes: `2^bits - 1` and `10^digits - 1` in the fewest bytes, then as ordered bytes of a given length.
fn ones(bits: u32) -> Vec<u8> {
  let mut v = vec![255u8; bits.div_ceil(8) as usize];
  if bits % 8 != 0 {
    v[0] = (1 << (bits % 8)) - 1
  }
  v
}

fn nines(digits: u32) -> Vec<u8> {
  let mut v = vec![0u8];
  for _ in 0..digits {
    let mut carry = 9u32;
    for b in v.iter_mut().rev() {
      let n = *b as u32 * 10 + carry;
      *b = n as u8;
      carry = n >> 8
    }
    if carry > 0 {
      v.insert(0, carry as u8)
    }
  }
  v
}

/// `top` and its counterpart below zero, in `len` ordered bytes: two's complement with the first bit flipped. `whole`: the lower end is -top - 1.
fn ordered(top: &[u8], len: usize, whole: bool) -> (Vec<u8>, Vec<u8>) {
  let mut hi = vec![0; len - top.len()];
  hi.extend(top);
  let mut lo: Vec<u8> = hi.iter().map(|b| !b).collect();
  if !whole {
    for b in lo.iter_mut().rev() {
      *b = b.wrapping_add(1);
      if *b != 0 {
        break;
      }
    }
  }
  hi[0] ^= 128;
  lo[0] ^= 128;
  (lo, hi)
}

fn hex(b: &[u8]) -> S {
  b.iter().map(|b| format!("{b:02X}")).collect()
}

fn text(s: &str) -> S {
  format!("'{}'", s.replace('\'', "''"))
}

fn id(s: &str) -> S {
  format!("\"{}\"", s.replace('"', "\"\""))
}

impl Column {
  fn words(&self) -> S {
    self.storage.word() + &self.max.map_or(S::new(), |n| format!(" max {n}"))
  }

  /// What SQLite is to hold beside the column's type: the constraint's name, made of the column and the words of its line that it stands for, and its
  /// condition. None where the type says all there is. A null passes, since NOT NULL is a word of its own.
  pub fn check(&self, column: &str) -> Option<(S, S)> {
    let c = id(column);
    let kind = |k: &str, more: S| format!("typeof({c}) IN ('{k}', 'null'){more}");
    let between = |(lo, hi): (Vec<u8>, Vec<u8>)| {
      format!(
        " AND length({c}) = {} AND {c} BETWEEN x'{}' AND x'{}'",
        lo.len(),
        hex(&lo),
        hex(&hi)
      )
    };
    let plain = matches!(
      self.storage,
      Storage::I64 | Storage::F64 | Storage::Text | Storage::Blob { len: None }
    );
    if plain && self.max.is_none() {
      return None;
    }
    let mut it = match self.storage {
      Storage::Bool => format!("{c} IN (0, 1)"),
      Storage::I64
      | Storage::Coefficient { .. }
      | Storage::UnixS
      | Storage::UnixMs
      | Storage::UnixUs
      | Storage::UnixNs => kind("integer", S::new()),
      Storage::F64 => kind("real", S::new()),
      Storage::Text | Storage::TextNumber => kind("text", S::new()),
      Storage::Blob { len } => kind(
        "blob",
        len.map_or(S::new(), |n| format!(" AND length({c}) = {n}")),
      ),
      // a width of whole bytes needs its length alone: every such text of bytes is a number of the type
      Storage::Wide { bits, .. } if bits % 8 == 0 => {
        kind("blob", format!(" AND length({c}) = {}", bits / 8))
      }
      Storage::Wide {
        signed: false,
        bits,
      } => {
        let hi = ones(bits);
        kind("blob", between((vec![0; hi.len()], hi)))
      }
      Storage::Wide { signed: true, bits } => kind(
        "blob",
        between(ordered(&ones(bits - 1), bits.div_ceil(8) as usize, true)),
      ),
      Storage::Decimal {
        digits: None,
        scale,
      } => kind(
        "blob",
        format!(" AND length({c}) = 18 AND substr({c}, 1, 2) = x'{scale:04X}'"),
      ),
      Storage::Decimal {
        digits: Some(p),
        scale,
      } => {
        let top = nines(p);
        let len = top.len() + (top[0] > 127) as usize;
        let (lo, hi) = ordered(&top, len, false);
        let cell = |v: Vec<u8>| [scale.to_be_bytes().to_vec(), v].concat();
        kind("blob", between((cell(lo), cell(hi))))
      }
    };
    if let Some(n) = self.max {
      it += &format!(
        " AND length({}) <= {n}",
        if self.storage.sqlite() == "BLOB" {
          c
        } else {
          format!("CAST({c} AS BLOB)")
        }
      )
    }
    let words = self.words();
    Some((format!("louver {} {words}", head(column, words.len())), it))
  }
}

/// `louver`, the column, the words: no blank in the column's part, so one column's name never begins another's. A column that is no plain identifier, or
/// that would make the whole longer than the 63 bytes which Postgres keeps, is its start with `_` for every other letter, and a hash of its whole name.
fn head(column: &str, words: usize) -> S {
  let room = 63usize.saturating_sub("louver  ".len() + words);
  let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
  if column.len() <= room && !column.is_empty() && column.bytes().all(|b| word(&b)) {
    return column.into();
  }
  let hash = column.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
    (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
  });
  column
    .chars()
    .map(|c| {
      if c.is_ascii() && word(&(c as u8)) {
        c
      } else {
        '_'
      }
    })
    .take(room.saturating_sub(9))
    .collect::<S>()
    + &format!("~{:08x}", hash as u32)
}

impl Schema {
  /// The columns' half of `check_text`, for SQLite: one statement for a table, one row for a difference: table, column, wanted, found. SQLite keeps no
  /// list of its checks, so the constraint is looked for in the text that made the table, letter by letter as `check` gives it.
  pub fn check_columns(&self) -> Vec<S> {
    self.tables.iter().filter(|t| !t.1.view).map(|(t, it)| {
            let rows = it.columns.iter().map(|(c, d)| { let k = d.check(c); let or = |x: Option<S>| x.map_or("NULL".into(), |x| text(&x));
                format!("({}, '{}', {}, {}, {}, {})", text(c), d.storage.sqlite(), !d.nullable as u8, text(&format!("CONSTRAINT \"louver {} ", head(c, d.words().len()))), or(k.as_ref().map(|k| format!("CONSTRAINT {}", id(&k.0)))), or(k.as_ref().map(|k| format!("CONSTRAINT {} CHECK ({})", id(&k.0), k.1)))) }).collect::<Vec<_>>().join(",\n  ");
            format!("WITH \"w\"(\"c\", \"form\", \"nn\", \"head\", \"label\", \"whole\") AS (VALUES\n  {rows}),\n\"m\"(\"sql\") AS (SELECT \"sql\" FROM \"sqlite_schema\" WHERE \"type\" = 'table' AND \"name\" = {0}),
\"i\"(\"at\", \"is\", \"never\") AS (SELECT \"name\", upper(\"type\"), \"notnull\" FROM pragma_table_xinfo({0}))
SELECT {0}, \"c\", \"form\" || iif(\"nn\", ' NOT NULL', ''), iif(\"at\" IS NULL, 'no such column', \"is\" || iif(\"never\", ' NOT NULL', ''))
  FROM \"w\" LEFT JOIN \"i\" ON \"at\" = \"c\" WHERE \"at\" IS NULL OR \"is\" <> \"form\" OR \"never\" <> \"nn\"
UNION ALL SELECT {0}, \"c\", coalesce(\"whole\", 'no CHECK of louver''s'), CASE WHEN instr(\"sql\", \"label\") THEN 'the name, over another condition' WHEN instr(\"sql\", \"head\")
    THEN 'CONSTRAINT \"' || substr(substr(\"sql\", instr(\"sql\", \"head\") + 12), 1, instr(substr(\"sql\", instr(\"sql\", \"head\") + 12), '\"')) ELSE 'none' END
  FROM \"w\", \"m\" WHERE \"c\" IN (SELECT \"at\" FROM \"i\") AND iif(\"whole\" IS NULL, instr(\"sql\", \"head\") > 0, instr(\"sql\", \"whole\") = 0);", text(t)) }).collect()
  }
}

/// Neutral names out of Rust's, for members, for an enum's variants and for tables: an underscore before an upper-case letter that follows a
/// lower-case one or a digit, or that begins a word after a run of upper-case ones.
pub fn snake(s: &str) -> S {
  let c: Vec<char> = s.chars().collect();
  let mut out = S::new();
  for (i, x) in c.iter().enumerate() {
    if x.is_ascii_uppercase()
      && i > 0
      && c[i - 1] != '_'
      && (!c[i - 1].is_ascii_uppercase() || c.get(i + 1).is_some_and(|n| n.is_ascii_lowercase()))
    {
      out.push('_')
    }
    out.push(x.to_ascii_lowercase())
  }
  out
}

/// Where a collection lies if its mapping says nothing. By the entity and not by the mapping's table, so a view of issues finds the same rows.
/// `path` leads to the collection, through composites; `inside`: the columns of an element, `value` for a scalar.
/// `nulls`: whether an element may be null. A list keeps it, since its key is the parent's with the position. A set's table has the element in its key.
pub fn child(
  entity: &str,
  key: &[&str],
  path: &[&str],
  list: bool,
  nulls: bool,
  inside: &[&str],
) -> Result<(S, Vec<S>, Option<S>, Vec<S>), S> {
  if !list && nulls {
    return Err(format!(
      "the set `{}` may hold a null, and its table is keyed by the element: make it a list, or its element never null",
      path.join(".")
    ));
  }
  let e = snake(entity);
  let parent: Vec<S> = key.iter().map(|k| format!("{e}_{k}")).collect();
  let position = list.then(|| S::from("position"));
  if let Some(c) = inside
    .iter()
    .find(|c| parent.iter().any(|p| p == *c) || position.as_deref() == Some(*c))
  {
    return Err(format!(
      "the element's `{c}` and a column of louver's have one name in `{e}_{}`: name one in the mapping",
      path.join("_")
    ));
  }
  Ok((
    format!("{e}_{}", path.join("_")),
    parent,
    position,
    inside.iter().map(|c| S::from(*c)).collect(),
  ))
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Column {
  pub member: S,
  pub was: Vec<S>,
  pub storage: Storage,
  pub of: Option<S>,
  pub collation: Option<S>,
  pub max: Option<u32>,
  pub nullable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IndexKey {
  pub column: S,
  pub desc: bool,
  pub nulls_last: Option<bool>,
} // a placement only for a column that can be null

#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
  pub from: Vec<S>,
  pub to: S,
  pub at: Vec<S>,
  pub enforced: bool,
} // enforced: the application asked for a FOREIGN KEY

/// Whose rows a table holds. One table may be an entity's own and hold the elements of another's collection.
#[derive(Clone, Debug, PartialEq)]
pub struct Elements {
  pub of: S,
  pub member: S,
  pub set: bool,
  pub parent: Vec<S>,
  pub position: Option<S>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Table {
  pub view: bool,
  pub entity: Option<(S, u32)>,
  pub elements: Vec<Elements>,
  pub columns: BTreeMap<S, Column>,
  pub presence: BTreeMap<S, S>,
  pub key: Vec<S>,
  pub unique: Vec<Vec<S>>,
  pub indexes: Vec<Vec<IndexKey>>,
  pub references: Vec<Reference>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Enum {
  pub by_number: bool,
  pub unknown: bool,
  pub values: Vec<(S, Option<u32>)>,
}

/// Sorted by name, so equal schemas write equal text and a diff in version control reads well.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Schema {
  pub tables: BTreeMap<S, Table>,
  pub enums: BTreeMap<S, Enum>,
}

/// The grammar's own words. A name that is one of them, or is no plain identifier, is quoted, with its quotes doubled.
const WORDS: [&str; 31] = [
  "max",
  "table",
  "view",
  "entity",
  "revision",
  "elements",
  "list",
  "set",
  "parent",
  "position",
  "column",
  "member",
  "storage",
  "enum",
  "collation",
  "null",
  "not_null",
  "was",
  "presence",
  "key",
  "unique",
  "index",
  "references",
  "at",
  "enforced",
  "store",
  "name",
  "number",
  "unknown",
  "value",
  "desc",
];

fn plain(s: &str) -> bool {
  let mut b = s.bytes();
  b.next()
    .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
    && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
    && !WORDS.contains(&s)
}

fn q(s: &str) -> S {
  if plain(s) {
    s.into()
  } else {
    format!("\"{}\"", s.replace('"', "\"\""))
  }
}

fn qs(v: &[S]) -> S {
  v.iter().map(|s| q(s)).collect::<Vec<_>>().join(" ")
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Bad {
  Version,
  UnknownLine(usize),
  Malformed(usize),
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
  Word(S),
  Name(S),
  Tag(S),
} // a bare run; a quoted name; `:desc` right after a name

fn tokens(line: &str) -> Option<Vec<Token>> {
  let (mut out, mut c) = (vec![], line.chars().peekable());
  while let Some(x) = c.next() {
    match x {
      ' ' => {}
      '"' => {
        let mut s = S::new();
        loop {
          match c.next()? {
            '"' if c.peek() == Some(&'"') => {
              c.next();
              s.push('"')
            }
            '"' => break,
            x if x.is_control() => return None,
            x => s.push(x),
          }
        }
        out.push(Token::Name(s))
      }
      ':' => {
        let mut s = S::new();
        while let Some(x) = c.next_if(|x| x.is_ascii_lowercase() || *x == '-') {
          s.push(x)
        }
        if out.is_empty() {
          return None;
        }
        out.push(Token::Tag(s))
      }
      x if x.is_ascii_graphic() => {
        let mut s = S::from(x);
        while let Some(x) = c.next_if(|x| x.is_ascii_graphic() && *x != '"' && *x != ':') {
          s.push(x)
        }
        out.push(Token::Word(s))
      }
      _ => return None,
    }
  }
  Some(out)
}

struct Line {
  t: std::iter::Peekable<std::vec::IntoIter<Token>>,
}

impl Line {
  fn word(&mut self, w: &str) -> bool {
    self
      .t
      .next_if(|t| matches!(t, Token::Word(x) if x == w))
      .is_some()
  }

  fn need(&mut self, w: &str) -> Option<()> {
    self.word(w).then_some(())
  }

  fn name(&mut self) -> Option<S> {
    match self.t.next_if(|t| match t {
      Token::Name(_) => true,
      Token::Word(w) => plain(w),
      _ => false,
    })? {
      Token::Name(s) | Token::Word(s) => Some(s),
      _ => None,
    }
  }

  fn names(&mut self) -> Option<Vec<S>> {
    let mut v = vec![self.name()?];
    while let Some(n) = self.name() {
      v.push(n)
    }
    Some(v)
  }

  fn raw(&mut self) -> Option<S> {
    match self.t.next()? {
      Token::Word(s) => Some(s),
      _ => None,
    }
  }

  fn end(mut self) -> Option<()> {
    self.t.next().is_none().then_some(())
  }
}

impl Schema {
  pub fn write(&self) -> S {
    let mut s = S::from("louver-schema 1\n");
    for (n, e) in &self.enums {
      let _ = writeln!(
        s,
        "enum {} store {}{}",
        q(n),
        if e.by_number { "number" } else { "name" },
        if e.unknown { " unknown" } else { "" }
      );
      for (v, n) in &e.values {
        let _ = writeln!(
          s,
          "  value {}{}",
          q(v),
          n.map_or(S::new(), |n| format!(" {n}"))
        );
      }
    }
    for (n, t) in &self.tables {
      let _ = writeln!(s, "{} {}", if t.view { "view" } else { "table" }, q(n));
      if let Some((e, r)) = &t.entity {
        let _ = writeln!(s, "  entity {} revision {r}", q(e));
      }
      for e in &t.elements {
        let _ = writeln!(
          s,
          "  elements {} member {} {} parent {}{}",
          q(&e.of),
          q(&e.member),
          if e.set { "set" } else { "list" },
          qs(&e.parent),
          e.position
            .as_ref()
            .map_or(S::new(), |p| format!(" position {}", q(p)))
        );
      }
      for (c, d) in &t.columns {
        let _ = writeln!(
          s,
          "  column {} member {} storage {}{}{}{} {}{}",
          q(c),
          q(&d.member),
          d.storage.word(),
          d.of
            .as_ref()
            .map_or(S::new(), |e| format!(" enum {}", q(e))),
          d.collation
            .as_ref()
            .map_or(S::new(), |e| format!(" collation {}", q(e))),
          d.max.map_or(S::new(), |n| format!(" max {n}")),
          if d.nullable { "null" } else { "not_null" },
          if d.was.is_empty() {
            S::new()
          } else {
            format!(" was {}", qs(&d.was))
          }
        );
      }
      for (c, m) in &t.presence {
        let _ = writeln!(s, "  presence {} member {}", q(c), q(m));
      }
      if !t.key.is_empty() {
        let _ = writeln!(s, "  key {}", qs(&t.key));
      }
      for u in &t.unique {
        let _ = writeln!(s, "  unique {}", qs(u));
      }
      for i in &t.indexes {
        let _ = writeln!(
          s,
          "  index {}",
          i.iter()
            .map(|k| format!(
              "{}{}{}",
              q(&k.column),
              if k.desc { ":desc" } else { "" },
              match k.nulls_last {
                None => "",
                Some(true) => ":nulls-last",
                Some(false) => ":nulls-first",
              }
            ))
            .collect::<Vec<_>>()
            .join(" ")
        );
      }
      for r in &t.references {
        let _ = writeln!(
          s,
          "  references {} at {} {}{}",
          q(&r.to),
          qs(&r.from),
          r.at
            .iter()
            .map(|a| format!("= {}", q(a)))
            .collect::<Vec<_>>()
            .join(" "),
          if r.enforced { " enforced" } else { "" }
        );
      }
    }
    s
  }

  pub fn read(text: &str) -> Result<Self, Bad> {
    let mut out = Self::default();
    let mut lines = text.lines().enumerate();
    if lines.next().map(|l| l.1) != Some("louver-schema 1") {
      return Err(Bad::Version);
    }

    enum At {
      Nothing,
      Table(S),
      Enum(S),
    }
    let mut at = At::Nothing;
    for (i, l) in lines {
      let n = i + 1;
      let bad = Bad::Malformed(n);
      let mut l = Line {
        t: tokens(l).ok_or(bad)?.into_iter().peekable(),
      };
      let head = l.raw().ok_or(bad)?;
      match head.as_str() {
        "table" | "view" => (|| {
          let t = l.name()?;
          l.end()?;
          if out
            .tables
            .insert(
              t.clone(),
              Table {
                view: head == "view",
                ..Default::default()
              },
            )
            .is_some()
          {
            return None;
          }
          at = At::Table(t);
          Some(())
        })()
        .ok_or(bad)?,
        "enum" => (|| {
          let e = l.name()?;
          l.need("store")?;
          let by_number = l.word("number");
          if !by_number {
            l.need("name")?
          }
          let unknown = l.word("unknown");
          l.end()?;
          if out
            .enums
            .insert(
              e.clone(),
              Enum {
                by_number,
                unknown,
                values: vec![],
              },
            )
            .is_some()
          {
            return None;
          }
          at = At::Enum(e);
          Some(())
        })()
        .ok_or(bad)?,
        "value" => (|| {
          let At::Enum(e) = &at else { return None };
          let v = l.name()?;
          let n = match l.raw() {
            None => None,
            Some(w) => Some(w.parse().ok()?),
          };
          l.end()?;
          let e = out.enums.get_mut(e)?;
          if e.values.iter().any(|x| x.0 == v) {
            return None;
          }
          e.values.push((v, n));
          Some(())
        })()
        .ok_or(bad)?,
        "entity" | "elements" | "column" | "presence" | "key" | "unique" | "index"
        | "references" => (|| {
          let At::Table(t) = &at else { return None };
          let t = out.tables.get_mut(t)?;
          match head.as_str() {
            "entity" => {
              let e = l.name()?;
              l.need("revision")?;
              let r = l.raw()?.parse().ok()?;
              if t.entity.replace((e, r)).is_some() {
                return None;
              }
            }
            "elements" => {
              let of = l.name()?;
              l.need("member")?;
              let member = l.name()?;
              let set = l.word("set");
              if !set {
                l.need("list")?
              }
              l.need("parent")?;
              let parent = l.names()?;
              let position = if l.word("position") {
                Some(l.name()?)
              } else {
                None
              };
              if set == position.is_some() {
                return None;
              }
              t.elements.push(Elements {
                of,
                member,
                set,
                parent,
                position,
              })
            }
            "column" => {
              let c = l.name()?;
              l.need("member")?;
              let member = l.name()?;
              l.need("storage")?;
              let storage = Storage::parse(&l.raw()?)?;
              let of = if l.word("enum") {
                Some(l.name()?)
              } else {
                None
              };
              let collation = if l.word("collation") {
                Some(l.name()?)
              } else {
                None
              };
              let max = if l.word("max") {
                let w = l.raw()?;
                let n: u32 = w.parse().ok()?;
                if n.to_string() != w
                  || !matches!(
                    storage,
                    Storage::Text | Storage::TextNumber | Storage::Blob { len: None }
                  )
                {
                  return None;
                }
                Some(n)
              } else {
                None
              };
              let nullable = l.word("null");
              if !nullable {
                l.need("not_null")?
              }
              let was = if l.word("was") { l.names()? } else { vec![] };
              if t
                .columns
                .insert(
                  c,
                  Column {
                    member,
                    was,
                    storage,
                    of,
                    collation,
                    max,
                    nullable,
                  },
                )
                .is_some()
              {
                return None;
              }
            }
            "presence" => {
              let c = l.name()?;
              l.need("member")?;
              if t.presence.insert(c, l.name()?).is_some() {
                return None;
              }
            }
            "key" => {
              if !t.key.is_empty() {
                return None;
              }
              t.key = l.names()?
            }
            "unique" => t.unique.push(l.names()?),
            "index" => {
              let mut v = vec![];
              while let Some(column) = l.name() {
                let mut k = IndexKey {
                  column,
                  desc: false,
                  nulls_last: None,
                };
                while let Some(Token::Tag(x)) = l.t.next_if(|t| matches!(t, Token::Tag(_))) {
                  match x.as_str() {
                    "desc" if !k.desc && k.nulls_last.is_none() => k.desc = true,
                    "nulls-first" if k.nulls_last.is_none() => k.nulls_last = Some(false),
                    "nulls-last" if k.nulls_last.is_none() => k.nulls_last = Some(true),
                    _ => return None,
                  }
                }
                v.push(k)
              }
              if v.is_empty() {
                return None;
              }
              t.indexes.push(v)
            }
            _ => {
              let to = l.name()?;
              l.need("at")?;
              let from = l.names()?;
              let mut a = vec![];
              while l.word("=") {
                a.push(l.name()?)
              }
              if a.len() != from.len() {
                return None;
              }
              let enforced = l.word("enforced");
              t.references.push(Reference {
                from,
                to,
                at: a,
                enforced,
              })
            }
          }
          l.end()
        })()
        .ok_or(bad)?,
        _ => return Err(Bad::UnknownLine(n)),
      }
    }
    Ok(out)
  }
}

// ------------------------------------------------------------------ the steps between two schemas, over the public data above
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
  DropIndex(S),
  CreateTable(S),
  RenameColumn(S, S, S),
  AddColumn(S, S),
  Convert(S, S, S, S),
  NotNull(S, S),
  CreateIndex(S),
  DropColumn(S, S),
  DropTable(S),
} // the order of the variants is the order of the steps

/// `allow` names what may be lost, as `table` or `table.column`. Without it a losing step is refused, all of them at once.
pub fn diff(old: &Schema, new: &Schema, allow: &[&str]) -> Result<Vec<Step>, Vec<S>> {
  let (mut steps, mut lost) = (vec![], vec![]);
  let mut lose = |what: S, step: Step, steps: &mut Vec<Step>| {
    if allow.contains(&what.as_str()) {
      steps.push(step)
    } else {
      lost.push(what)
    }
  };
  for name in old.tables.keys().filter(|t| !new.tables.contains_key(*t)) {
    lose(name.clone(), Step::DropTable(name.clone()), &mut steps)
  }
  for (name, t) in new.tables.iter().filter(|t| !t.1.view) {
    // a view is the application's
    let Some(o) = old.tables.get(name) else {
      steps.push(Step::CreateTable(name.clone()));
      continue;
    };
    let mut taken = vec![];
    for (c, d) in &t.columns {
      // the same column, or one whose member had an earlier name (`was`): the hint that tells a rename from a drop and an add
      let before = o.columns.get_key_value(c).or_else(|| {
        o.columns
          .iter()
          .find(|(_, x)| d.was.contains(&x.member) || x.member == d.member)
      });
      let Some((oc, od)) = before else {
        steps.push(Step::AddColumn(name.clone(), c.clone()));
        if !d.nullable {
          lose(
            format!("{name}.{c}"),
            Step::NotNull(name.clone(), c.clone()),
            &mut steps,
          )
        }
        continue;
      };
      taken.push(oc.clone());
      if oc != c {
        steps.push(Step::RenameColumn(name.clone(), oc.clone(), c.clone()))
      }
      if od.storage != d.storage {
        lose(
          format!("{name}.{c}"),
          Step::Convert(name.clone(), c.clone(), od.storage.word(), d.storage.word()),
          &mut steps,
        )
      }
      if od.nullable && !d.nullable {
        lose(
          format!("{name}.{c}"),
          Step::NotNull(name.clone(), c.clone()),
          &mut steps,
        )
      }
    }
    for c in o.columns.keys().filter(|c| !taken.contains(c)) {
      lose(
        format!("{name}.{c}"),
        Step::DropColumn(name.clone(), c.clone()),
        &mut steps,
      )
    }
    let show = |i: &Vec<IndexKey>| {
      format!(
        "{name}({})",
        i.iter()
          .map(|k| k.column.as_str())
          .collect::<Vec<_>>()
          .join(",")
      )
    };
    for i in o.indexes.iter().filter(|i| !t.indexes.contains(i)) {
      steps.push(Step::DropIndex(show(i)))
    }
    for i in t.indexes.iter().filter(|i| !o.indexes.contains(i)) {
      steps.push(Step::CreateIndex(show(i)))
    }
  }
  steps.sort();
  if lost.is_empty() {
    Ok(steps)
  } else {
    Err(lost)
  }
}

const SNAPSHOT: &str = "\
louver-schema 1
enum State store number unknown
  value todo 1
  value done 2
table issue
  entity Issue revision 2
  column estimate member estimate storage decimal(18,8) not_null was guess
  column no member no storage i64 not_null
  column project_id member project_id storage blob(16) not_null
  column state member state storage i64 enum State not_null
  column \"taken at\" member seen storage unix-ms null
  column title member title storage text collation BINARY max 200 null
  presence has_files member files
  key project_id no
  unique title
  index project_id \"taken at\":desc:nulls-last no:desc
  references project at project_id = id enforced
table issue_label_ids
  elements issue member label_ids list parent issue_project_id issue_no position \"position\"
  column \"value\" member \"value\" storage i64 not_null
  index \"value\" issue_project_id issue_no
view open_issue
  entity Issue revision 2
  column no member no storage i64 not_null
";

// ------------------------------------------------------------------ databases that exist, and what the comparison says of each
const BALANCE: &str = "louver-schema 1\ntable balance\n  column amount member amount storage u128 not_null\n  column code member code storage text collation BINARY max 8 null\n  column delta member delta storage i65 not_null\n  column kept member kept storage i64 not_null\n  column price member price storage decimal(20,8) not_null\n  column seen member seen storage unix-ms null\n";

fn made(s: &Schema, change: &dyn Fn(&str, S) -> Option<S>) -> S {
  let t = &s.tables["balance"];
  format!(
    "CREATE TABLE \"balance\"({}) STRICT;",
    t.columns
      .iter()
      .filter_map(|(c, d)| change(
        c,
        format!(
          "{} {}{}{}",
          id(c),
          d.storage.sqlite(),
          if d.nullable { "" } else { " NOT NULL" },
          d.check(c).map_or(S::new(), |k| format!(
            " CONSTRAINT {} CHECK ({})",
            id(&k.0),
            k.1
          ))
        )
      ))
      .collect::<Vec<_>>()
      .join(", ")
  )
}

/// (what was done to the table, how, what the rows say)
type Case = (&'static str, fn(&str, S) -> Option<S>, &'static str);

const CASES: [Case; 9] = [
  ("as wanted", |_, d| Some(d), ""),
  (
    "a signed column where an unsigned one is wanted: both are 16 bytes",
    |c, d| {
      Some(if c == "amount" {
        d.replace("u128", "i128")
      } else {
        d
      })
    },
    "amount: wanted CONSTRAINT \"louver amount u128\" CHECK (typeof(\"amount\") IN ('blob', 'null') AND length(\"amount\") = 16), found CONSTRAINT \"louver amount i128\"",
  ),
  (
    "nanoseconds where milliseconds are wanted: both are INTEGER",
    |c, d| {
      Some(if c == "seen" {
        d.replace("unix-ms", "unix-ns")
      } else {
        d
      })
    },
    "seen: wanted CONSTRAINT \"louver seen unix-ms\" CHECK (typeof(\"seen\") IN ('integer', 'null')), found CONSTRAINT \"louver seen unix-ns\"",
  ),
  (
    "milliseconds where a plain integer is wanted",
    |c, d| {
      Some(if c == "kept" {
        d + " CONSTRAINT \"louver kept unix-ms\" CHECK (typeof(\"kept\") IN ('integer', 'null'))"
      } else {
        d
      })
    },
    "kept: wanted no CHECK of louver's, found CONSTRAINT \"louver kept unix-ms\"",
  ),
  (
    "no check",
    |c, d| {
      Some(if c == "code" {
        d.split(" CONSTRAINT").next().unwrap().into()
      } else {
        d
      })
    },
    "code: wanted CONSTRAINT \"louver code text max 8\" CHECK (typeof(\"code\") IN ('text', 'null') AND length(CAST(\"code\" AS BLOB)) <= 8), found none",
  ),
  (
    "the name over another condition",
    |c, d| {
      Some(if c == "delta" {
        d.replace("= 9 AND", "= 9 OR")
      } else {
        d
      })
    },
    "delta: wanted CONSTRAINT \"louver delta i65\" CHECK (typeof(\"delta\") IN ('blob', 'null') AND length(\"delta\") = 9 AND \"delta\" BETWEEN x'7F0000000000000000' AND x'80FFFFFFFFFFFFFFFF'), found the name, over another condition",
  ),
  (
    "another type",
    |c, d| {
      Some(if c == "kept" {
        d.replace("INTEGER", "TEXT")
      } else {
        d
      })
    },
    "kept: wanted INTEGER NOT NULL, found TEXT NOT NULL",
  ),
  (
    "null where none is wanted",
    |c, d| {
      Some(if c == "kept" {
        d.replace(" NOT NULL", "")
      } else {
        d
      })
    },
    "kept: wanted INTEGER NOT NULL, found INTEGER",
  ),
  (
    "no column",
    |c, d| (c != "kept").then_some(d),
    "kept: wanted INTEGER NOT NULL, found no such column",
  ),
];

/// What the checks themselves let in: values of each form at both ends and one beyond, each in a table of its own.
fn fits() -> Vec<(S, Vec<(&'static str, bool)>)> {
  let col = |storage: &str, max| Column {
    storage: Storage::parse(storage).unwrap(),
    max,
    nullable: true,
    ..Default::default()
  };
  let ddl = |d: Column| {
    let k = d.check("x").unwrap();
    format!(
      "CREATE TABLE \"one\"(\"x\" ANY CONSTRAINT {} CHECK ({})) STRICT;",
      id(&k.0),
      k.1
    )
  };
  vec![
    (
      ddl(col("i65", None)),
      vec![
        ("x'7F0000000000000000'", true),
        ("x'80FFFFFFFFFFFFFFFF'", true),
        ("x'7EFFFFFFFFFFFFFFFF'", false),
        ("x'810000000000000000'", false),
        ("x'8000000000000000'", false),
        ("NULL", true),
        ("'123456789'", false),
      ],
    ),
    (
      ddl(col("u65", None)),
      vec![
        ("x'000000000000000000'", true),
        ("x'01FFFFFFFFFFFFFFFF'", true),
        ("x'020000000000000000'", false),
      ],
    ),
    (
      ddl(col("u128", None)),
      vec![
        ("x'00000000000000000000000000000000'", true),
        ("x'FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF'", true),
        ("x'00'", false),
        ("5", false),
      ],
    ),
    (
      ddl(col("decimal(20,8)", None)),
      vec![
        ("x'00087A9438A1D29CF00001'", true),
        ("x'0008856BC75E2D630FFFFF'", true),
        ("x'0008856BC75E2D63100000'", false),
        ("x'000A8000000005F5E10000'", false),
        ("5", false),
      ],
    ),
    (
      ddl(col("decimal(2,1)", None)),
      vec![
        ("x'00011D'", true),
        ("x'0001E3'", true),
        ("x'00011C'", false),
        ("x'0001E4'", false),
      ],
    ),
    (
      ddl(col("decimal(*,8)", None)),
      vec![
        ("x'000800000000000000000000000000000000'", true),
        ("x'000900000000000000000000000000000000'", false),
      ],
    ),
    (
      ddl(col("text", Some(3))),
      vec![
        ("'abc'", true),
        ("'é'", true),
        ("'éé'", false),
        ("''", true),
        ("x'61'", false),
      ],
    ),
    (
      ddl(col("blob(2)", None)),
      vec![("x'0001'", true), ("x'01'", false)],
    ),
    (ddl(col("bool", None)), vec![("1", true), ("2", false)]),
  ]
}

fn emit() -> S {
  let s = Schema::read(BALANCE).unwrap();
  let mut out = S::from(".mode list\n.separator \"\"\n");
  for (what, change, _) in CASES {
    let _ = write!(out, ".print {what}\n{}\n", made(&s, &change));
    for q in s.check_columns() {
      let (head, last) = q.split_at(q.rfind("SELECT 'balance', \"c\", \"form\"").unwrap());
      let _ = writeln!(
        out,
        "{head}, \"d\"(\"t\", \"c\", \"want\", \"have\") AS ({}) SELECT '  ', \"c\", ': wanted ', \"want\", ', found ', \"have\" FROM \"d\";",
        last.trim_end_matches(';')
      );
    }
    out += "DROP TABLE \"balance\";\n"
  }
  for (ddl, vs) in fits() {
    let _ = writeln!(out, "{ddl}");
    for (v, _) in &vs {
      let _ = writeln!(
        out,
        "INSERT OR IGNORE INTO \"one\" VALUES ({v}); SELECT changes();"
      );
    }
    out += "DROP TABLE \"one\";\n"
  }
  out
}

fn expected() -> S {
  let mut out = S::new();
  for (what, _, row) in CASES {
    let _ = writeln!(out, "{what}");
    if !row.is_empty() {
      let _ = writeln!(out, "  {row}");
    }
  }
  for (_, vs) in fits() {
    for (_, ok) in vs {
      let _ = writeln!(out, "{}", ok as u8);
    }
  }
  out
}

#[test]
fn laws() {
  let s = Schema::read(SNAPSHOT).unwrap();
  assert_eq!(s.write(), SNAPSHOT); // the text above is what `write` gives
  assert_eq!(
    (
      s.tables["issue"].indexes[0][1].clone(),
      s.tables["issue_label_ids"].elements[0].position.as_deref()
    ),
    (
      IndexKey {
        column: "taken at".into(),
        desc: true,
        nulls_last: Some(true)
      },
      Some("position")
    )
  );
  // refused, with the line: another version, an unknown line, a line that is cut, a name given twice, a line in no table
  let with = |l: &str| Schema::read(&format!("louver-schema 1\ntable t\n{l}\n")).unwrap_err();
  assert_eq!(
    [
      Schema::read("louver-schema 2\n").unwrap_err(),
      with("  trigger x"),
      with("  column a member"),
      with("  column a member a storage decimal(18, 8) null"),
      with("  column a member a storage millis null"),
      with("  column a member a storage i64 max 9 null"),
      with("  column a member a storage text max 09 null"),
      with("  index a:up"),
      with("  key \"a"),
      Schema::read("louver-schema 1\n  key a\n").unwrap_err(),
      Schema::read("louver-schema 1\ntable t\ntable t\n").unwrap_err()
    ],
    [
      Bad::Version,
      Bad::UnknownLine(3),
      Bad::Malformed(3),
      Bad::Malformed(3),
      Bad::Malformed(3),
      Bad::Malformed(3),
      Bad::Malformed(3),
      Bad::Malformed(3),
      Bad::Malformed(3),
      Bad::Malformed(2),
      Bad::Malformed(3)
    ]
  );
  // the storage forms: one word each, one spelling each
  let all: Vec<Storage> = [
    Storage::Bool,
    Storage::I64,
    Storage::F64,
    Storage::Text,
    Storage::TextNumber,
    Storage::Blob { len: None },
    Storage::Blob { len: Some(16) },
    Storage::UnixS,
    Storage::UnixMs,
    Storage::UnixUs,
    Storage::UnixNs,
    Storage::Coefficient { scale: 8 },
    Storage::Decimal {
      digits: Some(18),
      scale: 8,
    },
    Storage::Decimal {
      digits: Some(20),
      scale: 0,
    },
    Storage::Decimal {
      digits: None,
      scale: 8,
    },
    Storage::Wide {
      signed: false,
      bits: 64,
    },
    Storage::Wide {
      signed: true,
      bits: 65,
    },
    Storage::Wide {
      signed: false,
      bits: 256,
    },
  ]
  .into();
  for a in &all {
    assert_eq!(Storage::parse(&a.word()), Some(*a))
  }
  println!(
    "storage: {}",
    all
      .iter()
      .map(|a| format!("{} {}", a.word(), a.sqlite()))
      .collect::<Vec<_>>()
      .join(" | ")
  );
  for no in [
    "",
    "u63",
    "i63",
    "u064",
    "u",
    "decimal",
    "decimal(18)",
    "decimal(018,8)",
    "decimal(18,65536)",
    "decimal(18,-1)",
    "blob()",
    "blob(016)",
    "blob(+16)",
    "millis",
    "Text",
    "unix-ms ",
    "coefficient(*)",
  ] {
    assert_eq!(Storage::parse(no), None, "{no}")
  }
  // the checks: named by their words; a name that Postgres would cut keeps them
  let of = |c: &str, storage: &str, max| {
    Column {
      storage: Storage::parse(storage).unwrap(),
      max,
      ..Default::default()
    }
    .check(c)
  };
  assert!(
    [
      of("n", "i64", None),
      of("n", "text", None),
      of("n", "f64", None),
      of("n", "blob", None)
    ]
    .iter()
    .all(Option::is_none)
  );
  assert_eq!(
    of("price", "decimal(20,8)", None).unwrap().1,
    "typeof(\"price\") IN ('blob', 'null') AND length(\"price\") = 11 AND \"price\" BETWEEN x'00087A9438A1D29CF00001' AND x'0008856BC75E2D630FFFFF'"
  );
  assert_eq!(
    [
      of("taken at", "unix-ms", None),
      of("taken_at", "unix-ms", None),
      of("a\"b", "unix-ms", None)
    ]
    .map(|k| k.unwrap().0),
    [
      "louver taken_at~0ae054bd unix-ms",
      "louver taken_at unix-ms",
      "louver a_b~048964d8 unix-ms"
    ]
  );
  let long = "a_very_long_name_of_a_column_that_says_everything";
  let (a, b) = (
    of(long, "decimal(18,8)", None).unwrap().0,
    of(&(S::from(long) + "s"), "decimal(18,8)", None).unwrap().0,
  );
  assert!(a.len() <= 63 && b.len() <= 63 && a != b && a.ends_with(" decimal(18,8)"));
  println!("a long column's check: {a}");
  // names that nobody states
  assert_eq!(
    [
      "Issue",
      "OrderLine",
      "HTTPLog",
      "Utf8Bytes",
      "V2Key",
      "InReview",
      "ID",
      "already_snake",
      "A"
    ]
    .map(snake),
    [
      "issue",
      "order_line",
      "http_log",
      "utf8_bytes",
      "v2_key",
      "in_review",
      "id",
      "already_snake",
      "a"
    ]
  );
  let show = |c: Result<(S, Vec<S>, Option<S>, Vec<S>), S>| {
    c.map(|(t, p, at, v)| {
      format!(
        "{t}({}{}; {})",
        p.join(", "),
        at.map_or(S::new(), |a| format!(", {a}")),
        v.join(", ")
      )
    })
  };
  for (got, want) in [
    (
      child("Issue", &["id"], &["label_ids"], true, false, &["value"]),
      "issue_label_ids(issue_id, position; value)",
    ),
    (
      child(
        "Issue",
        &["project_id", "no"],
        &["label_ids"],
        true,
        false,
        &["value"],
      ),
      "issue_label_ids(issue_project_id, issue_no, position; value)",
    ),
    (
      child("Issue", &["id"], &["watcher_ids"], false, false, &["value"]),
      "issue_watcher_ids(issue_id; value)",
    ),
    (
      child(
        "Order",
        &["id"],
        &["lines"],
        true,
        false,
        &["product_id", "price_amount", "price_currency"],
      ),
      "order_lines(order_id, position; product_id, price_amount, price_currency)",
    ),
    (
      child(
        "User",
        &["id"],
        &["home", "phones"],
        true,
        false,
        &["value"],
      ),
      "user_home_phones(user_id, position; value)",
    ),
  ] {
    assert_eq!(show(got).unwrap(), want)
  }
  assert!(
    show(child(
      "Order",
      &["id"],
      &["lines"],
      true,
      false,
      &["order_id"]
    ))
    .unwrap_err()
    .contains("`order_id`")
      && child("Order", &["id"], &["lines"], true, false, &["position"]).is_err()
      && child("Order", &["id"], &["lines"], false, false, &["position"]).is_ok()
  );
  assert!(
    child("Issue", &["id"], &["scores"], true, true, &["value"]).is_ok()
      && show(child(
        "Issue",
        &["id"],
        &["scores"],
        false,
        true,
        &["value"]
      ))
      .unwrap_err()
      .contains("may hold a null")
  );
  // names that SQL allows: every one of them comes back
  let odd = [
    "a b", "a\"b", "\"", "key", "select", "é", "1", "", "a:desc", "=", "a.b", "日本", " ", "desc",
  ];
  let all = Schema {
    tables: odd
      .iter()
      .map(|n| {
        (
          (*n).into(),
          Table {
            key: vec![(*n).into(), "x".into()],
            unique: vec![vec![(*n).into()]],
            indexes: vec![vec![IndexKey {
              column: (*n).into(),
              desc: true,
              nulls_last: Some(false),
            }]],
            references: vec![Reference {
              from: vec![(*n).into()],
              to: (*n).into(),
              at: vec![(*n).into()],
              enforced: true,
            }],
            ..Default::default()
          },
        )
      })
      .collect(),
    ..Default::default()
  };
  assert_eq!(Schema::read(&all.write()), Ok(all));
  // any text: an answer and never a panic; what is accepted is written and read alike
  let mut g = 0x9E37_79B9_7F4A_7C15u64;
  let mut next = |n: usize| {
    g ^= g << 13;
    g ^= g >> 7;
    g ^= g << 17;
    (g % n as u64) as usize
  };
  let (mut ok, lines) = (0, SNAPSHOT.lines().collect::<Vec<_>>());
  for i in 0..300_000 {
    let mut b: Vec<char> = if i % 2 == 0 {
      SNAPSHOT.chars().collect()
    } else {
      let mut v = vec![lines[0]];
      for _ in 0..next(6) {
        v.push(lines[next(lines.len())])
      }
      v.join("\n").chars().collect()
    };
    for _ in 0..next(4) {
      if b.is_empty() {
        break;
      }
      let at = next(b.len());
      match next(4) {
        0 => {
          b.remove(at);
        }
        1 => b.insert(at, ['"', ' ', ':', '\n', '=', 'x', '\0', 'é'][next(8)]),
        2 => b.truncate(at.max(1)),
        _ => {
          let to = next(b.len());
          b.swap(at, to)
        }
      }
    }
    let text: S = b.into_iter().collect();
    if let Ok(s) = Schema::read(&text) {
      ok += 1;
      assert_eq!(Schema::read(&s.write()).as_ref(), Ok(&s), "{text}")
    }
  }
  println!(
    "300000 damaged snapshots: {ok} accepted and written back alike, the others refused with a line number, no panic"
  );
  // the sketch of a migration: `guess` became `estimate`, milliseconds became nanoseconds (both INTEGER in the database), a column goes
  let mut old = s.clone();
  {
    let t = old.tables.get_mut("issue").unwrap();
    let c = t.columns.remove("estimate").unwrap();
    t.columns.insert(
      "guess".into(),
      Column {
        member: "guess".into(),
        was: vec![],
        ..c
      },
    );
    t.columns.insert(
      "note".into(),
      Column {
        member: "note".into(),
        storage: Storage::Text,
        nullable: true,
        ..Default::default()
      },
    );
    t.indexes.clear()
  }
  let mut new = s.clone();
  new
    .tables
    .get_mut("issue")
    .unwrap()
    .columns
    .get_mut("taken at")
    .unwrap()
    .storage = Storage::UnixNs;
  assert_eq!(
    diff(&old, &new, &[]).unwrap_err(),
    ["issue.taken at", "issue.note"]
  );
  assert_eq!(
    diff(&old, &new, &["issue.taken at", "issue.note"]).unwrap(),
    [
      Step::RenameColumn("issue".into(), "guess".into(), "estimate".into()),
      Step::Convert(
        "issue".into(),
        "taken at".into(),
        "unix-ms".into(),
        "unix-ns".into()
      ),
      Step::CreateIndex("issue(project_id,taken at,no)".into()),
      Step::DropColumn("issue".into(), "note".into())
    ]
  );
  new
    .tables
    .get_mut("issue")
    .unwrap()
    .columns
    .get_mut("estimate")
    .unwrap()
    .was
    .clear(); // without the recorded name the rename is a loss
  assert!(
    diff(&old, &new, &["issue.taken at", "issue.note"])
      .unwrap_err()
      .contains(&"issue.guess".to_string())
  );
  println!("a rename, a change of unit and a loss are told apart by the snapshot alone");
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

#[test]
#[ignore = "needs the sqlite3 command line, 3.41 or later"]
fn the_engine_tells_the_forms_apart() {
  assert_eq!(sqlite(&emit()), expected())
}

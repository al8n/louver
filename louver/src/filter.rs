//! Conditions: what a caller says of an entity's rows, or of the elements of a collection.
use crate::{
  Cell, Limit, OutOfMemory, Row, Scalar, ValueRef,
  guard::ReachedFrom,
  link::{Link, ToMany, ToOne},
  memory::{Room, copied},
  meta::{Composite, Members, Meta, Whole, leaves},
  op::{Op, Quant, Subject},
  operand::Operand,
  ops::{HasBits, HasEq, HasOrd, HasText},
  path::{CanBeNull, Far, Never, NullState, Path, Steps, marked},
  shape::{Compared, List, Shape},
};
use core::{
  cmp::Ordering,
  fmt,
  marker::PhantomData,
  ops::{Bound, Not, Range},
};
use packvec::Utf8BytesMut;
use std::vec::Vec;
use vitrina::View;

#[cfg(test)]
mod tests;

/// The two ends of a range: its operands, the lower first, are those that are there.
pub(crate) type Edges = (Bound<()>, Bound<()>);

/// What is said, in one flat list: each node stands after the nodes inside it, and `len` counts
/// those. So a filter is dropped, cloned and joined to another by loops, at any depth.
#[vitrina::variants(suffix = Said, view(view = none, skip(get)))]
#[derive(Clone, Copy)]
pub(crate) enum Said {
  /// Every one of the nodes inside. None: it holds for every row.
  All { len: u32 },
  /// One of them at least. None: it holds for no row.
  Any { len: u32 },
  /// The nodes inside do not hold.
  Not { len: u32 },
  /// A test on a value, in the plan's own words. Its operands are `count` from `first` on.
  Test {
    on: Subject,
    op: Op,
    negated: bool,
    folded: bool,
    edges: Edges,
    first: u32,
    count: u32,
  },
  /// A collection or a relation, and a condition on what is there.
  Through { at: Steps, by: Quant, len: u32 },
}

/// What a test compares with.
#[vitrina::variants(suffix = Given, view(view = none, skip(get)))]
pub(crate) enum Given {
  Value(Operand),
  /// In a whole composite: this member is null.
  Null,
  /// In a whole composite: this member is a composite too, and what its members hold is next.
  Inside,
  /// A value without a stored form.
  Unstorable {
    /// The enum's name.
    of: &'static str,
    /// The number that the enum does not know.
    number: Option<u32>,
  },
}

impl Given {
  fn copy(&self) -> Result<Self, OutOfMemory> {
    Ok(match self {
      Self::Value(v) => Self::Value(v.copy()?),
      Self::Null => Self::Null,
      Self::Inside => Self::Inside,
      Self::Unstorable(v) => Self::Unstorable(UnstorableGiven {
        of: v.of,
        number: v.number,
      }),
    })
  }
}

/// Why something was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Over {
  /// It would pass a hard cap.
  Limit(Limit),
  /// No memory was left for it.
  Memory,
}

impl From<OutOfMemory> for Over {
  fn from(_: OutOfMemory) -> Self {
    Self::Memory
  }
}

impl Over {
  /// Of two reasons a limit is said: it is passed whatever memory there is.
  fn or(self, other: Self) -> Self {
    match self {
      Self::Limit(_) => self,
      Self::Memory => other,
    }
  }
}

/// It is asked before the memory for what it may forbid.
pub(crate) fn cap(n: usize, limit: Limit) -> Result<(), Over> {
  if n > limit.cap() as usize {
    Err(Over::Limit(limit))
  } else {
    Ok(())
  }
}

/// A filter without its entity, or why it was not made: then nothing of it is left, for whoever
/// checks it. Trusted code meets no panic, and no filter that was cut.
pub struct RawFilter(Result<Made, Over>);

/// A filter that was made. It has a node at least, for every row is an [`All`](Said::All) of none:
/// a list without one is no filter, and never every row.
pub(crate) struct Made {
  nodes: Vec<Said>,
  operands: Vec<Given>,
  bytes: usize,
}

const _: () = assert!(size_of::<Said>() <= 40, "a filter is a list of these");

impl Made {
  /// Closed by that node, which stands behind all the others.
  fn closed(mut self, last: Said) -> Result<Self, Over> {
    cap(self.nodes.len() + 1, Limit::Nodes)?;
    self.nodes.give(last)?;
    Ok(self)
  }

  /// The same once more.
  pub(crate) fn copy(&self) -> Result<Self, OutOfMemory> {
    Ok(Self {
      nodes: copied(&self.nodes, |node| Ok(*node))?,
      operands: copied(&self.operands, Given::copy)?,
      bytes: self.bytes,
    })
  }

  /// This and that.
  pub(crate) fn and(self, more: Self) -> Result<Self, Over> {
    RawFilter::group([self, more].map(|f| RawFilter(Ok(f))), false).0
  }

  /// Puts in an operand of so many bytes. It is made once they are allowed.
  fn put(
    &mut self,
    len: usize,
    make: impl FnOnce() -> Result<Given, OutOfMemory>,
  ) -> Result<(), Over> {
    cap(len, Limit::OperandBytes)?;
    cap(self.bytes + len, Limit::Bytes)?;
    cap(self.operands.len() + 1, Limit::Operands)?;
    self.operands.give(make()?)?;
    self.bytes += len;
    Ok(())
  }

  fn keep(&mut self, v: ValueRef<'_>, folded: bool) -> Result<(), Over> {
    let len = Operand::len_of(v);
    if let ValueRef::Number(_) = v {
      cap(len, Limit::NumberBytes)?
    }
    self.put(len, || {
      let mut v = Operand::keep(v)?;
      if folded && let Operand::Text(v) = &mut v {
        v.as_mut_str().make_ascii_lowercase()
      }
      Ok(Given::Value(v))
    })
  }

  fn give<S: Compared>(&mut self, v: &S::Operand, folded: bool) -> Result<(), Over> {
    if let Some(e) = S::without_form(v) {
      let (of, number) = (e.of(), Some(e.number()));
      return self.put(0, || Ok(Given::Unstorable(UnstorableGiven { of, number })));
    }
    match (S::as_cell(v), S::FACTS.inside()) {
      (Cell::Value(v), _) => self.keep(v, folded),
      (Cell::Row(row), Some(of)) => self.give_whole(of(), row),
      _ => self.put(0, || Ok(Given::Null)),
    }
  }

  fn give_whole(&mut self, of: &'static Meta, whole: &dyn Row) -> Result<(), Over> {
    let mut given = Ok(());
    let fits = leaves(of, Steps::NONE, &mut |at, m| {
      let v = Cell::Row(whole).at(at);
      if given.is_ok() {
        given = match v {
          Cell::Value(v) => match m.lacks_form(v) {
            None => self.keep(v, false),
            Some(of) => self.put(0, || {
              Ok(Given::Unstorable(UnstorableGiven { of, number: None }))
            }),
          },
          Cell::Row(_) => self.put(0, || Ok(Given::Inside)),
          Cell::Null | Cell::List => self.put(0, || Ok(Given::Null)),
        }
      }
      given.is_ok() && matches!(v, Cell::Row(_))
    });
    if !fits {
      return Err(Over::Limit(Limit::Steps));
    }
    given
  }

  /// Adds the nodes of another; those of a group of this sort stand for the group.
  fn take(&mut self, more: RawFilter, any: bool) -> Result<(), Over> {
    let mut more = more.0?;
    more.nodes.pop_if(|last| match last {
      Said::Any(_) => any,
      Said::All(_) => !any,
      _ => false,
    });
    let (before, bytes) = (self.operands.len(), self.bytes + more.bytes);
    cap(self.nodes.len() + more.nodes.len(), Limit::Nodes)?;
    cap(before + more.operands.len(), Limit::Operands)?;
    cap(bytes, Limit::Bytes)?;
    if before > 0 {
      for node in &mut more.nodes {
        if let Said::Test(test) = node {
          test.first += before as u32
        }
      }
    }
    self.nodes.join(more.nodes)?;
    self.operands.join(more.operands)?;
    self.bytes = bytes;
    Ok(())
  }
}

/// Where there is no room for the copy, the copy says so.
impl Clone for RawFilter {
  fn clone(&self) -> Self {
    Self(match &self.0 {
      Ok(made) => made.copy().map_err(Over::from),
      Err(over) => Err(*over),
    })
  }
}

impl TestSaid {
  /// Neither negated nor folded, and without an operand.
  const fn new(on: Subject, op: Op) -> Self {
    Self {
      on,
      op,
      negated: false,
      folded: false,
      edges: (Bound::Unbounded, Bound::Unbounded),
      first: 0,
      count: 0,
    }
  }
}

impl RawFilter {
  /// The filter, or why it was not made. There is no other way to what it says.
  pub(crate) fn into_made(self) -> Result<Made, Over> {
    self.0
  }

  /// `f` gathers all but the last node, and gives that one.
  fn made(f: impl FnOnce(&mut Made) -> Result<Said, Over>) -> Self {
    let mut out = Made {
      nodes: Vec::new(),
      operands: Vec::new(),
      bytes: 0,
    };
    let last = f(&mut out);
    Self(last.and_then(|last| out.closed(last)))
  }

  /// Closed by a node that has all the others inside.
  fn closed(self, head: impl FnOnce(u32) -> Said) -> Self {
    Self(self.0.and_then(|made| {
      let len = made.nodes.len() as u32;
      made.closed(head(len))
    }))
  }

  /// `f` gathers the operands.
  fn test(test: TestSaid, f: impl FnOnce(&mut Made) -> Result<(), Over>) -> Self {
    Self::made(|out| {
      f(out)?;
      let count = out.operands.len() as u32;
      Ok(Said::Test(TestSaid { count, ..test }))
    })
  }

  fn null(on: Subject, negated: bool) -> Self {
    let test = TestSaid::new(on, Op::Null);
    Self::test(TestSaid { negated, ..test }, |_| Ok(()))
  }

  fn bits<K: Scalar>(on: Subject, op: Op, mask: &K::Value, negated: bool) -> Self {
    let test = TestSaid::new(on, op);
    Self::test(TestSaid { negated, ..test }, |out| {
      out.give::<K>(mask, false)
    })
  }

  fn list<S: Compared>(
    on: Subject,
    of: impl IntoIterator<Item = S::Operand>,
    folded: bool,
    negated: bool,
  ) -> Self {
    let of = of.into_iter();
    let test = TestSaid {
      negated,
      folded,
      ..TestSaid::new(on, Op::In)
    };
    Self::test(test, |out| {
      let least = of.size_hint().0;
      cap(least, Limit::Items)?;
      // a single one is measured before anything is asked for
      if least > 1 {
        out.operands.room(least)?
      }
      for (v, n) in of.zip(1..) {
        cap(n, Limit::Items)?;
        out.give::<S>(&v, folded)?
      }
      Ok(())
    })
  }

  fn range<K: Scalar>(on: Subject, low: Bound<&K::Value>, high: Bound<&K::Value>) -> Self {
    let test = TestSaid {
      edges: (low.map(|_| ()), high.map(|_| ())),
      ..TestSaid::new(on, Op::Range)
    };
    Self::test(test, |out| {
      for v in [low, high] {
        if let Bound::Included(v) | Bound::Excluded(v) = v {
          out.give::<K>(v, false)?
        }
      }
      Ok(())
    })
  }

  /// The texts that begin with `p`: from that on, up to the first after all of them.
  fn starts(on: Subject, p: &str, folded: bool) -> Self {
    let next = after(p, folded);
    let high = next.map_or(Bound::Unbounded, |_| Bound::Excluded(()));
    let test = TestSaid {
      folded,
      edges: (Bound::Included(()), high),
      ..TestSaid::new(on, Op::Range)
    };
    Self::test(test, |out| {
      let len = next.map_or(0, |(same, next)| same.len() + next.len_utf8());
      cap(len, Limit::OperandBytes)?;
      out.keep(ValueRef::Text(p), folded)?;
      let Some((same, next)) = next else {
        return Ok(());
      };
      out.put(len, || {
        let mut end = Utf8BytesMut::try_with_capacity(len).map_err(|_| OutOfMemory)?;
        end.push_str(same);
        if folded {
          end.as_mut_str().make_ascii_lowercase()
        }
        // the letter after `@` is `A`, and is not folded
        end.push(next);
        Ok(Given::Value(Operand::Text(end)))
      })
    })
  }

  /// A text that stands in a value, or at its end.
  fn text(on: Subject, op: Op, needle: &str, folded: bool) -> Self {
    let test = TestSaid::new(on, op);
    Self::test(TestSaid { folded, ..test }, |out| {
      out.keep(ValueRef::Text(needle), folded)
    })
  }

  fn group(of: impl IntoIterator<Item = Self>, any: bool) -> Self {
    let mut of = of.into_iter();
    let (first, second) = match (of.next(), of.next()) {
      (Some(one), None) => return one,
      two => two,
    };
    let mut of = first.into_iter().chain(second).chain(of);
    Self::made(|out| {
      match of.try_for_each(|f| out.take(f, any)) {
        // another may hold a limit, and of two reasons that one is said. So the word does not
        // follow from the order of the filters. The cap on nodes ends the search
        Err(Over::Memory) => {
          let rest = of.take(Limit::Nodes.cap() as usize);
          let whys = rest.filter_map(|f| f.0.err());
          return Err(whys.fold(Over::Memory, Over::or));
        }
        done => done?,
      }
      let len = out.nodes.len() as u32;
      Ok(if any {
        Said::Any(AnySaid { len })
      } else {
        Said::All(AllSaid { len })
      })
    })
  }

  fn not(mut self) -> Self {
    let twice = self.0.as_mut().is_ok_and(|made| {
      let last = made.nodes.pop_if(|last| matches!(last, Said::Not(_)));
      last.is_some()
    });
    if twice {
      return self;
    }
    self.closed(|len| Said::Not(NotSaid { len }))
  }

  fn through(self, at: Steps, by: Quant) -> Self {
    self.closed(|len| Said::Through(ThroughSaid { at, by, len }))
  }

  /// There is a visible row.
  fn found(at: Steps) -> Self {
    let by = Quant::Found;
    Self::made(|_| Ok(Said::Through(ThroughSaid { at, by, len: 0 })))
  }
}

/// The first text after all those that begin with `p`: so much of it, and then that letter. `None`:
/// there is none.
fn after(p: &str, folded: bool) -> Option<(&str, char)> {
  let mut chars = p.chars();
  while let Some(last) = chars.next_back() {
    let last = if folded {
      last.to_ascii_lowercase()
    } else {
      last
    };
    let next = match last {
      char::MAX => continue,
      '\u{D7FF}' => '\u{E000}',
      _ => char::from_u32(last as u32 + 1)?,
    };
    return Some((chars.as_str(), next));
  }
  None
}

/// It shows what is asked, and no operand: one may be a secret.
impl fmt::Debug for RawFilter {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match &self.0 {
      Ok(made) => made.fmt(f),
      Err(Over::Limit(limit)) => write!(f, "[too many {limit}]"),
      Err(Over::Memory) => f.write_str("[no memory was left]"),
    }
  }
}

impl fmt::Debug for Made {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let mut out = f.debug_list();
    for n in &self.nodes {
      match n {
        Said::All(AllSaid { len }) => out.entry(&format_args!("All({len})")),
        Said::Any(AnySaid { len }) => out.entry(&format_args!("Any({len})")),
        Said::Not(NotSaid { len }) => out.entry(&format_args!("Not({len})")),
        Said::Through(ThroughSaid { at, by, len }) => {
          out.entry(&format_args!("{by:?}({at:?}, {len})"))
        }
        Said::Test(TestSaid {
          on,
          op,
          negated,
          folded,
          edges,
          first,
          count,
        }) => {
          let not = if *negated { "not " } else { "" };
          let folded = if *folded { ", folded" } else { "" };
          let given = &self.operands[*first as usize..][..*count as usize];
          let edges = if matches!(op, Op::Range) {
            Some(edges)
          } else {
            None
          };
          out.entry(&format_args!(
            "{not}{op:?}({on:?}, {given:?}{folded}{})",
            Within(edges)
          ))
        }
      };
    }
    out.finish()
  }
}

struct Within<'a>(Option<&'a Edges>);

impl fmt::Display for Within<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let Some((low, high)) = self.0 else {
      return Ok(());
    };
    f.write_str(match low {
      Bound::Included(()) => ", from",
      Bound::Excluded(()) => ", above",
      Bound::Unbounded => "",
    })?;
    f.write_str(match high {
      Bound::Included(()) => ", up to",
      Bound::Excluded(()) => ", below",
      Bound::Unbounded => "",
    })
  }
}

impl fmt::Debug for Given {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Value(v) => v.fmt(f),
      Self::Null => f.write_str("Null"),
      Self::Inside => f.write_str("Inside"),
      Self::Unstorable(UnstorableGiven { of, number }) => {
        let known = if number.is_some() { "(..)" } else { "" };
        write!(f, "Unstorable({of}{known})")
      }
    }
  }
}

/// A condition on `E`: an entity's rows, or a collection's elements. Every row it is asked of
/// passes it, fails it, or has a null where it needs a value, and does neither.
///
/// Where no memory is left for it, the filter says so to whoever checks it, and holds nothing else.
/// No operator ends the process, nor does `clone`, and none returns a `Result`.
#[derive(View)]
#[view(view = none, skip(get))]
pub struct Filter<E> {
  /// The filter without its entity.
  #[view(into(vis = pub(crate)))]
  raw: RawFilter,
  of: PhantomData<fn() -> E>,
}

impl<E> From<RawFilter> for Filter<E> {
  fn from(raw: RawFilter) -> Self {
    Self {
      raw,
      of: PhantomData,
    }
  }
}

impl<E> Clone for Filter<E> {
  fn clone(&self) -> Self {
    self.raw.clone().into()
  }
}

impl<E> fmt::Debug for Filter<E> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.raw.fmt(f)
  }
}

impl<E> Filter<E> {
  /// Every row.
  pub fn always() -> Self {
    Self::all([])
  }

  /// No row.
  pub fn never() -> Self {
    Self::any([])
  }

  /// Every one of these. None of them: every row.
  pub fn all(of: impl IntoIterator<Item = Self>) -> Self {
    RawFilter::group(of.into_iter().map(|f| f.raw), false).into()
  }

  /// One of these at least. None of them: no row.
  pub fn any(of: impl IntoIterator<Item = Self>) -> Self {
    RawFilter::group(of.into_iter().map(|f| f.raw), true).into()
  }

  /// This and that.
  pub fn and(self, other: Self) -> Self {
    Self::all([self, other])
  }

  /// This, or that, or both.
  pub fn or(self, other: Self) -> Self {
    Self::any([self, other])
  }

  /// The rows that fail this one. A row that has a null where it needs a value is not among them.
  #[allow(clippy::should_implement_trait)] // it is `!filter`, at the end of a chain
  pub fn not(self) -> Self {
    self.raw.not().into()
  }
}

impl<E> Not for Filter<E> {
  type Output = Self;

  fn not(self) -> Self {
    self.raw.not().into()
  }
}

impl<R, S, N> Path<R, S, N> {
  const fn on(self) -> Subject {
    Subject::Member(self.at())
  }

  /// It is that value.
  pub fn eq(self, v: S::Operand) -> Filter<R>
  where
    S: Compared<Ops: HasEq>,
  {
    self.is_in([v])
  }

  /// It is another value.
  pub fn ne(self, v: S::Operand) -> Filter<R>
  where
    S: Compared<Ops: HasEq>,
  {
    self.not_in([v])
  }

  /// It is one of those values. None of them: no row.
  pub fn is_in(self, of: impl IntoIterator<Item = S::Operand>) -> Filter<R>
  where
    S: Compared<Ops: HasEq>,
  {
    RawFilter::list::<S>(self.on(), of, false, false).into()
  }

  /// It is none of those values. None of them: every row.
  pub fn not_in(self, of: impl IntoIterator<Item = S::Operand>) -> Filter<R>
  where
    S: Compared<Ops: HasEq>,
  {
    RawFilter::list::<S>(self.on(), of, false, true).into()
  }

  /// It is null.
  pub fn is_null(self) -> Filter<R>
  where
    N: CanBeNull,
  {
    RawFilter::null(self.on(), false).into()
  }

  /// It is not null.
  pub fn is_present(self) -> Filter<R>
  where
    N: CanBeNull,
  {
    RawFilter::null(self.on(), true).into()
  }

  /// It is another value, or null.
  pub fn differs_from(self, v: S::Operand) -> Filter<R>
  where
    S: Compared<Ops: HasEq>,
    N: CanBeNull,
  {
    self.ne(v).or(self.is_null())
  }
}

impl<R, K: Scalar, N> Path<R, K, N> {
  /// It lies below.
  pub fn lt(self, v: K::Value) -> Filter<R>
  where
    K::Ops: HasOrd,
  {
    self.lies(Bound::Unbounded, Bound::Excluded(&v))
  }

  /// It lies below, or is that value.
  pub fn le(self, v: K::Value) -> Filter<R>
  where
    K::Ops: HasOrd,
  {
    self.lies(Bound::Unbounded, Bound::Included(&v))
  }

  /// It lies above.
  pub fn gt(self, v: K::Value) -> Filter<R>
  where
    K::Ops: HasOrd,
  {
    self.lies(Bound::Excluded(&v), Bound::Unbounded)
  }

  /// It lies above, or is that value.
  pub fn ge(self, v: K::Value) -> Filter<R>
  where
    K::Ops: HasOrd,
  {
    self.lies(Bound::Included(&v), Bound::Unbounded)
  }

  /// It lies in that range, whose start is in it and whose end is not. One that ends before it
  /// starts is refused where the filter is checked; one that ends where it starts has no row.
  pub fn in_range(self, of: Range<K::Value>) -> Filter<R>
  where
    K::Ops: HasOrd,
  {
    self.lies(Bound::Included(&of.start), Bound::Excluded(&of.end))
  }

  fn lies(self, low: Bound<&K::Value>, high: Bound<&K::Value>) -> Filter<R> {
    RawFilter::range::<K>(self.on(), low, high).into()
  }

  /// Every bit of `mask` is set. No bit in the mask: every value.
  pub fn has_all(self, mask: K::Value) -> Filter<R>
  where
    K::Ops: HasBits,
  {
    self.bits(Op::HasAll, mask, false)
  }

  /// A bit of `mask` is set. No bit in the mask: no value.
  pub fn has_any(self, mask: K::Value) -> Filter<R>
  where
    K::Ops: HasBits,
  {
    self.bits(Op::HasAny, mask, false)
  }

  /// No bit of `mask` is set.
  pub fn has_none(self, mask: K::Value) -> Filter<R>
  where
    K::Ops: HasBits,
  {
    self.bits(Op::HasAny, mask, true)
  }

  fn bits(self, op: Op, mask: K::Value, not: bool) -> Filter<R> {
    RawFilter::bits::<K>(self.on(), op, &mask, not).into()
  }

  /// It begins with that text.
  pub fn starts_with(self, text: &str) -> Filter<R>
  where
    K::Ops: HasText,
  {
    RawFilter::starts(self.on(), text, false).into()
  }

  /// It ends with that text.
  pub fn ends_with(self, text: &str) -> Filter<R>
  where
    K::Ops: HasText,
  {
    RawFilter::text(self.on(), Op::Suffix, text, false).into()
  }

  /// That text stands in it.
  pub fn contains(self, text: &str) -> Filter<R>
  where
    K::Ops: HasText,
  {
    RawFilter::text(self.on(), Op::Infix, text, false).into()
  }

  /// The same member, with `A` to `Z` read as `a` to `z` in it and in what it is compared with.
  pub const fn ascii_ci(self) -> AsciiCi<R, K, N>
  where
    K::Ops: HasText,
  {
    AsciiCi(self)
  }
}

/// A text member whose case is not looked at, `A` to `Z` alone: [`Path::ascii_ci`].
pub struct AsciiCi<R, K, N>(Path<R, K, N>);

marked!(AsciiCi < R, K, N > 0);

impl<R, K: Scalar, N> AsciiCi<R, K, N> {
  /// It is that text.
  pub fn eq(self, v: K::Value) -> Filter<R>
  where
    K::Ops: HasEq,
  {
    self.is_in([v])
  }

  /// It is another text.
  pub fn ne(self, v: K::Value) -> Filter<R>
  where
    K::Ops: HasEq,
  {
    self.not_in([v])
  }

  /// It is one of those texts.
  pub fn is_in(self, of: impl IntoIterator<Item = K::Value>) -> Filter<R>
  where
    K::Ops: HasEq,
  {
    RawFilter::list::<K>(self.0.on(), of, true, false).into()
  }

  /// It is none of those texts.
  pub fn not_in(self, of: impl IntoIterator<Item = K::Value>) -> Filter<R>
  where
    K::Ops: HasEq,
  {
    RawFilter::list::<K>(self.0.on(), of, true, true).into()
  }

  /// It begins with that text.
  pub fn starts_with(self, text: &str) -> Filter<R> {
    RawFilter::starts(self.0.on(), text, true).into()
  }

  /// It ends with that text.
  pub fn ends_with(self, text: &str) -> Filter<R> {
    RawFilter::text(self.0.on(), Op::Suffix, text, true).into()
  }

  /// That text stands in it.
  pub fn contains(self, text: &str) -> Filter<R> {
    RawFilter::text(self.0.on(), Op::Infix, text, true).into()
  }
}

/// A composite that is a stretch from one of its members up to another, the end left out. One
/// whose ends are equal is an instant, and that instant is in it.
pub trait Ranged: Composite {
  /// The codec of both members.
  type Point: Scalar<Ops: HasOrd>;

  /// Where it starts.
  const START: Path<Self, Self::Point, Never>;

  /// Where it ends.
  const END: Path<Self, Self::Point, Never>;
}

type PointOf<C> = <<C as Ranged>::Point as Scalar>::Value;

type End<R, C, N> = Path<R, <C as Ranged>::Point, <N as NullState>::Or<Never>>;

impl<R: Members, C: Ranged, N: NullState> Path<R, Whole<C>, N> {
  /// They share an instant.
  pub fn overlaps(self, with: Range<PointOf<C>>) -> Filter<R>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    self.stretch(&with, |start, end, a, b, instant| {
      let last = if instant {
        Bound::Included(b)
      } else {
        Bound::Excluded(b)
      };
      let runs_on = end.lies(Bound::Excluded(a), Bound::Unbounded);
      let begins = start.lies(Bound::Included(a), Bound::Unbounded);
      start.lies(Bound::Unbounded, last).and(runs_on.or(begins))
    })
  }

  /// It has all of that range in it.
  pub fn encloses(self, other: Range<PointOf<C>>) -> Filter<R>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    self.stretch(&other, |start, end, a, b, instant| {
      let begins = start.lies(Bound::Unbounded, Bound::Included(a));
      if instant {
        let at = start.lies(Bound::Included(a), Bound::Unbounded);
        begins.and(end.lies(Bound::Excluded(a), Bound::Unbounded).or(at))
      } else {
        begins.and(end.lies(Bound::Included(b), Bound::Unbounded))
      }
    })
  }

  /// That range has all of it.
  pub fn enclosed_by(self, other: Range<PointOf<C>>) -> Filter<R>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    self.stretch(&other, |start, end, a, b, instant| {
      let last = if instant {
        Bound::Unbounded
      } else {
        Bound::Excluded(b)
      };
      start
        .lies(Bound::Included(a), last)
        .and(end.lies(Bound::Unbounded, Bound::Included(b)))
    })
  }

  /// `f` has both members, both ends of the operand, and whether that is an instant. An operand that
  /// ends before it starts becomes a range on the start, for whoever checks the filter to refuse.
  fn stretch(
    self,
    of: &Range<PointOf<C>>,
    f: impl FnOnce(End<R, C, N>, End<R, C, N>, &PointOf<C>, &PointOf<C>, bool) -> Filter<R>,
  ) -> Filter<R>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    let (start, end) = (self.then(C::START), self.then(C::END));
    let [a, b]: [ValueRef<'_>; 2] = [&of.start, &of.end].map(|v| C::Point::lower(v).into());
    match a.partial_cmp(&b) {
      Some(Ordering::Less) => f(start, end, &of.start, &of.end, false),
      Some(Ordering::Equal) => f(start, end, &of.start, &of.end, true),
      _ => start.lies(Bound::Included(&of.start), Bound::Excluded(&of.end)),
    }
  }
}

impl<R: Members, S: Shape, O, N> Path<R, List<S, O>, N> {
  /// An element meets the condition.
  pub fn any(self, p: Filter<S::About>) -> Filter<R>
  where
    S::Guarding: ReachedFrom<R::Guarding>,
  {
    p.raw.through(self.at(), Quant::Any).into()
  }

  /// Every element meets it. It holds where there is none.
  pub fn all(self, p: Filter<S::About>) -> Filter<R>
  where
    S::Guarding: ReachedFrom<R::Guarding>,
  {
    p.raw.through(self.at(), Quant::All).into()
  }

  /// No element meets it.
  pub fn none(self, p: Filter<S::About>) -> Filter<R>
  where
    S::Guarding: ReachedFrom<R::Guarding>,
  {
    self.any(p).not()
  }

  /// It has no element.
  pub fn is_empty(self) -> Filter<R> {
    let any = Filter::<S>::always().raw.through(self.at(), Quant::Any);
    any.not().into()
  }

  /// How many elements it has, a null one counted.
  pub const fn count(self) -> Count<R> {
    Count {
      at: self.at(),
      of: PhantomData,
    }
  }

  /// That value is among them.
  pub fn has(self, v: <S::Core as Compared>::Operand) -> Filter<R>
  where
    S::Core: Compared<Ops: HasEq>,
  {
    self.has_any([v])
  }

  /// Each of those values is among them. No value: every row.
  pub fn has_all(self, of: impl IntoIterator<Item = <S::Core as Compared>::Operand>) -> Filter<R>
  where
    S::Core: Compared<Ops: HasEq>,
  {
    Filter::all(of.into_iter().map(|v| self.has(v)))
  }

  /// One of those values is among them.
  pub fn has_any(self, of: impl IntoIterator<Item = <S::Core as Compared>::Operand>) -> Filter<R>
  where
    S::Core: Compared<Ops: HasEq>,
  {
    let on = Subject::Member(Steps::NONE);
    let one = RawFilter::list::<S::Core>(on, of, false, false);
    one.through(self.at(), Quant::Any).into()
  }

  /// Every element is one of those values.
  pub fn within_set(self, of: impl IntoIterator<Item = <S::Core as Compared>::Operand>) -> Filter<R>
  where
    S::Core: Compared<Ops: HasEq>,
  {
    let on = Subject::Member(Steps::NONE);
    let one = RawFilter::list::<S::Core>(on, of, false, false);
    one.through(self.at(), Quant::All).into()
  }
}

/// How many elements a collection has, or how many visible rows a relation leads to. A collection
/// that is null has no number, and no order goes by one.
pub struct Count<R> {
  at: Steps,
  of: PhantomData<fn() -> R>,
}

marked!(Count<R> at);

impl<R> Count<R> {
  /// They are so many.
  pub fn eq(self, n: u64) -> Filter<R> {
    self.is_in([n])
  }

  /// They are not so many.
  pub fn ne(self, n: u64) -> Filter<R> {
    self.not_in([n])
  }

  /// They are as many as one of those says.
  pub fn is_in(self, of: impl IntoIterator<Item = u64>) -> Filter<R> {
    self.is(RawFilter::list::<u64>(Subject::Count, of, false, false))
  }

  /// They are as many as none of those says.
  pub fn not_in(self, of: impl IntoIterator<Item = u64>) -> Filter<R> {
    self.is(RawFilter::list::<u64>(Subject::Count, of, false, true))
  }

  /// They are fewer.
  pub fn lt(self, n: u64) -> Filter<R> {
    self.lies(Bound::Unbounded, Bound::Excluded(&n))
  }

  /// They are fewer, or so many.
  pub fn le(self, n: u64) -> Filter<R> {
    self.lies(Bound::Unbounded, Bound::Included(&n))
  }

  /// They are more.
  pub fn gt(self, n: u64) -> Filter<R> {
    self.lies(Bound::Excluded(&n), Bound::Unbounded)
  }

  /// They are more, or so many.
  pub fn ge(self, n: u64) -> Filter<R> {
    self.lies(Bound::Included(&n), Bound::Unbounded)
  }

  fn lies(self, low: Bound<&u64>, high: Bound<&u64>) -> Filter<R> {
    self.is(RawFilter::range::<u64>(Subject::Count, low, high))
  }

  fn is(self, test: RawFilter) -> Filter<R> {
    test.through(self.at, Quant::Count).into()
  }
}

impl<S, T, A> Link<S, T, A> {
  fn through(self, p: RawFilter, by: Quant) -> Filter<S> {
    p.through(self.at(), by).into()
  }

  /// There is a visible row, and it meets the condition. Under `not` there is one that fails it.
  pub fn is(self, p: Filter<T>) -> Filter<S>
  where
    A: ToOne,
  {
    self.through(p.raw, Quant::Is)
  }

  /// There is a visible row.
  pub fn is_found(self) -> Filter<S>
  where
    A: ToOne,
  {
    RawFilter::found(self.at()).into()
  }

  /// On to a member of the row there. It is null where no visible row is.
  ///
  /// It panics, and so a constant does not compile, where a path gets more than eight steps.
  pub const fn then<K, N>(self, to: Path<T, K, N>) -> Path<S, K, Far>
  where
    A: ToOne,
  {
    Path::over(self.at().then(to.at()))
  }

  /// A visible row meets the condition.
  pub fn any(self, p: Filter<T>) -> Filter<S>
  where
    A: ToMany,
  {
    self.through(p.raw, Quant::Any)
  }

  /// Every visible row meets it. It holds where there is none.
  pub fn all(self, p: Filter<T>) -> Filter<S>
  where
    A: ToMany,
  {
    self.through(p.raw, Quant::All)
  }

  /// No visible row meets it.
  pub fn none(self, p: Filter<T>) -> Filter<S>
  where
    A: ToMany,
  {
    self.any(p).not()
  }

  /// There is no visible row.
  pub fn is_empty(self) -> Filter<S>
  where
    A: ToMany,
  {
    self.any(Filter::always()).not()
  }

  /// How many visible rows there are.
  pub const fn count(self) -> Count<S>
  where
    A: ToMany,
  {
    Count {
      at: self.at(),
      of: PhantomData,
    }
  }
}

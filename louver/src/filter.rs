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
  path::{CanBeNull, Far, Heap, Never, NullState, Path, Steps, marked},
  shape::{Compared, List, Shape},
};
use core::{
  cmp::Ordering,
  fmt,
  marker::PhantomData,
  ops::{Bound, Not, Range},
};
use packvec::Utf8BytesMut;
use std::{
  alloc::{Allocator, Global},
  vec::Vec,
};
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
pub(crate) enum Given<A: Allocator = Global> {
  Value(Operand<A>),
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

impl<A: Allocator> Given<A> {
  fn copy_in<B: Allocator + Clone>(&self, alloc: &B) -> Result<Given<B>, OutOfMemory> {
    Ok(match self {
      Self::Value(v) => Given::Value(v.copy_in(alloc)?),
      Self::Null => Given::Null,
      Self::Inside => Given::Inside,
      Self::Unstorable(v) => Given::Unstorable(UnstorableGiven {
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

  /// One value has several parts: where the memory ends at the first, the next is measured
  /// nevertheless.
  fn both(first: Result<(), Self>, next: impl FnOnce() -> Result<(), Self>) -> Result<(), Self> {
    match first {
      Ok(()) => next(),
      Err(Self::Limit(_)) => first,
      Err(Self::Memory) => next().and(first),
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

/// Counts on from `n`, where the memory ended at the last of those: too many are too many whatever
/// memory there is. It reads one past the cap at most.
pub(crate) fn counted(rest: impl Iterator, n: usize, limit: Limit) -> Result<(), Over> {
  let most = (limit.cap() as usize + 1).saturating_sub(n);
  cap(n + rest.take(most).count(), limit)
}

/// How many bytes that has, if it may be an operand. It is asked before the value is copied, and
/// before it is compared with another: both are work that grows with it.
pub(crate) fn measured(v: ValueRef<'_>) -> Result<usize, Over> {
  let len = Operand::len_of(v);
  if let ValueRef::Number(_) = v {
    cap(len, Limit::NumberBytes)?
  }
  cap(len, Limit::OperandBytes)?;
  Ok(len)
}

/// A filter without its entity, or why it was not made: then nothing of it is left, for whoever
/// checks it. Trusted code meets no panic, and no filter that was cut.
pub struct RawFilter<A: Allocator = Global>(Result<Made<A>, Over>);

/// A filter that was made. It has a node at least, for every row is an [`All`](Said::All) of none:
/// a list without one is no filter, and never every row.
pub(crate) struct Made<A: Allocator = Global> {
  nodes: Vec<Said, A>,
  operands: Vec<Given<A>, A>,
  bytes: usize,
}

const _: () = assert!(size_of::<Said>() <= 40, "a filter is a list of these");

impl<A: Allocator + Clone> Made<A> {
  /// The memory in which it lies.
  pub(crate) fn alloc(&self) -> A {
    self.nodes.allocator().clone()
  }

  /// Closed by that node, which stands behind all the others.
  fn closed(mut self, last: Said) -> Result<Self, Over> {
    cap(self.nodes.len() + 1, Limit::Nodes)?;
    self.nodes.give(last)?;
    Ok(self)
  }

  /// The same in another memory.
  pub(crate) fn copy_in<B: Allocator + Clone>(&self, alloc: &B) -> Result<Made<B>, OutOfMemory> {
    Ok(Made {
      nodes: copied(&self.nodes, |node| Ok(*node), alloc)?,
      operands: copied(&self.operands, |v| v.copy_in(alloc), alloc)?,
      bytes: self.bytes,
    })
  }

  /// This and that.
  pub(crate) fn and(self, more: Self) -> Result<Self, Over> {
    RawFilter(Ok(self)).with(RawFilter(Ok(more)), false).0
  }

  /// Puts in an operand of so many bytes. It is made once they are allowed.
  fn put(
    &mut self,
    len: usize,
    make: impl FnOnce() -> Result<Given<A>, OutOfMemory>,
  ) -> Result<(), Over> {
    cap(len, Limit::OperandBytes)?;
    cap(self.bytes + len, Limit::Bytes)?;
    cap(self.operands.len() + 1, Limit::Operands)?;
    self.bytes += len;
    Ok(self.operands.give(make()?)?)
  }

  fn keep(&mut self, v: ValueRef<'_>, folded: bool) -> Result<(), Over> {
    let (len, alloc) = (measured(v)?, self.alloc());
    self.put(len, || {
      let mut v = Operand::keep(v, &alloc)?;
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
      given = Over::both(given, || match v {
        Cell::Value(v) => match m.lacks_form(v) {
          None => self.keep(v, false),
          Some(of) => self.put(0, || {
            Ok(Given::Unstorable(UnstorableGiven { of, number: None }))
          }),
        },
        Cell::Row(_) => self.put(0, || Ok(Given::Inside)),
        Cell::Null | Cell::List => self.put(0, || Ok(Given::Null)),
      });
      !matches!(given, Err(Over::Limit(_))) && matches!(v, Cell::Row(_))
    });
    if !fits {
      return Err(Over::Limit(Limit::Steps));
    }
    given
  }

  /// Adds the nodes of another; those of a group of this sort stand for the group. One node more
  /// closes the group that is made, and is counted here, before there is memory for these.
  fn take(&mut self, more: RawFilter<A>, any: bool) -> Result<(), Over> {
    let mut more = more.0?;
    more.nodes.pop_if(|last| match last {
      Said::Any(_) => any,
      Said::All(_) => !any,
      _ => false,
    });
    let (before, bytes) = (self.operands.len(), self.bytes + more.bytes);
    cap(self.nodes.len() + more.nodes.len() + 1, Limit::Nodes)?;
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
impl<A: Allocator + Clone> Clone for RawFilter<A> {
  fn clone(&self) -> Self {
    match &self.0 {
      Ok(made) => self.copy_in(&made.alloc()),
      Err(over) => Self(Err(*over)),
    }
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

impl<A: Allocator + Clone> RawFilter<A> {
  /// The filter, or why it was not made. There is no other way to what it says.
  pub(crate) fn into_made(self) -> Result<Made<A>, Over> {
    self.0
  }

  /// The same in another memory.
  fn copy_in<B: Allocator + Clone>(&self, alloc: &B) -> RawFilter<B> {
    RawFilter(match &self.0 {
      Ok(made) => made.copy_in(alloc).map_err(Over::from),
      Err(over) => Err(*over),
    })
  }

  /// This and another.
  fn with(self, other: Self, any: bool) -> Self {
    // whichever: a group asks it only where it has no filter
    let alloc = match (&self.0, &other.0) {
      (Ok(made), _) | (_, Ok(made)) => made.alloc(),
      (Err(a), Err(b)) => return Self(Err(a.or(*b))),
    };
    Self::group([self, other], any, alloc)
  }

  /// `f` gathers all but the last node, and gives that one.
  fn made(alloc: A, f: impl FnOnce(&mut Made<A>) -> Result<Said, Over>) -> Self {
    let mut out = Made {
      nodes: Vec::new_in(alloc.clone()),
      operands: Vec::new_in(alloc),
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
  fn test(test: TestSaid, alloc: A, f: impl FnOnce(&mut Made<A>) -> Result<(), Over>) -> Self {
    Self::made(alloc, |out| {
      f(out)?;
      let count = out.operands.len() as u32;
      Ok(Said::Test(TestSaid { count, ..test }))
    })
  }

  fn null(on: Subject, negated: bool, alloc: A) -> Self {
    let test = TestSaid::new(on, Op::Null);
    Self::test(TestSaid { negated, ..test }, alloc, |_| Ok(()))
  }

  fn bits<K: Scalar>(on: Subject, op: Op, mask: &K::Value, negated: bool, alloc: A) -> Self {
    let test = TestSaid::new(on, op);
    Self::test(TestSaid { negated, ..test }, alloc, |out| {
      out.give::<K>(mask, false)
    })
  }

  fn list<S: Compared>(
    on: Subject,
    of: impl IntoIterator<Item = S::Operand>,
    folded: bool,
    negated: bool,
    alloc: A,
  ) -> Self {
    let (mut of, mut n) = (of.into_iter(), 0);
    let test = TestSaid {
      negated,
      folded,
      ..TestSaid::new(on, Op::In)
    };
    Self::test(test, alloc, |out| {
      let least = of.size_hint().0;
      cap(least, Limit::Items)?;
      // a single one is measured before anything is asked for
      let room = match least {
        0 | 1 => Ok(()),
        _ => out.operands.room(least).map_err(Over::from),
      };
      let done = room.and_then(|()| {
        of.try_for_each(|v| {
          n += 1;
          cap(n, Limit::Items)?;
          out.give::<S>(&v, folded)
        })
      });
      if let Err(Over::Memory) = done {
        counted(of, n, Limit::Items)?
      }
      done
    })
  }

  fn range<K: Scalar>(
    on: Subject,
    low: Bound<&K::Value>,
    high: Bound<&K::Value>,
    alloc: A,
  ) -> Self {
    let test = TestSaid {
      edges: (low.map(|_| ()), high.map(|_| ())),
      ..TestSaid::new(on, Op::Range)
    };
    Self::test(test, alloc, |out| {
      let mut given = Ok(());
      for v in [low, high] {
        if let Bound::Included(v) | Bound::Excluded(v) = v {
          given = Over::both(given, || out.give::<K>(v, false))
        }
      }
      given
    })
  }

  /// The texts that begin with `p`: from that on, up to the first after all of them.
  fn starts(on: Subject, p: &str, folded: bool, alloc: A) -> Self {
    let next = after(p, folded);
    let high = next.map_or(Bound::Unbounded, |_| Bound::Excluded(()));
    let test = TestSaid {
      folded,
      edges: (Bound::Included(()), high),
      ..TestSaid::new(on, Op::Range)
    };
    Self::test(test, alloc.clone(), |out| {
      let len = next.map_or(0, |(same, next)| same.len() + next.len_utf8());
      cap(len, Limit::OperandBytes)?;
      out.keep(ValueRef::Text(p), folded)?;
      let Some((same, next)) = next else {
        return Ok(());
      };
      out.put(len, || {
        let end = Utf8BytesMut::try_with_capacity_in(len, alloc);
        let mut end = end.map_err(|_| OutOfMemory)?;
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
  fn text(on: Subject, op: Op, needle: &str, folded: bool, alloc: A) -> Self {
    let test = TestSaid::new(on, op);
    Self::test(TestSaid { folded, ..test }, alloc, |out| {
      out.keep(ValueRef::Text(needle), folded)
    })
  }

  fn group(of: impl IntoIterator<Item = Self>, any: bool, alloc: A) -> Self {
    let mut of = of.into_iter().fuse();
    let (first, second) = match (of.next(), of.next()) {
      (Some(one), None) => return one,
      two => two,
    };
    let mut of = first.into_iter().chain(second).chain(of);
    Self::made(alloc, |out| {
      // one that leaves no node here is counted too, or a list of such had no end
      let mut n = 0;
      match of.try_for_each(|f| {
        n += 1;
        cap(n, Limit::Nodes)?;
        out.take(f, any)
      }) {
        // another may hold a limit, or they are too many, and of two reasons a limit is said. So the
        // word does not follow from the order of the filters
        Err(Over::Memory) => {
          let mut why = Over::Memory;
          let rest = of.inspect(|f| {
            if let Err(over) = f.0 {
              why = why.or(over)
            }
          });
          let many = counted(rest, n, Limit::Nodes);
          return Err(many.err().map_or(why, |many| why.or(many)));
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
  fn found(at: Steps, alloc: A) -> Self {
    let by = Quant::Found;
    Self::made(alloc, |_| Ok(Said::Through(ThroughSaid { at, by, len: 0 })))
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
impl<A: Allocator> fmt::Debug for RawFilter<A> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match &self.0 {
      Ok(made) => made.fmt(f),
      Err(Over::Limit(limit)) => write!(f, "[too many {limit}]"),
      Err(Over::Memory) => f.write_str("[no memory was left]"),
    }
  }
}

impl<A: Allocator> fmt::Debug for Made<A> {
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

impl<A: Allocator> fmt::Debug for Given<A> {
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
/// It lies in the memory of `A`. Where that has no room left, the filter says so to whoever checks
/// it, and holds nothing else: no operator ends the process, nor does `clone`, and none returns a
/// `Result`.
#[derive(View)]
#[view(view = none, skip(get))]
pub struct Filter<E, A: Allocator = Global> {
  /// The filter without its entity.
  #[view(into(vis = pub(crate)))]
  raw: RawFilter<A>,
  of: PhantomData<fn() -> E>,
}

impl<E, A: Allocator> From<RawFilter<A>> for Filter<E, A> {
  fn from(raw: RawFilter<A>) -> Self {
    Self {
      raw,
      of: PhantomData,
    }
  }
}

impl<E, A: Allocator + Clone> Clone for Filter<E, A> {
  fn clone(&self) -> Self {
    self.raw.clone().into()
  }
}

impl<E, A: Allocator> fmt::Debug for Filter<E, A> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.raw.fmt(f)
  }
}

impl<E> Filter<E> {
  /// Every row.
  pub fn always() -> Self {
    Self::always_in(Global)
  }

  /// No row.
  pub fn never() -> Self {
    Self::never_in(Global)
  }

  /// Every one of these. None of them: every row. More than the cap of [`Limit::Nodes`] are refused,
  /// and of those that are too many one is read.
  pub fn all(of: impl IntoIterator<Item = Self>) -> Self {
    Self::all_in(of, Global)
  }

  /// One of these at least. None of them: no row. No more of them than for [`all`](Self::all).
  pub fn any(of: impl IntoIterator<Item = Self>) -> Self {
    Self::any_in(of, Global)
  }
}

impl<E, A: Allocator + Clone> Filter<E, A> {
  /// Every row, said in that memory.
  pub fn always_in(alloc: A) -> Self {
    Self::all_in([], alloc)
  }

  /// No row, said in that memory.
  pub fn never_in(alloc: A) -> Self {
    Self::any_in([], alloc)
  }

  /// Every one of these, as [`all`](Filter::all). What they lie in is asked for more room, and
  /// `alloc` only where there are none.
  pub fn all_in(of: impl IntoIterator<Item = Self>, alloc: A) -> Self {
    RawFilter::group(of.into_iter().map(|f| f.raw), false, alloc).into()
  }

  /// One of these at least, as [`any`](Filter::any), and for memory as [`all_in`](Self::all_in).
  pub fn any_in(of: impl IntoIterator<Item = Self>, alloc: A) -> Self {
    RawFilter::group(of.into_iter().map(|f| f.raw), true, alloc).into()
  }

  /// The same filter in another memory.
  pub fn copy_in<B: Allocator + Clone>(&self, alloc: B) -> Filter<E, B> {
    self.raw.copy_in(&alloc).into()
  }

  /// This and that.
  pub fn and(self, other: Self) -> Self {
    self.raw.with(other.raw, false).into()
  }

  /// This, or that, or both.
  pub fn or(self, other: Self) -> Self {
    self.raw.with(other.raw, true).into()
  }

  /// The rows that fail this one. A row that has a null where it needs a value is not among them.
  #[allow(clippy::should_implement_trait)] // it is `!filter`, at the end of a chain
  pub fn not(self) -> Self {
    self.raw.not().into()
  }
}

impl<E, A: Allocator + Clone> Not for Filter<E, A> {
  type Output = Self;

  fn not(self) -> Self {
    self.raw.not().into()
  }
}

impl<R, S, N, A: Allocator + Clone> Path<R, S, N, A> {
  fn on(&self) -> Subject {
    Subject::Member(self.at())
  }

  /// It is that value.
  pub fn eq(self, v: S::Operand) -> Filter<R, A>
  where
    S: Compared<Ops: HasEq>,
  {
    self.is_in([v])
  }

  /// It is another value.
  pub fn ne(self, v: S::Operand) -> Filter<R, A>
  where
    S: Compared<Ops: HasEq>,
  {
    self.not_in([v])
  }

  /// It is one of those values. None of them: no row.
  pub fn is_in(self, of: impl IntoIterator<Item = S::Operand>) -> Filter<R, A>
  where
    S: Compared<Ops: HasEq>,
  {
    RawFilter::list::<S>(self.on(), of, false, false, self.into_alloc()).into()
  }

  /// It is none of those values. None of them: every row.
  pub fn not_in(self, of: impl IntoIterator<Item = S::Operand>) -> Filter<R, A>
  where
    S: Compared<Ops: HasEq>,
  {
    RawFilter::list::<S>(self.on(), of, false, true, self.into_alloc()).into()
  }

  /// It is null.
  pub fn is_null(self) -> Filter<R, A>
  where
    N: CanBeNull,
  {
    RawFilter::null(self.on(), false, self.into_alloc()).into()
  }

  /// It is not null.
  pub fn is_present(self) -> Filter<R, A>
  where
    N: CanBeNull,
  {
    RawFilter::null(self.on(), true, self.into_alloc()).into()
  }

  /// It is another value, or null.
  pub fn differs_from(self, v: S::Operand) -> Filter<R, A>
  where
    S: Compared<Ops: HasEq>,
    N: CanBeNull,
  {
    self.clone().ne(v).or(self.is_null())
  }
}

impl<R, K: Scalar, N, A: Allocator + Clone> Path<R, K, N, A> {
  /// It lies below.
  pub fn lt(self, v: K::Value) -> Filter<R, A>
  where
    K::Ops: HasOrd,
  {
    self.lies(Bound::Unbounded, Bound::Excluded(&v))
  }

  /// It lies below, or is that value.
  pub fn le(self, v: K::Value) -> Filter<R, A>
  where
    K::Ops: HasOrd,
  {
    self.lies(Bound::Unbounded, Bound::Included(&v))
  }

  /// It lies above.
  pub fn gt(self, v: K::Value) -> Filter<R, A>
  where
    K::Ops: HasOrd,
  {
    self.lies(Bound::Excluded(&v), Bound::Unbounded)
  }

  /// It lies above, or is that value.
  pub fn ge(self, v: K::Value) -> Filter<R, A>
  where
    K::Ops: HasOrd,
  {
    self.lies(Bound::Included(&v), Bound::Unbounded)
  }

  /// It lies in that range, whose start is in it and whose end is not. One that ends before it
  /// starts is refused where the filter is checked; one that ends where it starts has no row.
  pub fn in_range(self, of: Range<K::Value>) -> Filter<R, A>
  where
    K::Ops: HasOrd,
  {
    self.lies(Bound::Included(&of.start), Bound::Excluded(&of.end))
  }

  fn lies(self, low: Bound<&K::Value>, high: Bound<&K::Value>) -> Filter<R, A> {
    RawFilter::range::<K>(self.on(), low, high, self.into_alloc()).into()
  }

  /// Every bit of `mask` is set. No bit in the mask: every value.
  pub fn has_all(self, mask: K::Value) -> Filter<R, A>
  where
    K::Ops: HasBits,
  {
    self.bits(Op::HasAll, mask, false)
  }

  /// A bit of `mask` is set. No bit in the mask: no value.
  pub fn has_any(self, mask: K::Value) -> Filter<R, A>
  where
    K::Ops: HasBits,
  {
    self.bits(Op::HasAny, mask, false)
  }

  /// No bit of `mask` is set.
  pub fn has_none(self, mask: K::Value) -> Filter<R, A>
  where
    K::Ops: HasBits,
  {
    self.bits(Op::HasAny, mask, true)
  }

  fn bits(self, op: Op, mask: K::Value, not: bool) -> Filter<R, A> {
    RawFilter::bits::<K>(self.on(), op, &mask, not, self.into_alloc()).into()
  }

  /// It begins with that text.
  pub fn starts_with(self, text: &str) -> Filter<R, A>
  where
    K::Ops: HasText,
  {
    RawFilter::starts(self.on(), text, false, self.into_alloc()).into()
  }

  /// It ends with that text.
  pub fn ends_with(self, text: &str) -> Filter<R, A>
  where
    K::Ops: HasText,
  {
    RawFilter::text(self.on(), Op::Suffix, text, false, self.into_alloc()).into()
  }

  /// That text stands in it.
  pub fn contains(self, text: &str) -> Filter<R, A>
  where
    K::Ops: HasText,
  {
    RawFilter::text(self.on(), Op::Infix, text, false, self.into_alloc()).into()
  }

  /// The same member, with `A` to `Z` read as `a` to `z` in it and in what it is compared with.
  pub const fn ascii_ci(self) -> AsciiCi<R, K, N, A>
  where
    K::Ops: HasText,
  {
    AsciiCi(self)
  }
}

/// A text member whose case is not looked at, `A` to `Z` alone: [`Path::ascii_ci`].
pub struct AsciiCi<R, K, N, A = Heap>(Path<R, K, N, A>);

impl<R, K, N, A: Clone> Clone for AsciiCi<R, K, N, A> {
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<R, K, N, A: Copy> Copy for AsciiCi<R, K, N, A> {}

marked!(@debug AsciiCi<R, K, N, A> 0);

impl<R, K: Scalar, N, A: Allocator + Clone> AsciiCi<R, K, N, A> {
  /// It is that text.
  pub fn eq(self, v: K::Value) -> Filter<R, A>
  where
    K::Ops: HasEq,
  {
    self.is_in([v])
  }

  /// It is another text.
  pub fn ne(self, v: K::Value) -> Filter<R, A>
  where
    K::Ops: HasEq,
  {
    self.not_in([v])
  }

  /// It is one of those texts.
  pub fn is_in(self, of: impl IntoIterator<Item = K::Value>) -> Filter<R, A>
  where
    K::Ops: HasEq,
  {
    RawFilter::list::<K>(self.0.on(), of, true, false, self.0.into_alloc()).into()
  }

  /// It is none of those texts.
  pub fn not_in(self, of: impl IntoIterator<Item = K::Value>) -> Filter<R, A>
  where
    K::Ops: HasEq,
  {
    RawFilter::list::<K>(self.0.on(), of, true, true, self.0.into_alloc()).into()
  }

  /// It begins with that text.
  pub fn starts_with(self, text: &str) -> Filter<R, A> {
    RawFilter::starts(self.0.on(), text, true, self.0.into_alloc()).into()
  }

  /// It ends with that text.
  pub fn ends_with(self, text: &str) -> Filter<R, A> {
    RawFilter::text(self.0.on(), Op::Suffix, text, true, self.0.into_alloc()).into()
  }

  /// That text stands in it.
  pub fn contains(self, text: &str) -> Filter<R, A> {
    RawFilter::text(self.0.on(), Op::Infix, text, true, self.0.into_alloc()).into()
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

impl<R: Members, C: Ranged, N: NullState, A: Allocator + Clone> Path<R, Whole<C>, N, A> {
  /// They share an instant.
  pub fn overlaps(self, with: Range<PointOf<C>>) -> Filter<R, A>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    self.overlapping::<C, C::Point>(&with)
  }

  /// It has all of that range in it.
  pub fn encloses(self, other: Range<PointOf<C>>) -> Filter<R, A>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    self.enclosing::<C, C::Point>(&other)
  }

  /// That range has all of it.
  pub fn enclosed_by(self, other: Range<PointOf<C>>) -> Filter<R, A>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    self.enclosed::<C, C::Point>(&other)
  }
}

/// An end of a stretch, whose operands are values of `P`.
type End<R, P, N, A> = Path<R, P, <N as NullState>::Or<Never>, A>;

/// The operators on a stretch `C` that stands at this path, by ends that are values of `P`: of its
/// own points, or only borrowed.
impl<R: Members, S, N: NullState, A: Allocator + Clone> Path<R, S, N, A> {
  /// They share an instant.
  pub(crate) fn overlapping<C: Ranged, P: Scalar>(self, with: &Range<P::Value>) -> Filter<R, A>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    self.stretch::<C, P>(with, |start, end, a, b, instant| {
      let last = if instant {
        Bound::Included(b)
      } else {
        Bound::Excluded(b)
      };
      let runs_on = end.lies(Bound::Excluded(a), Bound::Unbounded);
      let begins = start.clone().lies(Bound::Included(a), Bound::Unbounded);
      start.lies(Bound::Unbounded, last).and(runs_on.or(begins))
    })
  }

  /// It has all of that range in it.
  pub(crate) fn enclosing<C: Ranged, P: Scalar>(self, other: &Range<P::Value>) -> Filter<R, A>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    self.stretch::<C, P>(other, |start, end, a, b, instant| {
      let begins = start.clone().lies(Bound::Unbounded, Bound::Included(a));
      if instant {
        let at = start.lies(Bound::Included(a), Bound::Unbounded);
        begins.and(end.lies(Bound::Excluded(a), Bound::Unbounded).or(at))
      } else {
        begins.and(end.lies(Bound::Included(b), Bound::Unbounded))
      }
    })
  }

  /// That range has all of it.
  pub(crate) fn enclosed<C: Ranged, P: Scalar>(self, other: &Range<P::Value>) -> Filter<R, A>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    self.stretch::<C, P>(other, |start, end, a, b, instant| {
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
  /// The ends are a step beyond this path, and may be one too many.
  fn stretch<C: Ranged, P: Scalar>(
    self,
    of: &Range<P::Value>,
    f: impl FnOnce(End<R, P, N, A>, End<R, P, N, A>, &P::Value, &P::Value, bool) -> Filter<R, A>,
  ) -> Filter<R, A>
  where
    C::Guarding: ReachedFrom<R::Guarding>,
  {
    let edge = |to: Steps| {
      let at = self.at().join(to)?;
      Some(Path::over_in(at, self.clone().into_alloc()))
    };
    let (Some(start), Some(end)) = (edge(C::START.at()), edge(C::END.at())) else {
      return RawFilter(Err(Over::Limit(Limit::Steps))).into();
    };
    let [a, b]: [ValueRef<'_>; 2] = [&of.start, &of.end].map(|v| P::lower(v).into());
    if let Err(over) = measured(a).and(measured(b)) {
      return RawFilter(Err(over)).into();
    }
    match a.partial_cmp(&b) {
      Some(Ordering::Less) => f(start, end, &of.start, &of.end, false),
      Some(Ordering::Equal) => f(start, end, &of.start, &of.end, true),
      _ => start.lies(Bound::Included(&of.start), Bound::Excluded(&of.end)),
    }
  }
}

impl<R: Members, S: Shape, O, N, A: Allocator + Clone> Path<R, List<S, O>, N, A> {
  /// An element meets the condition.
  pub fn any<B: Allocator + Clone>(self, p: Filter<S::About, B>) -> Filter<R, B>
  where
    S::Guarding: ReachedFrom<R::Guarding>,
  {
    p.raw.through(self.at(), Quant::Any).into()
  }

  /// Every element meets it. It holds where there is none.
  pub fn all<B: Allocator + Clone>(self, p: Filter<S::About, B>) -> Filter<R, B>
  where
    S::Guarding: ReachedFrom<R::Guarding>,
  {
    p.raw.through(self.at(), Quant::All).into()
  }

  /// No element meets it.
  pub fn none<B: Allocator + Clone>(self, p: Filter<S::About, B>) -> Filter<R, B>
  where
    S::Guarding: ReachedFrom<R::Guarding>,
  {
    self.any(p).not()
  }

  /// It has no element.
  pub fn is_empty(self) -> Filter<R, A> {
    let at = self.at();
    let any = Filter::<S, A>::always_in(self.into_alloc())
      .raw
      .through(at, Quant::Any);
    any.not().into()
  }

  /// How many elements it has, a null one counted.
  pub fn count(self) -> Count<R, A> {
    Count {
      at: self.at(),
      alloc: self.into_alloc(),
      of: PhantomData,
    }
  }

  /// That value is among them.
  pub fn has(self, v: <S::Core as Compared>::Operand) -> Filter<R, A>
  where
    S::Core: Compared<Ops: HasEq>,
  {
    self.has_any([v])
  }

  /// Each of those values is among them. No value: every row.
  pub fn has_all(self, of: impl IntoIterator<Item = <S::Core as Compared>::Operand>) -> Filter<R, A>
  where
    S::Core: Compared<Ops: HasEq>,
  {
    let alloc = self.clone().into_alloc();
    Filter::all_in(of.into_iter().map(|v| self.clone().has(v)), alloc)
  }

  /// One of those values is among them.
  pub fn has_any(self, of: impl IntoIterator<Item = <S::Core as Compared>::Operand>) -> Filter<R, A>
  where
    S::Core: Compared<Ops: HasEq>,
  {
    let on = Subject::Member(Steps::NONE);
    let at = self.at();
    let one = RawFilter::list::<S::Core>(on, of, false, false, self.into_alloc());
    one.through(at, Quant::Any).into()
  }

  /// Every element is one of those values.
  pub fn within_set(
    self,
    of: impl IntoIterator<Item = <S::Core as Compared>::Operand>,
  ) -> Filter<R, A>
  where
    S::Core: Compared<Ops: HasEq>,
  {
    let on = Subject::Member(Steps::NONE);
    let at = self.at();
    let one = RawFilter::list::<S::Core>(on, of, false, false, self.into_alloc());
    one.through(at, Quant::All).into()
  }
}

/// How many elements a collection has, or how many visible rows a relation leads to. A collection
/// that is null has no number, and no order goes by one.
pub struct Count<R, A = Heap> {
  at: Steps,
  alloc: A,
  of: PhantomData<fn() -> R>,
}

marked!(Count<R; A> at);

impl<R, A: Allocator + Clone> Count<R, A> {
  /// They are so many.
  pub fn eq(self, n: u64) -> Filter<R, A> {
    self.is_in([n])
  }

  /// They are not so many.
  pub fn ne(self, n: u64) -> Filter<R, A> {
    self.not_in([n])
  }

  /// They are as many as one of those says.
  pub fn is_in(self, of: impl IntoIterator<Item = u64>) -> Filter<R, A> {
    let alloc = self.alloc.clone();
    self.is(RawFilter::list::<u64>(
      Subject::Count,
      of,
      false,
      false,
      alloc,
    ))
  }

  /// They are as many as none of those says.
  pub fn not_in(self, of: impl IntoIterator<Item = u64>) -> Filter<R, A> {
    let alloc = self.alloc.clone();
    self.is(RawFilter::list::<u64>(
      Subject::Count,
      of,
      false,
      true,
      alloc,
    ))
  }

  /// They are fewer.
  pub fn lt(self, n: u64) -> Filter<R, A> {
    self.lies(Bound::Unbounded, Bound::Excluded(&n))
  }

  /// They are fewer, or so many.
  pub fn le(self, n: u64) -> Filter<R, A> {
    self.lies(Bound::Unbounded, Bound::Included(&n))
  }

  /// They are more.
  pub fn gt(self, n: u64) -> Filter<R, A> {
    self.lies(Bound::Excluded(&n), Bound::Unbounded)
  }

  /// They are more, or so many.
  pub fn ge(self, n: u64) -> Filter<R, A> {
    self.lies(Bound::Included(&n), Bound::Unbounded)
  }

  fn lies(self, low: Bound<&u64>, high: Bound<&u64>) -> Filter<R, A> {
    let alloc = self.alloc.clone();
    self.is(RawFilter::range::<u64>(Subject::Count, low, high, alloc))
  }

  fn is(self, test: RawFilter<A>) -> Filter<R, A> {
    test.through(self.at, Quant::Count).into()
  }
}

impl<S, T, M, A: Allocator + Clone> Link<S, T, M, A> {
  /// There is a visible row, and it meets the condition. Under `not` there is one that fails it.
  pub fn is<B: Allocator + Clone>(self, p: Filter<T, B>) -> Filter<S, B>
  where
    M: ToOne,
  {
    p.raw.through(self.at(), Quant::Is).into()
  }

  /// There is a visible row.
  pub fn is_found(self) -> Filter<S, A>
  where
    M: ToOne,
  {
    let at = self.at();
    RawFilter::found(at, self.into_alloc()).into()
  }

  /// A visible row meets the condition.
  pub fn any<B: Allocator + Clone>(self, p: Filter<T, B>) -> Filter<S, B>
  where
    M: ToMany,
  {
    p.raw.through(self.at(), Quant::Any).into()
  }

  /// Every visible row meets it. It holds where there is none.
  pub fn all<B: Allocator + Clone>(self, p: Filter<T, B>) -> Filter<S, B>
  where
    M: ToMany,
  {
    p.raw.through(self.at(), Quant::All).into()
  }

  /// No visible row meets it.
  pub fn none<B: Allocator + Clone>(self, p: Filter<T, B>) -> Filter<S, B>
  where
    M: ToMany,
  {
    self.any(p).not()
  }

  /// There is no visible row.
  pub fn is_empty(self) -> Filter<S, A>
  where
    M: ToMany,
  {
    let always = Filter::always_in(self.clone().into_alloc());
    self.any(always).not()
  }

  /// How many visible rows there are.
  pub fn count(self) -> Count<S, A>
  where
    M: ToMany,
  {
    Count {
      at: self.at(),
      alloc: self.into_alloc(),
      of: PhantomData,
    }
  }
}

impl<S, T, M> Link<S, T, M> {
  /// On to a member of the row there. It is null where no visible row is.
  ///
  /// It panics, and so a constant does not compile, where a path gets more than eight steps.
  pub const fn then<K, N>(self, to: Path<T, K, N>) -> Path<S, K, Far>
  where
    M: ToOne,
  {
    Path::over(self.at().then(to.at()))
  }
}

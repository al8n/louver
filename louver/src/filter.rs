//! Conditions: what a caller says of an entity's rows, or of the elements of a collection.
use crate::{
  Cell, Limit, Row, Scalar, ValueRef,
  guard::ReachedFrom,
  link::{Link, ToMany, ToOne},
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
use std::{string::String, vec, vec::Vec};
use vitrina::View;

#[cfg(test)]
mod tests;

/// The two ends of a range: its operands, the lower first, are those that are there.
pub(crate) type Edges = (Bound<()>, Bound<()>);

/// What is said, in one flat list: each node stands after the nodes inside it, and `len` counts
/// those. So a filter is dropped, cloned and joined to another by loops, at any depth.
#[vitrina::variants(suffix = Said, view(view = none, skip(get)))]
#[derive(Clone)]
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
#[derive(Clone)]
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

/// A filter without its entity. One that passes a hard cap holds the limit and nothing else, for
/// whoever checks it: trusted code meets no panic and no filter that was cut.
#[derive(Clone, Default)]
pub struct RawFilter {
  nodes: Vec<Said>,
  operands: Vec<Given>,
  bytes: usize,
  over: Option<Limit>,
}

const _: () = assert!(size_of::<Said>() <= 40, "a filter is a list of these");

impl RawFilter {
  fn one(node: Said) -> Self {
    Self {
      nodes: vec![node],
      ..Self::default()
    }
  }

  fn test(on: Subject, op: Op) -> Self {
    Self::one(Said::Test(TestSaid {
      on,
      op,
      negated: false,
      folded: false,
      edges: (Bound::Unbounded, Bound::Unbounded),
      first: 0,
      count: 0,
    }))
  }

  /// It is too large.
  fn exceed(&mut self, limit: Limit) {
    *self = Self {
      over: Some(limit),
      ..Self::default()
    }
  }

  fn cap(&mut self, n: usize, limit: Limit) {
    if self.over.is_none() && n > limit.cap() as usize {
      self.exceed(limit)
    }
  }

  /// One operand more for a filter that is one test.
  fn push(&mut self, v: Given) {
    if let Given::Value(v) = &v {
      let limit = if matches!(v, Operand::Number(_)) {
        Limit::NumberBytes
      } else {
        Limit::OperandBytes
      };
      let len = v.len();
      self.bytes += len;
      self.cap(len, limit);
      self.cap(self.bytes, Limit::Bytes)
    }
    if let Some(Said::Test(test)) = self.nodes.last_mut() {
      test.count += 1;
      self.operands.push(v);
      self.cap(self.operands.len(), Limit::Operands)
    }
  }

  fn give<S: Compared>(&mut self, v: &S::Operand, folded: bool) {
    if let Some(e) = S::without_form(v) {
      return self.push(Given::Unstorable(UnstorableGiven {
        of: e.of(),
        number: Some(e.number()),
      }));
    }
    match (S::as_cell(v), S::FACTS.inside()) {
      (Cell::Value(ValueRef::Text(v)), _) if folded => {
        self.push(Given::Value(ValueRef::Text(&v.to_ascii_lowercase()).into()))
      }
      (Cell::Value(v), _) => self.push(Given::Value(v.into())),
      (Cell::Row(row), Some(of)) => self.give_whole(of(), row),
      _ => self.push(Given::Null),
    }
  }

  fn give_whole(&mut self, of: &'static Meta, whole: &dyn Row) {
    let deep = !leaves(of, Steps::NONE, &mut |at, m| {
      let stands = match Cell::Row(whole).at(at) {
        Cell::Value(v) => match m.lacks_form(v) {
          None => Given::Value(v.into()),
          Some(of) => Given::Unstorable(UnstorableGiven { of, number: None }),
        },
        Cell::Row(_) => Given::Inside,
        Cell::Null | Cell::List => Given::Null,
      };
      let inside = matches!(stands, Given::Inside);
      self.push(stands);
      inside && self.over.is_none()
    });
    if deep {
      self.exceed(Limit::Steps)
    }
  }

  fn list<S: Compared>(
    on: Subject,
    of: impl IntoIterator<Item = S::Operand>,
    folded: bool,
    negated: bool,
  ) -> Self {
    let mut out = Self::test(on, Op::In).signed(negated, folded);
    for (n, v) in of.into_iter().enumerate() {
      out.give::<S>(&v, folded);
      out.cap(n + 1, Limit::Items);
      if out.over.is_some() {
        break;
      }
    }
    out
  }

  fn range<K: Scalar>(on: Subject, low: Bound<&K::Value>, high: Bound<&K::Value>) -> Self {
    let mut out = Self::test(on, Op::Range).between(low.map(|_| ()), high.map(|_| ()));
    for v in [low, high] {
      if let Bound::Included(v) | Bound::Excluded(v) = v {
        out.give::<K>(v, false)
      }
    }
    out
  }

  fn text(on: Subject, op: Op, needle: &str, folded: bool) -> Self {
    // it is measured before it is folded or copied: whoever asks says how long it is
    let mut out = Self::default();
    out.cap(needle.len(), Limit::OperandBytes);
    if out.over.is_some() {
      return out;
    }
    out = Self::test(on, op).signed(false, folded);
    let needle = if folded {
      needle.to_ascii_lowercase()
    } else {
      needle.into()
    };
    if let Op::Range = op {
      let next = after(&needle);
      let high = next
        .as_ref()
        .map_or(Bound::Unbounded, |_| Bound::Excluded(()));
      out = out.between(Bound::Included(()), high);
      out.push(Given::Value(ValueRef::Text(&needle).into()));
      if let Some(next) = next {
        out.push(Given::Value(ValueRef::Text(&next).into()))
      }
    } else {
      out.push(Given::Value(ValueRef::Text(&needle).into()))
    }
    out
  }

  fn signed(mut self, not: bool, fold: bool) -> Self {
    if let Some(Said::Test(test)) = self.nodes.last_mut() {
      (test.negated, test.folded) = (not, fold)
    }
    self
  }

  fn between(mut self, low: Bound<()>, high: Bound<()>) -> Self {
    if let Some(Said::Test(test)) = self.nodes.last_mut() {
      test.edges = (low, high)
    }
    self
  }

  /// Adds the nodes of another; those of a group of this sort stand for the group.
  fn take(&mut self, mut more: Self, any: bool) {
    if let Some(limit) = self.over.or(more.over) {
      return self.exceed(limit);
    }
    if matches!(
      (more.nodes.last(), any),
      (Some(Said::Any(_)), true) | (Some(Said::All(_)), false)
    ) {
      more.nodes.pop();
    }
    if self.nodes.is_empty() {
      // the first one keeps its own storage, so a chain of `and` costs no copy of what was said
      return *self = more;
    }
    let by = self.operands.len() as u32;
    self.nodes.extend(more.nodes.into_iter().map(|mut n| {
      if let Said::Test(test) = &mut n {
        test.first += by
      }
      n
    }));
    self.operands.append(&mut more.operands);
    self.bytes += more.bytes;
    self.cap(self.nodes.len(), Limit::Nodes);
    self.cap(self.operands.len(), Limit::Operands);
    self.cap(self.bytes, Limit::Bytes)
  }

  /// Closes it by a node that has all the others inside.
  fn closed(mut self, head: impl FnOnce(u32) -> Said) -> Self {
    if self.over.is_none() {
      self.nodes.push(head(self.nodes.len() as u32));
      self.cap(self.nodes.len(), Limit::Nodes)
    }
    self
  }

  fn group(of: impl IntoIterator<Item = Self>, any: bool) -> Self {
    let (mut of, mut out) = (of.into_iter(), Self::default());
    match (of.next(), of.next()) {
      (Some(one), None) => return one,
      (first, second) => {
        for f in first.into_iter().chain(second).chain(of) {
          out.take(f, any);
          if out.over.is_some() {
            return out;
          }
        }
      }
    }
    out.closed(|len| {
      if any {
        Said::Any(AnySaid { len })
      } else {
        Said::All(AllSaid { len })
      }
    })
  }

  fn not(mut self) -> Self {
    if let Some(Said::Not(_)) = self.nodes.last() {
      self.nodes.pop();
      return self;
    }
    self.closed(|len| Said::Not(NotSaid { len }))
  }

  fn through(self, at: Steps, by: Quant) -> Self {
    self.closed(|len| Said::Through(ThroughSaid { at, by, len }))
  }
}

/// The first text after all those that begin with `p`. `None`: there is none.
fn after(p: &str) -> Option<String> {
  let mut chars = p.chars();
  while let Some(last) = chars.next_back() {
    let next = match last {
      char::MAX => continue,
      '\u{D7FF}' => '\u{E000}',
      _ => char::from_u32(last as u32 + 1)?,
    };
    let mut out = String::from(chars.as_str());
    out.push(next);
    return Some(out);
  }
  None
}

/// It shows what is asked, and no operand: one may be a secret.
impl fmt::Debug for RawFilter {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if let Some(limit) = self.over {
      return write!(f, "[too many {limit}]");
    }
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
    RawFilter::test(self.on(), Op::Null).into()
  }

  /// It is not null.
  pub fn is_present(self) -> Filter<R>
  where
    N: CanBeNull,
  {
    RawFilter::test(self.on(), Op::Null)
      .signed(true, false)
      .into()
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
    let mut out = RawFilter::test(self.on(), op).signed(not, false);
    out.give::<K>(&mask, false);
    out.into()
  }

  /// It begins with that text.
  pub fn starts_with(self, text: &str) -> Filter<R>
  where
    K::Ops: HasText,
  {
    RawFilter::text(self.on(), Op::Range, text, false).into()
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
    RawFilter::text(self.0.on(), Op::Range, text, true).into()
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
    self.through(RawFilter::default(), Quant::Found)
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

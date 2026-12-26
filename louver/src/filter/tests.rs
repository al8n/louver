//! What each operator says, read off a filter by an evaluator that stands here alone, and held
//! against the same said in plain Rust.
use super::*;
use crate::{fixture::entities::*, meta::MadeGuard, path::*, *};
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::{boxed::Box, collections::BTreeSet, format, rc::Rc, string::String, thread, vec};

/// What a filter says of a row: `None` where a null stands in the place of a value.
fn says<E: Members>(f: &Filter<E>, row: &E) -> Option<bool> {
  let f = made(f);
  node(
    f,
    f.nodes.len() - 1,
    Some(Meta::of::<E>()),
    Cell::Row(row),
    0,
  )
}

fn made<E>(f: &Filter<E>) -> &Made {
  f.raw.0.as_ref().unwrap()
}

/// Why it was not made.
fn why<E>(f: &Filter<E>) -> Option<Over> {
  f.raw.0.as_ref().err().copied()
}

/// Both have the same nodes, and operands of the same values, which `Debug` does not say.
#[track_caller]
fn alike<E>(one: &Filter<E>, other: &Filter<E>) {
  let (one, other) = (made(one), made(other));
  assert_eq!(format!("{one:?}"), format!("{other:?}"));
  assert_eq!(one.bytes, other.bytes);
  let operands = |f: &Made| -> Vec<_> {
    let given = f.operands.iter().map(|v| match v {
      Given::Value(v) => (Some(v.clone()), None),
      Given::Unstorable(v) => (None, Some((v.of, v.number))),
      Given::Null | Given::Inside => (None, None),
    });
    given.collect()
  };
  assert_eq!(operands(one), operands(other))
}

/// `and` over three values: the least, where false is less than unknown, and unknown than true.
fn both(a: Option<bool>, b: Option<bool>) -> Option<bool> {
  match (a, b) {
    (Some(false), _) | (_, Some(false)) => Some(false),
    (Some(true), Some(true)) => Some(true),
    _ => None,
  }
}

fn not(v: Option<bool>) -> Option<bool> {
  v.map(|v| !v)
}

/// The member at the end of a way, its number, and what has it: `None` where a composite on the way
/// is null.
fn reached<'a>(
  mut of: &'static Meta,
  row: Cell<'a>,
  way: Steps,
) -> (&'static MemberMeta, u16, Option<&'a dyn Row>) {
  let whole = |cell: Cell<'a>| match cell {
    Cell::Row(row) => Some(row),
    Cell::Null => None,
    _ => panic!("{way:?} goes through what has no members"),
  };
  let (mut holder, mut hops) = (whole(row), way.iter().peekable());
  loop {
    let Some(Hop::Member(n)) = hops.next() else {
      panic!("{way:?} ends at no member")
    };
    let m = &of.members()[usize::from(n)];
    if hops.peek().is_none() {
      return (m, n, holder);
    }
    of = m.inside().unwrap();
    holder = holder.and_then(|row| whole(row.cell(n)))
  }
}

/// The node at that place, of a row or an element of that type; `many` is what is counted.
fn node(f: &Made, at: usize, of: Option<&'static Meta>, row: Cell<'_>, many: u64) -> Option<bool> {
  let len = |n: usize| match &f.nodes[n] {
    Said::All(AllSaid { len }) | Said::Any(AnySaid { len }) | Said::Not(NotSaid { len }) => {
      *len as usize
    }
    Said::Through(through) => through.len as usize,
    Said::Test(_) => 0,
  };
  // the nodes right inside, the last first
  let (from, mut end) = (at - len(at), at);
  let mut inside = vec![];
  while end > from {
    inside.push(end - 1);
    end = end - 1 - len(end - 1)
  }
  assert_eq!(end, from, "a node ends where the one before it begins");
  let mut inside = inside.into_iter().map(|n| node(f, n, of, row, many));
  match &f.nodes[at] {
    Said::All(_) => inside.fold(Some(true), both),
    Said::Any(_) => not(inside.map(not).fold(Some(true), both)),
    Said::Not(_) => {
      let one = inside.next().unwrap();
      assert!(inside.next().is_none());
      not(one)
    }
    Said::Through(ThroughSaid { at: way, by, .. }) => {
      let (m, n, holder) = reached(of.unwrap(), row, *way);
      let meets = |cell: Cell<'_>, many| node(f, at - 1, m.inside(), cell, many) == Some(true);
      match by {
        Quant::Any => holder?.each(n, &mut |cell| meets(cell, 0)),
        Quant::All => not(holder?.each(n, &mut |cell| !meets(cell, 0))),
        Quant::Count => {
          let mut many = 0;
          holder?.each(n, &mut |_| {
            many += 1;
            false
          })?;
          Some(meets(Cell::Null, many))
        }
        by => panic!("{by} is about a relation"),
      }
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
      let given = &f.operands[*first as usize..][..*count as usize];
      let (cell, whole) = match on {
        Subject::Member(way) if way.is_empty() => (row, of),
        Subject::Member(way) => {
          let (m, n, holder) = reached(of.unwrap(), row, *way);
          (holder.map_or(Cell::Null, |row| row.cell(n)), m.inside())
        }
        _ => (Cell::Value(u64::lower(&many).into()), None),
      };
      let holds = match (op, cell) {
        (Op::Null, cell) => matches!(cell, Cell::Null),
        (Op::In, _) if given.is_empty() => false,
        (_, Cell::Null) => return None,
        (Op::In, Cell::Row(row)) => {
          let (mut given, mut found) = (given.iter(), false);
          while !given.as_slice().is_empty() {
            found |= same(whole.unwrap(), Some(row), &mut given)
          }
          found
        }
        (op, Cell::Value(v)) => test(*op, v, *folded, *edges, given),
        _ => panic!("{op} asks a value"),
      };
      Some(holds != *negated)
    }
  }
}

/// Whether a composite is the one whose members come next. A derived member is not among them.
fn same(
  of: &'static Meta,
  row: Option<&dyn Row>,
  given: &mut core::slice::Iter<'_, Given>,
) -> bool {
  let mut all = row.is_some();
  for (n, m) in (0..)
    .zip(of.members())
    .filter(|(_, m)| m.derived().is_empty())
  {
    let cell = row.map_or(Cell::Null, |row| row.cell(n));
    all &= match (given.next().unwrap(), cell) {
      (Given::Value(a), Cell::Value(b)) => a.get() == b,
      (Given::Null, Cell::Null) => true,
      (Given::Inside, Cell::Row(row)) => same(m.inside().unwrap(), Some(row), given),
      (Given::Inside, _) => same(m.inside().unwrap(), None, given),
      _ => false,
    }
  }
  all
}

/// A test on a value that is there.
fn test(
  op: Op,
  v: ValueRef<'_>,
  folded: bool,
  edges: (Bound<()>, Bound<()>),
  given: &[Given],
) -> bool {
  let lowered;
  let v = match v {
    ValueRef::Text(v) if folded => {
      lowered = v.to_ascii_lowercase();
      ValueRef::Text(&lowered)
    }
    v => v,
  };
  let mut given = given.iter().map(|given| match given {
    Given::Value(v) => v.get(),
    given => panic!("{given:?} is no value"),
  });
  let holds = match (op, v) {
    (Op::In, v) => given.by_ref().fold(false, |found, one| found | (one == v)),
    (Op::Range, v) => {
      let low = match edges.0 {
        Bound::Included(()) => v >= given.next().unwrap(),
        Bound::Excluded(()) => v > given.next().unwrap(),
        Bound::Unbounded => true,
      };
      let high = match edges.1 {
        Bound::Included(()) => v <= given.next().unwrap(),
        Bound::Excluded(()) => v < given.next().unwrap(),
        Bound::Unbounded => true,
      };
      low && high
    }
    (Op::Infix | Op::Suffix, ValueRef::Text(v)) => {
      let Some(ValueRef::Text(needle)) = given.next() else {
        panic!("a needle is a text")
      };
      if let Op::Infix = op {
        v.contains(needle)
      } else {
        v.ends_with(needle)
      }
    }
    (Op::HasAll | Op::HasAny, v) => {
      let (v, mask) = [Some(v), given.next()]
        .map(|v| u32::lift(v.unwrap()).unwrap())
        .into();
      if let Op::HasAll = op {
        v & mask == mask
      } else {
        v & mask != 0
      }
    }
    (op, v) => panic!("{op} on {v:?}"),
  };
  assert!(given.next().is_none(), "every operand is read");
  holds
}

/// Rows, and how often a question about them was answered by no, by nothing and by yes.
struct Rows<E> {
  rows: Vec<E>,
  answers: [usize; 3],
}

impl<E: Held + Members + core::fmt::Debug> Rows<E> {
  fn new(n: usize) -> Self {
    Self {
      rows: Dice(3).of(n),
      answers: [0; 3],
    }
  }

  fn ask(&mut self, f: Filter<E>, want: impl Fn(&E) -> Option<bool>) {
    for row in &self.rows {
      let want = want(row);
      assert_eq!(says(&f, row), want, "{f:?} of {row:?}");
      self.answers[want.map_or(1, |v| usize::from(v) * 2)] += 1
    }
  }

  /// Every answer was given, so that no question above was idle.
  fn done(self) {
    assert!(self.answers.iter().all(|n| *n > 0), "{:?}", self.answers);
  }
}

fn numbers<N: NullState>(path: Path<Issue, i64, N>, get: impl Fn(&Issue) -> Option<i64> + Copy) {
  let mut rows = Rows::<Issue>::new(150);
  for v in -1..=4 {
    let is = |want: fn(&i64, &i64) -> bool| move |i: &Issue| get(i).map(|n| want(&n, &v));
    rows.ask(path.eq(v), is(i64::eq));
    rows.ask(path.ne(v), is(i64::ne));
    rows.ask(path.lt(v), is(i64::lt));
    rows.ask(path.le(v), is(i64::le));
    rows.ask(path.gt(v), is(i64::gt));
    rows.ask(path.ge(v), is(i64::ge));
    rows.ask(path.is_in([v, 2]), is(|n, v| n == v || *n == 2));
    rows.ask(path.not_in([v, 2]), is(|n, v| n != v && *n != 2));
    for end in v..=4 {
      rows.ask(path.in_range(v..end), |i| {
        get(i).map(|n| (v..end).contains(&n))
      });
    }
  }
  // no value decides this
  rows.ask(path.is_in([]), |_| Some(false));
  rows.ask(path.not_in([]), |_| Some(true));
  assert_eq!(rows.answers[1] > 0, N::NULLABLE);
}

/// The value in a guard is the asker's own.
#[test]
fn a_guard_lets_the_rows_of_its_own_tenant_pass() {
  let guard = Meta::of::<Issue>().guard_fn().unwrap();
  let Some(MadeGuard::Heap(raw)) = guard(&Viewer { tenant: 7 }, &Global) else {
    panic!()
  };
  let passes = |tenant| {
    let row = Issue {
      tenant,
      ..Issue::default()
    };
    says(&Filter::from(raw.clone()), &row)
  };
  assert_eq!((passes(7), passes(8)), (Some(true), Some(false)));
}

/// It is no other guard than the one on the heap, and none for another context.
#[test]
fn a_guard_is_made_in_the_memory_that_is_lent() {
  let (by, lent) = (Viewer { tenant: 7 }, Rc::new(Global));
  let make = Meta::of::<Sprint>().guard_fn().unwrap();
  let Some(MadeGuard::Memory(raw)) = make(&by, &lent) else {
    panic!()
  };
  let there = raw.0.as_ref().unwrap().alloc();
  assert!(core::ptr::addr_eq(there, &lent));
  for guard in [raw.copy_in(&Global).into(), Sprint::guard(&by)] {
    let passes = |tenant| says(&guard, &Sprint { id: 1, tenant });
    assert_eq!((passes(7), passes(8)), (Some(true), Some(false)));
  }
  assert!(make(&7i64, &lent).is_none());
}

#[test]
fn numbers_are_compared() {
  numbers(Issue::NO, |i| Some(i.no));
  numbers(Issue::PARENT_NO, |i| i.parent_no);
  // null where either of the two is
  numbers(Issue::SHIFT.then(Shift::END), |i| {
    i.shift.as_ref().map(|s| s.end)
  });
  numbers(Issue::FILED.then(Place::KEEPER_ID), |i| {
    i.filed.as_ref()?.keeper_id
  });
}

#[test]
fn a_null_is_asked_for() {
  let mut rows = Rows::<Issue>::new(100);
  rows.ask(Issue::PARENT_NO.is_null(), |i| Some(i.parent_no.is_none()));
  rows.ask(Issue::PARENT_NO.is_present(), |i| {
    Some(i.parent_no.is_some())
  });
  rows.ask(Issue::PARENT_NO.differs_from(2), |i| {
    Some(i.parent_no != Some(2))
  });
  rows.ask(!Issue::PARENT_NO.differs_from(2), |i| {
    Some(i.parent_no == Some(2))
  });
  rows.ask(Issue::FILED.is_null(), |i| Some(i.filed.is_none()));
  let city = Issue::FILED.then(Place::CITY);
  rows.ask(city.is_null(), |i| {
    Some(i.filed.as_ref().is_none_or(|p| p.city.is_none()))
  });
  rows.ask(Issue::TAGS.is_null(), |i| Some(i.tags.is_none()));
  assert!(rows.answers[0] > 0 && rows.answers[1] == 0 && rows.answers[2] > 0);
}

#[test]
fn texts_are_searched() {
  let mut rows = Rows::<Issue>::new(150);
  let title = Issue::TITLE;
  let more = [
    "\u{10FFFF}\u{10FFFF}",
    "\u{D7FF}",
    "a\u{D7FF}\u{10FFFF}",
    "Ba",
    "B",
  ];
  for v in TEXTS.iter().copied().chain(more) {
    let is = |want: fn(&str, &str) -> bool| move |i: &Issue| i.title.as_deref().map(|t| want(t, v));
    rows.ask(title.starts_with(v), is(|t, v| t.starts_with(v)));
    rows.ask(title.ends_with(v), is(|t, v| t.ends_with(v)));
    rows.ask(title.contains(v), is(|t, v| t.contains(v)));
    let folded = |want: fn(&str, &str) -> bool| {
      move |i: &Issue| {
        let t = i.title.as_ref()?.to_ascii_lowercase();
        Some(want(&t, &v.to_ascii_lowercase()))
      }
    };
    let (any_case, two) = (title.ascii_ci(), || [v.into(), "b".into()]);
    rows.ask(any_case.starts_with(v), folded(|t, v| t.starts_with(v)));
    rows.ask(any_case.ends_with(v), folded(|t, v| t.ends_with(v)));
    rows.ask(any_case.contains(v), folded(|t, v| t.contains(v)));
    rows.ask(any_case.eq(v.into()), folded(|t, v| t == v));
    rows.ask(any_case.ne(v.into()), folded(|t, v| t != v));
    rows.ask(any_case.is_in(two()), folded(|t, v| t == v || t == "b"));
    rows.ask(any_case.not_in(two()), folded(|t, v| t != v && t != "b"));
  }
  rows.done()
}

/// After `@` comes `A`, and no text has one once it is folded: `x[` lies between that and an `a`.
#[test]
fn the_letter_behind_a_prefix_is_not_folded() {
  let f = Issue::TITLE.ascii_ci().starts_with("X@");
  let passes = |title: &str| {
    let title = Some(title.into());
    says(
      &f,
      &Issue {
        title,
        ..Issue::default()
      },
    )
  };
  assert_eq!(["x@", "X@b"].map(passes), [Some(true); 2]);
  assert_eq!(["x", "x[", "xa"].map(passes), [Some(false); 3]);
}

#[test]
fn bits_are_held_against_a_mask() {
  let mut rows = Rows::<Issue>::new(50);
  for mask in 0..8 {
    let bits = |i: &Issue| i.rights.0 & mask;
    rows.ask(Issue::RIGHTS.has_all(Rights(mask)), |i| {
      Some(bits(i) == mask)
    });
    rows.ask(Issue::RIGHTS.has_any(Rights(mask)), |i| Some(bits(i) != 0));
    rows.ask(Issue::RIGHTS.has_none(Rights(mask)), |i| Some(bits(i) == 0));
  }
  assert!(rows.answers[0] > 0 && rows.answers[2] > 0);
}

#[test]
fn stretches_are_sets_of_instants() {
  // an instant and the time up to the next one are two cells; equal ends are the instant alone
  let cells = |s: Range<i64>| {
    let end = if s.start == s.end {
      2 * s.end + 1
    } else {
      2 * s.end
    };
    (2 * s.start..end).collect::<BTreeSet<_>>()
  };
  let mut rows = Rows::<Issue>::new(150);
  for shift in rows.rows.iter_mut().filter_map(|i| i.shift.as_mut()) {
    (shift.start, shift.end) = (shift.start.min(shift.end), shift.start.max(shift.end))
  }
  for (start, end) in (0..5).flat_map(|a| (a..5).map(move |b| (a, b))) {
    let other = cells(start..end);
    let mine = |i: &Issue| i.shift.as_ref().map(|s| cells(s.start..s.end));
    let shift = Issue::SHIFT;
    rows.ask(shift.overlaps(start..end), |i| {
      Some(!mine(i)?.is_disjoint(&other))
    });
    rows.ask(shift.encloses(start..end), |i| {
      Some(mine(i)?.is_superset(&other))
    });
    rows.ask(shift.enclosed_by(start..end), |i| {
      Some(mine(i)?.is_subset(&other))
    });
  }
  rows.done();
  // one that ends before it starts is left for whoever checks the filter
  let (start, end) = (3, 2);
  let reversed = "[Range(Member([Member(11), Member(0)]), [Number(..), Number(..)], from, below)]";
  for f in [
    Issue::SHIFT.overlaps(start..end),
    Issue::SHIFT.encloses(start..end),
    Issue::SHIFT.enclosed_by(start..end),
  ] {
    assert_eq!(format!("{f:?}"), reversed);
  }
}

#[test]
fn a_whole_composite_is_compared_member_by_member() {
  let known = |p: &&Place| !matches!(p.state, Some(State::Other(_)));
  let mut rows = Rows::<Issue>::new(300);
  let places: Vec<Place> = Dice(5)
    .of::<Place>(60)
    .iter()
    .filter(known)
    .cloned()
    .collect();
  for two in places.windows(2) {
    let is =
      |want: fn(&Place, &[Place]) -> bool| move |i: &Issue| i.filed.as_ref().map(|p| want(p, two));
    rows.ask(Issue::FILED.eq(two[0].clone()), is(|p, two| *p == two[0]));
    rows.ask(Issue::FILED.ne(two[0].clone()), is(|p, two| *p != two[0]));
    rows.ask(
      Issue::FILED.is_in(two.to_vec()),
      is(|p, two| two.contains(p)),
    );
    rows.ask(
      Issue::FILED.not_in(two.to_vec()),
      is(|p, two| !two.contains(p)),
    );
    let differs = |i: &Issue| Some(i.filed.as_ref() != Some(&two[0]));
    rows.ask(Issue::FILED.differs_from(two[0].clone()), differs);
  }
  rows.done();
  // one inside another, and a member that follows from two others
  let mut rows = Rows::<Desk>::new(100);
  let mut found = 0;
  for row in &rows.rows.clone() {
    let mut price = row.price.clone();
    price.sum = None;
    if price.at.as_ref().is_some_and(|p| !known(&p)) {
      continue;
    }
    let same = |d: &Desk| {
      Price {
        sum: None,
        ..d.price.clone()
      } == price
    };
    rows.ask(Desk::PRICE.eq(price.clone()), |d| Some(same(d)));
    found += 1;
  }
  assert!(found > 50 && rows.answers[2] >= found);
  // one that holds itself
  let mut rows = Rows::<Note>::new(60);
  fn depth(deep: &Deep) -> usize {
    1 + deep.inner.as_deref().map_or(0, depth)
  }
  let eight = |note: &&Note| depth(&note.deep) <= 8;
  for row in rows.rows.clone().iter().filter(eight) {
    rows.ask(Note::DEEP.is_in([row.deep.clone()]), |n| {
      Some(n.deep == row.deep)
    });
  }
  assert!(rows.answers[2] >= 50);
}

/// A scalar may borrow its own values. One without a stored form stays one.
impl Borrows<State> for State {
  fn lower_borrowed(v: &State) -> &str {
    Self::lower(v)
  }

  fn storable_borrowed(v: &State) -> Result<(), Unstorable> {
    Self::storable(v)
  }
}

impl Borrows<i64> for i64 {
  fn lower_borrowed(v: &i64) -> Number<'_> {
    Self::lower(v)
  }

  fn storable_borrowed(_: &i64) -> Result<(), Unstorable> {
    Ok(())
  }
}

/// A place that is only borrowed, by a row of another type.
struct Lent<'a>(&'a Place);

impl Row for Lent<'_> {
  type Of = Place;

  fn cell(&self, member: u16) -> Cell<'_> {
    Row::cell(self.0, member)
  }

  fn each(&self, member: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    Row::each(self.0, member, f)
  }
}

/// What is kept of a borrowed operand is what is kept of the value that it stands for.
#[test]
fn a_borrowed_operand_is_kept_as_what_it_stands_for() {
  let (title, tags, filed) = (Issue::TITLE, Issue::TAGS, Issue::FILED);
  let texts = [
    "a text that is longer than what lies in the handle of one",
    "b",
  ];
  let (long, own) = (texts[0], texts.map(String::from));
  // a short one: where nothing can be shared, packvec's text holds no other
  let packed = packvec::Utf8Bytes::copy_from_str("b");
  alike(&title.borrowed().eq(long), &title.eq(long.into()));
  alike(&title.borrowed().eq(&long), &title.eq(long.into()));
  alike(&title.borrowed().eq(&own[0]), &title.eq(long.into()));
  alike(&title.borrowed().eq(&packed), &title.eq("b".into()));
  alike(&title.borrowed().is_in(texts), &title.is_in(own.clone()));
  alike(&title.borrowed().not_in(&own), &title.not_in(own.clone()));
  alike(&title.borrowed().lt(long), &title.lt(long.into()));
  let range = "a".into()..long.into();
  alike(
    &title.borrowed().in_range("a"..long),
    &title.in_range(range),
  );
  let folded = title.borrowed().ascii_ci().ne(long);
  alike(&folded, &title.ascii_ci().ne(long.into()));
  // through a collection
  alike(&tags.borrowed().has(long), &tags.has(long.into()));
  alike(&tags.borrowed().has_all(texts), &tags.has_all(own.clone()));
  alike(
    &tags.borrowed().within_set(&own),
    &tags.within_set(own.clone()),
  );
  // one of them has no stored form
  let states = [State::Other(7), State::Done];
  let borrowed = Issue::STATE.borrowed().is_in(&states);
  alike(&borrowed, &Issue::STATE.is_in(states.clone()));
  // composites, some with nulls inside
  for place in Dice(5).of::<Place>(20) {
    let (own, places) = (place.clone(), [place.clone(), Place::default()]);
    alike(&filed.borrowed().eq(&place), &filed.eq(own.clone()));
    alike(&filed.borrowed().ne(&Lent(&place)), &filed.ne(own.clone()));
    alike(
      &filed.borrowed().differs_from(&place),
      &filed.differs_from(own),
    );
    alike(
      &filed.borrowed().not_in(&places),
      &filed.not_in(places.clone()),
    )
  }
  // a stretch, an instant, and one that ends before it starts
  let (shift, lent) = (Issue::SHIFT, Issue::SHIFT.borrowed());
  for (a, b) in [(2, 5), (3, 3), (5, 2)] {
    alike(&lent.overlaps(&a..&b), &shift.overlaps(a..b));
    alike(&lent.encloses(&a..&b), &shift.encloses(a..b));
    alike(&lent.enclosed_by(&a..&b), &shift.enclosed_by(a..b))
  }
}

#[test]
fn a_collection_is_asked_through_its_elements() {
  let (ids, id) = (Issue::LABEL_IDS, Issue::LABEL_IDS.item());
  let mut rows = Rows::<Issue>::new(150);
  for (v, w) in (0..4).flat_map(|v| (0..4).map(move |w| (v, w))) {
    let has = |i: &Issue, v| i.label_ids.contains(&Some(v));
    rows.ask(ids.has(v), |i| Some(has(i, v)));
    rows.ask(ids.has_all([v, w]), |i| Some(has(i, v) && has(i, w)));
    rows.ask(ids.has_any([v, w]), |i| Some(has(i, v) || has(i, w)));
    let within = |i: &Issue| i.label_ids.iter().all(|n| [Some(v), Some(w)].contains(n));
    rows.ask(ids.within_set([v, w]), |i| Some(within(i)));
    let some = |i: &Issue| i.label_ids.iter().any(|n| n.is_some_and(|n| n < v));
    rows.ask(ids.any(id.lt(v)), |i| Some(some(i)));
    rows.ask(ids.none(id.lt(v)), |i| Some(!some(i)));
    let all = |i: &Issue| i.label_ids.iter().all(|n| n.is_some_and(|n| n < v));
    rows.ask(ids.all(id.lt(v)), |i| Some(all(i)));
    let len = |i: &Issue| i.label_ids.len() as u64;
    let n = v as u64;
    rows.ask(ids.count().eq(n), |i| Some(len(i) == n));
    rows.ask(ids.count().ne(n), |i| Some(len(i) != n));
    rows.ask(ids.count().lt(n), |i| Some(len(i) < n));
    rows.ask(ids.count().le(n), |i| Some(len(i) <= n));
    rows.ask(ids.count().gt(n), |i| Some(len(i) > n));
    rows.ask(ids.count().ge(n), |i| Some(len(i) >= n));
    rows.ask(ids.count().is_in([n, w as u64]), |i| {
      Some([n, w as u64].contains(&len(i)))
    });
    rows.ask(ids.count().not_in([n, w as u64]), |i| {
      Some(![n, w as u64].contains(&len(i)))
    });
  }
  rows.ask(ids.any(id.is_null()), |i| Some(i.label_ids.contains(&None)));
  rows.ask(ids.all(id.is_present()), |i| {
    Some(!i.label_ids.contains(&None))
  });
  rows.ask(ids.is_empty(), |i| Some(i.label_ids.is_empty()));
  rows.ask(ids.has_all([]), |_| Some(true));
  rows.ask(ids.has_any([]), |_| Some(false));
  rows.ask(ids.within_set([]), |i| Some(i.label_ids.is_empty()));
  // a collection that is null answers nothing
  let (tags, tag) = (Issue::TAGS, Issue::TAGS.item());
  let of = |want: fn(&[String]) -> bool| move |i: &Issue| i.tags.as_deref().map(want);
  rows.ask(tags.has("a".into()), of(|t| t.contains(&"a".into())));
  rows.ask(
    tags.any(tag.starts_with("a")),
    of(|t| t.iter().any(|t| t.starts_with('a'))),
  );
  rows.ask(
    tags.none(tag.starts_with("a")),
    of(|t| !t.iter().any(|t| t.starts_with('a'))),
  );
  rows.ask(
    tags.all(tag.starts_with("a")),
    of(|t| t.iter().all(|t| t.starts_with('a'))),
  );
  rows.ask(tags.is_empty(), of(<[String]>::is_empty));
  rows.ask(tags.count().gt(1), of(|t| t.len() > 1));
  rows.ask(tags.within_set([]), of(<[String]>::is_empty));
  // one element meets the whole condition
  let one = Tie::NOTE
    .eq("a".into())
    .or(Tie::KEY.then(IssueKey::NO).eq(1));
  let meets = |t: &Tie| t.note.as_deref() == Some("a") || t.key.no == 1;
  rows.ask(Issue::TIES.any(one.clone()), |i| {
    Some(i.ties.iter().any(meets))
  });
  rows.ask(Issue::TIES.all(one), |i| Some(i.ties.iter().all(meets)));
  let two = Tie::NOTE
    .ne("a".into())
    .and(Tie::KEY.then(IssueKey::NO).eq(1));
  let meets = |t: &Tie| t.note.as_deref().is_some_and(|n| n != "a") && t.key.no == 1;
  rows.ask(Issue::TIES.any(two), |i| Some(i.ties.iter().any(meets)));
  let ties: Vec<Tie> = Dice(5).of(40);
  for tie in &ties {
    let want = |i: &Issue| Some(i.ties.contains(tie));
    rows.ask(Issue::TIES.has(tie.clone()), want);
  }
  rows.done()
}

/// A formula over four tests.
enum Form {
  One(usize),
  Not(Box<Form>),
  All(Vec<Form>),
  Any(Vec<Form>),
}

impl Form {
  fn some(dice: &mut Dice, depth: u32) -> Self {
    if depth == 0 || dice.roll(5) == 0 {
      return Self::One(dice.roll(4) as usize);
    }
    if dice.roll(3) == 0 {
      return Self::Not(Self::some(dice, depth - 1).into());
    }
    let n = dice.roll(4);
    let inside = (0..n).map(|_| Self::some(dice, depth - 1)).collect();
    match dice.roll(2) {
      0 => Self::All(inside),
      _ => Self::Any(inside),
    }
  }

  /// As a filter, by one of the ways to write it.
  fn filter(&self, dice: &mut Dice, ones: &[Filter<Issue>]) -> Filter<Issue> {
    let by_two = dice.roll(2) == 0;
    let mut each = |of: &[Self]| -> Vec<_> { of.iter().map(|f| f.filter(dice, ones)).collect() };
    match self {
      Self::One(n) => ones[*n].clone(),
      Self::Not(f) if by_two => !f.filter(dice, ones),
      Self::Not(f) => f.filter(dice, ones).not(),
      Self::All(of) if by_two => each(of).into_iter().fold(Filter::always(), Filter::and),
      Self::All(of) => Filter::all(each(of)),
      Self::Any(of) if by_two => each(of).into_iter().fold(Filter::never(), Filter::or),
      Self::Any(of) => Filter::any(each(of)),
    }
  }

  fn answer(&self, ones: &[Option<bool>]) -> Option<bool> {
    let each = |of: &[Self], f: fn(Option<bool>) -> Option<bool>| {
      f(of
        .iter()
        .map(|one| f(one.answer(ones)))
        .fold(Some(true), both))
    };
    match self {
      Self::One(n) => ones[*n],
      Self::Not(f) => not(f.answer(ones)),
      Self::All(of) => each(of, |v| v),
      Self::Any(of) => each(of, not),
    }
  }
}

#[test]
fn a_formula_means_the_same_however_it_is_written() {
  let ones = [
    Issue::NO.lt(2),
    Issue::PARENT_NO.eq(1),
    Issue::TITLE.contains("a"),
    Issue::TIES.any(Tie::NOTE.eq("a".into()).or(Tie::NOTE.is_null())),
  ];
  let (rows, mut dice) = (Dice(3).of::<Issue>(16), Dice(11));
  let mut answers = [0; 3];
  for _ in 0..3_000 {
    let form = Form::some(&mut dice, 4);
    let filter = form.filter(&mut dice, &ones);
    for row in &rows {
      let want = form.answer(&ones.each_ref().map(|f| says(f, row)));
      assert_eq!(says(&filter, row), want, "{filter:?}");
      answers[want.map_or(1, |v| usize::from(v) * 2)] += 1
    }
  }
  assert!(answers.iter().all(|n| *n > 3_000), "{answers:?}");
}

#[test]
fn a_filter_shows_what_it_asks_and_never_with_what() {
  let secret = || String::from("s3cret");
  let place = |state| Place {
    city: Some(secret()),
    keeper_id: None,
    state: Some(state),
  };
  let user = || User::NAME.eq(secret());
  let (no, title, tie) = (Issue::NO, Issue::TITLE, Issue::TIES);
  let said = [
    (no.eq(777), "[In(Member([Member(1)]), [Number(..)])]"),
    (
      no.not_in([777, 1]),
      "[not In(Member([Member(1)]), [Number(..), Number(..)])]",
    ),
    (no.is_in([]), "[In(Member([Member(1)]), [])]"),
    (
      no.lt(777),
      "[Range(Member([Member(1)]), [Number(..)], below)]",
    ),
    (
      no.le(777),
      "[Range(Member([Member(1)]), [Number(..)], up to)]",
    ),
    (
      no.gt(777),
      "[Range(Member([Member(1)]), [Number(..)], above)]",
    ),
    (
      no.ge(777),
      "[Range(Member([Member(1)]), [Number(..)], from)]",
    ),
    (
      no.in_range(7..777),
      "[Range(Member([Member(1)]), [Number(..), Number(..)], from, below)]",
    ),
    (title.is_null(), "[Null(Member([Member(3)]), [])]"),
    (title.is_present(), "[not Null(Member([Member(3)]), [])]"),
    (
      title.differs_from(secret()),
      "[not In(Member([Member(3)]), [Text(..)]), Null(Member([Member(3)]), []), Any(2)]",
    ),
    (
      title.starts_with("s3cret"),
      "[Range(Member([Member(3)]), [Text(..), Text(..)], from, below)]",
    ),
    // nothing comes after them all
    (
      title.starts_with(""),
      "[Range(Member([Member(3)]), [Text(..)], from)]",
    ),
    (
      title.ends_with("s3cret"),
      "[Suffix(Member([Member(3)]), [Text(..)])]",
    ),
    (
      title.ascii_ci().contains("s3cret"),
      "[Infix(Member([Member(3)]), [Text(..)], folded)]",
    ),
    (
      title.ascii_ci().ne(secret()),
      "[not In(Member([Member(3)]), [Text(..)], folded)]",
    ),
    (
      Issue::RIGHTS.has_all(Rights(6)),
      "[HasAll(Member([Member(10)]), [Number(..)])]",
    ),
    (
      Issue::RIGHTS.has_any(Rights(6)),
      "[HasAny(Member([Member(10)]), [Number(..)])]",
    ),
    (
      Issue::RIGHTS.has_none(Rights(6)),
      "[not HasAny(Member([Member(10)]), [Number(..)])]",
    ),
    // no column holds this one, and no test has it
    (
      Issue::STATE.eq(State::Other(777)),
      "[In(Member([Member(4)]), [Unstorable(state(..))])]",
    ),
    (
      Issue::FILED.is_in([place(State::Done), place(State::Other(777))]),
      "[In(Member([Member(8)]), [Text(..), Null, Text(..), Text(..), Null, Unstorable(state)])]",
    ),
    (
      tie.count().ge(777),
      "[Range(Count, [Number(..)], from), Count([Member(7)], 1)]",
    ),
    (tie.is_empty(), "[All(0), Any([Member(7)], 1), Not(2)]"),
    (
      tie.all(Tie::NOTE.is_null()),
      "[Null(Member([Member(1)]), []), All([Member(7)], 1)]",
    ),
    (
      Issue::LABEL_IDS.has_all([1, 777]),
      "[In(Member([]), [Number(..)]), Any([Member(6)], 1), \
       In(Member([]), [Number(..)]), Any([Member(6)], 1), All(4)]",
    ),
    (
      Issue::LABEL_IDS.within_set([1, 777]),
      "[In(Member([]), [Number(..), Number(..)]), All([Member(6)], 1)]",
    ),
    // relations: to one, and to many
    (
      Issue::PROJECT.is(Project::LEAD.is(user())),
      "[In(Member([Member(2)]), [Text(..)]), Is([Relation(0)], 1), Is([Relation(0)], 2)]",
    ),
    (Issue::PROJECT.is_found(), "[Found([Relation(0)], 0)]"),
    (
      Issue::PROJECT
        .then(Project::LEAD.then(User::HOME.then(Place::CITY)))
        .eq(secret()),
      "[In(Member([Relation(0), Relation(0), Member(3), Member(0)]), [Text(..)])]",
    ),
    (
      Issue::FILED.to(Place::KEEPER).is(user()),
      "[In(Member([Member(2)]), [Text(..)]), Is([Member(8), Relation(0)], 1)]",
    ),
    (
      Issue::NAMESAKES.any(user()),
      "[In(Member([Member(2)]), [Text(..)]), Any([Relation(6)], 1)]",
    ),
    (
      Issue::NAMESAKES.none(user()),
      "[In(Member([Member(2)]), [Text(..)]), Any([Relation(6)], 1), Not(2)]",
    ),
    (
      Issue::NAMESAKES.all(user()),
      "[In(Member([Member(2)]), [Text(..)]), All([Relation(6)], 1)]",
    ),
    (
      Issue::NAMESAKES.is_empty(),
      "[All(0), Any([Relation(6)], 1), Not(2)]",
    ),
    (
      Issue::NAMESAKES.count().eq(777),
      "[In(Count, [Number(..)]), Count([Relation(6)], 1)]",
    ),
    (
      Issue::TIES.each(Tie::ISSUE).any(no.eq(777)),
      "[In(Member([Member(1)]), [Number(..)]), Any([Member(7), Relation(0)], 1)]",
    ),
    // groups of one sort are one group, and two `not` are none
    (Filter::always(), "[All(0)]"),
    (Filter::never(), "[Any(0)]"),
    (Filter::all([Filter::never()]), "[Any(0)]"),
    (!!Filter::never(), "[Any(0)]"),
    (
      Filter::always()
        .and(Filter::never())
        .and(Filter::always().or(Filter::never())),
      "[Any(0), All(0), Any(1), All(3)]",
    ),
  ];
  for (filter, want) in said {
    assert_eq!(format!("{filter:?}"), want);
  }
  let height = User::HEIGHT.ge(777.0);
  assert_eq!(
    format!("{height:?}"),
    "[Range(Member([Member(5)]), [Float(..)], from)]"
  );
  let price = Price {
    net: 777,
    ..Price::default()
  };
  // the derived member is left out
  let whole = "[In(Member([Member(3)]), [Number(..), Null, Null])]";
  assert_eq!(format!("{:?}", Desk::PRICE.eq(price)), whole);
}

/// `&Global` is another memory by its type, so that every value is kept anew.
#[test]
fn a_copy_in_another_memory_is_the_same_filter() {
  fn there_and_back<E>(f: &Filter<E>) -> Filter<E> {
    f.copy_in(&Global).copy_in(Global)
  }

  #[track_caller]
  fn same<E>(f: Filter<E>) {
    alike(&f, &there_and_back(&f))
  }
  let place = |state| Place {
    city: Some("a city that is longer than thirty bytes".into()),
    keeper_id: None,
    state: Some(state),
  };
  let one = |inner, n| Some(Box::new(Deep { inner, n }));
  same(Issue::STATE.is_in([State::Done, State::Other(777)]));
  same(Issue::FILED.is_in([place(State::Done), place(State::Other(777))]));
  same(Note::DEEP.eq(*(0..3).fold(None, one).unwrap()));
  same(User::HEIGHT.ge(1.5));
  same(
    Issue::NO
      .in_range(-7..777)
      .and(!Issue::TIES.count().is_in([1, 2])),
  );
  let many = there_and_back(&Issue::NO.is_in(0..));
  assert_eq!(why(&many), Some(Over::Limit(Limit::Items)));
}

/// So many limbs, and the top one of them.
struct Wide(usize, u64);

impl Limbs for Wide {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    self.0
  }

  fn limb(&self, i: usize) -> u64 {
    if i + 1 == self.0 { self.1 } else { 7 }
  }
}

impl Scalar for Wide {
  type Value = Self;
  type Kind = kind::Number;
  type Ops = ops::Ordered;

  fn lower(v: &Self) -> Number<'_> {
    Number::wide(v)
  }
}

#[test]
fn a_filter_that_is_too_large_holds_the_limit_alone() {
  let fits = |f: Filter<Issue>, nodes, operands| {
    let f = made(&f);
    assert_eq!((f.nodes.len(), f.operands.len()), (nodes, operands))
  };
  let refused = |f: Filter<Issue>, limit| {
    let one = Issue::NO.eq(1);
    assert_eq!(format!("{f:?}"), format!("[too many {limit}]"));
    // and so does whatever it goes into
    for f in [
      f.clone().and(one.clone()),
      one.clone().or(f.clone()),
      Filter::all([one.clone(), f.clone(), one]),
      !f.clone(),
      Issue::PARENT.is(f.clone()),
      f,
    ] {
      assert_eq!(why(&f), Some(Over::Limit(limit)))
    }
  };
  let cap = |limit: Limit| limit.cap() as i64;
  let (no, title) = (Issue::NO, Issue::TITLE);
  let one = |n| no.eq(n);
  let n = cap(Limit::Nodes);
  fits(Filter::all((1..n).map(one)), n as usize, n as usize - 1);
  refused(Filter::all((0..n).map(one)), Limit::Nodes);
  refused(Filter::any((0..).map(one)), Limit::Nodes);
  refused(!Filter::any((1..n).map(one)), Limit::Nodes);
  let n = cap(Limit::Items);
  fits(no.is_in(0..n), 1, n as usize);
  refused(no.is_in(0..=n), Limit::Items);
  refused(no.not_in(0..), Limit::Items);
  refused(Issue::TIES.count().is_in(0..), Limit::Items);
  let n = cap(Limit::Operands) / 2;
  fits(no.is_in(0..n).and(no.is_in(0..n)), 3, 2 * n as usize);
  refused(no.is_in(0..n).and(no.is_in(0..=n)), Limit::Operands);
  let text = |n: i64| "a".repeat(n as usize);
  let n = cap(Limit::OperandBytes);
  fits(title.eq(text(n)), 1, 1);
  refused(title.eq(text(n + 1)), Limit::OperandBytes);
  let long = text(n + 1);
  refused(title.starts_with(&long), Limit::OperandBytes);
  refused(title.ends_with(&long), Limit::OperandBytes);
  refused(title.ascii_ci().contains(&long), Limit::OperandBytes);
  fits(title.ascii_ci().starts_with(&text(n)), 1, 2);
  // the letter after this one is longer by a byte
  let last = |n| text(n) + "\u{7f}";
  fits(title.starts_with(&last(n - 2)), 1, 2);
  refused(title.starts_with(&last(n - 1)), Limit::OperandBytes);
  let sixteen = || title.is_in((0..16).map(|_| text(n)));
  fits(sixteen(), 1, 16);
  refused(sixteen().or(title.eq(text(1))), Limit::Bytes);
  refused(title.is_in((0..17).map(|_| text(n))), Limit::Bytes);
  // a list that says it is too long is not read
  refused(title.is_in((0..).map(|_| text(n))), Limit::Items);
  let wide = Path::<Issue, Wide>::new(1);
  let limbs = cap(Limit::NumberBytes) as usize / 8;
  fits(wide.lt(Wide(limbs, u64::MAX >> 1)), 1, 1);
  refused(wide.lt(Wide(limbs + 1, 1)), Limit::NumberBytes);
}

/// In whichever order they come, and wherever the two meet.
#[test]
fn of_two_reasons_a_filter_holds_the_limit() {
  let over = |over| Filter::<Issue>::from(RawFilter(Err(over)));
  let (memory, depth) = (Over::Memory, Over::Limit(Limit::Depth));
  let one = || Issue::NO.eq(1);
  for (a, b) in [(memory, depth), (depth, memory)] {
    let many = [one(), over(a), one(), over(b), one()];
    for f in [over(a).and(over(b)), over(a).or(over(b)), Filter::all(many)] {
      assert_eq!(why(&f), Some(depth));
      assert_eq!(why(&f.clone()), Some(depth))
    }
  }
  for f in [
    over(memory).and(one()),
    one().or(over(memory)),
    !over(memory),
  ] {
    assert_eq!(why(&f), Some(memory))
  }
  // the search for a limit has an end, and finds one there: they are too many
  let endless = core::iter::repeat_with(|| over(memory));
  assert_eq!(why(&Filter::any(endless)), Some(Over::Limit(Limit::Nodes)));
}

#[test]
fn a_whole_that_goes_deeper_than_a_path_is_refused() {
  let deep = |n: i64| {
    let one = |inner, n| Some(Box::new(Deep { inner, n }));
    *(0..=n).fold(None, one).unwrap()
  };
  assert_eq!(made(&Note::DEEP.eq(deep(7))).operands.len(), 16);
  for n in [8, 100] {
    let steps = Some(Over::Limit(Limit::Steps));
    assert_eq!(why(&Note::DEEP.eq(deep(n))), steps)
  }
}

/// A question can be sent to another thread, and kept there, whatever its entity is made of.
#[test]
fn a_filter_asks_nothing_of_its_entity() {
  fn kept<T: Clone + Send + Sync + 'static>(_: T) {}
  type Raw = *const u8;
  kept(Filter::<Raw>::always());
  kept(Path::<Raw, Raw, Raw>::over(Steps::NONE));
  kept(Issue::TITLE.ascii_ci());
  fn of<S: Clone + Copy + Send + Sync + 'static>() {}
  of::<Link<Raw, Raw, Raw>>();
  of::<Pair<Raw, Raw>>();
  of::<Count<Raw>>();
  of::<AsciiCi<Raw, Raw, Raw>>();
}

#[test]
fn no_depth_of_a_filter_reaches_the_stack() {
  let one = |n| Issue::NO.eq(n);
  let body = move || {
    let deep = (0..1_900).fold(one(0), |f, n| !f.and(one(n)).or(one(n)));
    let copy = deep.clone();
    assert_eq!(made(&copy).nodes.len(), 1 + 5 * 1_900);
    let both = copy.and(one(1));
    assert_eq!(made(&both).nodes.len(), 3 + 5 * 1_900);
    drop(deep);
    assert!(format!("{both:?}").len() > 1_900);
  };
  let small = thread::Builder::new().stack_size(64 << 10);
  small.spawn(body).unwrap().join().unwrap()
}

/// The ends of a stretch are a step beyond it.
#[test]
fn a_stretch_that_goes_deeper_than_a_path_is_refused() {
  let at = |n| (0..n).fold(Steps::NONE, |s, _| s.and(Hop::Member(0)).unwrap());
  let shift = |n| Path::<Issue, Whole<Shift>>::over(at(n));
  assert_eq!(made(&shift(7).overlaps(1..2)).operands.len(), 3);
  for f in [
    shift(8).overlaps(1..2),
    shift(8).encloses(1..1),
    shift(8).enclosed_by(2..1),
  ] {
    assert_eq!(why(&f), Some(Over::Limit(Limit::Steps)))
  }
}

static READ: AtomicUsize = AtomicUsize::new(0);

/// It counts how often it is asked for a limb.
struct Counted(usize);

impl Limbs for Counted {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    self.0
  }

  fn limb(&self, _: usize) -> u64 {
    READ.fetch_add(1, Relaxed);
    7
  }
}

impl Scalar for Counted {
  type Value = Self;
  type Kind = kind::Number;
  type Ops = ops::Ordered;

  fn lower(v: &Self) -> Number<'_> {
    Number::wide(v)
  }
}

/// To compare two is work that grows with them.
#[test]
fn the_ends_of_a_stretch_are_measured_before_they_are_compared() {
  let ends = Counted(1 << 16)..Counted(1 << 16);
  let f = Issue::SHIFT.overlapping::<Shift, Counted>(&ends);
  assert_eq!(why(&f), Some(Over::Limit(Limit::NumberBytes)));
  let read = READ.load(Relaxed);
  assert!(read < 100, "{read}")
}

/// What an iterator gives after its end is not looked at.
#[test]
fn a_group_ends_with_its_first_none() {
  let late = |f: Filter<Issue>| {
    let mut each = [None, Some(f), None].into_iter();
    core::iter::from_fn(move || each.next().flatten())
  };
  let issue = Issue::default();
  assert_eq!(
    says(&Filter::any(late(Filter::always())), &issue),
    Some(false)
  );
  assert_eq!(
    says(&Filter::all(late(Filter::never())), &issue),
    Some(true)
  );
}

/// Those that leave no node in the group are filters nevertheless.
#[test]
fn a_group_counts_the_filters_that_it_is_given() {
  let n = Limit::Nodes.cap() as usize;
  let always = || Filter::<Issue>::always();
  let few = Filter::all(core::iter::repeat_with(always).take(n));
  assert_eq!(made(&few).nodes.len(), 1);
  let over = Some(Over::Limit(Limit::Nodes));
  // so many and no more: an end would come, much later
  let many = core::iter::repeat_with(always).take(10 * n);
  assert_eq!(why(&Filter::all(many)), over);
  let many = core::iter::repeat_with(Filter::<Issue>::never).take(10 * n);
  assert_eq!(why(&Filter::any(many)), over);
}

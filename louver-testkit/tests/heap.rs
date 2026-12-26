//! What is made on the program's heap, where that has no memory left: a filter, a request and a
//! value are whole, or have the word for it, and nothing ends the process. A filter, a request, a
//! guard and a context that are made in a caller's memory ask the heap for nothing.
//!
//! case_two_memories_in_one_filter: E0308
//! case_a_step_behind_the_memory: E0599
//! case_a_memory_that_is_not_shared: E0277
//! case_two_memories_in_one_request: E0308
//! case_two_guards_for_one_entity: E0119
#![allow(dead_code, unexpected_cfgs)]

use louver::{enums::*, guard::*, ops, path::*, plan::Context, *};
use louver_testkit::memory::{
  Heap, Metered, beside_the_heap as beside, whole_or_out_of_heap as whole, whole_or_out_of_memory,
};
use std::{
  alloc::{Allocator, Global},
  fmt::Debug,
};

#[global_allocator]
static HEAP: Heap = Heap;

/// Longer than the thirty bytes that lie in an operand.
const LONG: Text = Text("a text that does not lie in the operand");

// ---- values that own no memory, since a test may only take in what lies elsewhere
#[derive(Clone, Copy)]
struct Text(&'static str);

impl Scalar for Text {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Textual;

  fn lower(v: &Self) -> &str {
    v.0
  }
}

/// So many limbs.
#[derive(Clone, Copy)]
struct Wide(usize);

impl Limbs for Wide {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    self.0
  }

  fn limb(&self, _: usize) -> u64 {
    7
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

#[derive(Clone, Copy)]
struct Rights(u32);

impl Scalar for Rights {
  type Value = Self;
  type Kind = kind::Number;
  type Ops = ops::Flags;
  const HOLDS: Holds = Holds::flags(0b111);

  fn lower(v: &Self) -> Number<'_> {
    Number::int(i128::from(v.0))
  }
}

/// What it does not know has no name to be written by.
#[derive(Clone, Copy)]
struct State(u32);

static STATE: EnumMeta = EnumMeta::by_name("state", &[EnumValue::new("todo")]);

impl Scalar for State {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;
  const ENUM: Option<&'static EnumMeta> = Some(&STATE);

  fn lower(v: &Self) -> &str {
    if v.0 == 0 { "todo" } else { NO_NAME }
  }

  fn storable(v: &Self) -> Result<(), Unstorable> {
    match v.0 {
      0 => Ok(()),
      n => Err(Unstorable::new("state", n)),
    }
  }
}

// ---- entities
#[derive(Clone, Copy)]
struct Shift {
  start: i64,
  end: Option<i64>,
  room: Text,
}

struct Span;

struct Project {
  id: i64,
}

struct Issue {
  id: i64,
  project_id: i64,
  state: State,
  project_ids: Vec<i64>,
}

/// Its key has two parts, and the first of them asks for memory. Its relation compares a whole
/// composite.
struct Seat {
  room: Text,
  no: i64,
  shift: Shift,
}

/// Its guard asks nothing of the heap.
struct Sprint {
  id: i64,
  team: Text,
}

/// Who asks, and for which team.
#[derive(Clone, Copy)]
struct Viewer {
  team: Text,
}

const DAY: Shift = Shift {
  start: 1,
  end: None,
  room: LONG,
};

impl Shift {
  const START: Path<Shift, i64> = Path::new(0);
  const END: Path<Shift, i64, Maybe> = Path::new(1);
  const ROOM: Path<Shift, Text> = Path::new(2);
}

impl Span {
  const START: Path<Span, i64> = Path::new(0);
  const END: Path<Span, i64> = Path::new(1);
}

impl Project {
  const ID: Path<Project, i64> = Path::new(0);
  const ISSUES: Link<Project, Issue, Many> = Issue::PROJECT.back(0, "issues");
}

impl Issue {
  const ID: Path<Issue, i64> = Path::new(0);
  const PROJECT_ID: Path<Issue, i64> = Path::new(1);
  const TITLE: Path<Issue, Text, Maybe> = Path::new(2);
  const WEIGHT: Path<Issue, Wide> = Path::new(3);
  const RIGHTS: Path<Issue, Rights> = Path::new(4);
  const STATE: Path<Issue, State> = Path::new(5);
  const SHIFT: Path<Issue, Whole<Shift>> = Path::new(6);
  const TAGS: Path<Issue, List<Text>> = Path::new(7);
  const PROJECT_IDS: Path<Issue, List<i64>> = Path::new(8);
  const SPAN: Path<Issue, Whole<Span>> = Path::new(9);

  const PROJECT: Link<Issue, Project, One> =
    Link::reference(0, "project", &[pair(Issue::PROJECT_ID, Project::KEY.0)]);
  const PROJECTS: Link<Issue, Project, Many> = Link::references(
    1,
    "projects",
    Issue::PROJECT_IDS,
    &[pair(Issue::PROJECT_IDS.item(), Project::KEY.0)],
  );
  const ALIKE: Link<Issue, Issue, Many> =
    Link::join(2, "alike", &[pair(Issue::STATE, Issue::STATE)]);
}

impl Seat {
  const ROOM: Path<Seat, Text> = Path::new(0);
  const NO: Path<Seat, i64> = Path::new(1);
  const SHIFT: Path<Seat, Whole<Shift>> = Path::new(2);

  const SAME: Link<Seat, Seat, Many> = Link::join(
    0,
    "same",
    &[pair(Seat::SHIFT, Seat::SHIFT), pair(Seat::NO, Seat::NO)],
  );
}

impl Sprint {
  const ID: Path<Sprint, i64> = Path::new(0);
  const TEAM: Path<Sprint, Text> = Path::new(1);
}

fn cell<K: Scalar>(v: &K::Value) -> Cell<'_> {
  Cell::Value(K::lower(v).into())
}

impl Row for Shift {
  type Of = Self;

  fn cell(&self, member: u16) -> Cell<'_> {
    match (member, &self.end) {
      (0, _) => cell::<i64>(&self.start),
      (1, Some(end)) => cell::<i64>(end),
      (2, _) => cell::<Text>(&self.room),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Row for Span {
  type Of = Self;

  fn cell(&self, _: u16) -> Cell<'_> {
    Cell::Null
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Row for Project {
  type Of = Self;

  fn cell(&self, member: u16) -> Cell<'_> {
    match member {
      0 => cell::<i64>(&self.id),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Row for Seat {
  type Of = Self;

  fn cell(&self, member: u16) -> Cell<'_> {
    match member {
      0 => cell::<Text>(&self.room),
      1 => cell::<i64>(&self.no),
      2 => Cell::Row(&self.shift),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Row for Sprint {
  type Of = Self;

  fn cell(&self, member: u16) -> Cell<'_> {
    match member {
      0 => cell::<i64>(&self.id),
      1 => cell::<Text>(&self.team),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Row for Issue {
  type Of = Self;

  fn cell(&self, member: u16) -> Cell<'_> {
    match member {
      0 => cell::<i64>(&self.id),
      1 => cell::<i64>(&self.project_id),
      5 => cell::<State>(&self.state),
      8 => Cell::List,
      _ => Cell::Null,
    }
  }

  /// It gives every element, and does not look at the answer.
  fn each(&self, member: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    if member != 8 {
      return None;
    }
    for id in &self.project_ids {
      f(cell::<i64>(id));
    }
    Some(false)
  }
}

impl Members for Shift {
  type Guarding = Anywhere;
  const PARTS: Parts = Parts::new(
    "Shift",
    &[
      Shift::START.named("start"),
      Shift::END.named("end"),
      Shift::ROOM.named("room"),
    ],
    &[],
  );
}

impl Composite for Shift {
  type Ops = ops::Equal;
}

impl Members for Span {
  type Guarding = Anywhere;
  const PARTS: Parts = Parts::new(
    "Span",
    &[Span::START.named("start"), Span::END.named("end")],
    &[],
  );
}

impl Composite for Span {
  type Ops = ops::Equal;
}

impl Ranged for Span {
  type Point = i64;
  const START: Path<Span, i64> = Span::START;
  const END: Path<Span, i64> = Span::END;
}

impl Members for Project {
  type Guarding = Ready;
  const PARTS: Parts = Parts::new(
    "Project",
    &[Project::ID.named("id")],
    &[Project::ISSUES.raw()],
  );
}

impl Members for Seat {
  type Guarding = Ready;
  const PARTS: Parts = Parts::new(
    "Seat",
    &[
      Seat::ROOM.named("room"),
      Seat::NO.named("no"),
      Seat::SHIFT.named("shift"),
    ],
    &[Seat::SAME.raw()],
  );
}

impl Members for Sprint {
  type Guarding = NeedsGuard<Viewer>;
  const PARTS: Parts = Parts::new(
    "Sprint",
    &[Sprint::ID.named("id"), Sprint::TEAM.named("team")],
    &[],
  );
}

impl GuardIn for Sprint {
  type By = Viewer;

  fn guard_in<'m>(by: &Viewer, memory: Memory<'m>) -> Filter<Self, Memory<'m>> {
    Sprint::TEAM.within(memory).eq(by.team)
  }
}

#[cfg(case_two_guards_for_one_entity)]
impl Guarded for Sprint {
  type By = Viewer;

  fn guard(by: &Viewer) -> Filter<Self> {
    Sprint::TEAM.eq(by.team)
  }
}

impl Members for Issue {
  type Guarding = Ready;
  const PARTS: Parts = Parts::new(
    "Issue",
    &[
      Issue::ID.named("id"),
      Issue::PROJECT_ID.named("project_id"),
      Issue::TITLE.named("title"),
      Issue::WEIGHT.named("weight"),
      Issue::RIGHTS.named("rights"),
      Issue::STATE.named("state"),
      Issue::SHIFT.named("shift"),
      Issue::TAGS.named("tags"),
      Issue::PROJECT_IDS.named("project_ids"),
      Issue::SPAN.named("span"),
    ],
    &[
      Issue::PROJECT.raw(),
      Issue::PROJECTS.raw(),
      Issue::ALIKE.raw(),
    ],
  );
}

impl Entity for Project {
  type Key = i64;
  type KeyPaths = (Path<Project, i64>,);
  const KEY: Self::KeyPaths = (Project::ID,);
}

impl Entity for Seat {
  type Key = (Text, i64);
  type KeyPaths = (Path<Seat, Text>, Path<Seat, i64>);
  const KEY: Self::KeyPaths = (Seat::ROOM, Seat::NO);
}

impl Entity for Sprint {
  type Key = i64;
  type KeyPaths = (Path<Sprint, i64>,);
  const KEY: Self::KeyPaths = (Sprint::ID,);
}

impl Entity for Issue {
  type Key = i64;
  type KeyPaths = (Path<Issue, i64>,);
  const KEY: Self::KeyPaths = (Issue::ID,);
}

// ---- whole, or the word
fn one() -> Filter<Issue> {
  Issue::TITLE.eq(LONG)
}

/// Three tests with an operand each, and four nodes more.
fn some() -> Filter<Issue> {
  let of = Issue::PROJECT.is(Project::ID.eq(7)).or(!one());
  Filter::all([of, Issue::ID.lt(9), Issue::TITLE.is_present()])
}

#[test]
fn a_test_is_whole_or_out_of_memory() {
  let asked = [
    whole(Filter::<Issue>::always),
    whole(Filter::<Issue>::never),
    whole(|| Issue::ID.eq(1)),
    whole(one),
    whole(|| Issue::TITLE.is_in([LONG; 9])),
    whole(|| Issue::TITLE.is_in((0..9).filter(|n| n % 2 == 0).map(|_| LONG))),
    whole(|| Issue::TITLE.is_null()),
    whole(|| Issue::TITLE.differs_from(LONG)),
    whole(|| Issue::TITLE.in_range(LONG..Text("b"))),
    whole(|| Issue::TITLE.starts_with(LONG.0)),
    whole(|| Issue::TITLE.ends_with(LONG.0)),
    whole(|| Issue::TITLE.ascii_ci().starts_with(LONG.0)),
    whole(|| Issue::TITLE.ascii_ci().not_in([LONG; 2])),
    whole(|| Issue::WEIGHT.ge(Wide(4))),
    whole(|| Issue::WEIGHT.ge(Wide(9))),
    whole(|| Issue::RIGHTS.has_none(Rights(5))),
    whole(|| Issue::STATE.is_in([State(0), State(7)])),
    whole(|| Issue::SHIFT.eq(DAY)),
    whole(|| Issue::SHIFT.then(Shift::ROOM).contains(LONG.0)),
  ];
  assert!(asked.iter().all(|n| *n > 0), "{asked:?}");
}

#[test]
fn a_filter_is_whole_or_out_of_memory() {
  let (made, long) = (some(), Filter::any((0..99).map(|_| some())));
  let asked = [
    whole(some),
    whole(|| !!some()),
    whole(|| one().and(one()).and(one()).or(one())),
    whole(|| one().and(one().and(one().and(one())))),
    whole(|| Filter::all([one(), Filter::never(), some(), Filter::always(), some()])),
    whole(|| Filter::any((0..9).map(|_| some()))),
    whole(|| {
      Issue::TAGS.any(
        Issue::TAGS
          .item()
          .eq(LONG)
          .or(Issue::TAGS.item().contains("a")),
      )
    }),
    whole(|| Issue::TAGS.has_all([LONG; 3])),
    whole(|| Issue::TAGS.within_set([LONG; 3])),
    whole(|| Issue::TAGS.is_empty()),
    whole(|| Issue::TAGS.count().ge(2)),
    whole(|| Issue::PROJECT.is_found()),
    whole(|| Project::ISSUES.none(some())),
    whole(|| made.clone()),
    whole(|| long.clone().and(made.clone())),
  ];
  assert!(asked.iter().all(|n| *n > 0), "{asked:?}");
}

/// Makes a filter in that memory.
type Make<A> = fn(A) -> Filter<Issue, A>;

/// Each operator there is.
fn each<A: Allocator + Clone>() -> Vec<Make<A>> {
  let all: [Make<A>; _] = [
    |a| Filter::always_in(a),
    |a| Filter::never_in(a),
    |a| Issue::TITLE.within(a).eq(LONG),
    |a| Issue::TITLE.within(a).ne(LONG),
    |a| Issue::TITLE.within(a).is_in([LONG; 9]),
    |a| {
      let some = (0..9).filter(|n| n % 2 == 0).map(|_| LONG);
      Issue::TITLE.within(a).not_in(some)
    },
    |a| Issue::TITLE.within(a).is_null(),
    |a| Issue::TITLE.within(a).is_present(),
    |a| Issue::TITLE.within(a).differs_from(LONG),
    |a| Issue::STATE.within(a).is_in([State(0), State(7)]),
    |a| Issue::SHIFT.within(a).eq(DAY),
    |a| Issue::WEIGHT.within(a).lt(Wide(9)),
    |a| Issue::WEIGHT.within(a).le(Wide(9)),
    |a| Issue::WEIGHT.within(a).gt(Wide(9)),
    |a| Issue::WEIGHT.within(a).ge(Wide(9)),
    |a| Issue::TITLE.within(a).in_range(LONG..Text("b")),
    |a| Issue::RIGHTS.within(a).has_all(Rights(5)),
    |a| Issue::RIGHTS.within(a).has_any(Rights(5)),
    |a| Issue::RIGHTS.within(a).has_none(Rights(5)),
    |a| Issue::TITLE.within(a).starts_with(LONG.0),
    |a| Issue::TITLE.within(a).ends_with(LONG.0),
    |a| Issue::TITLE.within(a).contains(LONG.0),
    |a| Issue::TITLE.within(a).ascii_ci().eq(LONG),
    |a| Issue::TITLE.within(a).ascii_ci().ne(LONG),
    |a| Issue::TITLE.within(a).ascii_ci().is_in([LONG; 2]),
    |a| Issue::TITLE.within(a).ascii_ci().not_in([LONG; 2]),
    |a| Issue::TITLE.within(a).ascii_ci().starts_with(LONG.0),
    |a| Issue::TITLE.within(a).ascii_ci().ends_with(LONG.0),
    |a| Issue::TITLE.within(a).ascii_ci().contains(LONG.0),
    // a stretch, and one that is an instant
    |a| Issue::SPAN.within(a).overlaps(1..9),
    |a| Issue::SPAN.within(a).overlaps(9..9),
    |a| Issue::SPAN.within(a).encloses(1..9),
    |a| Issue::SPAN.within(a).encloses(9..9),
    |a| Issue::SPAN.within(a).enclosed_by(1..9),
    |a| Issue::SPAN.within(a).enclosed_by(9..9),
    // a collection
    |a| Issue::TAGS.any(Issue::TAGS.item().within(a).eq(LONG)),
    |a| Issue::TAGS.all(Issue::TAGS.item().within(a).eq(LONG)),
    |a| Issue::TAGS.none(Issue::TAGS.item().within(a).eq(LONG)),
    |a| Issue::TAGS.within(a).is_empty(),
    |a| Issue::TAGS.within(a).has(LONG),
    |a| Issue::TAGS.within(a).has_all([LONG; 3]),
    |a| Issue::TAGS.within(a).has_any([LONG; 3]),
    |a| Issue::TAGS.within(a).within_set([LONG; 3]),
    |a| Issue::TAGS.within(a).count().eq(2),
    |a| Issue::TAGS.within(a).count().ne(2),
    |a| Issue::TAGS.within(a).count().is_in(0..9),
    |a| Issue::TAGS.within(a).count().not_in(0..9),
    |a| Issue::TAGS.within(a).count().lt(2),
    |a| Issue::TAGS.within(a).count().le(2),
    |a| Issue::TAGS.within(a).count().gt(2),
    |a| Issue::TAGS.within(a).count().ge(2),
    // a relation
    |a| Issue::PROJECT.within(a).is_found(),
    |a| Issue::PROJECT.is(Project::ID.within(a).eq(7)),
    |a| Issue::PROJECTS.any(Project::ID.within(a).eq(7)),
    |a| Issue::PROJECTS.all(Project::ID.within(a).eq(7)),
    |a| Issue::PROJECTS.none(Project::ID.within(a).eq(7)),
    |a| Issue::PROJECTS.within(a).is_empty(),
    |a| Issue::PROJECTS.within(a).count().ge(2),
    // several
    |a| {
      let one = Issue::PROJECT.then(Project::ID).within(a.clone()).lt(9);
      let two = !Issue::TITLE.within(a.clone()).eq(LONG);
      let all = [
        one.clone().or(two.clone()),
        Filter::always_in(a.clone()),
        two,
      ];
      Filter::any_in(
        [Filter::all_in(all, a.clone()), one.clone().and(one).not()],
        a,
      )
    },
  ];
  all.into()
}

#[test]
fn a_filter_beside_the_heap_asks_it_for_nothing() {
  let none = Metered::granting(0);
  for (n, on_heap) in each().into_iter().enumerate() {
    let said = format!("{:?}", on_heap(Global));
    let asked = whole_or_out_of_memory(|memory| {
      let make = each()[n];
      let made = Heap::metered(&none, || make(memory));
      let there = format!("{made:?}");
      Heap::metered(&none, || drop(made));
      assert!(memory.refused() > 0 || there == said, "{there}, and {said}");
      there
    });
    // it asks there as often as it does on the heap
    assert!(asked > 0 && asked == whole(|| on_heap(Global)), "{said}");
  }
  assert_eq!(none.asked(), 0);
}

#[test]
fn a_filter_is_copied_from_one_memory_into_another() {
  let (none, from) = (Metered::granting(0), Metered::granting_all());
  for make in each() {
    let (made, before) = (make(&from), from.asked());
    let asked = whole_or_out_of_memory(|memory| {
      let copy = Heap::metered(&none, || made.copy_in(memory));
      let there = format!("{copy:?}");
      Heap::metered(&none, || drop(copy));
      assert!(memory.refused() > 0 || there == format!("{made:?}"));
      there
    });
    assert!(asked > 0 && from.asked() == before, "{made:?}")
  }
  assert_eq!((none.asked(), from.held()), (0, 0));
}

/// The two are of one type. What is joined asks either for more room, and no third one.
#[test]
fn a_filter_can_lie_in_two_memories() {
  let asked = whole_or_out_of_memory(|memory| {
    let (other, third) = (Metered::granting_all(), Metered::granting(0));
    let few = || Issue::TITLE.within(memory).eq(LONG);
    let more = || Issue::ID.within(&other).is_in(0..9);
    let joined = Filter::all_in([few(), more(), few()], &third).or(more());
    let said = format!("{joined:?}");
    drop(joined);
    assert_eq!((other.held(), third.asked()), (0, 0));
    #[cfg(case_two_memories_in_one_filter)]
    let _ = few().and(one());
    #[cfg(case_a_step_behind_the_memory)]
    let _ = Issue::PROJECT.within(memory).then(Project::ID).eq(1);
    #[cfg(case_a_memory_that_is_not_shared)]
    let _ = Issue::ID.within(Metered::granting_all());
    said
  });
  assert!(asked > 0)
}

#[test]
fn a_request_is_whole_or_out_of_memory() {
  let rows: Vec<_> = (0..300).map(|n| Project { id: n % 150 }).collect();
  let issue = Issue {
    id: 1,
    project_id: 2,
    state: State(0),
    project_ids: (0..300).map(|n| n % 150).collect(),
  };
  let shift = Shift {
    end: Some(5),
    ..DAY
  };
  let room = LONG;
  let seats = [1, 2, 1].map(|no| Seat { room, no, shift });
  let keys = [1, 2, 1].map(|no| (LONG, no));
  let page = Take::first(20).after(LONG.0).before(LONG.0);
  let full = || {
    let sorted = Request::list().order([Issue::ID.asc(), Issue::TITLE.desc()]);
    let sorted = sorted.order([Issue::PROJECT.then(Project::ID).asc()]);
    let filtered = sorted.filter(one()).filter(some());
    let with = filtered.with(Issue::PROJECT.then(Project::ID)).take(page);
    with.with(Issue::PROJECT.then(Project::ID))
  };
  let made = full();
  let asked = [
    whole(Request::<Issue>::list),
    whole(|| Request::from(some())),
    whole(full),
    whole(|| made.clone()),
    whole(|| Request::<Issue>::by_id(&7)),
    whole(|| Request::<Issue>::by_ids(&[7, 8, 7]).filter(some())),
    whole(|| Request::<Issue>::by_ids([7, 8, 7].iter().filter(|n| **n > 7))),
    whole(|| Request::targets(Project::ISSUES, &rows).take(page)),
    whole(|| Request::targets(Project::ISSUES, &rows).clone()),
    whole(|| Request::targets(Issue::PROJECTS, [&issue])),
    whole(|| Request::<Seat>::by_ids(&keys)),
    whole(|| Request::targets(Seat::SAME, &seats)),
  ];
  assert!(asked.iter().all(|n| *n > 0), "{asked:?}");
}

/// `there` asks in a caller's memory for what `here` asks for on the heap. It is copied from there
/// into another.
fn asks<E>(there: impl Fn(&Metered) -> Request<E, &Metered>, here: impl Fn() -> Request<E>) {
  let said = format!("{:?}", here());
  let same = |memory: &Metered, words: String| {
    assert!(memory.refused() > 0 || words == said, "{words}, and {said}");
    words
  };
  let asked = whole_or_out_of_memory(|memory| same(memory, beside(|| there(memory))));
  // it asks there as often as it does on the heap
  assert!(asked > 0 && asked == whole(&here), "{said}");
  let from = Metered::granting_all();
  let (made, before) = (there(&from), from.asked());
  let copied = whole_or_out_of_memory(|memory| same(memory, beside(|| made.copy_in(memory))));
  assert!(copied > 0 && from.asked() == before, "{said}");
}

macro_rules! asks {
  ($($memory:ident: $ask:expr;)+) => {
    $(asks(|$memory| $ask, || {
      let $memory = Global;
      $ask
    });)+
  };
}

#[test]
fn a_request_beside_the_heap_asks_it_for_nothing() {
  let projects: Vec<_> = (0..300).map(|n| Project { id: n % 150 }).collect();
  let issue = Issue {
    id: 1,
    project_id: 2,
    state: State(0),
    project_ids: vec![1, 2, 1],
  };
  let shift = Shift {
    end: Some(5),
    ..DAY
  };
  let room = LONG;
  let seats = [1, 2, 1].map(|no| Seat { room, no, shift });
  let name = Issue::PROJECT.then(Project::ID);
  let page = Take::first(20).after(LONG.0).before(LONG.0);
  asks! {
    a: Request::<Issue, _>::list_in(a);
    a: Request::from(Issue::TITLE.within(a).eq(LONG)).order([name.asc()]).with(name).take(page);
    a: Request::list_in(a).filter(Issue::ID.within(a).lt(9)).take(page).clone();
    a: Request::<Issue, _>::by_id_in(&7, a).filter(Issue::TITLE.within(a).eq(LONG));
    a: Request::<Seat, _>::by_ids_in(&[(LONG, 1), (LONG, 2)], a).clone();
    a: Request::targets_in(Project::ISSUES, &projects, a);
    a: Request::targets_in(Issue::PROJECTS, [&issue], a);
    a: Request::targets_in(Seat::SAME, &seats, a);
  }
}

/// A condition that is joined to it may stay where it was made. What is said later is kept where
/// the request was begun, and all of a copy is.
#[test]
fn a_request_stays_in_the_memory_in_which_it_was_begun() {
  let (own, other) = (Metered::granting_all(), Metered::granting_all());
  let larger = (0..9).map(|n| Issue::ID.within(&other).is_in([n, n + 9]));
  let asked = Request::list_in(&own).filter(Filter::any_in(larger, &other));
  assert!(own.held() == 0 && other.held() > 0);
  let before = (own.asked(), other.asked());
  let asked = asked
    .order([Issue::ID.asc()])
    .with(Issue::PROJECT.then(Project::ID))
    .take(Take::first(20).after(LONG.0).before(LONG.0));
  let copy = asked.clone();
  // four things were said later, and the copy has these and the two lists of its condition
  assert!(own.asked() >= before.0 + 10);
  assert_eq!(other.asked(), before.1);
  #[cfg(case_two_memories_in_one_request)]
  let _ = asked.filter(one());
  drop(asked);
  assert_eq!(other.held(), 0);
  drop(copy);
  assert_eq!(own.held(), 0);
}

#[test]
fn a_guard_beside_the_heap_asks_it_for_nothing() {
  let by = Viewer { team: LONG };
  let said = format!("{:?}", Sprint::guard(&by));
  let asked = whole_or_out_of_memory(|memory| {
    let there = beside(|| Sprint::guard_in(&by, memory));
    assert!(memory.refused() > 0 || there == said, "{there}, and {said}");
    there
  });
  // the one on the heap is made there, and copied
  assert!(asked > 0 && 2 * asked == whole(|| Sprint::guard(&by)));
}

#[test]
fn a_context_is_kept_in_the_memory_of_its_query() {
  let by = Viewer { team: LONG };
  let team = |of: Context<&Metered>| of.get().downcast_ref::<Viewer>().map(|by| by.team.0);
  let asked = whole_or_out_of_memory(|memory| {
    let kept = || Context::new_in(by, memory)?.copy_in(memory).map(team);
    let there = beside(kept);
    assert!(memory.refused() > 0 || there.contains(LONG.0), "{there}");
    there
  });
  assert_eq!(asked, 2);
  // `clone` stays in that memory, and `copy_in` goes into another of its type
  let (own, other) = (Metered::granting_all(), Metered::granting_all());
  let first = Context::new_in(by, &own).unwrap();
  let copy = first.clone();
  assert_eq!((own.asked(), other.asked()), (2, 0));
  let there = first.copy_in(&other).unwrap();
  assert_eq!((own.asked(), other.asked()), (2, 1));
  drop((first, copy));
  assert_eq!((own.held(), team(there)), (0, Some(LONG.0)));
}

#[test]
fn a_value_and_a_context_are_whole_or_out_of_memory() {
  let (text, bytes) = (ValueRef::Text(LONG.0), ValueRef::Bytes(LONG.0.as_bytes()));
  let weight = Wide(9);
  let asked = [
    whole(|| String::lift(text)),
    whole(|| packvec::Utf8Bytes::lift(text)),
    whole(|| Blob::lift(bytes)),
    whole(|| NumberBuf::try_from(Number::wide(&weight))),
    whole(|| NumberBuf::parse("12345678901234567890123456789012345678901234567890", 99)),
    whole(|| Context::new([7; 9]).map(|of| of.get().is::<[i32; 9]>())),
  ];
  assert!(asked.iter().all(|n| *n > 0), "{asked:?}");
}

// ---- what has nothing to do with memory is said before the lack of it
/// What is made where nothing is left says that limit. Gives how many requests there were.
fn over<T: Debug>(limit: Limit, make: impl FnOnce() -> T) -> usize {
  let none = Metered::granting(0);
  let said = format!("{:?}", Heap::metered(&none, make));
  // in the words of a filter, and in those of a request
  let words = [format!("[too many {limit}]"), format!("which: {limit:?},")];
  assert!(words.iter().any(|w| said.contains(w)), "{limit:?}: {said}");
  none.asked()
}

/// It says so before it asks for any memory.
fn refused<T: Debug>(limit: Limit, make: impl FnOnce() -> T) {
  assert_eq!(over(limit, make), 0, "{limit:?}")
}

#[test]
fn a_key_without_a_stored_form_is_said_before_the_memory() {
  let issue = Issue {
    id: 1,
    project_id: 2,
    state: State(7),
    project_ids: vec![],
  };
  let said = [0, 1, 9].map(|n| {
    let few = Metered::granting(n);
    let made = Heap::metered(&few, || Request::targets(Issue::ALIKE, [&issue]));
    (few.refused() > 0, format!("{made:?}"))
  });
  // the members are asked for first, and for a key that is refused nothing is
  assert_eq!(said[0], (true, "Request(OutOfMemory)".into()));
  assert!(!said[1].0 && said[1] == said[2], "{said:?}");
  assert!(said[1].1.contains("Issue.state"), "{said:?}");
}

/// Neither that part nor one after it is copied.
#[test]
fn a_key_that_is_too_long_is_said_before_the_memory() {
  let room = Text("t".repeat(Limit::OperandBytes.cap() as usize + 1).leak());
  let seat = Seat {
    room,
    no: 1,
    shift: DAY,
  };
  let makes: [&dyn Fn() -> Request<Seat>; 2] = [&|| Request::by_id(&(room, 1)), &|| {
    Request::by_rows([&seat])
  }];
  for make in makes {
    let small = Metered::up_to(1 << 10);
    let said = format!("{:?}", Heap::metered(&small, make));
    assert!(said.contains("which: OperandBytes,"), "{said}");
    assert_eq!(small.refused(), 0)
  }
}

#[test]
fn a_limit_is_said_before_the_memory() {
  let title = Issue::TITLE;
  let of = |limit: Limit, more: usize| limit.cap() as usize + more;
  let long = &*"t".repeat(of(Limit::OperandBytes, 1)).leak();
  // it is no longer than it may be, and the end of the texts that begin with it is
  let end = "t".repeat(of(Limit::OperandBytes, 0) - 1) + "\u{7f}";
  let token = "t".repeat(of(Limit::Token, 1));
  refused(Limit::OperandBytes, || title.eq(Text(long)));
  refused(Limit::OperandBytes, || title.ends_with(long));
  refused(Limit::OperandBytes, || title.starts_with(long));
  refused(Limit::OperandBytes, || title.ascii_ci().starts_with(&end));
  refused(Limit::NumberBytes, || {
    Issue::WEIGHT.eq(Wide(of(Limit::NumberBytes, 1) / 8 + 1))
  });
  refused(Limit::Items, || Issue::ID.is_in(0..));
  refused(Limit::Items, || {
    Request::<Issue>::by_ids(std::iter::repeat(&7))
  });
  let keys = [Issue::ID.asc(); 9];
  let made = Request::<Issue>::list();
  let copy = made.clone();
  refused(Limit::SortKeys, || copy.order(keys));
  let copy = made.clone();
  refused(Limit::Token, || copy.take(Take::first(1).after(&token)));

  // whichever comes first, and also where the other one had no room
  let many = || Issue::ID.is_in(0..);
  over(Limit::Items, || one().and(many()));
  over(Limit::Items, || many().or(one()));
  over(Limit::Items, || !Filter::all([one(), one(), many(), one()]));
  over(Limit::Items, || Request::from(one()).filter(many()));
  over(Limit::Items, || Request::from(many()).filter(one()));
  over(Limit::SortKeys, || Request::<Issue>::list().order(keys));
  over(Limit::Token, || {
    Request::<Issue>::list().take(Take::last(1).before(&token))
  });
}

/// A filter is closed by a node of its own, which is counted with those inside.
#[test]
fn the_last_node_is_counted_before_the_memory() {
  let half = Limit::Nodes.cap() as i64 / 2;
  let group = || Filter::all((0..half).map(|n| Issue::ID.eq(n)));
  let (one, two) = (group(), group());
  refused(Limit::Nodes, || one.and(two));
}

#[test]
fn a_page_that_is_too_long_is_said_before_the_memory() {
  let token = "t".repeat(1 << 10);
  let most = Limit::PageSize.cap();
  let made = Request::<Issue>::list();
  for take in [Take::first(most + 1), Take::last(most + 1)] {
    let copy = made.clone();
    refused(Limit::PageSize, || copy.take(take.after(&token)));
  }
  let fits = format!("{:?}", made.take(Take::first(most)));
  assert!(fits.contains("size: Some(10000)"), "{fits}");
}

/// A value of several parts is one value: each part is measured, wherever the memory ends.
#[test]
fn each_part_of_a_value_is_measured_whatever_the_memory() {
  let long = Text("t".repeat(Limit::OperandBytes.cap() as usize + 1).leak());
  let of = |room| Shift {
    start: 1,
    end: None,
    room,
  };
  over(Limit::OperandBytes, || Seat::SHIFT.eq(of(long)));
  over(Limit::OperandBytes, || Issue::TITLE.in_range(LONG..long));
}

/// The members of the key are asked for, and nothing else before it is measured.
#[test]
fn a_single_key_is_measured_before_its_room() {
  let long = Text("t".repeat(Limit::OperandBytes.cap() as usize + 1).leak());
  let seat = |room| Seat {
    room,
    no: 1,
    shift: DAY,
  };
  let makes: [&dyn Fn() -> Request<Seat>; 2] = [&|| Request::by_id(&(long, 1)), &|| {
    Request::by_rows([&seat(long)])
  }];
  for make in makes {
    let few = Metered::granting(1);
    let said = format!("{:?}", Heap::metered(&few, make));
    assert!(said.contains("which: OperandBytes,"), "{said}");
    assert_eq!(few.refused(), 0)
  }
}

/// Limbs on top that only repeat the sign ask for no room.
#[test]
fn a_number_takes_room_for_its_value_alone() {
  struct Low;

  impl Limbs for Low {
    fn negative(&self) -> bool {
      false
    }

    fn limbs(&self) -> usize {
      1 << 20
    }

    fn limb(&self, i: usize) -> u64 {
      if i < 3 { 7 } else { 0 }
    }
  }

  let small = Metered::up_to(1 << 10);
  let made = Heap::metered(&small, || {
    let n = Number::wide(&Low);
    let cut = n.over(9).fit(Holds::signed(256));
    (NumberBuf::try_from(n), cut)
  });
  assert!(matches!(made, (Ok(_), Ok(Fit::Between(_)))), "{made:?}");
  assert_eq!(small.refused(), 0);
}

/// Says the limit where the memory ends at the first of too many, which do not say how many they
/// are, and reads one past the cap.
fn counted_on<T: Debug, V>(
  limit: Limit,
  one: impl Fn() -> V,
  make: impl FnOnce(&mut dyn Iterator<Item = V>) -> T,
) {
  let mut read = 0;
  let mut each = std::iter::from_fn(|| {
    read += 1;
    Some(one())
  });
  assert!(over(limit, || make(&mut each)) > 0);
  assert_eq!(read, limit.cap() + 1, "{limit:?}");
}

#[test]
fn too_many_filters_are_counted_where_the_memory_ends() {
  counted_on(Limit::Nodes, one, |each| Filter::all(each));
  counted_on(Limit::Nodes, one, |each| Filter::any(each));
  // so many without room are not too many
  let none = Metered::granting(0);
  let most = Limit::Nodes.cap() as usize;
  let made = Heap::metered(&none, || {
    Filter::all(std::iter::repeat_with(one).take(most))
  });
  assert_eq!(format!("{made:?}"), "[no memory was left]");
}

#[test]
fn too_many_items_are_counted_where_the_memory_ends() {
  counted_on(Limit::Items, || LONG, |each| Issue::TITLE.is_in(each));
  counted_on(
    Limit::Items,
    || LONG,
    |each| Issue::TITLE.ascii_ci().not_in(each),
  );
  // two that it says, for which there is no room, and more that it does not
  counted_on(
    Limit::Items,
    || LONG,
    |each| Issue::TITLE.is_in([LONG, LONG].into_iter().chain(each.skip(2))),
  );
}

#[test]
fn too_many_keys_are_counted_where_the_memory_ends() {
  let seat = Seat {
    room: LONG,
    no: 1,
    shift: DAY,
  };
  let key = (LONG, 1);
  counted_on(Limit::Items, || &key, |each| Request::<Seat>::by_ids(each));
  counted_on(
    Limit::Items,
    || &seat,
    |each| Request::<Seat>::by_rows(each),
  );
}

//! Entities as another crate writes them by hand, and what must not compile: each beside lines
//! that do.
//!
//! case_order_on_equal: E0277, "this type's operators do not include an order"
//! case_order_on_flags: E0277, "this type's operators do not include an order"
//! case_order_on_a_composite: E0599
//! case_text_on_a_number: E0277, "this type's operators do not include text search"
//! case_equality_that_is_not_there: E0277, "this type's operators do not include equality"
//! case_folded_equality_that_is_not_there: E0277, "this type's operators do not include equality"
//! case_equality_of_an_opaque_whole: E0277, "this type's operators do not include equality"
//! case_equality_of_a_list: E0277, "a collection is asked through its elements"
//! case_elements_of_bytes: E0599
//! case_null_on_never: E0277, "this member is never null"
//! case_another_entity: E0308
//! case_two_members: E0308
//! case_the_row_inside_an_element: E0308
//! case_a_foreign_element: E0308
//! case_null_twice: E0277, "is no shape"
//! case_a_composite_without_its_word: E0277, "a composite stands in a path as `Whole<Place>`"
//! case_a_list_of_lists: E0080, "louver has no operators on a list of lists"
//! case_a_member_beyond_them_all: E0080, "a type has at most 32,768 members"
//! case_a_member_beyond_a_reference: E0277, "a path through a reference names no member of this row"
//! case_nine_steps: E0080, "a path has at most eight steps"
//! case_a_key_that_may_be_null: E0308
//! case_a_key_that_says_null: E0277, "is no key of `Unit`"
//! case_a_key_without_an_order: E0277, "this type's operators do not include an order"
//! case_a_key_of_nine_parts: E0277, "is no key of `Unit`"
//! case_a_key_of_another_type: E0271
//! case_a_key_of_nobody: E0080, "a key or a `unique` names a member that is not here"
//! case_guarded_without_a_guard: E0277, "says `guarded`, and has no guard"
//! case_a_guard_of_another_context: E0271
//! case_a_guard_on_unguarded: E0271
//! case_a_guard_on_a_composite: E0277, "an entity says `guarded` or `unguarded`"
//! case_a_composite_as_rows: E0277, "an entity says `guarded` or `unguarded`"
//! case_rows_as_a_composite: E0277, "a composite has no guard of its own"
//! case_a_meta_by_hand: E0451
//! case_a_name_of_nothing: E0080, "this is no name for a type"
//! case_a_member_of_no_name: E0080, "this is no name for a member or a relation"
//! case_an_earlier_name_of_nothing: E0080, "this is no earlier name"
//! case_a_name_given_twice: E0080, "two members or relations have one name"
//! case_a_relation_named_like_a_member: E0080, "two members or relations have one name"
//! case_a_member_out_of_its_place: E0080, "the number of a member or a relation is its place here"
//! case_a_relation_out_of_its_place: E0080, "the number of a member or a relation is its place here"
//! case_a_member_from_beyond: E0080, "only a member of the type itself has metadata here"
//! case_derived_from_itself: E0080, "a derived member follows from members that are not derived"
//! case_derived_from_a_derived: E0080, "a derived member follows from members that are not derived"
//! case_derived_from_nobody: E0080, "a derived member names a member that is not here"
//! case_max_on_a_number: E0080, "`max` is for text and bytes"
//! case_nulls_on_never: E0080, "a member that is never null sorts no nulls"
//! case_clients_place_no_nulls: E0080, "a member that is never null sorts no nulls"
//! case_a_unique_of_nothing: E0080, "a `unique` names no member"
//! case_a_unique_of_nobody: E0080, "a key or a `unique` names a member that is not here"
//! case_a_unique_of_a_list: E0080, "a key or a `unique` names a collection"
//! case_a_unique_of_a_relation: E0080, "a `unique` names what is no member"
//! case_a_composite_with_a_revision: E0080, "a composite has no revision"
//! case_a_whole_of_nothing: E0080, "a composite is compared as a whole, and has no member"
//! case_a_whole_with_a_list: E0080, "a composite is compared as a whole, and one of its members cannot be"
//! case_a_whole_with_a_memo: E0080, "a composite is compared as a whole, and one of its members cannot be"
//! case_an_order_over_nulls: E0080, "a composite can be a key, and one of its members cannot be"
//! case_operators_of_text_on_a_whole: E0277, "these operators do not exist on a composite"
//! case_half_a_key: E0080, "a reference names every part of its target's key"
//! case_half_a_key_in_a_list: E0080, "a reference names every part of its target's key"
//! case_a_relation_of_nobody: E0080, "a relation compares a member that is not here"
//! case_a_way_back_of_nobody: E0080, "a relation compares a member that is not here"
//! case_no_pair: E0080, "a relation has one to nine pairs"
//! case_ten_pairs: E0080, "a relation has one to nine pairs"
//! case_a_pair_of_two_types: E0308
//! case_a_pair_without_equality: E0277, "this type's operators do not include equality"
//! case_far_in_a_pair: E0277, "a path through a reference names no member of this row"
//! case_a_far_unique: E0277, "a path through a reference names no member of this row"
//! case_join_to_many_as_one: E0080, "to one: the pairs cover the target's key or a `unique`"
//! case_two_may_point_back: E0080, "back to one: mark the reference `unique`"
//! case_back_of_a_way_back: E0080, "a way back is made from the reference"
//! case_back_of_nothing: E0599
//! case_back_of_a_member: E0599
//! case_back_of_another: E0308
//! case_unguarded_to_guarded: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_to_another_context: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_a_composite_elsewhere: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_through_a_composite_elsewhere: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_elements_elsewhere: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_a_join_to_guarded: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_a_join_to_one_guarded: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_a_list_of_references_to_guarded: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_a_way_back_to_guarded: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_a_way_back_to_one_guarded: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_each_elsewhere: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_all_elements_elsewhere: E0277, "a relation would reach rows that need a guard this side cannot give"
//! case_members_of_a_codec: E0308
//! case_a_lift_of_another: E0308
//! case_a_lift_too_long: E0080, "the lift and the reference's member make more than eight steps"
//! case_each_of_many: E0308
//! case_is_on_many: E0277, "this relation leads to many rows"
//! case_then_on_many: E0277, "this relation leads to many rows"
//! case_any_on_one: E0277, "this relation leads to at most one row"
//! case_a_guard_word_of_ones_own: E0277, "cannot have this guard word"
#![allow(unexpected_cfgs, dead_code)]
use louver::{enums::*, guard::*, ops, path::*, *};

/// How a field is read, for these entities alone.
trait Held {
  fn cell(&self) -> Cell<'_>;

  fn each(&self, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl<T: Held> Held for Option<T> {
  fn cell(&self) -> Cell<'_> {
    self.as_ref().map_or(Cell::Null, Held::cell)
  }

  fn each(&self, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    self.as_ref().and_then(|v| v.each(f))
  }
}

impl<T: Held> Held for Vec<T> {
  fn cell(&self) -> Cell<'_> {
    Cell::List
  }

  fn each(&self, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    Some(self.iter().any(|v| f(v.cell())))
  }
}

impl<T: Held> Held for Box<T> {
  fn cell(&self) -> Cell<'_> {
    (**self).cell()
  }
}

macro_rules! held {
  (rows $($t:ty)*) => { $(impl Held for $t {
    fn cell(&self) -> Cell<'_> { Cell::Row(self) }
  })* };
  ($($t:ty)*) => { $(impl Held for $t {
    fn cell(&self) -> Cell<'_> { Cell::Value(<$t>::lower(self).into()) }
  })* };
}

held!(i64 String State Rights Memo);

impl Held for packvec::Bytes {
  fn cell(&self) -> Cell<'_> {
    Cell::Value(ValueRef::Bytes(self.as_ref()))
  }
}

held!(rows Place Tie Shift Deep Loose);

macro_rules! row {
  ($T:ty: $($n:literal $f:ident)*) => {
    impl Row for $T {
      type Entity = Self;

      fn cell(&self, member: u16) -> Cell<'_> {
        match member {
          $($n => Held::cell(&self.$f),)*
          _ => Cell::Null,
        }
      }

      fn each(&self, member: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
        match member {
          $($n => Held::each(&self.$f, f),)*
          _ => None,
        }
      }
    }
  };
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
  #[default]
  Todo,
  Done,
}

static STATE: EnumMeta =
  EnumMeta::by_name("state", &[EnumValue::new("todo"), EnumValue::new("done")]);

impl Scalar for State {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;
  const ENUM: Option<&'static EnumMeta> = Some(&STATE);

  fn lower(v: &Self) -> &str {
    match v {
      Self::Todo => "todo",
      Self::Done => "done",
    }
  }
}

#[derive(Clone, Copy, Debug, Default)]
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

/// A text that is searched and never compared.
#[derive(Clone, Debug, Default)]
struct Memo(String);

impl Scalar for Memo {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Ops<false, false, true, false, false>;

  fn lower(v: &Self) -> &str {
    &v.0
  }
}

// ---- what a hand writes for an entity
#[derive(Clone)]
struct Viewer {
  tenant: i64,
}

#[derive(Clone, Default)]
struct Issue {
  project_id: i64,
  no: i64,
  tenant: i64,
  title: Option<String>,
  state: State,
  parent_no: Option<i64>,
  tags: Vec<Option<String>>,
  ties: Vec<Tie>,
  filed: Option<Place>,
  shift: Shift,
  rights: Rights,
  digest: packvec::Bytes,
  memo: Memo,
}

impl Issue {
  const PROJECT_ID: Path<Issue, i64> = Path::new(0);
  const NO: Path<Issue, i64> = Path::new(1);
  const TENANT: Path<Issue, i64> = Path::new(2);
  const TITLE: Path<Issue, String, Maybe> = Path::new(3);
  const STATE: Path<Issue, State> = Path::new(4);
  const PARENT_NO: Path<Issue, i64, Maybe> = Path::new(5);
  const TAGS: Path<Issue, List<Nullable<String>>> = Path::new(6);
  const TIES: Path<Issue, List<Whole<Tie>>> = Path::new(7);
  const FILED: Path<Issue, Whole<Place>, Maybe> = Path::new(8);
  const SHIFT: Path<Issue, Whole<Shift>> = Path::new(9);
  const RIGHTS: Path<Issue, Rights> = Path::new(10);
  const DIGEST: Path<Issue, Blob> = Path::new(11);
  const MEMO: Path<Issue, Memo> = Path::new(12);

  const PROJECT: Link<Issue, Project, One> =
    Link::reference(0, "project", &[pair(Issue::PROJECT_ID, Project::KEY.0)]);
  const PARENT: Link<Issue, Issue, One> = Link::reference(
    1,
    "parent",
    &[
      pair(Issue::PROJECT_ID, Issue::KEY.0),
      pair(Issue::PARENT_NO, Issue::KEY.1),
    ],
  );
  const PARTS: Link<Issue, Issue, Many> = Issue::PARENT.back(2, "parts");
  const TIED: Link<Issue, Issue, Many> = Issue::TIES.each(Tie::ISSUE).back(3, "tied");
}

row!(Issue: 0 project_id 1 no 2 tenant 3 title 4 state 5 parent_no 6 tags 7 ties 8 filed 9 shift 10 rights 11 digest 12 memo);

impl Members for Issue {
  type Guarding = NeedsGuard<Viewer>;
  const PARTS: Parts = Parts::new(
    "Issue",
    &[
      Issue::PROJECT_ID.named("project_id"),
      Issue::NO.named("no"),
      Issue::TENANT
        .named("tenant")
        .with_policy(PolicyWord::Restricted),
      Issue::TITLE
        .named("title")
        .with_max(200)
        .with_was(&["name"])
        .with_nulls(NullPlace::Last)
        .with_client_nulls(),
      Issue::STATE.named("state"),
      Issue::PARENT_NO.named("parent_no"),
      Issue::TAGS.named("tags"),
      Issue::TIES.named("ties"),
      Issue::FILED.named("filed"),
      Issue::SHIFT.named("shift"),
      Issue::RIGHTS.named("rights"),
      Issue::DIGEST.named("digest"),
      Issue::MEMO.named("memo"),
    ],
    &[
      Issue::PROJECT.raw(),
      Issue::PARENT.raw(),
      Issue::PARTS.raw(),
      Issue::TIED.raw(),
    ],
  )
  .with_was(&["Ticket"])
  .with_revision(3);
}

impl Entity for Issue {
  type Key = (i64, i64);
  type KeyPaths = (Path<Issue, i64>, Path<Issue, i64>);
  const KEY: Self::KeyPaths = (Issue::PROJECT_ID, Issue::NO);
}

impl Guarded for Issue {
  type By = Viewer;

  fn guard(by: &Viewer) -> Filter<Self> {
    Issue::TENANT
      .eq(by.tenant)
      .and(Issue::PROJECT.is(Project::NAME.ne(String::new())))
  }
}

// It has the whole checked where it stands: a constant that nobody uses is not evaluated.
const _: &Meta = Meta::of::<Issue>();

// ---- the same for the rest, by a macro
macro_rules! members {
  ($T:ident: $guarding:ty {
    $($n:literal $C:ident $f:ident: $t:ty => $k:ty, $null:ident $(, $with:ident($($arg:tt)*))*;)*
  } [$($r:expr),*] $($more:ident($($of:tt)*))*) => {
    #[derive(Clone, Default)]
    struct $T {
      $($f: $t),*
    }

    impl $T {
      $(const $C: Path<$T, $k, $null> = Path::new($n);)*
    }
    row!($T: $($n $f)*);
    impl Members for $T {
      type Guarding = $guarding;
      const PARTS: Parts = Parts::new(
        stringify!($T),
        &[$($T::$C.named(stringify!($f))$(.$with($($arg)*))*),*],
        &[$($r.raw()),*],
      )$(.$more($($of)*))*;
    }

    const _: &Meta = Meta::of::<$T>();
  };
}

macro_rules! keyed {
  ($T:ident, $value:ty, ($($C:ident: $k:ty),+) $(, unique $unique:expr)?) => {
    impl Entity for $T {
      type Key = $value;
      type KeyPaths = ($(Path<$T, $k>,)+);
      const KEY: Self::KeyPaths = ($($T::$C,)+);
      $(const UNIQUE: &'static [&'static [Steps]] = $unique;)?
    }
  };
}

members!(Project: NeedsGuard<Viewer> {
  0 ID id: i64 => i64, Never;
  1 NAME name: String => String, Never;
  2 OWNER_ID owner_id: Option<i64> => i64, Maybe;
} [Project::ISSUES]);

keyed!(Project, i64, (ID: i64), unique &[&[Project::OWNER_ID.steps()]]);

impl Project {
  const ISSUES: Link<Project, Issue, Many> = Issue::PROJECT.back(0, "issues");

  #[cfg(case_back_of_nothing)]
  const X: Link<Project, Issue, Many> = Issue::PROJEKT.back(1, "x");

  #[cfg(case_back_of_a_member)]
  const X: Link<Project, Issue, Many> = Issue::NO.back(1, "x");

  #[cfg(case_back_of_another)]
  const X: Link<Project, Issue, Many> = Issue::PARENT.back(1, "x");
}

impl Guarded for Project {
  type By = Viewer;

  fn guard(_: &Viewer) -> Filter<Self> {
    Filter::always()
  }
}

// composites: one that holds a reference to a guarded entity, and says by whom that is guarded
members!(Tie: Inside<Viewer> {
  0 PROJECT_ID project_id: i64 => i64, Never;
  1 NO no: Option<i64> => i64, Maybe;
  2 NOTE note: String => String, Never;
} [Tie::ISSUE]);

impl Tie {
  const ISSUE: Link<Tie, Issue, One> = Link::reference(
    0,
    "issue",
    &[
      pair(Tie::PROJECT_ID, Issue::KEY.0),
      pair(Tie::NO, Issue::KEY.1),
    ],
  );
}

members!(Place: Inside<Viewer> {
  0 CITY city: String => String, Never;
  1 PROJECT_ID project_id: Option<i64> => i64, Maybe;
} [Place::PROJECT]);

impl Place {
  const PROJECT: Link<Place, Project, One> =
    Link::reference(0, "project", &[pair(Place::PROJECT_ID, Project::KEY.0)]);
}

members!(Shift: Anywhere {
  0 START start: i64 => i64, Never;
  1 END end: i64 => i64, Never;
  2 HOURS hours: i64 => i64, Never, with_derived(&[0, 1]);
} []);

impl Ranged for Shift {
  type Point = i64;
  const START: Path<Self, i64> = Shift::START;
  const END: Path<Self, i64> = Shift::END;
}

// it holds itself, and nothing can be asked of it as a whole
members!(Deep: Inside<Viewer> {
  0 INNER inner: Option<Box<Deep>> => Whole<Deep>, Maybe;
  1 TIE tie: Tie => Whole<Tie>, Never;
} [Deep::ISSUE]);

impl Deep {
  /// Its members lie one composite further in.
  const ISSUE: Link<Deep, Issue, One> = Link::reference(
    0,
    "issue",
    &[
      pair(Deep::TIE.then(Tie::PROJECT_ID), Issue::KEY.0),
      pair(Deep::TIE.then(Tie::NO), Issue::KEY.1),
    ],
  );
  const SIX: Path<Deep, Whole<Deep>, Maybe> = Deep::INNER
    .then(Deep::INNER)
    .then(Deep::INNER)
    .then(Deep::INNER)
    .then(Deep::INNER)
    .then(Deep::INNER);

  /// Eight steps: six to the composite, and two from there to the members of the reference.
  const LIFTED: Link<Deep, Issue, One> = Deep::SIX.to(Deep::ISSUE);

  #[cfg(case_a_lift_too_long)]
  const X: Link<Deep, Issue, One> = Deep::SIX.then(Deep::INNER).to(Deep::ISSUE);
  const EIGHT: Path<Deep, Whole<Tie>, Maybe> = Deep::SIX.then(Deep::INNER).then(Deep::TIE);

  #[cfg(case_nine_steps)]
  const X: Path<Deep, String, Maybe> = Deep::SIX.then(Deep::INNER).then(Deep::TIE).then(Tie::NOTE);
}

const _: () = {
  let _ = (Deep::LIFTED, Deep::EIGHT);
  #[cfg(any(case_a_lift_too_long, case_nine_steps))]
  let _ = Deep::X;
};

macro_rules! composites {
  ($($T:ident $ops:ident)*) => { $(impl Composite for $T {
    type Ops = ops::$ops;
  })* };
}

composites!(Tie Equal Place Equal Shift Ordered Deep Opaque Loose Opaque);

// an entity that says nobody guards it; it stands beside every case about types
members!(Loose: Anywhere {
  0 MANY many: Vec<i64> => List<i64>, Never;
} []);

members!(Unit: Ready {
  0 ID id: i64 => i64, Never;
  1 NAME name: Option<String> => String, Maybe;
  2 LOOSE loose: Loose => Whole<Loose>, Never;
} []);

#[cfg(not(any(
  case_a_key_that_may_be_null,
  case_a_key_that_says_null,
  case_a_key_without_an_order,
  case_a_key_of_nine_parts,
  case_a_key_of_another_type,
  case_a_key_of_nobody
)))]
keyed!(Unit, i64, (ID: i64));

#[cfg(case_a_key_that_may_be_null)]
keyed!(Unit, String, (NAME: String));

#[cfg(case_a_key_that_says_null)]
impl Entity for Unit {
  type Key = String;
  type KeyPaths = (Path<Unit, String, Maybe>,);
  const KEY: Self::KeyPaths = (Unit::NAME,);
}

#[cfg(case_a_key_without_an_order)]
impl Entity for Unit {
  type Key = State;
  type KeyPaths = (Path<Unit, State>,);
  const KEY: Self::KeyPaths = (Path::new(0),);
}

#[cfg(case_a_key_of_nine_parts)]
impl Entity for Unit {
  type Key = ();
  type KeyPaths = ([Path<Unit, i64>; 9],);
  const KEY: Self::KeyPaths = ([Unit::ID; 9],);
}

#[cfg(case_a_key_of_another_type)]
keyed!(Unit, u64, (ID: i64));

#[cfg(case_a_key_of_nobody)]
impl Entity for Unit {
  type Key = i64;
  type KeyPaths = (Path<Unit, i64>,);
  const KEY: Self::KeyPaths = (Path::new(3),);
}

// ---- an entity of another context
#[derive(Clone)]
struct Clerk;

members!(Ledger: NeedsGuard<Clerk> {
  0 ID id: i64 => i64, Never;
  1 AT at: Shift => Whole<Shift>, Never;
  2 UNIT_ID unit_id: i64 => i64, Never;
  3 PLACE place: Place => Whole<Place>, Never;
  4 PLACES places: Vec<Place> => List<Whole<Place>>, Never;
} [Ledger::UNIT]);

keyed!(Ledger, (i64, i64), (ID: i64, FROM: i64), unique &[&[Ledger::UNIT_ID.steps()]]);

impl Ledger {
  /// A part of a key may lie in a composite.
  const FROM: Path<Ledger, i64> = Ledger::AT.then(Shift::START);

  /// Whoever is guarded may lead to rows that need no guard.
  const UNIT: Link<Ledger, Unit, One> =
    Link::reference(0, "unit", &[pair(Ledger::UNIT_ID, Unit::KEY.0)]);

  #[cfg(case_to_another_context)]
  const X: Link<Ledger, Project, One> =
    Link::reference(1, "x", &[pair(Ledger::UNIT_ID, Project::KEY.0)]);
}

impl Guarded for Ledger {
  type By = Clerk;

  fn guard(_: &Clerk) -> Filter<Self> {
    Filter::always()
  }
}

#[cfg(case_unguarded_to_guarded)]
const X: Link<Unit, Project, One> = Link::reference(0, "x", &[pair(Unit::ID, Project::KEY.0)]);

#[cfg(case_a_join_to_guarded)]
const X: Link<Unit, Project, Many> = Link::join(0, "x", &[pair(Unit::ID, Project::ID)]);

#[cfg(case_a_join_to_one_guarded)]
const X: Link<Unit, Project, One> = Link::join_one(0, "x", &[pair(Unit::ID, Project::ID)]);

#[cfg(case_a_list_of_references_to_guarded)]
const X: Link<Loose, Project, Many> = Link::references(
  0,
  "x",
  Loose::MANY,
  &[pair(Loose::MANY.item(), Project::KEY.0)],
);

// the way back of a reference that leads to unguarded rows would lead from them to guarded ones
#[cfg(case_a_way_back_to_guarded)]
const X: Link<Unit, Ledger, Many> = Ledger::UNIT.back(0, "x");

#[cfg(case_a_way_back_to_one_guarded)]
const X: Link<Unit, Ledger, One> = Ledger::UNIT.back_to_one(0, "x");

// ---- a generic entity, and an enum whose variants hold values: its tag, and a member for each
struct Versioned<T> {
  id: i64,
  body: T,
}

impl<T: Scalar<Value = T> + 'static> Versioned<T> {
  const ID: Path<Self, i64> = Path::new(0);
  const BODY: Path<Self, T> = Path::new(1);
}

impl<T: Scalar<Value = T> + 'static> Row for Versioned<T> {
  type Entity = Self;

  fn cell(&self, member: u16) -> Cell<'_> {
    match member {
      0 => Held::cell(&self.id),
      1 => Cell::Value(T::lower(&self.body).into()),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl<T: Scalar<Value = T> + 'static> Members for Versioned<T> {
  type Guarding = Ready;
  const PARTS: Parts = Parts::new(
    "Versioned",
    &[Self::ID.named("id"), Self::BODY.named("body")],
    &[],
  );
}

impl<T: Scalar<Value = T> + 'static> Entity for Versioned<T> {
  type Key = i64;
  type KeyPaths = (Path<Self, i64>,);
  const KEY: Self::KeyPaths = (Self::ID,);
}

enum Holder {
  Place(Place),
  Shift(Shift),
}

impl Holder {
  const TAG: Path<Holder, String> = Path::new(0);
  const PLACE: Path<Holder, Whole<Place>, Maybe> = Path::new(1);
  const SHIFT: Path<Holder, Whole<Shift>, Maybe> = Path::new(2);
}

impl Row for Holder {
  type Entity = Self;

  fn cell(&self, member: u16) -> Cell<'_> {
    match (member, self) {
      (0, Self::Place(_)) => Cell::Value("place".into()),
      (0, Self::Shift(_)) => Cell::Value("shift".into()),
      (1, Self::Place(v)) => Cell::Row(v),
      (2, Self::Shift(v)) => Cell::Row(v),
      _ => Cell::Null,
    }
  }

  fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl Members for Holder {
  type Guarding = Inside<Viewer>;
  const PARTS: Parts = Parts::new(
    "Holder",
    &[
      Holder::TAG.named("tag"),
      Holder::PLACE.named("place"),
      Holder::SHIFT.named("shift"),
    ],
    &[],
  );
}

impl Composite for Holder {
  type Ops = ops::Equal;
}

// ---- questions that compile, and beside them those that do not
fn questions() -> Vec<Filter<Issue>> {
  let place = || Place {
    city: "Peru".into(),
    project_id: None,
  };
  vec![
    Issue::NO.lt(3).and(Issue::TITLE.starts_with("a")),
    Issue::STATE.is_in([State::Todo, State::Done]),
    Issue::TITLE.is_null().or(Issue::PARENT_NO.differs_from(1)),
    !Issue::TITLE.ascii_ci().eq("a".into()),
    Issue::MEMO.ascii_ci().contains("a"),
    Issue::RIGHTS.has_all(Rights(1)),
    Issue::DIGEST.ge(packvec::Bytes::from(&b"a"[..])),
    Issue::TAGS.has("a".into()),
    Issue::TAGS.any(Issue::TAGS.item().contains("a")),
    Issue::TAGS.all(Issue::TAGS.item().is_present()),
    Issue::TIES.any(Tie::NOTE.eq("a".into()).and(Tie::ISSUE.is(Issue::NO.eq(1)))),
    Issue::TIES.count().ge(2),
    Issue::FILED.eq(place()),
    Issue::FILED.is_null(),
    Issue::FILED.then(Place::CITY).is_present(),
    Issue::FILED.to(Place::PROJECT).is_found(),
    Issue::SHIFT.overlaps(1..3),
    Issue::PROJECT.is(Project::NAME.eq("a".into())),
    Issue::PROJECT.then(Project::NAME).is_null(),
    Issue::PARENT
      .then(Issue::PROJECT.then(Project::NAME))
      .eq("a".into()),
    Issue::PARTS.none(Issue::STATE.eq(State::Todo)),
    Issue::PARTS.count().eq(0),
    #[cfg(case_order_on_equal)]
    Issue::STATE.lt(State::Todo),
    #[cfg(case_order_on_flags)]
    Issue::RIGHTS.lt(Rights(1)),
    #[cfg(case_order_on_a_composite)]
    Issue::FILED.lt(place()),
    #[cfg(case_text_on_a_number)]
    Issue::NO.starts_with("1"),
    #[cfg(case_equality_that_is_not_there)]
    Issue::MEMO.eq(Memo::default()),
    #[cfg(case_folded_equality_that_is_not_there)]
    Issue::MEMO.ascii_ci().eq(Memo::default()),
    #[cfg(case_equality_of_a_list)]
    Issue::TAGS.eq(vec![]),
    #[cfg(case_elements_of_bytes)]
    Issue::DIGEST.has(1),
    #[cfg(case_null_on_never)]
    Issue::NO.is_null(),
    #[cfg(case_another_entity)]
    Issue::NO.eq(1).and(Unit::ID.eq(1)),
    #[cfg(case_two_members)]
    Issue::NO.eq(Issue::PARENT_NO),
    #[cfg(case_the_row_inside_an_element)]
    Issue::TIES.any(Issue::NO.eq(1)),
    #[cfg(case_a_foreign_element)]
    Issue::TIES.any(Place::CITY.eq("a".into())),
    #[cfg(case_is_on_many)]
    Issue::PARTS.is(Issue::NO.eq(1)),
    #[cfg(case_then_on_many)]
    Issue::PARTS.then(Issue::NO).eq(1),
    #[cfg(case_any_on_one)]
    Issue::PARENT.any(Issue::NO.eq(1)),
  ]
}

#[cfg(case_equality_of_an_opaque_whole)]
fn of_an_opaque_whole() -> Filter<Unit> {
  Unit::LOOSE.eq(Loose::default())
}

#[cfg(case_a_composite_elsewhere)]
fn elsewhere() -> Filter<Ledger> {
  Ledger::PLACE.to(Place::PROJECT).is_found()
}

#[cfg(case_through_a_composite_elsewhere)]
fn elsewhere() -> Filter<Ledger> {
  Ledger::PLACE
    .then(Place::PROJECT.then(Project::NAME))
    .is_null()
}

#[cfg(case_elements_elsewhere)]
fn elsewhere() -> Filter<Ledger> {
  Ledger::PLACES.any(Place::PROJECT.is_found())
}

#[cfg(case_all_elements_elsewhere)]
fn elsewhere() -> Filter<Ledger> {
  Ledger::PLACES.all(Place::PROJECT.is_found())
}

#[cfg(case_each_elsewhere)]
fn elsewhere() -> Link<Ledger, Project, Many> {
  Ledger::PLACES.each(Place::PROJECT)
}

// a type may be a codec too: over the elements of the codec no condition names its members
#[cfg(case_members_of_a_codec)]
impl Scalar for Place {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;

  fn lower(v: &Self) -> &str {
    &v.city
  }
}

#[cfg(case_members_of_a_codec)]
fn elsewhere() -> Filter<Unit> {
  Path::<Unit, List<Place>>::new(0).any(Place::PROJECT.is_found())
}

#[cfg(case_a_lift_of_another)]
fn of_another() -> Link<Issue, Issue, One> {
  Issue::FILED.to(Tie::ISSUE)
}

#[cfg(case_each_of_many)]
fn of_many(many: Link<Tie, Issue, Many>) -> Link<Issue, Issue, Many> {
  Issue::TIES.each(many)
}

// ---- relations
const _: () = {
  let one = pair(Unit::ID, Unit::ID);
  let _: Link<Unit, Unit, Many> = Link::join(0, "x", &[one; 9]);
  #[cfg(case_ten_pairs)]
  let _: Link<Unit, Unit, Many> = Link::join(0, "x", &[one; 10]);
  #[cfg(case_no_pair)]
  let _: Link<Unit, Unit, Many> = Link::join(0, "x", &[]);
  // a whole composite names every part of a key that lies in it
  let _: Link<Ledger, Ledger, One> = Link::reference(
    0,
    "x",
    &[
      pair(Ledger::UNIT_ID, Ledger::KEY.0),
      pair(Ledger::AT, Ledger::AT),
    ],
  );
  let _: Link<Issue, Project, One> =
    Link::join_one(0, "x", &[pair(Issue::PARENT_NO, Project::OWNER_ID)]);
  #[cfg(case_join_to_many_as_one)]
  let _: Link<Issue, Issue, One> =
    Link::join_one(0, "x", &[pair(Issue::PROJECT_ID, Issue::PROJECT_ID)]);
  #[cfg(case_half_a_key)]
  let _: Link<Issue, Issue, One> =
    Link::reference(0, "x", &[pair(Issue::PROJECT_ID, Issue::KEY.0)]);
  #[cfg(case_half_a_key_in_a_list)]
  let _: Link<Issue, Issue, Many> =
    Link::references(0, "x", Issue::TIES, &[pair(Tie::PROJECT_ID, Issue::KEY.0)]);
  #[cfg(case_a_pair_of_two_types)]
  let _ = pair(Issue::TITLE, Project::KEY.0);
  #[cfg(case_a_pair_without_equality)]
  let _ = pair(Issue::MEMO, Issue::MEMO);
  #[cfg(case_far_in_a_pair)]
  let _ = pair(Issue::PROJECT.then(Project::OWNER_ID), Project::KEY.0);
  let _ = Issue::FILED.then(Place::CITY).steps();
  #[cfg(case_a_far_unique)]
  let _ = Issue::PROJECT.then(Project::NAME).steps();
  // whoever holds the key, or a `unique`, is the only one that points there
  let owner: Link<Project, Project, One> =
    Link::reference(0, "x", &[pair(Project::OWNER_ID, Project::KEY.0)]);
  let _: Link<Project, Project, One> = owner.back_to_one(0, "x");
  let _: Link<Project, Project, Many> = owner.back(0, "x");
  #[cfg(case_two_may_point_back)]
  let _ = Issue::PROJECT.back_to_one(0, "x");
  #[cfg(case_back_of_a_way_back)]
  let _ = Issue::PARTS.back(0, "x");
};

// ---- what a type says of itself
/// An entity whose parts are these. It has one member that is read, and says it has more.
macro_rules! says {
  ($name:ident: $parts:expr) => {
    says!($name: $parts, &[]);
  };
  ($name:ident: $parts:expr, $unique:expr) => {
    mod $name {
      use super::*;
      pub struct Said(i64);
      pub const ID: Path<Said, i64> = Path::new(0);
      pub const NAME: Path<Said, String, Maybe> = Path::new(1);
      pub const SUM: Path<Said, i64> = Path::new(2);
      pub const TAGS: Path<Said, List<i64>> = Path::new(3);
      pub const SAME: Link<Said, Said, Many> = Link::join(0, "same", &[pair(ID, ID)]);
      impl Row for Said {
        type Entity = Self;

        fn cell(&self, member: u16) -> Cell<'_> {
          match member {
            0 => Held::cell(&self.0),
            _ => Cell::Null,
          }
        }

        fn each(&self, _: u16, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
          None
        }
      }

      impl Members for Said {
        type Guarding = Ready;
        const PARTS: Parts = $parts;
      }

      impl Entity for Said {
        type Key = i64;
        type KeyPaths = (Path<Said, i64>,);
        const KEY: Self::KeyPaths = (ID,);
        const UNIQUE: &'static [&'static [Steps]] = $unique;
      }

      const _: &Meta = Meta::of::<Said>();
    }
  };
}

says!(
  right: Parts::new(
    "Said",
    &[
      ID.named("id"),
      NAME
        .named("name")
        .with_max(9)
        .with_nulls(NullPlace::First)
        .with_client_nulls()
        .with_was(&["title"]),
      SUM.named("sum").with_derived(&[0, 1]),
      TAGS.named("tags"),
    ],
    &[SAME.raw()]
  ),
  &[&[ID.steps(), NAME.steps()]]
);

#[cfg(case_a_name_of_nothing)]
says!(wrong: Parts::new("", &[ID.named("id")], &[]));

#[cfg(case_a_member_of_no_name)]
says!(wrong: Parts::new("Said", &[ID.named("i\nd")], &[]));

#[cfg(case_an_earlier_name_of_nothing)]
says!(wrong: Parts::new("Said", &[ID.named("id").with_was(&["no", ""])], &[]));

#[cfg(case_a_name_given_twice)]
says!(wrong: Parts::new("Said", &[ID.named("id"), NAME.named("id")], &[]));

#[cfg(case_a_relation_named_like_a_member)]
says!(wrong: Parts::new("Said", &[ID.named("same")], &[SAME.raw()]));

#[cfg(case_a_member_out_of_its_place)]
says!(wrong: Parts::new("Said", &[NAME.named("name"), ID.named("id")], &[]));

#[cfg(case_a_relation_out_of_its_place)]
says!(wrong: Parts::new(
  "Said",
  &[ID.named("id")],
  &[
    SAME.raw(),
    Link::<Said, Said, Many>::join(0, "other", &[pair(ID, ID)]).raw()
  ]
));

#[cfg(case_a_relation_of_nobody)]
says!(wrong: Parts::new(
  "Said",
  &[ID.named("id")],
  &[Link::<Said, Said, Many>::join(0, "same", &[pair(SUM, ID)]).raw()]
));

#[cfg(case_a_way_back_of_nobody)]
says!(wrong: Parts::new(
  "Said",
  &[ID.named("id")],
  &[Link::<Said, Said, Many>::join(0, "same", &[pair(ID, SUM)])
    .back(0, "back")
    .raw()]
));

#[cfg(case_a_member_from_beyond)]
says!(wrong: Parts::new("Said", &[Issue::SHIFT.then(Shift::START).named("id")], &[]));

#[cfg(case_derived_from_itself)]
says!(wrong: Parts::new("Said", &[ID.named("id").with_derived(&[0])], &[]));

#[cfg(case_derived_from_a_derived)]
says!(wrong: Parts::new(
  "Said",
  &[
    ID.named("id"),
    NAME.named("name").with_derived(&[0]),
    SUM.named("sum").with_derived(&[0, 1]),
  ],
  &[]
));

#[cfg(case_derived_from_nobody)]
says!(wrong: Parts::new("Said", &[ID.named("id").with_derived(&[1])], &[]));

#[cfg(case_max_on_a_number)]
says!(wrong: Parts::new("Said", &[ID.named("id").with_max(9)], &[]));

#[cfg(case_nulls_on_never)]
says!(wrong: Parts::new("Said", &[ID.named("id").with_nulls(NullPlace::First)], &[]));

#[cfg(case_clients_place_no_nulls)]
says!(wrong: Parts::new("Said", &[ID.named("id").with_client_nulls()], &[]));

#[cfg(case_a_unique_of_nothing)]
says!(wrong: Parts::new("Said", &[ID.named("id")], &[]), &[&[ID.steps()], &[]]);

#[cfg(case_a_unique_of_nobody)]
says!(wrong: Parts::new("Said", &[ID.named("id")], &[]), &[&[ID.steps(), NAME.steps()]]);

#[cfg(case_a_unique_of_a_list)]
says!(
  wrong: Parts::new(
    "Said",
    &[ID.named("id"), NAME.named("name"), SUM.named("sum"), TAGS.named("tags")],
    &[]
  ),
  &[&[TAGS.steps()]]
);

#[cfg(case_a_unique_of_a_relation)]
says!(
  wrong: Parts::new("Said", &[ID.named("id")], &[SAME.raw()]),
  &[&[Steps::one(Hop::Relation(0))]]
);

/// A composite of these members, with these operators.
macro_rules! whole {
  ($T:ident: $ops:ident { $($n:literal $C:ident $f:ident: $t:ty => $k:ty, $null:ident;)* } $($more:tt)*) => {
    members!($T: Anywhere { $($n $C $f: $t => $k, $null;)* } [] $($more)*);
    impl Composite for $T {
      type Ops = ops::$ops;
    }
  };
}

whole!(Right: Ordered { 0 N n: i64 => i64, Never; 1 M m: i64 => i64, Never; } with_was(&["Sum"]));

#[cfg(case_a_composite_with_a_revision)]
whole!(Wrong: Equal { 0 N n: i64 => i64, Never; } with_revision(1));

#[cfg(case_a_whole_of_nothing)]
whole!(Wrong: Equal {});

#[cfg(case_a_whole_with_a_list)]
whole!(Wrong: Equal { 0 N n: Vec<i64> => List<i64>, Never; });

#[cfg(case_a_whole_with_a_memo)]
whole!(Wrong: Equal { 0 N n: Memo => Memo, Never; });

#[cfg(case_an_order_over_nulls)]
whole!(Wrong: Ordered { 0 N n: Option<i64> => i64, Maybe; });

#[cfg(case_operators_of_text_on_a_whole)]
whole!(Wrong: Textual { 0 N n: String => String, Never; });

const _: () = {
  let _ = <List<Nullable<i64>> as Shape>::FACTS;
  #[cfg(case_a_list_of_lists)]
  let _ = <List<List<i64>> as Shape>::FACTS;
};

const _: MemberMeta = {
  let one: Path<Unit, List<Nullable<Whole<Shift>>>> = Path::new(32_767);
  #[cfg(case_null_twice)]
  let one: Path<Unit, List<Nullable<Nullable<i64>>>> = Path::new(0);
  #[cfg(case_a_composite_without_its_word)]
  let one: Path<Unit, List<Shift>> = Path::new(0);
  #[cfg(case_a_member_beyond_them_all)]
  let one: Path<Unit, i64> = Path::new(32_768);
  #[cfg(case_a_member_beyond_a_reference)]
  let one: Path<Unit, i64, Far> = Path::new(0);
  one.named("x")
};

// ---- one word for a guard
#[cfg(case_guarded_without_a_guard)]
members!(Leaky: NeedsGuard<Viewer> { 0 ID id: i64 => i64, Never; } []);

#[cfg(case_guarded_without_a_guard)]
keyed!(Leaky, i64, (ID: i64));

#[cfg(case_a_guard_of_another_context)]
members!(Leaky: NeedsGuard<Viewer> { 0 ID id: i64 => i64, Never; } []);

#[cfg(case_a_guard_of_another_context)]
keyed!(Leaky, i64, (ID: i64));

#[cfg(case_a_guard_of_another_context)]
impl Guarded for Leaky {
  type By = Clerk;

  fn guard(_: &Clerk) -> Filter<Self> {
    Filter::never()
  }
}

#[cfg(case_a_guard_on_unguarded)]
impl Guarded for Unit {
  type By = Viewer;

  fn guard(_: &Viewer) -> Filter<Self> {
    Filter::never()
  }
}

#[cfg(case_a_guard_on_a_composite)]
impl Guarded for Shift {
  type By = Viewer;

  fn guard(_: &Viewer) -> Filter<Self> {
    Filter::never()
  }
}

#[cfg(case_a_composite_as_rows)]
keyed!(Shift, i64, (START: i64));

#[cfg(case_rows_as_a_composite)]
impl Composite for Unit {
  type Ops = ops::Equal;
}

#[cfg(case_a_meta_by_hand)]
fn by_hand() -> Meta {
  Meta {
    parts: Unit::PARTS,
    ..*Meta::of::<Unit>()
  }
}

#[cfg(case_a_guard_word_of_ones_own)]
struct Mine;

#[cfg(case_a_guard_word_of_ones_own)]
members!(Leaky: Mine { 0 ID id: i64 => i64, Never; } []);

#[test]
fn a_type_says_the_same_as_its_metadata() {
  let m = Meta::of::<Issue>();
  assert_eq!(
    (m.name(), m.was(), m.revision()),
    ("Issue", &["Ticket"][..], 3)
  );
  let title = &m.members()[3];
  assert_eq!(
    (
      title.name(),
      title.was(),
      title.is_nullable(),
      title.length().most()
    ),
    ("title", &["name"][..], true, Some(200))
  );
  assert_eq!(
    (title.nulls(), title.has_client_nulls(), title.kind()),
    (Some(NullPlace::Last), true, Some(KindName::Text))
  );
  assert_eq!(m.members()[2].policy(), PolicyWord::Restricted);
  assert!(matches!(m.members()[6].list(), ListKind::List(of) if of.is_nullable()));
  assert_eq!(m.members()[8].inside(), Some(Meta::of::<Place>()));
  assert_eq!(m.key(), [Issue::PROJECT_ID.steps(), Issue::NO.steps()]);
  assert!(m.is_guarded() && !Meta::of::<Unit>().is_guarded());
  let names: Vec<_> = m
    .relations()
    .iter()
    .map(|r| (r.name(), r.far().name()))
    .collect();
  assert_eq!(
    names,
    [
      ("project", "Project"),
      ("parent", "Issue"),
      ("parts", "Issue"),
      ("tied", "Issue")
    ]
  );
  assert_eq!(Meta::of::<Ledger>().key()[1].len(), 2);
  assert_eq!(Meta::of::<Holder>().members().len(), 3);
}

#[test]
fn two_types_of_one_name_are_two() {
  let (a, b) = (Meta::of::<Versioned<i64>>(), Meta::of::<Versioned<u8>>());
  assert_eq!(a.name(), b.name());
  assert_ne!(a, b);
  assert_eq!(a, Meta::of::<Versioned<i64>>());
}

#[test]
fn a_filter_shows_what_is_asked_and_never_with_what() {
  for f in questions() {
    let said = format!("{f:?}");
    assert!(!said.contains("Peru") && !said.contains("\"a\""), "{said}");
  }
  assert_eq!(
    format!("{:?}", Issue::guard(&Viewer { tenant: 7 })),
    "[In(Member([Member(2)]), [Number(..)]), \
     not In(Member([Member(1)]), [Text(..)]), Is([Relation(0)], 1), All(3)]"
  );
}

#[test]
fn a_row_of_every_shape_is_read() {
  let place = Holder::Place(Place::default());
  assert!(matches!(place.cell(1), Cell::Row(_)) && matches!(place.cell(2), Cell::Null));
  let shift = Holder::Shift(Shift::default());
  assert!(matches!(shift.cell(1), Cell::Null) && matches!(shift.cell(2), Cell::Row(_)));
  let issue = Issue {
    tags: vec![None, Some("a".into())],
    ..Issue::default()
  };
  let mut seen = vec![];
  let whole = issue.each(6, &mut |c| {
    seen.push(matches!(c, Cell::Null));
    false
  });
  assert_eq!((whole, seen), (Some(false), vec![true, false]));
  assert_eq!(issue.each(3, &mut |_| true), None);
}

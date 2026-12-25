//! Paths: a member's name as a value. The value is numbers; its type says from where the path
//! leads, to what, and whether that can be null.
use crate::sealed::Sealed;
use core::{fmt, marker::PhantomData};
use louver_model::MAX_STEPS;
#[cfg(not(any(feature = "std", feature = "alloc")))]
pub(crate) use no_heap::Heap;
#[cfg(any(feature = "std", feature = "alloc"))]
use std::alloc::Allocator;
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) use std::alloc::Global as Heap;
use vitrina::View;

#[cfg(not(any(feature = "std", feature = "alloc")))]
mod no_heap {
  /// Stands where the default allocator would, in a build without a heap. Nobody outside can name it.
  #[derive(Clone, Copy, Debug)]
  pub struct Heap;
}

/// `Clone`, `Copy` and `Debug` for a type whose parameters are marks: they ask nothing of them.
/// What stands after a semicolon is held, in `alloc`.
macro_rules! marked {
  ($n:ident<$($p:ident),+> $f:tt) => {
    impl<$($p),+> Clone for $n<$($p),+> {
      fn clone(&self) -> Self {
        *self
      }
    }

    impl<$($p),+> Copy for $n<$($p),+> {}
    marked!(@debug $n<$($p),+> $f);
  };
  ($n:ident<$($p:ident),+; $a:ident> $f:tt) => {
    impl<$($p),+, $a: Clone> Clone for $n<$($p),+, $a> {
      fn clone(&self) -> Self {
        Self {
          alloc: self.alloc.clone(),
          ..*self
        }
      }
    }

    impl<$($p),+, $a: Copy> Copy for $n<$($p),+, $a> {}
    marked!(@debug $n<$($p),+, $a> $f);
  };
  (@debug $n:ident<$($p:ident),+> $f:tt) => {
    impl<$($p),+> core::fmt::Debug for $n<$($p),+> {
      fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple(stringify!($n)).field(&self.$f).finish()
      }
    }
  };
}

#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) use marked;

#[cfg(test)]
mod tests;

/// A way passes at most so many relations: each is a step.
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) const MAX_ROUTE: usize = MAX_STEPS;

/// The top bit of a step: it goes over a relation.
const RELATION: u16 = 1 << 15;

/// One step of a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
pub enum Hop {
  /// To the member at that place of its type.
  Member(u16),
  /// Over the relation at that place of its type.
  Relation(u16),
}

/// The steps of a path: at most eight.
#[derive(Clone, Copy, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
pub struct Steps {
  #[view(skip(get))]
  len: u8,
  #[view(skip(get))]
  at: [u16; MAX_STEPS],
}

impl Steps {
  /// No step: the row, or the element, itself.
  pub const NONE: Self = Self {
    len: 0,
    at: [0; MAX_STEPS],
  };

  /// One step.
  pub const fn one(hop: Hop) -> Self {
    let mut s = Self::NONE;
    let (n, bit) = match hop {
      Hop::Member(n) => (n, 0),
      Hop::Relation(n) => (n, RELATION),
    };
    assert!(n < RELATION, "a type has at most 32,768 members");
    (s.len, s.at[0]) = (1, n | bit);
    s
  }

  /// These steps, and then those. It panics, and so a constant does not compile, where they are
  /// more than eight.
  pub const fn then(mut self, more: Self) -> Self {
    assert!(
      self.len() + more.len() <= MAX_STEPS,
      "a path has at most eight steps"
    );
    let mut i = 0;
    while i < more.len() {
      self.at[self.len as usize] = more.at[i];
      self.len += 1;
      i += 1
    }
    self
  }

  /// The same at run time. `None`: they would be more than eight.
  #[cfg(any(feature = "std", feature = "alloc"))]
  pub(crate) fn join(self, more: Self) -> Option<Self> {
    (self.len() + more.len() <= MAX_STEPS).then(|| self.then(more))
  }

  /// One step more. `None`: they are eight.
  #[cfg(any(feature = "std", feature = "alloc"))]
  pub(crate) fn and(self, hop: Hop) -> Option<Self> {
    self.join(Self::one(hop))
  }

  /// How many they are.
  pub const fn len(&self) -> usize {
    self.len as usize
  }

  /// Whether there is none.
  pub const fn is_empty(&self) -> bool {
    self.len == 0
  }

  /// The step at that place.
  pub const fn get(&self, i: usize) -> Option<Hop> {
    if i >= self.len() {
      return None;
    }
    let n = self.at[i];
    Some(if n & RELATION == 0 {
      Hop::Member(n)
    } else {
      Hop::Relation(n & !RELATION)
    })
  }

  /// Whether they begin with those.
  pub const fn starts_with(&self, those: &Self) -> bool {
    if self.len < those.len {
      return false;
    }
    let mut i = 0;
    while i < those.len() {
      if self.at[i] != those.at[i] {
        return false;
      }
      i += 1
    }
    true
  }

  /// Each of them, in order.
  pub fn iter(&self) -> impl Iterator<Item = Hop> + '_ {
    (0..self.len()).filter_map(|i| self.get(i))
  }
}

impl fmt::Debug for Steps {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_list().entries(self.iter()).finish()
  }
}

/// Never null.
#[derive(Clone, Copy, Debug)]
pub enum Never {}

/// Null, or not.
#[derive(Clone, Copy, Debug)]
pub enum Maybe {}

/// Beyond a reference: null where a step finds no visible row.
#[derive(Clone, Copy, Debug)]
pub enum Far {}

/// Whether a path can be null: [`Never`], [`Maybe`] or [`Far`].
pub trait NullState: Sealed {
  /// This and then that: the more open of the two.
  type Or<M: NullState>: NullState;

  /// This, or null.
  type Else: NullState;

  /// Whether it can be null.
  const NULLABLE: bool;
}

macro_rules! states {
  ($($n:ident $or:ty, $else:ident, $nullable:literal;)*) => { $(
    impl Sealed for $n {}
    impl NullState for $n {
      type Or<M: NullState> = $or;
      type Else = $else;
      const NULLABLE: bool = $nullable;
    }
  )* };
}

states! {
  Never M, Maybe, false;
  Maybe M::Else, Maybe, true;
  Far Far, Far, true;
}

/// A member that the entity's own row holds: a key's part, a pair's side, an index's column.
#[diagnostic::on_unimplemented(
  message = "a path through a reference names no member of this row",
  label = "it passes a reference"
)]
pub trait Stored: NullState {}

impl Stored for Never {}

impl Stored for Maybe {}

/// A path that can be null.
#[diagnostic::on_unimplemented(
  message = "this member is never null",
  label = "no `is_null`, `is_present` or `differs_from` here"
)]
pub trait CanBeNull: NullState {}

impl CanBeNull for Maybe {}

impl CanBeNull for Far {}

/// The types of a value that holds none of them.
pub(crate) type Of<T> = PhantomData<fn() -> T>;

/// The path from `R` to a member. `K` is what is there: a codec, a [`Whole`](crate::Whole)
/// composite or a [`List`](crate::List); `N` says whether it can be null. `A` is the memory of the
/// filters that its operators make: the heap, unless [`within`](Self::within) names another.
#[derive(View)]
#[view(view = none)]
pub struct Path<R, K, N = Never, A = Heap> {
  #[view(
    get(
      by = copy,
      const,
      vis = pub(crate),
      attrs(cfg(any(feature = "std", feature = "alloc"))),
      doc = "The steps, whatever they pass.",
    ),
    get(name = steps, by = copy, const, bound = "N: Stored", doc = "The steps, for a `unique`."),
  )]
  at: Steps,
  #[view(skip(get))]
  alloc: A,
  #[view(skip(get))]
  of: Of<(R, K, N)>,
}

marked!(Path < R, K, N; A > at);

impl<R, K, N> Path<R, K, N> {
  pub(crate) const fn over(at: Steps) -> Self {
    Self {
      at,
      alloc: Heap,
      of: PhantomData,
    }
  }

  /// The member that `R`'s [`Row`](crate::Row) gives for that number. Whoever writes the constant
  /// states what is there; a derive reads it off the field.
  pub const fn new(number: u16) -> Self
  where
    N: Stored,
  {
    Self::over(Steps::one(Hop::Member(number)))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<R, K, N, A> Path<R, K, N, A> {
  pub(crate) const fn over_in(at: Steps, alloc: A) -> Self {
    Self {
      at,
      alloc,
      of: PhantomData,
    }
  }

  /// The same path, whose operators make their filters in that memory. It stands last, before the
  /// operator: `Issue::PROJECT.then(Project::NAME).within(&arena).eq(name)`. One that takes a
  /// filter makes its own in the memory of that one.
  pub fn within<B: Allocator + Clone>(self, alloc: B) -> Path<R, K, N, B> {
    Path::over_in(self.at, alloc)
  }

  pub(crate) fn into_alloc(self) -> A {
    self.alloc
  }
}

//! A model of a guard that is said once, by the type. Three facts have to agree: the type-state that a query goes by (`Guarding`), the trait that holds the guard
//! (`Guarded`), and what the metadata tell the plan. The metadata have no place to say anything about a guard: whoever writes an entity states `Parts`, and
//! the `Meta` is made out of the parts and the type. The two traits hold each other: `Guarded` asks for `Guarding = NeedsGuard<Self::By>`, and a `Guarding`
//! of `NeedsGuard<By>` asks for `Guarded<By = By>`.
//!
//! case_a_composite_as_rows: E0277, "an entity says `guarded` or `unguarded`"
//! case_a_guard_on_a_composite: E0271
//! case_a_meta_by_hand: E0451
//! case_guard_of_another_context: E0271
//! case_guard_on_unguarded: E0271
//! case_guarded_without_one: E0277, "says `guarded`, and has no guard for this context"
#![allow(clippy::all, unexpected_cfgs)]
#![forbid(unsafe_code)]
#![allow(dead_code)]
use std::{
  any::{Any, TypeId},
  marker::PhantomData,
};

pub mod louver {
  use super::*;

  pub struct Filter<E> {
    pub nodes: Vec<&'static str>,
    of: PhantomData<fn() -> E>,
  }

  impl<E> Filter<E> {
    pub fn test(what: &'static str) -> Self {
      Filter {
        nodes: vec![what],
        of: PhantomData,
      }
    }
  }

  // ---- the type's one statement. An entity: `Ready`, or `NeedsGuard<By>`. A composite: `Anywhere`, or `Inside<By>`, the context that its references need
  pub struct Ready;

  pub struct NeedsGuard<By>(PhantomData<fn() -> By>);

  pub struct Anywhere;

  pub struct Inside<By>(PhantomData<fn() -> By>);

  pub type GuardFn = fn(&dyn Any) -> Option<Vec<&'static str>>; // `None`: a context of another type

  /// What a type's rows need before they are read. Three answers and no `Option`, so "none" is never the word for "nobody said".
  #[derive(Clone, Copy)]
  pub enum Standing {
    Composite,
    Unguarded,
    By(GuardFn),
  }

  /// How a type stands to a guard. Sealed: the four types above, and no other.
  pub trait Stands<T>: sealed::Sealed {
    const STANDING: Standing;
  }

  mod sealed {
    pub trait Sealed {}

    impl Sealed for super::Ready {}

    impl<By> Sealed for super::NeedsGuard<By> {}

    impl Sealed for super::Anywhere {}

    impl<By> Sealed for super::Inside<By> {}
  }

  impl<T> Stands<T> for Ready {
    const STANDING: Standing = Standing::Unguarded;
  }

  impl<T: Guarded<By = By>, By: Clone + Send + Sync + 'static> Stands<T> for NeedsGuard<By> {
    const STANDING: Standing =
      Standing::By(|by| by.downcast_ref::<By>().map(|by| T::guard(by).nodes));
  }

  impl<T> Stands<T> for Anywhere {
    const STANDING: Standing = Standing::Composite;
  }

  impl<T, By> Stands<T> for Inside<By> {
    const STANDING: Standing = Standing::Composite;
  }

  /// The two that an entity may say.
  #[diagnostic::on_unimplemented(
    message = "an entity says `guarded` or `unguarded`",
    label = "this is a composite's word"
  )]
  pub trait OfRows {}

  impl OfRows for Ready {}

  impl<By> OfRows for NeedsGuard<By> {}

  /// What the derive writes, or a hand: names and shapes. It has no place to say that there is a guard, or none.
  pub struct Parts {
    pub name: &'static str,
    pub revision: u32,
  }

  pub trait Members: Sized + 'static {
    type Guarding: Stands<Self>;
    const PARTS: Parts;
  }

  pub trait Entity: Members<Guarding: OfRows> {}

  pub trait Composite: Members {}

  #[diagnostic::on_unimplemented(
    message = "`{Self}` says `guarded`, and has no guard for this context",
    note = "write `impl Guarded for {Self}`, or say `#[louver(unguarded)]`"
  )]
  pub trait Guarded: Entity<Guarding = NeedsGuard<Self::By>> {
    type By: Clone + Send + Sync + 'static;

    fn guard(by: &Self::By) -> Filter<Self>;
  }

  pub struct Meta {
    parts: &'static Parts,
    id: fn() -> TypeId,
    standing: Standing,
  }

  struct Made<T>(PhantomData<T>);

  impl<T: Members> Made<T> {
    const META: &'static Meta = &Meta {
      parts: &T::PARTS,
      id: TypeId::of::<T>,
      standing: <T::Guarding as Stands<T>>::STANDING,
    };
  }

  impl Meta {
    pub const fn of<T: Members>() -> &'static Meta {
      Made::<T>::META
    }

    /// Two metadata are one type's if this says so, and never by their address: a debug build may hold a constant in several places.
    pub fn id(&self) -> TypeId {
      (self.id)()
    }

    pub fn name(&self) -> &'static str {
      self.parts.name
    }

    pub fn revision(&self) -> u32 {
      self.parts.revision
    }

    /// Asked by whoever is about to read rows of this type.
    pub fn guard(&self, by: &dyn Any) -> Result<Option<Vec<&'static str>>, &'static str> {
      match self.standing {
        Standing::Unguarded => Ok(None),
        Standing::By(f) => f(by).map(Some).ok_or("another context"),
        Standing::Composite => Err("a composite has no rows of its own"),
      }
    }
  }
}

use louver::*;

#[derive(Clone)]
pub struct Viewer {
  tenant: u32,
}

#[derive(Clone)]
pub struct Admin;

// what `#[derive(Entity)] #[louver(guarded)]` writes, and what the user writes beside it
pub struct Issue;

impl Members for Issue {
  type Guarding = NeedsGuard<<Issue as Guarded>::By>;
  const PARTS: Parts = Parts {
    name: "issue",
    revision: 2,
  };
}

impl Entity for Issue {}

impl Guarded for Issue {
  type By = Viewer;

  fn guard(by: &Viewer) -> Filter<Self> {
    assert_eq!(by.tenant, 7);
    Filter::test("tenant = 7")
  }
}

// `#[louver(unguarded)]`
pub struct Unit;

impl Members for Unit {
  type Guarding = Ready;
  const PARTS: Parts = Parts {
    name: "unit",
    revision: 0,
  };
}

impl Entity for Unit {}

// a generic entity, guarded; a composite whose references need a context, and one that may stand anywhere
pub struct Versioned<T>(PhantomData<T>);

impl<T: 'static> Members for Versioned<T> {
  type Guarding = NeedsGuard<<Self as Guarded>::By>;
  const PARTS: Parts = Parts {
    name: "versioned",
    revision: 0,
  };
}

impl<T: 'static> Entity for Versioned<T> {}

impl<T: 'static> Guarded for Versioned<T> {
  type By = Viewer;

  fn guard(_: &Viewer) -> Filter<Self> {
    Filter::test("kind = ?")
  }
}

pub struct Place;

impl Members for Place {
  type Guarding = Inside<Viewer>;
  const PARTS: Parts = Parts {
    name: "place",
    revision: 0,
  };
}

impl Composite for Place {}

pub struct Money;

impl Members for Money {
  type Guarding = Anywhere;
  const PARTS: Parts = Parts {
    name: "money",
    revision: 0,
  };
}

impl Composite for Money {}

#[cfg(case_guard_on_unguarded)]
impl Guarded for Unit {
  type By = Viewer;

  fn guard(_: &Viewer) -> Filter<Self> {
    Filter::test("never asked for")
  }
}

#[cfg(case_guarded_without_one)]
mod x {
  use super::*;

  pub struct Leaky;

  impl Members for Leaky {
    type Guarding = NeedsGuard<Viewer>;
    const PARTS: Parts = Parts {
      name: "leaky",
      revision: 0,
    };
  }

  impl Entity for Leaky {}
}

#[cfg(case_guard_of_another_context)]
mod x {
  use super::*;

  pub struct Leaky;

  impl Members for Leaky {
    type Guarding = NeedsGuard<Viewer>;
    const PARTS: Parts = Parts {
      name: "leaky",
      revision: 0,
    };
  }

  impl Entity for Leaky {}

  impl Guarded for Leaky {
    type By = Admin;

    fn guard(_: &Admin) -> Filter<Self> {
      Filter::test("x")
    }
  }
}

#[cfg(case_a_meta_by_hand)]
pub static META: Meta = Meta {
  parts: &Issue::PARTS,
  id: TypeId::of::<Issue>,
  standing: louver::Standing::Unguarded,
};

#[cfg(case_a_composite_as_rows)]
impl Entity for Place {}

#[cfg(case_a_guard_on_a_composite)]
impl Guarded for Money {
  type By = Viewer;

  fn guard(_: &Viewer) -> Filter<Self> {
    Filter::test("x")
  }
}

#[test]
fn laws() {
  let (me, you) = (Viewer { tenant: 7 }, Admin);
  for m in [
    Meta::of::<Issue>(),
    Meta::of::<Unit>(),
    Meta::of::<Versioned<u8>>(),
    Meta::of::<Place>(),
    Meta::of::<Money>(),
  ] {
    println!(
      "{:10} revision {}: {:?}; by another's context: {:?}",
      m.name(),
      m.revision(),
      m.guard(&me),
      m.guard(&you)
    );
  }
  assert!(Meta::of::<Versioned<u8>>().id() != Meta::of::<Versioned<u16>>().id());
}

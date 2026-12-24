//! A model of `Presence`, which tells an absent field from a null, and of the layers that entities and inputs have.
//!
//! case_from_option: E0277
//! case_into_option: E0277
//! case_option_operand: E0308
//! case_presence_in_an_entity: E0277, "is not a layer: nothing is known to be inside it"
#![allow(clippy::all, unexpected_cfgs)]
#![forbid(unsafe_code)]
#![allow(dead_code)]

// ===================================================================================================== layers
pub mod layers {
  use core::ops::Deref;

  /// What an input says about one field. Exhaustive, so that a reader must decide on all three.
  #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
  pub enum Presence<T> {
    #[default]
    Absent,
    Null,
    Value(T),
  }

  impl<T> Presence<T> {
    pub const fn as_ref(&self) -> Presence<&T> {
      match self {
        Self::Absent => Presence::Absent,
        Self::Null => Presence::Null,
        Self::Value(v) => Presence::Value(v),
      }
    }

    pub const fn is_absent(&self) -> bool {
      matches!(self, Self::Absent)
    }

    pub const fn is_null(&self) -> bool {
      matches!(self, Self::Null)
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Presence<U> {
      match self {
        Self::Absent => Presence::Absent,
        Self::Null => Presence::Null,
        Self::Value(v) => Presence::Value(f(v)),
      }
    }

    pub fn as_deref(&self) -> Presence<&T::Target>
    where
      T: Deref,
    {
      self.as_ref().map(|v| &**v)
    }
  }

  impl<T> From<T> for Presence<T> {
    fn from(v: T) -> Self {
      Self::Value(v)
    }
  }

  pub mod layer {
    mod sealed {
      pub trait Sealed {}
    }

    pub trait Kind: sealed::Sealed + 'static {}

    macro_rules! kinds { ($($k:ident)*) => { $(pub enum $k {} impl sealed::Sealed for $k {} impl Kind for $k {})* } }

    kinds!(Nullable List Set Map Pointer);
  }

  /// One layer of a field's type: its kind, what is one step inside, and a shared look at it.
  #[diagnostic::on_unimplemented(
    message = "`{Self}` is not a layer: nothing is known to be inside it"
  )]
  pub trait Layer {
    type Kind: layer::Kind;
    type Inside: ?Sized;

    /// Calls `f` with each value inside, in order, until it returns `true`; says whether it did.
    fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a Self::Inside) -> bool) -> bool;
  }

  macro_rules! many { ($kind:ident: $($t:ty, [$($g:tt)*];)*) => { $(impl<$($g)*> Layer for $t {
        type Kind = layer::$kind; type Inside = T;
        fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool { this.iter().any(f) }
    })* } }

  many!(Nullable: Option<T>, [T];);

  many!(List: [T], [T]; [T; N], [T, const N: usize];);

  impl<T: ?Sized> Layer for &T {
    type Kind = layer::Pointer;
    type Inside = T;

    fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool {
      f(this)
    }
  }

  mod heap {
    use super::{Layer, layer};
    use std::{
      boxed::Box,
      collections::{BTreeSet, HashSet},
      rc::Rc,
      sync::Arc,
      vec::Vec,
    };

    many!(List: Vec<T>, [T];);

    many!(Set: BTreeSet<T>, [T]; HashSet<T, S>, [T, S];); // `HashSet` with `std` alone

    macro_rules! pointers { ($($p:ident)*) => { $(impl<T: ?Sized> Layer for $p<T> { type Kind = layer::Pointer; type Inside = T; fn visit<'a>(this: &'a Self, f: &mut dyn FnMut(&'a T) -> bool) -> bool { f(this) } })* } }

    pointers!(Box Rc Arc);
  }
}

use layers::{Layer, Presence, layer};

// `const` as far as the language goes; `Default` and the rest ask nothing of `T`
struct Plain;

static GIVEN: Presence<u8> = Presence::Value(3);

const _: () =
  assert!(matches!(GIVEN.as_ref(), Presence::Value(3)) && !GIVEN.is_absent() && !GIVEN.is_null());

const fn is_copy<T: Copy>() {}

const _: () = is_copy::<Presence<&'static Plain>>(); // an operand can be passed on, whatever is behind it

fn nothing_asked_of_t() -> Presence<Plain> {
  Presence::default()
}

// ===================================================================================================== louver's reader
#[derive(Debug, PartialEq)]
pub struct Refused {
  member: &'static str,
  op: &'static str,
}

pub struct Reader {
  tests: usize,
}

impl Reader {
  pub fn test<T>(
    &mut self,
    member: &'static str,
    op: &'static str,
    v: Presence<&T>,
  ) -> Result<(), Refused> {
    match v {
      Presence::Absent => Ok(()),
      Presence::Null => Err(Refused { member, op }),
      Presence::Value(_) => {
        self.tests += 1;
        Ok(())
      }
    }
  }

  pub fn text(
    &mut self,
    member: &'static str,
    op: &'static str,
    v: Presence<&str>,
  ) -> Result<(), Refused> {
    self.test(member, op, v.as_ref())
  }

  /// An item can be null and never absent, so a list holds `Option`s. A null item is refused like a null operand.
  pub fn list<L: Layer<Kind = layer::List>>(
    &mut self,
    member: &'static str,
    op: &'static str,
    v: Presence<&L>,
  ) -> Result<(), Refused>
  where
    L::Inside: Layer<Kind = layer::Nullable>,
  {
    match v {
      Presence::Value(items)
        if Layer::visit(items, &mut |item| !Layer::visit(item, &mut |_| true)) =>
      {
        Err(Refused { member, op })
      }
      v => self.test(member, op, v),
    }
  }

  /// A nested input: absent is no condition, null is refused, a value is read by the caller.
  pub fn inner<'a, T>(
    &mut self,
    member: &'static str,
    v: &'a Presence<T>,
  ) -> Result<Option<&'a T>, Refused> {
    match v.as_ref() {
      Presence::Absent => Ok(None),
      Presence::Null => Err(Refused { member, op: "" }),
      Presence::Value(v) => Ok(Some(v)),
    }
  }
}

mod generated {
  use super::*;

  #[derive(Clone, Debug, PartialEq)]
  pub enum State {
    Todo,
  }

  #[derive(Default)]
  pub struct KindFilter {
    pub eq: Presence<State>,
    pub is_in: Presence<Vec<Option<State>>>,
    pub is_null: Presence<bool>,
  }

  #[derive(Default)]
  pub struct NameFilter {
    pub contains: Presence<String>,
  }

  #[derive(Default)]
  pub struct IssueFilter {
    pub and: Presence<Vec<IssueFilter>>,
    pub not: Presence<Box<IssueFilter>>,
    pub kind: Presence<KindFilter>,
    pub name: Presence<NameFilter>,
  }

  impl IssueFilter {
    pub fn read(&self, r: &mut Reader) -> Result<(), Refused> {
      for f in r.inner("and", &self.and)?.into_iter().flatten() {
        f.read(r)?
      }
      if let Some(f) = r.inner("not", &self.not)? {
        f.read(r)?
      }
      if let Some(f) = r.inner("kind", &self.kind)? {
        r.test("kind", "eq", f.eq.as_ref())?;
        r.list("kind", "in", f.is_in.as_ref())?;
        r.test("kind", "isNull", f.is_null.as_ref())?;
      }
      if let Some(f) = r.inner("name", &self.name)? {
        r.text("name", "contains", f.contains.as_deref())?;
      }
      Ok(())
    }
  }

  // an entity's field, through the same trait
  pub struct Row {
    pub tags: std::sync::Arc<Vec<Option<Box<u8>>>>,
  }

  fn is_nullable<L: Layer<Kind = layer::Nullable> + ?Sized>(_: &L) {}

  pub fn sum(row: &Row) -> u32 {
    let mut n = 0;
    Layer::visit(&row.tags, &mut |list| {
      Layer::visit(list, &mut |item| {
        is_nullable(item);
        Layer::visit(item, &mut |b| {
          Layer::visit(b, &mut |v| {
            n += *v as u32;
            true
          })
        });
        false
      })
    });
    n
  }

  #[cfg(case_from_option)]
  fn case(v: Option<State>) -> Presence<State> {
    v.into()
  }

  #[cfg(case_into_option)]
  fn case(v: Presence<State>) -> Option<State> {
    v.into()
  }

  #[cfg(case_option_operand)]
  fn case(r: &mut Reader, v: Option<State>) {
    let _ = r.test("kind", "eq", v.as_ref());
  }

  #[cfg(case_presence_in_an_entity)]
  fn case(v: Presence<u8>) {
    is_nullable(&v);
  }
}

#[test]
fn laws() {
  use generated::*;
  let read = |f: IssueFilter| {
    let mut r = Reader { tests: 0 };
    f.read(&mut r).map(|()| r.tests)
  };
  let kind = |k: KindFilter| IssueFilter {
    kind: k.into(),
    ..Default::default()
  };
  assert_eq!(read(IssueFilter::default()), Ok(0));
  assert_eq!(
    read(kind(KindFilter {
      eq: State::Todo.into(),
      ..Default::default()
    })),
    Ok(1)
  );
  assert_eq!(
    read(kind(KindFilter {
      eq: Presence::Null,
      ..Default::default()
    })),
    Err(Refused {
      member: "kind",
      op: "eq"
    })
  );
  assert_eq!(
    read(kind(KindFilter {
      is_in: vec![Some(State::Todo), None].into(),
      ..Default::default()
    })),
    Err(Refused {
      member: "kind",
      op: "in"
    })
  );
  assert_eq!(
    read(kind(KindFilter {
      is_in: vec![Some(State::Todo)].into(),
      is_null: false.into(),
      ..Default::default()
    })),
    Ok(2)
  );
  assert_eq!(
    read(IssueFilter {
      not: Box::new(IssueFilter {
        and: Presence::Null,
        ..Default::default()
      })
      .into(),
      ..Default::default()
    }),
    Err(Refused {
      member: "and",
      op: ""
    })
  );
  assert_eq!(
    read(IssueFilter {
      name: NameFilter {
        contains: String::from("a").into()
      }
      .into(),
      ..Default::default()
    }),
    Ok(1)
  );
  assert_eq!(
    sum(&Row {
      tags: std::sync::Arc::new(vec![Some(Box::new(2)), None, Some(Box::new(3))])
    }),
    5
  );
  println!("absent, null and value stay three answers from the input to the reader");
}

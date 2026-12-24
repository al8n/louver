//! A model of entities that hold themselves or each other, through real boxes and vectors, and of the traits as `dyn`. It has to compile.
#![allow(clippy::all, unexpected_cfgs)]
#![forbid(unsafe_code)]
#![allow(dead_code)]
use std::marker::PhantomData;

// ---- the smallest form of the traits
pub enum Cell<'a> {
  Null,
  Int(i128),
  Row(&'a dyn Row),
  List,
}

pub trait Row {
  fn cell(&self, member: u16) -> Cell<'_>;

  fn each(&self, member: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool>;
}

pub trait Scalar {
  type Value;
  const EQ: bool;

  fn lower(v: &Self::Value) -> i128;
}

impl Scalar for u64 {
  type Value = u64;
  const EQ: bool = true;

  fn lower(v: &u64) -> i128 {
    *v as i128
  }
}

pub struct Never;

pub struct Maybe;

#[derive(Clone, Copy)]
pub enum ShapeMeta {
  Scalar {
    nullable: bool,
  },
  Row {
    meta: fn() -> &'static Meta,
    nullable: bool,
  },
  List {
    item: &'static ShapeMeta,
  },
}

pub struct Meta {
  pub name: &'static str,
  pub members: &'static [(&'static str, ShapeMeta)],
}

impl ShapeMeta {
  pub const fn nullable(self) -> Self {
    match self {
      Self::Scalar { .. } => Self::Scalar { nullable: true },
      Self::Row { meta, .. } => Self::Row {
        meta,
        nullable: true,
      },
      l => l,
    }
  }
}

pub struct List<S>(PhantomData<fn() -> S>);

pub struct Boxed<S>(PhantomData<fn() -> S>);

pub trait Shape {
  type Rust;
  type Core;
  type Null;
  const META: ShapeMeta;

  fn cell(v: &Self::Rust) -> Cell<'_>;

  fn each(_: &Self::Rust, _: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    None
  }
}

impl<K: Scalar> Shape for K {
  type Rust = K::Value;
  type Core = K;
  type Null = Never;
  const META: ShapeMeta = ShapeMeta::Scalar { nullable: false };

  fn cell(v: &K::Value) -> Cell<'_> {
    Cell::Int(K::lower(v))
  }
}

impl<S: Shape<Null = Never>> Shape for Option<S> {
  type Rust = Option<S::Rust>;
  type Core = S::Core;
  type Null = Maybe;
  const META: ShapeMeta = S::META.nullable();

  fn cell(v: &Self::Rust) -> Cell<'_> {
    v.as_ref().map_or(Cell::Null, |v| S::cell(v))
  }
}

impl<S: Shape> Shape for Vec<S> {
  type Rust = Vec<S::Rust>;
  type Core = List<S>;
  type Null = Never;
  const META: ShapeMeta = ShapeMeta::List { item: &S::META };

  fn cell(_: &Self::Rust) -> Cell<'_> {
    Cell::List
  }

  fn each(v: &Self::Rust, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    Some(v.iter().any(|x| f(S::cell(x))))
  }
}

impl<S: Shape> Shape for Boxed<S> {
  type Rust = Box<S::Rust>;
  type Core = S::Core;
  type Null = S::Null;
  const META: ShapeMeta = S::META;

  fn cell(v: &Self::Rust) -> Cell<'_> {
    S::cell(v)
  }

  fn each(v: &Self::Rust, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    S::each(v, f)
  }
}

pub struct Path<R, C, N>(u16, PhantomData<fn() -> (R, C, N)>);

macro_rules! derive_by_hand { ($t:ident { $($m:ident $k:ident $n:literal: $s:ty),* $(,)? }) => {
    impl $t { $(pub const $k: Path<$t, <$s as Shape>::Core, <$s as Shape>::Null> = Path($n, PhantomData);)* }
    impl Row for $t {
        fn cell(&self, m: u16) -> Cell<'_> { match m { $($n => <$s as Shape>::cell(&self.$m),)* _ => Cell::Null } }
        fn each(&self, m: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> { match m { $($n => <$s as Shape>::each(&self.$m, f),)* _ => None } }
    }

    impl $t { pub fn meta() -> &'static Meta { const { &Meta { name: stringify!($t), members: &[$((stringify!($m), <$s as Shape>::META)),*] } } } }
    impl Shape for $t {
        type Rust = Self; type Core = Self; type Null = Never;
        const META: ShapeMeta = ShapeMeta::Row { meta: $t::meta, nullable: false };
        fn cell(v: &Self) -> Cell<'_> { Cell::Row(v) }
    }
} }

// ---- self and mutual recursion
pub struct Comment {
  id: u64,
  parent: Option<Box<Comment>>,
  replies: Vec<Comment>,
  author: Option<Box<User>>,
}

pub struct User {
  id: u64,
  pinned: Option<Box<Comment>>,
  friends: Vec<User>,
}

derive_by_hand!(Comment { id ID 0: u64, parent PARENT 1: Option<Boxed<Comment>>, replies REPLIES 2: Vec<Comment>, author AUTHOR 3: Option<Boxed<User>> });

derive_by_hand!(User { id ID 0: u64, pinned PINNED 1: Option<Boxed<Comment>>, friends FRIENDS 2: Vec<User> });

pub fn walk() -> (&'static str, usize) {
  // Metadata is followed on demand, by function pointer, so a cycle costs nothing.
  let mut meta = Comment::meta();
  for _ in 0..4 {
    for (_, shape) in meta.members {
      if let ShapeMeta::Row { meta: next, .. } = shape {
        meta = next();
        break;
      }
    }
  }
  (meta.name, meta.members.len())
}

// ---- hooks: each must work as `&dyn`
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum Use {
  Filter(u8),
  Order,
  Cursor { hidden: bool },
}

pub enum Verdict {
  Allow,
  Refuse,
}

pub struct FieldRef<'a> {
  names: &'a [&'static str],
  restricted: bool,
}

impl FieldRef<'_> {
  pub fn restricted(&self) -> bool {
    self.restricted
  }

  pub fn names(&self) -> &[&'static str] {
    self.names
  }
}

pub trait Policy {
  /// The default refuses every use of a restricted field.
  fn check(&self, field: &FieldRef<'_>, _usage: Use) -> Verdict {
    if field.restricted() {
      Verdict::Refuse
    } else {
      Verdict::Allow
    }
  }
}

pub struct Strict;

impl Policy for Strict {}

pub struct SealError;

pub trait Seal {
  fn hides(&self) -> bool;

  fn seal(&self, bind: &[u8], token: &mut Vec<u8>) -> Result<(), SealError>;

  fn open(&self, bind: &[u8], token: &mut Vec<u8>) -> Result<(), SealError>;
}

pub trait Projection<E> {
  fn wants(&self, member: &FieldRef<'_>) -> bool;
}

pub struct All;

impl<E> Projection<E> for All {
  fn wants(&self, _: &FieldRef<'_>) -> bool {
    true
  }
}

pub struct CommentSelector {
  id: bool,
}

impl Projection<Comment> for CommentSelector {
  fn wants(&self, m: &FieldRef<'_>) -> bool {
    m.names() != ["id"] || self.id
  }
}

/// An input member: absent and explicit null stay apart.
pub enum Input<T> {
  Absent,
  Null,
  Value(T),
}

pub enum Rejection {
  NullOperand,
  Operator,
  Depth,
}

#[derive(Clone, Copy)]
pub enum Group {
  And,
  Or,
  Not,
}

pub struct Reader<'g, E> {
  policy: &'g dyn Policy,
  depth: u8,
  max: u8,
  _e: PhantomData<fn() -> E>,
}

impl<'g, E> Reader<'g, E> {
  pub fn new(policy: &'g dyn Policy, max: u8) -> Self {
    Reader {
      policy,
      depth: 0,
      max,
      _e: PhantomData,
    }
  }

  pub fn open(&mut self, _: Group) -> Result<(), Rejection> {
    if self.depth == self.max {
      return Err(Rejection::Depth);
    }
    self.depth += 1;
    Ok(())
  }

  pub fn close(&mut self) {
    self.depth -= 1
  }

  pub fn test<K: Scalar, N>(
    &mut self,
    _at: Path<E, K, N>,
    arg: &Input<K::Value>,
  ) -> Result<(), Rejection> {
    if !K::EQ {
      return Err(Rejection::Operator);
    }
    match arg {
      Input::Absent => Ok(()),
      Input::Null => Err(Rejection::NullOperand),
      Input::Value(v) => {
        let _ = K::lower(v);
        Ok(())
      }
    }
  }
}

/// What the generator emits for a nested input type: it recurses, but `open` refuses before the next level.
pub struct CommentFilterInput {
  id: Input<u64>,
  not: Option<Box<CommentFilterInput>>,
}

impl CommentFilterInput {
  pub fn read(&self, r: &mut Reader<'_, Comment>) -> Result<(), Rejection> {
    r.test(Comment::ID, &self.id)?;
    if let Some(not) = &self.not {
      r.open(Group::Not)?;
      not.read(r)?;
      r.close();
    }
    Ok(())
  }
}

pub fn hooks(p: &dyn Policy, _: &dyn Seal, s: &dyn Projection<Comment>) -> bool {
  let f = FieldRef {
    names: &["id"],
    restricted: true,
  };
  let mut r = Reader::<Comment>::new(&Strict, 8);
  let _ = CommentFilterInput {
    id: Input::Value(1),
    not: None,
  }
  .read(&mut r);
  matches!(p.check(&f, Use::Order), Verdict::Allow) && s.wants(&f)
}

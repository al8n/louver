//! A query that has been checked, as a backend or a matcher reads it.
//!
//! It names no entity's type, so whoever reads it is compiled once. Its layout is not settled yet.
//!
//! It lies in the memory of `A`. Where that has no room for a copy, `clone` ends the process, as it
//! does for a list of std's.
use crate::{
  MemberMeta, Meta, Op, OutOfMemory, Quant, Rejection, Steps, Take, ValueRef, memory::Room,
  operand::Operand, path::MAX_ROUTE, rejection::NoGuardRejection,
};
pub use crate::{op::Subject, reach::Reach, request::KeyList};
use core::{
  any::Any,
  fmt,
  ops::{Bound, Range},
};
use louver_model::NullPlace;
use std::{
  alloc::{Allocator, Global, Layout, handle_alloc_error},
  boxed::Box,
  vec::Vec,
};
use vitrina::View;

#[cfg(test)]
mod tests;

/// One node of a tree that lies flat: each stands before the nodes inside it, and those are as
/// many as it says.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Node {
  /// It holds.
  Always,
  /// It does not hold.
  Never,
  /// All of the nodes inside hold.
  And(Group),
  /// One of the nodes inside holds.
  Or(Group),
  /// A test on one value.
  Test(Test),
  /// A test on several members as one value.
  Keys(Keys),
  /// A condition on the elements of a collection.
  Each(Each),
  /// A condition on the rows of a relation.
  Related(Related),
}

impl Node {
  /// How many nodes after it are inside it.
  pub const fn len(&self) -> u32 {
    match self {
      Self::And(g) | Self::Or(g) => g.len,
      Self::Each(e) => e.len,
      Self::Related(r) => r.len,
      _ => 0,
    }
  }

  /// Whether none is.
  pub const fn is_empty(&self) -> bool {
    self.len() == 0
  }
}

/// Nodes that are joined.
#[derive(Clone, Debug)]
pub struct Group {
  len: u32,
}

/// A test on one value. It holds if the value is there and passes, or, if it is negated, fails.
#[derive(Clone, Debug, View)]
#[view(view = none, get(const))]
pub struct Test {
  /// What it is about.
  subject: Subject,
  /// The test.
  op: Op,
  /// Whether it holds for the values that fail it.
  #[view(get(rename = is_negated))]
  negated: bool,
  /// Whether `A` to `Z` in the value are read as `a` to `z`. The operands are so already.
  #[view(get(rename = is_folded))]
  folded: bool,
  // of a range alone: its ends, by the places of their operands
  #[view(skip(get))]
  ends: (Bound<u32>, Bound<u32>),
  #[view(skip(get))]
  operands: Range<u32>,
}

/// A test of several members that are compared as one value with a set of keys. No member of them
/// is ever null.
#[derive(Clone, Debug, View)]
#[view(view = none)]
pub struct Keys {
  #[view(skip(get))]
  members: Range<u32>,
  /// Whether it holds for the rows whose key is not in the set.
  #[view(get(rename = is_negated, const))]
  negated: bool,
  #[view(skip(get))]
  operands: Range<u32>,
}

/// A condition on the elements of a collection.
#[derive(Clone, Debug, View)]
#[view(view = none, get(const))]
pub struct Each {
  /// The collection.
  at: Steps,
  /// How the condition goes over it.
  by: Quant,
  /// Whether it holds where the collection is there and the condition fails.
  #[view(get(rename = is_negated))]
  negated: bool,
  #[view(skip(get))]
  len: u32,
}

/// A condition on the rows of a relation. The guard of those rows is not among its nodes:
/// [`Guards::of`] has it.
#[derive(Clone, Debug, View)]
#[view(view = none, get(const))]
pub struct Related {
  /// The relation, by its place in [`Plan::links`].
  link: u16,
  /// How the condition goes over its rows.
  by: Quant,
  /// Whether it holds where the condition fails.
  #[view(get(rename = is_negated))]
  negated: bool,
  #[view(skip(get))]
  len: u32,
}

/// A condition: its nodes in reading order, and what they compare with. Its methods take a test of
/// its own, and panic or answer wrongly for another tree's.
#[derive(Clone, View)]
pub struct Tree<A: Allocator = Global> {
  /// The nodes. Every row is the one node [`Always`](Node::Always). None at all: nothing was said,
  /// and nobody may take that for every row.
  nodes: Vec<Node, A>,
  // the members of its tests that compare several as one value
  #[view(skip(get))]
  members: Vec<Steps, A>,
  #[view(skip(get))]
  operands: Vec<Operand<A>, A>,
}

impl<A: Allocator> Tree<A> {
  /// The operands of a test, in order: the values of a list, a mask, a needle, or a pattern.
  pub fn operands(&self, of: &Test) -> impl ExactSizeIterator<Item = ValueRef<'_>> {
    self.some(&of.operands).iter().map(Operand::get)
  }

  /// The two ends of a range.
  pub fn ends(&self, of: &Test) -> (Bound<ValueRef<'_>>, Bound<ValueRef<'_>>) {
    let end = |at: Bound<u32>| at.map(|at| self.operands[at as usize].get());
    (end(of.ends.0), end(of.ends.1))
  }

  /// The keys of a set: of each, a value for each member.
  pub fn keys(
    &self,
    of: &Keys,
  ) -> impl ExactSizeIterator<Item = impl ExactSizeIterator<Item = ValueRef<'_>>> {
    let keys = self.some(&of.operands).chunks_exact(of.members.len());
    keys.map(|key| key.iter().map(Operand::get))
  }

  /// The members of such a test.
  pub fn members(&self, of: &Keys) -> &[Steps] {
    &self.members[of.members.start as usize..of.members.end as usize]
  }

  fn some(&self, of: &Range<u32>) -> &[Operand<A>] {
    &self.operands[of.start as usize..of.end as usize]
  }
}

/// It shows no operand: one may be a secret.
impl<A: Allocator> fmt::Debug for Tree<A> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_list().entries(&self.nodes).finish()
  }
}

/// What a query's guards are made from.
#[derive(Clone, Default, View)]
pub enum By<A: Allocator = Global> {
  /// Nothing was given yet.
  #[default]
  Unsaid,
  /// The query's own copy of the application's context, so that a condition which comes later needs
  /// none.
  Context(Context<A>),
  /// Its guards are waived, for this reason.
  Waived(&'static str),
}

impl<A: Allocator> fmt::Debug for By<A> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Unsaid => f.write_str("Unsaid"),
      Self::Context(_) => f.write_str("Context(..)"),
      Self::Waived(why) => f.debug_tuple("Waived").field(why).finish(),
    }
  }
}

/// A value of the application's own type, in the query's memory.
pub struct Context<A: Allocator = Global>(Box<dyn Kept<A>, A>);

impl Context {
  /// Keeps it.
  pub fn new<T: Clone + Send + Sync + 'static>(v: T) -> Result<Self, OutOfMemory> {
    Self::new_in(v, Global)
  }
}

impl<A: Allocator> Context<A> {
  /// Keeps it in that memory.
  pub fn new_in<T: Clone + Send + Sync + 'static>(v: T, alloc: A) -> Result<Self, OutOfMemory> {
    // a list of one gives its block to a box: `Box::new_in` ends the process where there is no room
    let mut one = Vec::new_in(alloc);
    one.room(1)?;
    one.push(v);
    let one: Box<[T; 1], A> = one.into_boxed_slice().try_into().map_err(|_| OutOfMemory)?;
    Ok(Self(one))
  }

  /// The value, for the function of an entity that makes its guard.
  pub fn get(&self) -> &dyn Any {
    self.0.get()
  }

  /// The same value once more, in that memory. What its own `clone` asks for besides, and of which
  /// memory, is up to the value: one that holds an `Arc` asks for nothing.
  pub fn copy_in(&self, alloc: A) -> Result<Self, OutOfMemory> {
    self.0.again(alloc)
  }
}

/// Where there is no room for the copy, the process ends: it has no other way to say so.
impl<A: Allocator + Clone> Clone for Context<A> {
  fn clone(&self) -> Self {
    let alloc = Box::allocator(&self.0).clone();
    match self.copy_in(alloc) {
      Ok(v) => v,
      Err(OutOfMemory) => handle_alloc_error(Layout::for_value(&*self.0)),
    }
  }
}

trait Kept<A: Allocator>: Send + Sync {
  fn get(&self) -> &dyn Any;

  fn again(&self, alloc: A) -> Result<Context<A>, OutOfMemory>;
}

impl<T: Clone + Send + Sync + 'static, A: Allocator> Kept<A> for [T; 1] {
  fn get(&self) -> &dyn Any {
    &self[0]
  }

  fn again(&self, alloc: A) -> Result<Context<A>, OutOfMemory> {
    Context::new_in(self[0].clone(), alloc)
  }
}

/// The guards of a query: one entry for each guarded entity whose rows any part of it reads, the
/// entity that is asked for first.
#[derive(Clone, Debug, View)]
pub struct Guards<A: Allocator = Global> {
  #[view(skip(get))]
  entries: Vec<Entry<A>, A>,
}

impl Default for Guards {
  fn default() -> Self {
    Self {
      entries: Vec::new(),
    }
  }
}

#[derive(Clone, Debug)]
struct Entry<A: Allocator> {
  of: &'static Meta,
  // the condition, or why it is waived
  guard: Result<Tree<A>, &'static str>,
}

impl<A: Allocator> Entry<A> {
  /// What stands before the rows. A condition without a node was lost, and is an error.
  fn guard(&self) -> Result<Guard<'_, A>, Rejection> {
    match &self.guard {
      Ok(by) if by.nodes.is_empty() => Err(Rejection::NoGuard(NoGuardRejection::new(self.of))),
      Ok(by) => Ok(Guard::By(by)),
      Err(why) => Ok(Guard::Waived(why)),
    }
  }
}

/// What stands before an entity's rows.
#[derive(Debug, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Guard<'a, A: Allocator = Global> {
  /// The entity has no guard.
  None,
  /// Every row that is looked at meets this.
  By(&'a Tree<A>),
  /// The query waives it, for this reason.
  Waived(&'static str),
}

impl<A: Allocator> Clone for Guard<'_, A> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<A: Allocator> Copy for Guard<'_, A> {}

impl<A: Allocator> Guards<A> {
  /// The guard of an entity. Whoever reads its rows asks here and nowhere else, before any row is
  /// looked at and before any text is written.
  ///
  /// A guarded entity without an entry is an error: its guard was left out. So is one whose guard
  /// says nothing: a guard that lets every row pass says so, by a node.
  pub fn of(&self, entity: &'static Meta) -> Result<Guard<'_, A>, Rejection> {
    if !entity.is_guarded() {
      return Ok(Guard::None);
    }
    match self.entries.iter().find(|e| e.of == entity) {
      Some(entry) => entry.guard(),
      None => Err(Rejection::NoGuard(NoGuardRejection::new(entity))),
    }
  }
}

/// A member of the row, or of a row that references lead to. The guard of a row on the way is not
/// here: [`Guards::of`] has it.
#[derive(Clone, Copy, Debug, PartialEq, View)]
pub struct Reached {
  /// The references that lead there, one after the other, by their places in [`Plan::links`].
  #[view(get(type = &[u16], fn = Route::as_slice))]
  route: Route,
  /// The member, from the last row on the way.
  #[view(get(const))]
  at: Steps,
  /// Whether it can be null here. Beyond a reference it always can.
  #[view(get(rename = is_nullable, const))]
  nullable: bool,
}

/// At most as many references as a path has steps before a member.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Route {
  len: u8,
  at: [u16; MAX_ROUTE],
}

impl Route {
  #[cfg(test)]
  pub(crate) fn new(of: &[u16]) -> Option<Self> {
    let mut at = [0; MAX_ROUTE];
    at.get_mut(..of.len())?.copy_from_slice(of);
    Some(Self {
      len: of.len() as u8,
      at,
    })
  }

  fn as_slice(&self) -> &[u16] {
    &self.at[..usize::from(self.len)]
  }
}

/// A key of a resolved order.
#[derive(Clone, Copy, Debug, View)]
#[view(get(const))]
pub struct OrderKey {
  /// The member.
  member: Reached,
  /// What the member's type says of it.
  meta: &'static MemberMeta,
  /// Whether the largest value is first.
  #[view(get(rename = is_descending))]
  descending: bool,
  /// Where its nulls go. It means nothing for one that is never null.
  nulls: NullPlace,
}

/// An order that leaves no two rows level: the keys that were asked for, and what the entity's key
/// adds to them.
#[derive(Clone, Debug, View)]
pub struct Order<A: Allocator = Global> {
  /// The keys, the most important first.
  keys: Vec<OrderKey, A>,
}

impl Default for Order {
  fn default() -> Self {
    Self { keys: Vec::new() }
  }
}

/// A row's place in an order: its value for each key, or a null.
#[derive(Clone, View)]
pub struct Position<A: Allocator = Global> {
  #[view(skip(get))]
  values: Vec<Option<Operand<A>>, A>,
}

impl<A: Allocator> Position<A> {
  /// The value of each key.
  pub fn values(&self) -> impl ExactSizeIterator<Item = Option<ValueRef<'_>>> {
    self.values.iter().map(|v| v.as_ref().map(Operand::get))
  }
}

/// It shows no value: a sort key may be a secret.
impl<A: Allocator> fmt::Debug for Position<A> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "Position({} values)", self.values.len())
  }
}

/// Where a page starts.
#[derive(Clone, Debug, View)]
#[view(get(const))]
pub struct Seek<A: Allocator = Global> {
  /// The row beyond which it starts.
  from: Position<A>,
  /// The same as a condition: its tests are about keys of the order.
  tests: Tree<A>,
}

/// A checked query without its entity's type.
#[derive(Clone, Debug, View)]
#[view(view = none, get(const))]
pub struct Plan<A: Allocator = Global> {
  /// The entity that is asked for.
  meta: &'static Meta,
  /// The relations that any part passes, each once. A relation is named by its place here.
  #[view(get(const = false))]
  links: Vec<Reach, A>,
  /// What the guards are made from.
  by: By<A>,
  /// The guards.
  guards: Guards<A>,
  #[view(skip(get))]
  scope: Tree<A>,
  #[view(skip(get))]
  filter: Tree<A>,
  #[view(skip(get))]
  keys: Option<KeyList<A>>,
  #[view(skip(get))]
  order: Order<A>,
  #[view(skip(get))]
  seek: Option<Seek<A>>,
  /// How many rows are read, and from which end.
  take: Take<'static>,
  #[view(skip(get))]
  with: Vec<Reached, A>,
}

/// A part of a plan.
#[vitrina::variants(suffix = Part, view(new(const, vis = pub(crate)), get(const)))]
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Part<'a, A: Allocator = Global> {
  /// The guard of an entity whose rows are read.
  Guard {
    /// The entity.
    of: &'static Meta,
    /// What stands before its rows.
    guard: Guard<'a, A>,
  },
  /// What the server's own code asks besides.
  Scope(&'a Tree<A>),
  /// What the client asks.
  Filter(&'a Tree<A>),
  /// The rows that are named.
  Keys(&'a KeyList<A>),
  /// Where the page starts.
  Seek(&'a Seek<A>),
  /// The order.
  Order(&'a Order<A>),
  /// The members that are wanted beyond a reference.
  With(&'a [Reached]),
}

impl<A: Allocator> Plan<A> {
  /// Every part, each guard first. Whoever prints a statement, or makes a key for one, goes through
  /// this list and matches all of it, and so leaves none out.
  ///
  /// It is an error, and no part is given, where a guard says nothing, as for [`Guards::of`].
  pub fn parts(&self) -> Result<impl Iterator<Item = Part<'_, A>>, Rejection> {
    let entries = self.guards.entries.iter();
    entries.clone().try_for_each(|e| e.guard().map(drop))?;
    let guards = entries.filter_map(|e| {
      // none is left out here: one that is an error has ended it above
      let guard = e.guard().ok()?;
      Some(Part::Guard(GuardPart::new(e.of, guard)))
    });
    let asked = [Part::Scope(&self.scope), Part::Filter(&self.filter)];
    let named = self.keys.as_ref().map(Part::Keys);
    let seek = self.seek.as_ref().map(Part::Seek);
    let rest = [Part::Order(&self.order), Part::With(&self.with)];
    Ok(guards.chain(asked).chain(named).chain(seek).chain(rest))
  }
}

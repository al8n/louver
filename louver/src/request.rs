//! What is asked of an entity: which rows, in which order, and how many.
use crate::{
  Cell, Entity, FieldPath, Filter, KeyPaths, Limit, Link, MemberMeta, Members, Meta, Path,
  Rejection, Row, Scalar, Steps, ValueRef,
  meta::leaves,
  operand::Operand,
  ops::HasOrd,
  path::{Far, marked},
  reach::{Reach, member},
  rejection::UnstorableRejection,
};
use core::{fmt, marker::PhantomData};
use louver_model::NullPlace;
use std::{collections::BTreeSet, string::String, vec, vec::Vec};
use vitrina::View;

#[cfg(test)]
mod tests;

/// A sort key without its entity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, View)]
#[view(view = copy, get(const))]
pub struct RawSortKey {
  /// The member.
  at: Steps,
  /// Whether the largest value is first.
  #[view(get(rename = is_descending))]
  descending: bool,
  /// Where the nulls go, if the key says so.
  nulls: Option<NullPlace>,
}

/// A member to sort by, and how: [`Path::asc`] and [`Path::desc`] make it.
#[derive(View)]
#[view(view = none)]
pub struct SortKey<E> {
  /// The key without its entity.
  #[view(get(const))]
  raw: RawSortKey,
  #[view(skip(get))]
  of: PhantomData<fn() -> E>,
}

marked!(SortKey<E> raw);

impl<E> SortKey<E> {
  const fn new(at: Steps, descending: bool) -> Self {
    Self {
      raw: RawSortKey {
        at,
        descending,
        nulls: None,
      },
      of: PhantomData,
    }
  }

  /// Nulls first, whatever the direction. A member that is never null has none.
  #[must_use]
  pub const fn nulls_first(mut self) -> Self {
    self.raw.nulls = Some(NullPlace::First);
    self
  }

  /// Nulls last, whatever the direction. A member that is never null has none.
  #[must_use]
  pub const fn nulls_last(mut self) -> Self {
    self.raw.nulls = Some(NullPlace::Last);
    self
  }
}

impl<R, K: Scalar, N> Path<R, K, N> {
  /// Sorted by it, the smallest first.
  pub const fn asc(self) -> SortKey<R>
  where
    K::Ops: HasOrd,
  {
    SortKey::new(self.at(), false)
  }

  /// Sorted by it, the largest first.
  pub const fn desc(self) -> SortKey<R>
  where
    K::Ops: HasOrd,
  {
    SortKey::new(self.at(), true)
  }
}

/// A member of a row that a reference names, read with the row that holds the reference.
pub struct Wanted<E> {
  at: Steps,
  of: PhantomData<fn() -> E>,
}

marked!(Wanted<E> at);

/// A member of the row itself needs no such word, and so has none.
impl<E, K> From<Path<E, K, Far>> for Wanted<E> {
  fn from(path: Path<E, K, Far>) -> Self {
    Self {
      at: path.at(),
      of: PhantomData,
    }
  }
}

/// A page of a list: how many rows, from which end, and beyond which position.
///
/// It lends its tokens. A request keeps its own copy of them.
#[derive(Clone, Copy, Default, View)]
pub struct Take<'t> {
  /// Whether it is the last rows that are asked for.
  #[view(get(rename = is_last, const))]
  last: bool,
  /// How many rows, if somebody said so.
  #[view(get(const))]
  size: Option<u32>,
  /// The token of the row after which the page starts.
  #[view(option, get(rename = after_token), with(rename = after), skip(ref, ref_mut))]
  after: Option<&'t str>,
  /// The token of the row before which the page ends.
  #[view(option, get(rename = before_token), with(rename = before), skip(ref, ref_mut))]
  before: Option<&'t str>,
}

impl Take<'_> {
  /// The first rows. Go on by [`after`](Self::after).
  pub fn first(size: u32) -> Self {
    Self {
      size: Some(size),
      ..Self::default()
    }
  }

  /// The last rows, in the order's own direction. Go back by [`before`](Self::before).
  pub fn last(size: u32) -> Self {
    Self {
      last: true,
      ..Self::first(size)
    }
  }
}

/// It shows no token: one holds a row's values.
impl fmt::Debug for Take<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("Take")
      .field("last", &self.last)
      .field("size", &self.size)
      .field("after", &self.after.is_some())
      .field("before", &self.before.is_some())
      .finish()
  }
}

/// Rows that are asked for by name: members that are compared as one value, and that value for each
/// row, in the order in which they were named.
#[derive(Clone, View)]
#[view(view = none)]
pub struct KeyList {
  /// The members. A composite stands here by its own.
  members: Vec<Steps>,
  #[view(get(
    rename = is_empty,
    type = bool,
    fn = Vec::is_empty,
    doc = "Whether nothing is asked for.",
  ))]
  values: Vec<Operand>,
  /// Why it cannot be asked, for whoever checks the request: it has more keys than any list may
  /// have, or a value without a stored form.
  #[view(get(by = copy, const))]
  refused: Option<Rejection>,
}

impl KeyList {
  /// How many values there are. One that is named twice counts twice.
  pub fn len(&self) -> usize {
    self.values.len() / self.members.len().max(1)
  }

  /// The value at that place: a part for each member.
  pub fn get(&self, i: usize) -> Option<impl Iterator<Item = ValueRef<'_>>> {
    let parts = self.members.len().max(1);
    let value = self.values.chunks_exact(parts).nth(i)?;
    Some(value.iter().map(Operand::get))
  }
}

impl fmt::Debug for KeyList {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("KeyList")
      .field("members", &self.members)
      .field("len", &self.len())
      .finish()
  }
}

impl KeyList {
  /// For these members of that type; a whole composite is asked for by its own.
  fn new(of: &'static Meta, members: impl IntoIterator<Item = Steps>) -> Self {
    let (mut out, mut fits) = (vec![], true);
    for at in members {
      match member(of, at).and_then(|m| m.inside()) {
        None => out.push(at),
        Some(inside) => {
          fits &= leaves(inside, at, &mut |at, m| {
            if m.inside().is_none() {
              out.push(at)
            }
            true
          })
        }
      }
    }
    Self {
      members: out,
      values: vec![],
      refused: (!fits).then_some(Rejection::over(Limit::Steps)),
    }
  }

  /// Adds one value. `false`: no more can be added.
  fn push(&mut self, value: Vec<Operand>) -> bool {
    if self.refused.is_some() {
      return false;
    }
    self.values.extend(value);
    self.len() <= Limit::Items.cap() as usize || self.refuse(Rejection::over(Limit::Items))
  }

  fn refuse(&mut self, why: Rejection) -> bool {
    self.values = vec![];
    self.refused = self.refused.or(Some(why));
    false
  }
}

/// Adds what stands at a member of that type, or each member of a whole composite there, in the
/// order in which `KeyList::new` names them. `false`: a part is null, or is not what its type says,
/// and so meets nothing.
fn spread(
  of: &'static Meta,
  at: Steps,
  value: Cell<'_>,
  out: &mut Vec<Operand>,
) -> Result<bool, Rejection> {
  let (mut whole, mut refused) = (true, None);
  let mut put = |below: Steps, m: &'static MemberMeta| match (value.at(below), m.inside()) {
    (Cell::Row(_), Some(_)) => true,
    (Cell::Value(v), None) if m.kind() == Some(v.kind()) => {
      if let Some(name) = m.lacks_form(v) {
        refused = Some(Rejection::Unstorable(UnstorableRejection::new(
          FieldPath::new(of, at.join(below).unwrap_or(at)),
          name,
          None,
        )))
      }
      out.push(v.into());
      false
    }
    _ => {
      whole = false;
      false
    }
  };
  let Some(m) = member(of, at) else {
    return Ok(false);
  };
  if put(Steps::NONE, m)
    && let Some(inside) = m.inside()
    && !leaves(inside, Steps::NONE, &mut put)
  {
    return Err(Rejection::over(Limit::Steps));
  }
  refused.map_or(Ok(whole), Err)
}

/// What is asked of an entity: the rows that meet a condition, or that are named by their keys;
/// their order; one page of them; and what else is read beside each.
#[derive(View)]
#[view(view = none, skip(get))]
pub struct Request<E> {
  filter: Filter<E>,
  /// The rows that are named, if any are.
  #[view(into(vis = pub(crate), attrs(cfg(test))))]
  keys: Option<KeyList>,
  order: Vec<SortKey<E>>,
  /// This page, and its tokens beside it.
  take: Take<'static>,
  after: Option<String>,
  before: Option<String>,
  with: Vec<Wanted<E>>,
}

impl<E> Clone for Request<E> {
  fn clone(&self) -> Self {
    Self {
      filter: self.filter.clone(),
      keys: self.keys.clone(),
      order: self.order.clone(),
      take: self.take,
      after: self.after.clone(),
      before: self.before.clone(),
      with: self.with.clone(),
    }
  }
}

impl<E> fmt::Debug for Request<E> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let take = Take {
      after: self.after.as_deref(),
      before: self.before.as_deref(),
      ..self.take
    };
    f.debug_struct("Request")
      .field("filter", &self.filter)
      .field("keys", &self.keys)
      .field("order", &self.order)
      .field("take", &take)
      .field("with", &self.with)
      .finish()
  }
}

impl<E> From<Filter<E>> for Request<E> {
  fn from(filter: Filter<E>) -> Self {
    Self {
      filter,
      keys: None,
      order: vec![],
      take: Take::default(),
      after: None,
      before: None,
      with: vec![],
    }
  }
}

impl<E> Request<E> {
  /// Every row that may be seen, a page of them.
  pub fn list() -> Self {
    Filter::always().into()
  }

  /// Only the rows that meet this condition too.
  #[must_use]
  pub fn filter(mut self, more: Filter<E>) -> Self {
    self.filter = self.filter.and(more);
    self
  }

  /// This page. Its tokens are copied.
  #[must_use]
  pub fn take(mut self, page: Take<'_>) -> Self {
    self.after = page.after.map(Into::into);
    self.before = page.before.map(Into::into);
    self.take = Take {
      last: page.last,
      size: page.size,
      ..Take::default()
    };
    self
  }

  /// Sorted by these keys, the most important first, after those that it has.
  ///
  /// No order has more keys than the cap of [`Limit::SortKeys`]. One above it is kept, for which the
  /// request is refused, and the rest is not read.
  #[must_use]
  pub fn order(mut self, by: impl IntoIterator<Item = SortKey<E>>) -> Self {
    let room = (Limit::SortKeys.cap() as usize + 1).saturating_sub(self.order.len());
    self.order.extend(by.into_iter().take(room));
    self
  }

  /// Reads that member too, beyond a reference: `Issue::PROJECT.then(Project::NAME)`.
  #[must_use]
  pub fn with(mut self, member: impl Into<Wanted<E>>) -> Self {
    self.with.push(member.into());
    self
  }
}

impl<E: Entity> Request<E> {
  /// The row with that key.
  pub fn by_id(key: &E::Key) -> Self {
    Self::by_ids([key])
  }

  /// The rows with those keys.
  pub fn by_ids<'a>(keys: impl IntoIterator<Item = &'a E::Key>) -> Self
  where
    E::Key: 'a,
  {
    let of = Meta::of::<E>();
    let mut list = KeyList::new(of, of.key().iter().copied());
    for key in keys {
      let (mut parts, mut value, mut said) = (of.key().iter(), vec![], Ok(true));
      E::KeyPaths::each(key, &mut |part| {
        if let (Some(at), Ok(true)) = (parts.next(), said) {
          said = spread(of, *at, part, &mut value)
        }
      });
      let more = match said {
        Ok(whole) => !whole || list.push(value),
        Err(why) => list.refuse(why),
      };
      if !more {
        break;
      }
    }
    Self::named(list)
  }

  /// The rows to which a relation leads from these: each once, and none for a key with a null in
  /// it.
  pub fn targets<'a, S: Members, M>(
    relation: Link<S, E, M>,
    rows: impl IntoIterator<Item = &'a (impl Row<Entity = S> + 'a)>,
  ) -> Self {
    let (of, from) = (Meta::of::<E>(), Meta::of::<S>());
    let reach = match Reach::new(from, relation.at()) {
      Ok(reach) => reach,
      Err(why) => {
        let mut none = KeyList::new(of, []);
        none.refuse(why);
        return Self::named(none);
      }
    };
    let (here, there) = reach.sides();
    let mut list = KeyList::new(of, there.members());
    #[allow(clippy::mutable_key_type)] // a cell counts who shares the bytes, and they never change
    let mut values = BTreeSet::new();
    for row in rows {
      let mut one = |cell: Cell<'_>| {
        let (mut value, mut whole) = (vec![], true);
        for (at, below) in here.members().zip(here.below()) {
          match spread(from, at, cell.at(*below), &mut value) {
            Ok(all) => whole &= all,
            Err(why) => return !list.refuse(why),
          }
        }
        if whole {
          values.insert(value);
        }
        // one more than fit is enough for `push` to refuse them
        values.len() > Limit::Items.cap() as usize
      };
      let stop = match here.list() {
        None => one(Cell::Row(row)),
        Some(at) => Cell::Row(row).each(at, &mut one) == Some(true),
      };
      if stop {
        break;
      }
    }
    let _ = values.into_iter().all(|v| list.push(v));
    Self::named(list)
  }

  fn named(keys: KeyList) -> Self {
    Self {
      keys: Some(keys),
      ..Self::list()
    }
  }
}

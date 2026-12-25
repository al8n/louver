//! A relation as a query passes it.
use crate::{
  Cell, FieldPath, ListKind, MemberMeta, Meta, RawLink, RawPair, Rejection, Steps, field::step,
  path::Hop, rejection::NotOneRejection,
};
use vitrina::View;

#[cfg(test)]
mod tests;

/// A relation as a plan passes it: which rows are read, and the members that are compared.
#[derive(Clone, Copy, Debug, View)]
#[view(view = none, get(const))]
pub struct Reach {
  /// The type from whose row it is passed.
  from: &'static Meta,
  /// The way from there to the type that states it: a composite's relation has one.
  prefix: Steps,
  /// The relation, as its type states it.
  #[view(
    get,
    get(
      name = far,
      type = &'static Meta,
      fn = RawLink::far,
      const = false,
      doc = "The type whose rows are read.",
    ),
  )]
  raw: &'static RawLink,
  /// The collection whose elements hold the references, on the side that holds them: this one, or
  /// the far one of a way back.
  list: Option<Steps>,
  /// The way to the members that hold the reference, from its row, or from the element.
  #[view(skip(get))]
  rest: Steps,
}

impl Reach {
  /// The relation at the end of a way from that type, which passes no other.
  ///
  /// It is refused where the way ends in none, and where it passes a second collection.
  pub(crate) fn new(from: &'static Meta, at: Steps) -> Result<Self, Rejection> {
    Self::find(from, at).ok_or(Rejection::NotOne(NotOneRejection::new(FieldPath::new(
      from, at,
    ))))
  }

  fn find(from: &'static Meta, at: Steps) -> Option<Self> {
    let (prefix, Hop::Relation(n)) = last(at)? else {
      return None;
    };
    let raw = follow(from, prefix)?.relations().get(usize::from(n))?;
    // the way to the reference starts at the type that holds it: this one, or the far one
    let (mut here, way) = match raw.is_back() {
      true if prefix.is_empty() => (raw.root(), raw.way()),
      true => return None,
      false => (from, prefix.join(raw.way())?),
    };
    let (mut list, mut passed, mut rest) = (None, Steps::NONE, Steps::NONE);
    for hop in way.iter() {
      let Hop::Member(n) = hop else {
        return None;
      };
      let member = here.members().get(usize::from(n))?;
      (passed, rest) = (passed.and(hop)?, rest.and(hop)?);
      if !matches!(member.list(), ListKind::No) {
        if list.is_some() {
          return None;
        }
        (list, rest) = (Some(passed), Steps::NONE)
      }
      here = member.inside().unwrap_or(here)
    }
    // the whole way to each member, from the type and not from the element alone. What a reference
    // names has no way before it
    let whole = list.unwrap_or(Steps::NONE);
    let fits = raw.pairs().iter().all(|p| {
      let below = rest.join(p.mine());
      below.and_then(|at| whole.join(at)).is_some()
    });
    fits.then_some(Self {
      from,
      prefix,
      raw,
      list,
      rest,
    })
  }

  /// The members that hold the reference, from its row, or from the element.
  pub fn held(&self) -> impl ExactSizeIterator<Item = Steps> + Clone + use<> {
    self.side(true).below()
  }

  /// The members that it names, in the same order.
  pub fn named(&self) -> impl ExactSizeIterator<Item = Steps> + Clone + use<> {
    self.side(false).below()
  }

  fn side(&self, holds: bool) -> Side {
    Side {
      list: if holds { self.list } else { None },
      rest: if holds { self.rest } else { Steps::NONE },
      pairs: self.raw.pairs(),
      holds,
    }
  }

  /// The members that are compared, of the row from which it is passed, and of the rows that are
  /// read.
  pub(crate) fn sides(&self) -> (Side, Side) {
    let back = self.raw.is_back();
    (self.side(!back), self.side(back))
  }
}

/// Two are one relation if they leave one type by one way: an address says nothing.
impl PartialEq for Reach {
  fn eq(&self, other: &Self) -> bool {
    (self.from, self.prefix, self.raw.number()) == (other.from, other.prefix, other.raw.number())
  }
}

/// One side of a relation: the collection whose elements have the members, if one has, and the
/// members from there on.
#[derive(Clone, Copy, View)]
#[view(view = none)]
pub(crate) struct Side {
  /// The collection.
  list: Option<Steps>,
  #[view(skip(get))]
  rest: Steps,
  #[view(skip(get))]
  pairs: &'static [RawPair],
  #[view(skip(get))]
  holds: bool,
}

impl Side {
  /// The members, from an element of the collection, or from the row.
  pub(crate) fn below(self) -> impl ExactSizeIterator<Item = Steps> + Clone + use<> {
    self.pairs.iter().map(move |p| {
      if self.holds {
        self.rest.then(p.mine())
      } else {
        p.its()
      }
    })
  }

  /// The members, each by its whole way from the type.
  pub(crate) fn members(self) -> impl ExactSizeIterator<Item = Steps> + Clone + use<> {
    let list = self.list.unwrap_or(Steps::NONE);
    self.below().map(move |at| list.then(at))
  }
}

/// The last step of a way, and those before it.
fn last(way: Steps) -> Option<(Steps, Hop)> {
  let n = way.len().checked_sub(1)?;
  let before = way.iter().take(n);
  let before = before.fold(Steps::NONE, |s, hop| s.then(Steps::one(hop)));
  Some((before, way.get(n)?))
}

/// The type at the end of a way from another.
fn follow(of: &'static Meta, way: Steps) -> Option<&'static Meta> {
  way.iter().try_fold(of, |here, hop| step(here, hop)?.1)
}

/// The member at the end of a way, through composites and through the elements of collections.
pub(crate) fn member(of: &'static Meta, at: Steps) -> Option<&'static MemberMeta> {
  let (before, Hop::Member(n)) = last(at)? else {
    return None;
  };
  follow(of, before)?.members().get(usize::from(n))
}

impl Cell<'_> {
  /// Goes through the collection at the end of that way, as [`Row::each`](crate::Row::each) does.
  pub(crate) fn each(self, way: Steps, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    let (before, Hop::Member(n)) = last(way)? else {
      return None;
    };
    let Cell::Row(row) = self.at(before) else {
      return None;
    };
    row.each(n, f)
  }
}

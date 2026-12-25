//! Members and relations by name, and the ways that lead to them.
use crate::{Meta, Steps, path::Hop};
use core::fmt;
use vitrina::View;

#[cfg(test)]
mod tests;

/// A member or a relation, by the way from a type to it. It prints as `Issue.project.name`.
#[derive(Clone, Copy, PartialEq, Eq, View)]
#[view(view = copy, new(const, doc = "That way from that type."), get(const))]
pub struct FieldPath {
  /// The type where it starts.
  of: &'static Meta,
  /// The steps.
  at: Steps,
}

impl fmt::Display for FieldPath {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.of.name())?;
    let mut here = Some(self.of);
    for hop in self.at.iter() {
      let (name, next) = here.and_then(|m| step(m, hop)).unwrap_or(("?", None));
      write!(f, ".{name}")?;
      here = next
    }
    Ok(())
  }
}

impl fmt::Debug for FieldPath {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(self, f)
  }
}

/// One step from a type: its name, and the type to which it leads if that has members. `None`: there
/// is no such member or relation.
pub(crate) fn step(of: &Meta, hop: Hop) -> Option<(&'static str, Option<&'static Meta>)> {
  match hop {
    Hop::Member(n) => {
      let m = of.members().get(usize::from(n))?;
      Some((m.name(), m.inside()))
    }
    Hop::Relation(n) => {
      let r = of.relations().get(usize::from(n))?;
      Some((r.name(), Some(r.far())))
    }
  }
}

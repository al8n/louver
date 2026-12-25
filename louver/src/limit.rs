//! How much may be asked.
use core::fmt;
use louver_model::MAX_STEPS;
use vitrina::View;

#[cfg(test)]
mod tests;

/// What is limited.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
#[view(view = copy)]
#[non_exhaustive]
pub enum Limit {
  /// The nodes of a filter.
  Nodes,
  /// Groups inside each other.
  Depth,
  /// Collections and relations inside each other.
  Scopes,
  /// The work of a filter: each node counts once, and more for each scope to many around it.
  Work,
  /// The items of one list.
  Items,
  /// Operands in all. A composite counts its members.
  Operands,
  /// The bytes of one operand.
  OperandBytes,
  /// The bytes of one number.
  NumberBytes,
  /// The bytes of all operands.
  Bytes,
  /// The bytes of the keys that a request names its rows by.
  KeyBytes,
  /// The bytes of a regular expression.
  Pattern,
  /// The steps of a path.
  Steps,
  /// The references that an order, or a member beyond one, passes.
  Joins,
  /// The keys of an order.
  SortKeys,
  /// The rows of a page.
  PageSize,
  /// The bytes of a page token.
  Token,
}

/// Each limit's name, what stands for a client, and what nobody passes.
const TABLE: [(Limit, &str, u32, u32); 16] = [
  (Limit::Nodes, "nodes in a filter", 128, 10_000),
  (Limit::Depth, "groups inside each other", 8, 32),
  (
    Limit::Scopes,
    "collections and relations inside each other",
    3,
    8,
  ),
  (Limit::Work, "steps of work for a filter", 2_000, 1_000_000),
  (Limit::Items, "items in a list", 100, 65_536),
  (Limit::Operands, "operands", 500, 100_000),
  (Limit::OperandBytes, "bytes in an operand", 1 << 10, 1 << 20),
  (Limit::NumberBytes, "bytes in a number", 1 << 10, 8 << 10),
  (Limit::Bytes, "bytes in all operands", 16 << 10, 16 << 20),
  (Limit::KeyBytes, "bytes in the keys", 16 << 10, 16 << 20),
  (Limit::Pattern, "bytes in a pattern", 256, 4 << 10),
  (
    Limit::Steps,
    "steps in a path",
    MAX_STEPS as u32,
    MAX_STEPS as u32,
  ),
  (Limit::Joins, "references passed by an order", 4, 32),
  (Limit::SortKeys, "keys in an order", 3, 8),
  (Limit::PageSize, "rows in a page", 100, 10_000),
  (Limit::Token, "bytes in a page token", 1 << 10, 64 << 10),
];

const _: () = {
  let mut i = 0;
  while i < TABLE.len() {
    assert!(TABLE[i].0 as usize == i && TABLE[i].2 <= TABLE[i].3);
    i += 1
  }
};

impl Limit {
  /// What nobody passes, trusted code included.
  pub const fn cap(self) -> u32 {
    TABLE[self as usize].3
  }
}

impl fmt::Display for Limit {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(TABLE[*self as usize].1)
  }
}

/// How much may be asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, View)]
pub struct Limits {
  #[view(skip(get))]
  most: [u32; TABLE.len()],
  /// How often the work of a node counts for each scope to many around it, which is how many rows
  /// "to many" is taken to stand for: 10 where nobody says.
  #[view(get(const), with(const))]
  factor: u32,
}

impl Limits {
  const fn from(caps: bool) -> Self {
    let (mut most, mut i) = ([0; TABLE.len()], 0);
    while i < most.len() {
      most[i] = if caps { TABLE[i].3 } else { TABLE[i].2 };
      i += 1
    }
    Self { most, factor: 10 }
  }

  /// For what a client sends.
  pub const fn untrusted() -> Self {
    Self::from(false)
  }

  /// The hard caps, for trusted code.
  pub const fn caps() -> Self {
    Self::from(true)
  }

  /// With another number for one of them. Above its [`cap`](Limit::cap) the cap holds.
  #[must_use]
  pub const fn with(mut self, limit: Limit, most: u32) -> Self {
    let cap = limit.cap();
    self.most[limit as usize] = if most < cap { most } else { cap };
    self
  }

  /// The most of that.
  pub const fn get(&self, limit: Limit) -> u32 {
    self.most[limit as usize]
  }
}

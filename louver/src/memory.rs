//! Memory that can run out.
use core::fmt;
use std::{alloc::Allocator, vec::Vec};

#[cfg(test)]
mod tests;

/// The memory that was asked had no room left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfMemory;

impl fmt::Display for OutOfMemory {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("no memory was left")
  }
}

impl core::error::Error for OutOfMemory {}

/// Growing a list can fail, and never ends the process.
pub(crate) trait Room<T> {
  /// Puts one more behind the last.
  fn give(&mut self, v: T) -> Result<(), OutOfMemory>;

  /// Makes room for so many more, and for no others.
  fn room(&mut self, more: usize) -> Result<(), OutOfMemory>;
}

impl<T, A: Allocator> Room<T> for Vec<T, A> {
  fn give(&mut self, v: T) -> Result<(), OutOfMemory> {
    if self.len() == self.capacity() {
      self.try_reserve(1).map_err(|_| OutOfMemory)?
    }
    self.push(v);
    Ok(())
  }

  fn room(&mut self, more: usize) -> Result<(), OutOfMemory> {
    self.try_reserve_exact(more).map_err(|_| OutOfMemory)
  }
}

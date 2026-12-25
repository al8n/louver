//! Memory that can run out.
use core::fmt;
use std::{alloc::Allocator, vec::Vec};

#[cfg(test)]
mod tests;

/// Memory that is lent for a moment: a guard's filter is made in it.
pub type Memory<'m> = &'m dyn Allocator;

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
pub(crate) trait Room<T>: Sized {
  /// Puts one more behind the last.
  fn give(&mut self, v: T) -> Result<(), OutOfMemory>;

  /// Makes room for so many more, and for no others.
  fn room(&mut self, more: usize) -> Result<(), OutOfMemory>;

  /// Puts all of another list behind the last. The larger of the two takes in the other, so a list
  /// that grows at its front asks for no new memory at each step.
  fn join(&mut self, behind: Self) -> Result<(), OutOfMemory>;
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

  fn join(&mut self, mut behind: Self) -> Result<(), OutOfMemory> {
    let len = self.len();
    if behind.capacity() > self.capacity() {
      behind.try_reserve(len).map_err(|_| OutOfMemory)?;
      behind.append(self);
      behind.rotate_right(len);
      *self = behind
    } else {
      self.try_reserve(behind.len()).map_err(|_| OutOfMemory)?;
      self.append(&mut behind)
    }
    Ok(())
  }
}

/// A list of what `copy` makes of each, and so of as many.
pub(crate) fn copied<T, U, A: Allocator + Clone>(
  of: &[T],
  copy: impl Fn(&T) -> Result<U, OutOfMemory>,
  alloc: &A,
) -> Result<Vec<U, A>, OutOfMemory> {
  let mut out = Vec::new_in(alloc.clone());
  out.room(of.len())?;
  for v in of {
    out.push(copy(v)?)
  }
  Ok(out)
}

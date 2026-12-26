use super::{MOST_SCALE, Magnitude, Number, log2_of_power, rests};
use crate::{Holds, OutOfMemory, memory::Room};
use core::{cmp::Ordering, fmt};
use packvec::BytesMut;
use std::{
  alloc::{Allocator, Global},
  vec::Vec,
};

#[cfg(test)]
mod tests;

/// A number that is kept: an operand, or one read from text.
#[derive(Clone)]
pub struct NumberBuf<A: Allocator = Global> {
  /// The shortest two's complement, big-endian. Zero has no byte.
  be: BytesMut<A>,
  scale: u32,
}

/// The shortest two's complement of that number.
fn short(mut be: &[u8]) -> &[u8] {
  while let [a, rest @ ..] = be {
    let next = rest.first().map_or(0, |b| b >> 7);
    if (*a == 0 && next == 0) || (*a == 0xff && next == 1) {
      be = rest
    } else {
      break;
    }
  }
  be
}

impl Number<'_> {
  /// How many bytes that has, without making it: `usize::MAX` where nobody could.
  pub(crate) fn len(&self) -> usize {
    let sign = if self.repr.negative() { u64::MAX } else { 0 };
    let mut limbs = (0..self.repr.limbs())
      .rev()
      .map(|i| (i, self.repr.limb(i) ^ sign));
    match limbs.find(|(_, limb)| *limb != 0) {
      // so many bits that are not the sign's, and one that is
      Some((i, limb)) => i
        .saturating_mul(8)
        .saturating_add((limb.ilog2() as usize + 1) / 8 + 1),
      None => usize::from(self.repr.negative()),
    }
  }
}

impl NumberBuf {
  /// Plain decimal text, exact: a sign for one below zero, digits, and a point with digits on both
  /// sides.
  ///
  /// The digits are counted before any is read, so `max_digits` bounds the work, which grows with
  /// its square.
  pub fn parse(text: &str, max_digits: u32) -> Result<Self, BadNumber> {
    Self::parse_in(text, max_digits, Global)
  }
}

impl<A: Allocator> NumberBuf<A> {
  /// The same in the caller's memory. A number of 30 bytes takes none of it to be kept; to read a
  /// text takes some, and gives it back.
  pub fn parse_in(text: &str, max_digits: u32, alloc: A) -> Result<Self, BadNumber>
  where
    A: Clone,
  {
    let (negative, digits) = match text.strip_prefix('-') {
      Some(t) => (true, t),
      None => (false, text),
    };
    let (whole, part) = match digits.split_once('.') {
      Some((_, "")) => return Err(BadNumber::Form),
      Some(parts) => parts,
      None => (digits, ""),
    };
    if whole.is_empty() {
      return Err(BadNumber::Form);
    }
    if whole.len() + part.len() > max_digits as usize {
      return Err(BadNumber::Digits);
    }
    if !whole
      .bytes()
      .chain(part.bytes())
      .all(|b| b.is_ascii_digit())
    {
      return Err(BadNumber::Form);
    }
    let mut big = Big::new(negative, alloc);
    let (mut chunk, mut n) = (0, 0);
    for b in whole.bytes().chain(part.bytes()) {
      chunk = chunk * 10 + (b - b'0') as u32;
      n += 1;
      if n == 9 {
        big.mul_add(10u32.pow(n), chunk)?;
        (chunk, n) = (0, 0)
      }
    }
    big.mul_add(10u32.pow(n), chunk)?;
    Ok(big.keep(part.len() as u32)?)
  }

  fn new_in(be: &[u8], scale: u32, alloc: A) -> Result<Self, OutOfMemory> {
    let be = BytesMut::try_copy_from_slice_in(short(be), alloc).map_err(|_| OutOfMemory)?;
    Ok(Self { be, scale })
  }

  /// A copy of that number in the caller's memory. One of 30 bytes that is lent in at most four
  /// limbs takes none of it.
  pub fn copy_in(n: Number<'_>, alloc: A) -> Result<Self, OutOfMemory>
  where
    A: Clone,
  {
    if let Some(v) = n.coefficient() {
      return Self::new_in(&v.to_be_bytes(), n.scale, alloc);
    }
    // a sign and up to four limbs without a heap
    let (mut short, mut long) = ([0; 33], Vec::new_in(alloc.clone()));
    // the limbs that only repeat the sign are left where they are
    let limbs = n.len().div_ceil(8);
    let len = limbs.checked_mul(8).and_then(|len| len.checked_add(1));
    let len = len.ok_or(OutOfMemory)?;
    let be = match short.get_mut(..len) {
      Some(be) => be,
      None => {
        long.room(len)?;
        long.resize(len, 0);
        &mut long[..]
      }
    };
    be[0] = if n.repr.negative() { 0xff } else { 0 };
    for (i, b) in be[1..].rchunks_exact_mut(8).enumerate() {
      b.copy_from_slice(&n.repr.limb(i).to_be_bytes())
    }
    Self::new_in(be, n.scale, alloc)
  }

  /// The number, borrowed.
  pub fn as_number(&self) -> Number<'_> {
    Number::from_be(self.be.as_ref(), true, false).over(self.scale)
  }
}

impl TryFrom<Number<'_>> for NumberBuf {
  type Error = OutOfMemory;

  fn try_from(n: Number<'_>) -> Result<Self, OutOfMemory> {
    Self::copy_in(n, Global)
  }
}

impl<A: Allocator> Ord for NumberBuf<A> {
  fn cmp(&self, other: &Self) -> Ordering {
    self.as_number().cmp(&other.as_number())
  }
}

impl<A: Allocator> PartialOrd for NumberBuf<A> {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

impl<A: Allocator> PartialEq for NumberBuf<A> {
  fn eq(&self, other: &Self) -> bool {
    self.cmp(other) == Ordering::Equal
  }
}

impl<A: Allocator> Eq for NumberBuf<A> {}

impl<A: Allocator> fmt::Debug for NumberBuf<A> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("NumberBuf(..)")
  }
}

/// Why a text is no number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BadNumber {
  /// Not plain decimal text.
  Form,
  /// More digits than are read.
  Digits,
  /// No memory was left to read it in.
  OutOfMemory,
}

impl From<OutOfMemory> for BadNumber {
  fn from(_: OutOfMemory) -> Self {
    Self::OutOfMemory
  }
}

impl fmt::Display for BadNumber {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Form => "a plain decimal number is wanted",
      Self::Digits => "too many digits",
      Self::OutOfMemory => "no memory was left",
    })
  }
}

impl core::error::Error for BadNumber {}

/// Where an operand lies among the values that can be stored. There is no fifth place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit<T> {
  /// It can be stored.
  Exact(T),
  /// Between two that can, and this is the lower.
  Between(T),
  /// Above all of them.
  Above,
  /// Below all of them.
  Below,
}

impl Number<'_> {
  /// Brings an operand to what a type holds, at the type's scale, without rounding it.
  ///
  /// The ends are those of the bits, for a decimal those of its coefficient's whole bytes: so a
  /// value that another writer put beyond the digits is still compared. A type that does not say
  /// what it holds takes every operand as it is.
  pub fn fit(&self, holds: Holds) -> Result<Fit<NumberBuf>, OutOfMemory> {
    self.fit_in(holds, Global)
  }

  /// The same in the caller's memory.
  pub fn fit_in<A: Allocator + Clone>(
    &self,
    holds: Holds,
    alloc: A,
  ) -> Result<Fit<NumberBuf<A>>, OutOfMemory> {
    let keep = |n: Number<'_>| NumberBuf::copy_in(n, alloc.clone());
    let Some(bits) = holds.bits() else {
      return Ok(Fit::Exact(keep(*self)?));
    };
    let (signed, to) = (holds.is_signed(), holds.scale());
    let outside = || {
      if self.repr.negative() {
        Fit::Below
      } else {
        Fit::Above
      }
    };
    let place = |floor: Number<'_>, next: Number<'_>, cut: bool| {
      let within = |n: Number<'_>| n.is_within(signed, bits, None);
      Ok(if !within(floor) {
        outside()
      } else if !cut {
        Fit::Exact(keep(floor.over(to))?)
      } else if within(next) {
        Fit::Between(keep(floor.over(to))?)
      } else {
        outside()
      })
    };
    if to == self.scale {
      return place(self.over(0), Number::int(0), false);
    }
    // the short way, without a heap
    if let Some(v) = self.coefficient() {
      let (up, down) = (
        10i128.checked_pow(to.saturating_sub(self.scale)),
        10i128.checked_pow(self.scale.saturating_sub(to)),
      );
      if let (Some(up), Some(down)) = (up, down)
        && let Some(n) = v.checked_mul(up)
      {
        let floor = n.div_euclid(down);
        return place(
          Number::int(floor),
          Number::int(floor.saturating_add(1)),
          n.rem_euclid(down) != 0,
        );
      }
    }
    let m = Magnitude::new(self.repr);
    let size = m.bits();
    if size == 0 {
      return place(Number::int(0), Number::int(1), false);
    }
    if to > self.scale {
      // too large for the type before a digit is multiplied
      if (size - 1).saturating_add(log2_of_power(to - self.scale)) > bits as u64 + 1 {
        return Ok(outside());
      }
      let mut big = Big::of(&m, alloc.clone())?;
      big.scale_up(to - self.scale)?;
      let kept = big.keep(0)?;
      return place(kept.as_number(), Number::int(0), false);
    }
    let k = self.scale - to;
    if m.is_short_of(k) {
      let floor = if m.negative { -1 } else { 0 };
      return place(Number::int(floor), Number::int(floor + 1), true);
    }
    // too large for the type before a digit is divided
    if size > bits as u64 + log2_of_power(k) + 2 {
      return Ok(outside());
    }
    let mut big = Big::new(m.negative, alloc.clone());
    big.digits.room(m.limbs.saturating_mul(2))?;
    let mut each = |q: u64| {
      big.digits.push((q >> 32) as u32);
      big.digits.push(q as u32)
    };
    let whole = if k > MOST_SCALE {
      let mut rest = Vec::new_in(alloc.clone());
      rest.room(rests(k))?;
      rest.resize(rests(k), 0);
      m.divide_in(k, &mut rest, &mut each)
    } else {
      m.divide(k, &mut each)
    };
    big.digits.reverse();
    // the floor is the quotient; below zero with a rest, one less
    let mut next = Big::new(big.negative, alloc.clone());
    next.digits.room(big.digits.len())?;
    next.digits.extend_from_slice(&big.digits);
    if !whole {
      if m.negative {
        big.mul_add(1, 1)?
      } else {
        next.mul_add(1, 1)?
      }
    }
    let (floor, next) = (big.keep(0)?, next.keep(0)?);
    place(floor.as_number(), next.as_number(), !whole)
  }
}

/// A sign and a size, the least significant digit of 32 bits first.
struct Big<A: Allocator> {
  negative: bool,
  digits: Vec<u32, A>,
}

impl<A: Allocator> Big<A> {
  fn new(negative: bool, alloc: A) -> Self {
    Self {
      negative,
      digits: Vec::new_in(alloc),
    }
  }

  fn of(m: &Magnitude<'_>, alloc: A) -> Result<Self, OutOfMemory> {
    let mut big = Self::new(m.negative, alloc);
    big.digits.room(m.limbs.saturating_mul(2))?;
    big.digits.extend((0..m.limbs).flat_map(|i| {
      let l = m.limb(i);
      [l as u32, (l >> 32) as u32]
    }));
    Ok(big)
  }

  fn mul_add(&mut self, by: u32, add: u32) -> Result<(), OutOfMemory> {
    let mut carry = add as u64;
    for d in &mut self.digits {
      carry += *d as u64 * by as u64;
      *d = carry as u32;
      carry >>= 32
    }
    if carry > 0 {
      self.digits.give(carry as u32)?
    }
    Ok(())
  }

  fn scale_up(&mut self, mut k: u32) -> Result<(), OutOfMemory> {
    while k > 0 {
      let n = k.min(9);
      self.mul_add(10u32.pow(n), 0)?;
      k -= n
    }
    Ok(())
  }

  fn keep(self, scale: u32) -> Result<NumberBuf<A>, OutOfMemory>
  where
    A: Clone,
  {
    let mut be = Vec::new_in(self.digits.allocator().clone());
    be.room(4 * self.digits.len() + 1)?;
    be.push(0u8);
    for d in self.digits.iter().rev() {
      be.extend_from_slice(&d.to_be_bytes())
    }
    if self.negative {
      let mut carry = true;
      for b in be.iter_mut().rev() {
        (*b, carry) = (!*b).overflowing_add(carry as u8)
      }
    }
    NumberBuf::new_in(&be, scale, self.digits.allocator().clone())
  }
}

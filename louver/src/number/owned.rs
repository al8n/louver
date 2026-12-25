use super::{Magnitude, Number, log2_of_power};
use crate::Holds;
use core::{cmp::Ordering, fmt};
use packvec::Bytes;
use std::{vec, vec::Vec};

#[cfg(test)]
mod tests;

/// A number that is kept: an operand, or one read from text.
#[derive(Clone)]
pub struct NumberBuf {
  be: Kept,
  scale: u32,
}

/// The shortest two's complement, big-endian. Zero has no byte.
#[derive(Clone)]
enum Kept {
  Packed(Bytes),
  /// One that packvec refuses: it is long, and the target has no pointer-wide atomics to share its
  /// storage by.
  Plain(Vec<u8>),
}

impl Kept {
  fn new(mut be: &[u8]) -> Self {
    while let [a, rest @ ..] = be {
      let next = rest.first().map_or(0, |b| b >> 7);
      if (*a == 0 && next == 0) || (*a == 0xff && next == 1) {
        be = rest
      } else {
        break;
      }
    }
    match Bytes::try_copy_from_slice(be) {
      Ok(be) => Self::Packed(be),
      Err(_) => Self::Plain(be.into()),
    }
  }

  fn bytes(&self) -> &[u8] {
    match self {
      Self::Packed(be) => be.as_ref(),
      Self::Plain(be) => be,
    }
  }
}

impl NumberBuf {
  /// Plain decimal text, exact: a sign for one below zero, digits, and a point with digits on both
  /// sides.
  ///
  /// The digits are counted before any is read, so `max_digits` bounds the work, which grows with
  /// its square, and the stack that a comparison takes: 1 MiB is enough for 65,535.
  pub fn parse(text: &str, max_digits: u32) -> Result<Self, BadNumber> {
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
    let mut big = Big {
      negative,
      digits: vec![],
    };
    let (mut chunk, mut n) = (0, 0);
    for b in whole.bytes().chain(part.bytes()) {
      chunk = chunk * 10 + (b - b'0') as u32;
      n += 1;
      if n == 9 {
        big.mul_add(10u32.pow(n), chunk);
        (chunk, n) = (0, 0)
      }
    }
    big.mul_add(10u32.pow(n), chunk);
    Ok(big.keep(part.len() as u32))
  }

  /// The bytes of its shortest form.
  pub(crate) fn len(&self) -> usize {
    self.be.bytes().len()
  }

  /// The number, borrowed.
  pub fn as_number(&self) -> Number<'_> {
    Number::from_be(self.be.bytes(), true, false).over(self.scale)
  }
}

impl From<Number<'_>> for NumberBuf {
  fn from(n: Number<'_>) -> Self {
    if let Some(v) = n.coefficient() {
      return Self {
        be: Kept::new(&v.to_be_bytes()),
        scale: n.scale,
      };
    }
    // a sign and up to four limbs without a heap
    let (limbs, mut short, mut long) = (n.repr.limbs(), [0; 33], vec![]);
    let be = match short.get_mut(..8 * limbs + 1) {
      Some(be) => be,
      None => {
        long.resize(8 * limbs + 1, 0);
        &mut long[..]
      }
    };
    be[0] = if n.repr.negative() { 0xff } else { 0 };
    for (i, b) in be[1..].rchunks_exact_mut(8).enumerate() {
      b.copy_from_slice(&n.repr.limb(i).to_be_bytes())
    }
    Self {
      be: Kept::new(be),
      scale: n.scale,
    }
  }
}

impl Ord for NumberBuf {
  fn cmp(&self, other: &Self) -> Ordering {
    self.as_number().cmp(&other.as_number())
  }
}

impl PartialOrd for NumberBuf {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

impl PartialEq for NumberBuf {
  fn eq(&self, other: &Self) -> bool {
    self.cmp(other) == Ordering::Equal
  }
}

impl Eq for NumberBuf {}

impl fmt::Debug for NumberBuf {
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
}

impl fmt::Display for BadNumber {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Form => "a plain decimal number is wanted",
      Self::Digits => "too many digits",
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
  pub fn fit(&self, holds: Holds) -> Fit<NumberBuf> {
    let Some(bits) = holds.bits() else {
      return Fit::Exact((*self).into());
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
      if !within(floor) {
        outside()
      } else if !cut {
        Fit::Exact(floor.over(to).into())
      } else if within(next) {
        Fit::Between(floor.over(to).into())
      } else {
        outside()
      }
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
      if size - 1 + log2_of_power(to - self.scale) > bits as u64 + 1 {
        return outside();
      }
      let mut big = Big::of(&m);
      big.scale_up(to - self.scale);
      let kept = big.keep(0);
      return place(kept.as_number(), Number::int(0), false);
    }
    let k = self.scale - to;
    if m.is_short_of(k) {
      let floor = if m.negative { -1 } else { 0 };
      return place(Number::int(floor), Number::int(floor + 1), true);
    }
    let mut big = Big {
      negative: m.negative,
      digits: vec![],
    };
    let whole = m.divide(k, &mut |q| {
      big.digits.push((q >> 32) as u32);
      big.digits.push(q as u32)
    });
    big.digits.reverse();
    // the floor is the quotient; below zero with a rest, one less
    let mut next = Big {
      negative: big.negative,
      digits: big.digits.clone(),
    };
    if !whole {
      if m.negative {
        big.mul_add(1, 1)
      } else {
        next.mul_add(1, 1)
      }
    }
    let (floor, next) = (big.keep(0), next.keep(0));
    place(floor.as_number(), next.as_number(), !whole)
  }
}

/// A sign and a size, the least significant digit of 32 bits first.
struct Big {
  negative: bool,
  digits: Vec<u32>,
}

impl Big {
  fn of(m: &Magnitude<'_>) -> Self {
    Self {
      negative: m.negative,
      digits: (0..m.limbs)
        .flat_map(|i| {
          let l = m.limb(i);
          [l as u32, (l >> 32) as u32]
        })
        .collect(),
    }
  }

  fn mul_add(&mut self, by: u32, add: u32) {
    let mut carry = add as u64;
    for d in &mut self.digits {
      carry += *d as u64 * by as u64;
      *d = carry as u32;
      carry >>= 32
    }
    if carry > 0 {
      self.digits.push(carry as u32)
    }
  }

  fn scale_up(&mut self, mut k: u32) {
    while k > 0 {
      let n = k.min(9);
      self.mul_add(10u32.pow(n), 0);
      k -= n
    }
  }

  fn keep(self, scale: u32) -> NumberBuf {
    let mut be = vec![0u8];
    be.extend(self.digits.iter().rev().flat_map(|d| d.to_be_bytes()));
    if self.negative {
      let mut carry = true;
      for b in be.iter_mut().rev() {
        (*b, carry) = (!*b).overflowing_add(carry as u8)
      }
    }
    NumberBuf {
      be: Kept::new(&be),
      scale,
    }
  }
}

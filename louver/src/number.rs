use crate::holds::log2_of_power;
use core::{
  cmp::Ordering::{self, Equal, Greater, Less},
  fmt,
};
use vitrina::View;

#[cfg(test)]
mod tests;

/// An integer of any width, read where it lies: the least significant limb first, in two's
/// complement.
///
/// `Sync`, since whoever borrows a number may be held across an `.await`.
///
/// Its answers do not change while a number borrows it: each is asked more than once.
pub trait Limbs: Sync {
  /// Whether it is below zero.
  fn negative(&self) -> bool;

  /// How many limbs it has. Above them its sign repeats, so it needs none for the sign alone.
  fn limbs(&self) -> usize;

  /// The limb at `i`, which is below `limbs()`.
  fn limb(&self, i: usize) -> u64;
}

impl Limbs for u128 {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    2
  }

  fn limb(&self, i: usize) -> u64 {
    (*self >> (64 * i)) as u64
  }
}

/// `coefficient / 10^scale`, borrowed. Two are compared by value: 1.0 is 1.00.
///
/// To compare two takes no heap, and at most 32 KiB of the stack up to the scale 65,535, the largest
/// of a column. Beyond it two that are nearly level take half a byte for each digit of their scales.
#[derive(Clone, Copy, View)]
#[view(view = copy)]
pub struct Number<'a> {
  #[view(skip(get))]
  repr: Repr<'a>,
  /// The digits after the point.
  #[view(get(const), with(const, rename = over, doc = "The same coefficient over `10^scale`."))]
  scale: u32,
}

#[derive(Clone, Copy)]
enum Repr<'a> {
  Small(i128),
  /// Big-endian. `turned`: the top bit is turned, as in a column.
  Bytes {
    be: &'a [u8],
    negative: bool,
    turned: bool,
  },
  Wide(&'a dyn Limbs),
}

impl Repr<'_> {
  fn negative(&self) -> bool {
    match self {
      Self::Small(v) => *v < 0,
      Self::Bytes { negative, .. } => *negative,
      Self::Wide(w) => w.negative(),
    }
  }

  fn limbs(&self) -> usize {
    match self {
      Self::Small(_) => 2,
      Self::Bytes { be, .. } => be.len().div_ceil(8),
      Self::Wide(w) => w.limbs(),
    }
  }

  /// The limb at `i`; above the top the sign repeats.
  fn limb(&self, i: usize) -> u64 {
    let sign = if self.negative() { u64::MAX } else { 0 };
    match self {
      _ if i >= self.limbs() => sign,
      Self::Small(v) => (*v >> (64 * i)) as u64,
      Self::Wide(w) => w.limb(i),
      Self::Bytes { be, turned, .. } => {
        let mut out = sign.to_le_bytes();
        for (o, (at, b)) in out.iter_mut().zip(be.iter().rev().enumerate().skip(8 * i)) {
          *o = if *turned && at + 1 == be.len() {
            b ^ 0x80
          } else {
            *b
          }
        }
        u64::from_le_bytes(out)
      }
    }
  }

  /// Whether every bit from `from` upward is the sign's.
  fn is_sign_from(&self, from: u64) -> bool {
    let sign = if self.negative() { u64::MAX } else { 0 };
    let (first, bit) = ((from / 64) as usize, from % 64);
    (first..self.limbs()).all(|i| {
      let l = self.limb(i) ^ sign;
      if i == first { l >> bit == 0 } else { l == 0 }
    })
  }
}

/// A limb is divided by so many digits at once: `10^19` is the largest power in one.
const DIGITS: u32 = 19;
const BY: u64 = 10u64.pow(DIGITS);

/// The largest scale of a column.
const MOST_SCALE: u32 = u16::MAX as u32;

/// How many remainders a division by `10^k` has.
const fn rests(k: u32) -> usize {
  k.div_ceil(DIGITS) as usize
}

/// The next limb of a quotient by `10^k`, from the next limb below of what is divided. `rest` holds
/// what is left so far of each division by up to 19 digits.
fn step(mut limb: u64, k: u32, rest: &mut [u64]) -> u64 {
  let mut left = k;
  for r in rest.iter_mut().take(rests(k)) {
    let digits = left.min(DIGITS);
    left -= digits;
    let by = if digits == DIGITS {
      BY
    } else {
      10u64.pow(digits)
    } as u128;
    let v = ((*r as u128) << 64) | limb as u128;
    limb = (v / by) as u64;
    *r = (v % by) as u64
  }
  limb
}

/// The coefficient without its sign, the least significant limb first.
struct Magnitude<'a> {
  of: Repr<'a>,
  /// Up to the highest that is not zero.
  limbs: usize,
  negative: bool,
  low: usize,
}

impl<'a> Magnitude<'a> {
  fn new(of: Repr<'a>) -> Self {
    // One limb more below zero: -2^(64 n) may be lent as n limbs of zeros, and its size has n + 1.
    let limbs = of.limbs().saturating_add(of.negative() as usize);
    let mut m = Self {
      limbs,
      negative: of.negative(),
      low: (0..limbs).find(|i| of.limb(*i) != 0).unwrap_or(limbs),
      of,
    };
    // whatever is lent above its highest limb is neither divided nor copied
    m.limbs = (0..limbs)
      .rev()
      .find(|i| m.limb(*i) != 0)
      .map_or(0, |i| i + 1);
    m
  }

  /// `!x + 1` where it is negative: zeros up to the lowest limb that is not, its negation there,
  /// the bits turned above.
  fn limb(&self, i: usize) -> u64 {
    let l = if i < self.limbs {
      self.of.limb(i)
    } else {
      return 0;
    };
    if !self.negative {
      l
    } else if i > self.low {
      !l
    } else {
      l.wrapping_neg()
    }
  }

  fn bits(&self) -> u64 {
    let Some(top) = self.limbs.checked_sub(1) else {
      return 0;
    };
    (top as u64)
      .saturating_mul(64)
      .saturating_add(64 - self.limb(top).leading_zeros() as u64)
  }

  /// How many zero bits it ends with. A multiple of `10^k` has `k` at least.
  fn trailing_zeros(&self) -> u64 {
    (self.low as u64)
      .saturating_mul(64)
      .saturating_add(self.limb(self.low).trailing_zeros() as u64)
  }

  /// Whether it is below `10^k`, known from the bits alone.
  fn is_short_of(&self, k: u32) -> bool {
    self.bits() <= log2_of_power(k)
  }

  /// Divides by `10^k` and hands the quotient over, its top limb first. Tells whether nothing was
  /// left.
  ///
  /// No heap: what is left of each 19 digits lies on the stack, 28 KiB for the largest scale of a
  /// column. Beyond that there is a frame of that size for each 65,550 digits, so whoever comes here
  /// has asked first whether the bits decide.
  fn divide(&self, k: u32, each: &mut dyn FnMut(u64)) -> bool {
    match rests(k) {
      0..=8 => self.divide_on::<8>(k, each),
      9..=128 => self.divide_on::<128>(k, each),
      _ => self.divide_on::<{ rests(MOST_SCALE) }>(k, each),
    }
  }

  #[inline(never)]
  fn divide_on<const N: usize>(&self, k: u32, each: &mut dyn FnMut(u64)) -> bool {
    let mut rest = [0; N];
    let here = k.min(DIGITS * N as u32);
    if here == k {
      return self.divide_in(k, &mut rest, each);
    }
    let whole = self.divide(k - here, &mut |limb| each(step(limb, here, &mut rest)));
    whole && rest.iter().all(|r| *r == 0)
  }

  /// The same with the caller's room for what is left: `rests(k)` zeros at least.
  fn divide_in(&self, k: u32, rest: &mut [u64], each: &mut dyn FnMut(u64)) -> bool {
    for i in (0..self.limbs).rev() {
      each(step(self.limb(i), k, rest))
    }
    rest.iter().all(|r| *r == 0)
  }

  /// This over `10^k`, against another as it is.
  fn cmp_over(&self, k: u32, other: &Magnitude<'_>) -> Ordering {
    // 10^k has one bit more than its logarithm, which may be cut to one less, and a product has as
    // many bits as its factors or one less
    let (mine, its, power) = (self.bits(), other.bits(), log2_of_power(k));
    if mine == 0 || its == 0 {
      return mine.cmp(&its);
    }
    if mine < its.saturating_add(power) {
      return Less;
    }
    if mine > its.saturating_add(power).saturating_add(2) {
      return Greater;
    }
    if (self.limbs..other.limbs).any(|i| other.limb(i) != 0) {
      return Less;
    }
    let (mut order, mut i) = (Equal, self.limbs);
    let whole = self.divide(k, &mut |q| {
      i -= 1;
      order = order.then(q.cmp(&other.limb(i)))
    });
    order.then(if whole { Equal } else { Greater })
  }
}

impl<'a> Number<'a> {
  /// An integer.
  pub const fn int(v: i128) -> Self {
    Self {
      repr: Repr::Small(v),
      scale: 0,
    }
  }

  /// An integer of any width.
  pub fn wide(v: &'a dyn Limbs) -> Self {
    Self::new(Repr::Wide(v))
  }

  /// Big-endian bytes in two's complement, or, if `turned`, as a column has them.
  pub(crate) fn from_be(be: &'a [u8], signed: bool, turned: bool) -> Self {
    Self::new(Repr::Bytes {
      be,
      negative: signed && be.first().is_some_and(|b| (b >> 7 == 1) != turned),
      turned,
    })
  }

  /// What fits 128 bits takes the short way, whatever the width of its type.
  fn new(repr: Repr<'a>) -> Self {
    Self {
      repr: if repr.is_sign_from(127) {
        Repr::Small((((repr.limb(1) as u128) << 64) | repr.limb(0) as u128) as i128)
      } else {
        repr
      },
      scale: 0,
    }
  }

  /// The coefficient, if it fits an `i128`. A wider one is read by its limbs.
  pub const fn coefficient(&self) -> Option<i128> {
    match self.repr {
      Repr::Small(v) => Some(v),
      _ => None,
    }
  }

  /// The value, if it is whole and fits an `i128`.
  pub fn integer(&self) -> Option<i128> {
    let (negative, v) = self.whole().ok()?;
    if negative {
      0i128.checked_sub_unsigned(v)
    } else {
      v.try_into().ok()
    }
  }

  /// The sign and the size of a whole number, up to 2^128 - 1.
  pub(crate) fn whole(&self) -> Result<(bool, u128), crate::BadValue> {
    let m = Magnitude::new(self.repr);
    let scale = self.scale;
    if m.bits() > 0 && (m.trailing_zeros() < scale as u64 || scale > 0 && m.is_short_of(scale)) {
      return Err(crate::BadValue::Finer);
    }
    // 2^128 and more, whether or not something is left
    if m.bits() > log2_of_power(scale) + 130 {
      return Err(crate::BadValue::Range);
    }
    let (mut v, mut over) = (0u128, false);
    let whole = m.bits() == 0
      || m.divide(self.scale, &mut |q| {
        over |= v >> 64 != 0;
        v = (v << 64) | q as u128
      });
    if !whole {
      Err(crate::BadValue::Finer)
    } else if over {
      Err(crate::BadValue::Range)
    } else {
      Ok((m.negative && v > 0, v))
    }
  }

  /// Whether it lies within so many bits, and within so many digits. Its scale is not looked at.
  pub(crate) fn is_within(&self, signed: bool, bits: u32, digits: Option<u32>) -> bool {
    let within = match (signed, bits) {
      (true, 0) => Magnitude::new(self.repr).bits() == 0,
      (true, n) => self.repr.is_sign_from(n as u64 - 1),
      (false, n) => !self.repr.negative() && self.repr.is_sign_from(n as u64),
    };
    within
      && digits.is_none_or(|p| {
        let one = Magnitude::new(Repr::Small(1));
        Magnitude::new(self.repr).cmp_over(p, &one) == Less
      })
  }
}

/// Its coefficient, without the scale.
impl Limbs for Number<'_> {
  fn negative(&self) -> bool {
    self.repr.negative()
  }

  fn limbs(&self) -> usize {
    self.repr.limbs()
  }

  fn limb(&self, i: usize) -> u64 {
    self.repr.limb(i)
  }
}

impl Ord for Number<'_> {
  fn cmp(&self, other: &Self) -> Ordering {
    if self.scale < other.scale {
      return other.cmp(self).reverse();
    }
    let k = self.scale - other.scale;
    if let (Repr::Small(a), Repr::Small(b)) = (self.repr, other.repr) {
      if k == 0 {
        return a.cmp(&b);
      }
      if let Some(p) = 10i128.checked_pow(k) {
        return a
          .div_euclid(p)
          .cmp(&b)
          .then(if a.rem_euclid(p) == 0 { Equal } else { Greater });
      }
    }
    match (self.repr.negative(), other.repr.negative()) {
      (true, false) => Less,
      (false, true) => Greater,
      _ if k == 0 => {
        let top = self.repr.limbs().max(other.repr.limbs());
        let mut each = (0..top)
          .rev()
          .map(|i| self.repr.limb(i).cmp(&other.repr.limb(i)));
        each.find(|o| *o != Equal).unwrap_or(Equal)
      }
      (negative, _) => {
        let o = Magnitude::new(self.repr).cmp_over(k, &Magnitude::new(other.repr));
        if negative { o.reverse() } else { o }
      }
    }
  }
}

impl PartialOrd for Number<'_> {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

impl PartialEq for Number<'_> {
  fn eq(&self, other: &Self) -> bool {
    self.cmp(other) == Equal
  }
}

impl Eq for Number<'_> {}

impl fmt::Debug for Number<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("Number(..)")
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
pub use owned::{BadNumber, Fit, NumberBuf};

#[cfg(any(feature = "std", feature = "alloc"))]
mod owned;

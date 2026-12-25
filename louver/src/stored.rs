//! Numbers as bytes that sort like the numbers. Columns and other crates' files hold these bytes,
//! so they never change.
//!
//! An integer of `n` bits is ⌈n/8⌉ bytes, big-endian; a signed one is extended by its sign, and
//! the top bit of its first byte is turned. A decimal is its scale, 16 bits, big-endian, and then
//! its coefficient, always signed, in the fewest whole bytes that hold all its digits, or in 16.
//!
//! The bytes of an integer do not say whether its type has a sign: whoever keeps them has to. Nor
//! is there a version in any of them. A later form would be another [`Holds`], and what was written
//! keeps the form that it was written in.
use crate::{Holds, HoldsForm, Limbs, Number};
use core::fmt;

#[cfg(test)]
mod tests;

/// Why a number is not written, or bytes are not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StoredError {
  /// The type has no such bytes: it does not say what it holds, or it is a set of flags.
  NoForm,
  /// Another count of bytes.
  Length,
  /// Another scale.
  Scale,
  /// Beyond the type's bits, or its digits.
  Range,
}

impl fmt::Display for StoredError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::NoForm => "the type has no stored bytes",
      Self::Length => "not the type's count of bytes",
      Self::Scale => "not the type's scale",
      Self::Range => "outside what the type holds",
    })
  }
}

impl core::error::Error for StoredError {}

/// The bits, the digits, and whether a scale stands in front.
const fn form(holds: Holds) -> Option<(u32, Option<u32>, bool)> {
  match (holds.form(), holds.bits()) {
    (HoldsForm::Integer(_), Some(bits)) => Some((bits, None, false)),
    (HoldsForm::Decimal(decimal), Some(bits)) => Some((bits, decimal.digits(), true)),
    _ => None,
  }
}

/// How many bytes a number of such a type takes. `None` if the type does not say what it holds, and
/// for a set of flags.
pub const fn len(holds: Holds) -> Option<usize> {
  match form(holds) {
    Some((bits, _, scaled)) => Some(bits.div_ceil(8) as usize + if scaled { 2 } else { 0 }),
    None => None,
  }
}

/// Writes a number at the start of `out`, and says how many bytes it took. The number has the
/// type's own scale: `Number::fit` brings it there. On an error `out` is as it was.
///
/// A decimal's operand that `fit` places within the bytes and beyond the digits is
/// [`StoredError::Range`] here as well: no value of the type is written so. It lies above every
/// cell that can be read, or below them all, by its sign.
pub fn write(number: Number<'_>, holds: Holds, out: &mut [u8]) -> Result<usize, StoredError> {
  let (bits, digits, scaled) = form(holds).ok_or(StoredError::NoForm)?;
  let n = bits.div_ceil(8) as usize;
  let out = out
    .get_mut(..n + if scaled { 2 } else { 0 })
    .ok_or(StoredError::Length)?;
  if number.scale() != holds.scale() {
    return Err(StoredError::Scale);
  }
  if !number.is_within(holds.is_signed(), bits, digits) {
    return Err(StoredError::Range);
  }
  let whole = out.len();
  let (scale, body) = out.split_at_mut(whole - n);
  if scaled {
    scale.copy_from_slice(&(holds.scale() as u16).to_be_bytes())
  }
  // above its limbs a number goes on with its sign
  let sign = if number.negative() { 0xff } else { 0 };
  for (i, b) in body.iter_mut().rev().enumerate() {
    *b = if i / 8 < number.limbs() {
      (number.limb(i / 8) >> (8 * (i % 8))) as u8
    } else {
      sign
    }
  }
  if holds.is_signed()
    && let Some(first) = body.first_mut()
  {
    *first ^= 0x80
  }
  Ok(whole)
}

/// Reads what `write` wrote, where it lies, and nothing else.
pub fn read(bytes: &[u8], holds: Holds) -> Result<Number<'_>, StoredError> {
  let (bits, digits, scaled) = form(holds).ok_or(StoredError::NoForm)?;
  if Some(bytes.len()) != len(holds) {
    return Err(StoredError::Length);
  }
  let (scale, body) = bytes.split_at(if scaled { 2 } else { 0 });
  if scaled && *scale != (holds.scale() as u16).to_be_bytes() {
    return Err(StoredError::Scale);
  }
  let number = Number::from_be(body, holds.is_signed(), holds.is_signed());
  if !number.is_within(holds.is_signed(), bits, digits) {
    return Err(StoredError::Range);
  }
  Ok(number.over(holds.scale()))
}

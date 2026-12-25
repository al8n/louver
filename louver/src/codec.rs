use crate::{
  BadKind, BadValue, Holds, KindName, Lift, LiftIn, Number, Scalar, ValueRef, kind, ops,
};
use core::num::NonZero;

#[cfg(test)]
mod tests;

fn other(want: KindName, v: ValueRef<'_>) -> BadValue {
  BadValue::Kind(BadKind::new(want, v.kind()))
}

impl Scalar for bool {
  type Value = Self;
  type Kind = kind::Bool;
  type Ops = ops::Ordered;

  fn lower(v: &Self) -> bool {
    *v
  }
}

impl<A> LiftIn<A> for bool {
  fn lift_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
    if let ValueRef::Bool(v) = v {
      Ok(v)
    } else {
      Err(other(KindName::Bool, v))
    }
  }
}

/// A whole number out of a value: its sign and its size.
fn whole(v: ValueRef<'_>) -> Result<(bool, u128), BadValue> {
  if let ValueRef::Number(n) = v {
    n.whole()
  } else {
    Err(other(KindName::Number, v))
  }
}

/// The same, out of decimal text too: `5`, `-5`, `5.0`.
fn whole_or_text(v: ValueRef<'_>) -> Result<(bool, u128), BadValue> {
  let ValueRef::Text(t) = v else {
    return whole(v);
  };
  const FORM: BadValue = BadValue::Form("a plain decimal number");
  let (negative, digits) = match t.strip_prefix('-') {
    Some(d) => (true, d),
    None => (false, t),
  };
  let (int, part) = digits.split_once('.').unwrap_or((digits, "0"));
  if int.is_empty()
    || part.is_empty()
    || !int.bytes().chain(part.bytes()).all(|b| b.is_ascii_digit())
  {
    return Err(FORM);
  }
  if part.bytes().any(|b| b != b'0') {
    return Err(BadValue::Finer);
  }
  let size = int
    .bytes()
    .try_fold(0u128, |v, b| {
      v.checked_mul(10)?.checked_add((b - b'0') as u128)
    })
    .ok_or(BadValue::Range)?;
  Ok((negative && size > 0, size))
}

macro_rules! integers {
  ($($t:ident $holds:ident $bits:literal, $k:ident, $v:ident => $lower:expr;)*) => { $(
    impl Scalar for $t {
      type Value = Self;
      type Kind = kind::$k;
      type Ops = ops::Ordered;
      const HOLDS: Holds = Holds::$holds($bits);
      fn lower($v: &Self) -> <kind::$k as crate::Kind>::Ref<'_> {
        $lower
      }
    }

    impl<A> LiftIn<A> for $t {
      fn lift_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
        signed(whole(v)?).ok_or(BadValue::Range)
      }

      fn read_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
        signed(whole_or_text(v)?).ok_or(BadValue::Range)
      }
    }

    impl Scalar for NonZero<$t> {
      type Value = Self;
      type Kind = kind::Number;
      type Ops = ops::Ordered;
      const HOLDS: Holds = Holds::$holds($bits);
      fn lower(v: &Self) -> Number<'_> {
        non_zero!($t v)
      }
    }

    impl<A> LiftIn<A> for NonZero<$t> {
      fn lift_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
        NonZero::new(<$t>::lift(v)?).ok_or(BadValue::Range)
      }

      fn read_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
        NonZero::new(<$t>::read(v)?).ok_or(BadValue::Range)
      }
    }
  )* };
}

macro_rules! non_zero {
  (u128 $v:ident) => {
    Number::wide($v)
  };
  ($t:ident $v:ident) => {
    Number::int(i128::from($v.get()))
  };
}

impl crate::Limbs for NonZero<u128> {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    2
  }

  fn limb(&self, i: usize) -> u64 {
    self.get().limb(i)
  }
}

/// The sign and the size as a type of std's, if it holds them.
fn signed<T: TryFrom<i128> + TryFrom<u128>>((negative, size): (bool, u128)) -> Option<T> {
  if negative {
    T::try_from(0i128.checked_sub_unsigned(size)?).ok()
  } else {
    T::try_from(size).ok()
  }
}

integers! {
  i8 signed 8, Number, v => Number::int(*v as i128);
  i16 signed 16, Number, v => Number::int(*v as i128);
  i32 signed 32, Number, v => Number::int(*v as i128);
  i64 signed 64, Number, v => Number::int(*v as i128);
  i128 signed 128, Number, v => Number::int(*v);
  u8 unsigned 8, Octet, v => *v;
  u16 unsigned 16, Number, v => Number::int(*v as i128);
  u32 unsigned 32, Number, v => Number::int(*v as i128);
  u64 unsigned 64, Number, v => Number::int(*v as i128);
  u128 unsigned 128, Number, v => Number::wide(v);
}

/// Its code point.
impl Scalar for char {
  type Value = Self;
  type Kind = kind::Number;
  type Ops = ops::Ordered;
  const HOLDS: Holds = Holds::unsigned(21);

  fn lower(v: &Self) -> Number<'_> {
    Number::int(*v as i128)
  }
}

impl<A> LiftIn<A> for char {
  fn lift_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
    signed::<u32>(whole(v)?)
      .and_then(char::from_u32)
      .ok_or(BadValue::Range)
  }

  /// The character itself too, as a text.
  fn read_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
    let ValueRef::Text(t) = v else {
      return Self::lift(v);
    };
    let mut c = t.chars();
    match (c.next(), c.next()) {
      (Some(c), None) => Ok(c),
      _ => Err(BadValue::Form("one character")),
    }
  }
}

/// A whole number that a float of so many bits holds exactly.
fn exact(v: ValueRef<'_>, mantissa: u32) -> Result<f64, BadValue> {
  let ValueRef::Number(n) = v else {
    return Err(other(KindName::Float, v));
  };
  if n.scale() > 0 {
    return Err(other(KindName::Float, v));
  }
  let (negative, size) = n.whole()?;
  if size > 0 && 128 - size.leading_zeros() - size.trailing_zeros() > mantissa {
    return Err(BadValue::Finer);
  }
  Ok(if negative {
    -(size as f64)
  } else {
    size as f64
  })
}

impl Scalar for f64 {
  type Value = Self;
  type Kind = kind::Float;
  type Ops = ops::Ordered;

  fn lower(v: &Self) -> f64 {
    *v
  }
}

impl<A> LiftIn<A> for f64 {
  fn lift_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
    if let ValueRef::Float(v) = v {
      Ok(v)
    } else {
      Err(other(KindName::Float, v))
    }
  }

  fn read_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
    if let ValueRef::Float(v) = v {
      Ok(v)
    } else {
      exact(v, 53)
    }
  }
}

impl Scalar for f32 {
  type Value = Self;
  type Kind = kind::Float;
  type Ops = ops::Ordered;

  fn lower(v: &Self) -> f64 {
    f64::from(*v)
  }
}

impl<A> LiftIn<A> for f32 {
  fn lift_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
    let ValueRef::Float(v) = v else {
      return Err(other(KindName::Float, v));
    };
    let short = v as f32;
    if f64::from(short) == v || v.is_nan() {
      Ok(short)
    } else if short.is_infinite() {
      Err(BadValue::Range)
    } else {
      Err(BadValue::Finer)
    }
  }

  fn read_in(v: ValueRef<'_>, _: &A) -> Result<Self, BadValue> {
    if let ValueRef::Float(_) = v {
      Self::lift(v)
    } else {
      exact(v, 24).map(|v| v as f32)
    }
  }
}

impl<'t> Scalar for &'t str {
  type Value = &'t str;
  type Kind = kind::Text;
  type Ops = ops::Textual;

  fn lower<'a>(v: &'a &'t str) -> &'a str {
    v
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
pub use heap::Blob;

#[cfg(any(feature = "std", feature = "alloc"))]
mod heap;

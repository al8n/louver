//! What the tests of several modules share.
use crate::{enums::*, path::Heap, *};
use core::cmp::Ordering;
use std::{string::String, vec, vec::Vec};

#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) mod entities;

/// What needs a heap in the crate, beside what does not: every tier runs the rest.
macro_rules! heap { ($($t:tt)*) => { #[cfg(any(feature = "std", feature = "alloc"))] { $($t)* } } }

pub(crate) use heap;

/// The second way to every answer, which shares no code with the crate: decimal digits, the most
/// significant first, without leading zeros; zero has none, and no sign.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dec {
  pub(crate) negative: bool,
  pub(crate) digits: Vec<u8>,
  pub(crate) scale: usize,
}

impl Dec {
  pub(crate) fn new(text: &str) -> Self {
    let (negative, t) = match text.strip_prefix('-') {
      Some(t) => (true, t),
      None => (false, text),
    };
    Self::of(
      negative,
      t.bytes().filter(|b| *b != b'.').map(|b| b - b'0').collect(),
      t.split_once('.').map_or(0, |p| p.1.len()),
    )
  }

  pub(crate) fn of(negative: bool, digits: Vec<u8>, scale: usize) -> Self {
    let digits: Vec<u8> = digits.into_iter().skip_while(|d| *d == 0).collect();
    Self {
      negative: negative && !digits.is_empty(),
      digits,
      scale,
    }
  }

  pub(crate) fn text(&self) -> String {
    let pad = (self.scale + 1).saturating_sub(self.digits.len());
    let mut t: String = core::iter::repeat_n('0', pad)
      .chain(self.digits.iter().map(|d| (b'0' + d) as char))
      .collect();
    if self.scale > 0 {
      t.insert(t.len() - self.scale, '.')
    }
    if self.negative {
      t.insert(0, '-')
    }
    t
  }

  pub(crate) fn cmp(&self, o: &Self) -> Ordering {
    let s = self.scale.max(o.scale);
    let at = |d: &Self| {
      Self::of(
        d.negative,
        d.digits
          .iter()
          .copied()
          .chain(core::iter::repeat_n(0, s - d.scale))
          .collect(),
        s,
      )
    };
    let (a, b) = (at(self), at(o));
    match (a.negative, b.negative) {
      (true, false) => Ordering::Less,
      (false, true) => Ordering::Greater,
      (n, _) => {
        let c = a
          .digits
          .len()
          .cmp(&b.digits.len())
          .then(a.digits.cmp(&b.digits));
        if n { c.reverse() } else { c }
      }
    }
  }

  /// One further from zero.
  pub(crate) fn up(&self) -> Self {
    let mut d = self.digits.clone();
    d.insert(0, 0);
    for x in d.iter_mut().rev() {
      if *x == 9 {
        *x = 0
      } else {
        *x += 1;
        break;
      }
    }
    Self {
      negative: self.negative,
      digits: Self::of(false, d, 0).digits,
      scale: self.scale,
    }
  }

  pub(crate) fn power_of_two(n: u32) -> Self {
    let mut d = vec![1u8];
    for _ in 0..n {
      let mut c = 0;
      for x in d.iter_mut().rev() {
        c += *x * 2;
        *x = c % 10;
        c /= 10
      }
      if c > 0 {
        d.insert(0, c)
      }
    }
    Self::of(false, d, 0)
  }

  /// The smallest and the largest integer of so many bits.
  pub(crate) fn ends(signed: bool, bits: u32) -> (Self, Self) {
    let below = |n: u32| {
      let mut d = Self::power_of_two(n);
      for x in d.digits.iter_mut().rev() {
        if *x == 0 {
          *x = 9
        } else {
          *x -= 1;
          break;
        }
      }
      Self::of(false, d.digits, 0)
    };
    match (signed, bits) {
      (_, 0) => (Self::new("0"), Self::new("0")),
      (true, n) => (
        Self {
          negative: true,
          ..Self::power_of_two(n - 1)
        },
        below(n - 1),
      ),
      (false, n) => (Self::new("0"), below(n)),
    }
  }

  /// The coefficient in `n` bytes of two's complement, the least significant first.
  pub(crate) fn le(&self, n: usize) -> Vec<u8> {
    let (mut d, mut out) = (self.digits.clone(), vec![]);
    for _ in 0..n {
      let mut r = 0u32;
      for x in &mut d {
        r = r * 10 + *x as u32;
        *x = (r / 256) as u8;
        r %= 256
      }
      out.push(r as u8);
    }
    assert!(d.iter().all(|x| *x == 0), "too wide");
    if self.negative {
      let mut c = 1;
      for b in &mut out {
        c += !*b as u16;
        *b = c as u8;
        c >>= 8
      }
    }
    out
  }

  /// Out of a number, by its limbs.
  pub(crate) fn read(n: &Number<'_>) -> Self {
    let negative = n.negative();
    let mut le: Vec<u8> = (0..n.limbs())
      .flat_map(|i| n.limb(i).to_le_bytes())
      .collect();
    if negative {
      let mut c = 1;
      for b in &mut le {
        c += !*b as u16;
        *b = c as u8;
        c >>= 8
      }
    }
    let mut d: Vec<u8> = vec![];
    for b in le.iter().rev() {
      let mut c = *b as u32;
      for x in d.iter_mut().rev() {
        c += *x as u32 * 256;
        *x = (c % 10) as u8;
        c /= 10
      }
      while c > 0 {
        d.insert(0, (c % 10) as u8);
        c /= 10
      }
    }
    Self::of(negative, d, n.scale() as usize)
  }
}

pub(crate) struct Rng(pub(crate) u64);

impl Rng {
  pub(crate) fn next(&mut self) -> u64 {
    self.0 ^= self.0 << 13;
    self.0 ^= self.0 >> 7;
    self.0 ^= self.0 << 17;
    self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
  }

  pub(crate) fn below(&mut self, n: u64) -> u64 {
    (self.next() >> 32) % n
  }

  /// A coefficient of up to `most` digits, more often near an end or short than not.
  pub(crate) fn dec(&mut self, most: u64, scales: u64) -> Dec {
    let n = self.below(most + 1) as usize;
    let digits = (0..n)
      .map(|_| match self.below(4) {
        0 => 0,
        1 => 9,
        _ => self.below(10) as u8,
      })
      .collect();
    Dec::of(self.below(2) == 0, digits, self.below(scales) as usize)
  }
}

/// Limbs with a sign, as another crate keeps its integers.
pub(crate) struct Int<const N: usize>(pub(crate) [u64; N]);

impl<const N: usize> Limbs for Int<N> {
  fn negative(&self) -> bool {
    self.0[N - 1] >> 63 == 1
  }

  fn limbs(&self) -> usize {
    N
  }

  fn limb(&self, i: usize) -> u64 {
    self.0[i]
  }
}

/// Limbs without one.
pub(crate) struct Uint<const N: usize>(pub(crate) [u64; N]);

impl<const N: usize> Limbs for Uint<N> {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    N
  }

  fn limb(&self, i: usize) -> u64 {
    self.0[i]
  }
}

/// An unsigned one in bytes, which are no whole limbs.
pub(crate) struct Le<const N: usize>(pub(crate) [u8; N]);

impl<const N: usize> Limbs for Le<N> {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    N.div_ceil(8)
  }

  fn limb(&self, i: usize) -> u64 {
    let mut l = [0; 8];
    for (o, b) in l.iter_mut().zip(self.0.iter().skip(8 * i)) {
      *o = *b
    }
    u64::from_le_bytes(l)
  }
}

/// Limbs with a sign, without those on top that only repeat it: none for 0 and for -1.
pub(crate) struct Trimmed {
  pub(crate) negative: bool,
  pub(crate) limbs: Vec<u64>,
}

impl Trimmed {
  pub(crate) fn new(d: &Dec) -> Self {
    let (mut limbs, sign) = (
      limbs::<5>(d).to_vec(),
      if d.negative { u64::MAX } else { 0 },
    );
    while limbs.last() == Some(&sign) {
      limbs.pop();
    }
    Self {
      negative: d.negative,
      limbs,
    }
  }
}

impl Limbs for Trimmed {
  fn negative(&self) -> bool {
    self.negative
  }

  fn limbs(&self) -> usize {
    self.limbs.len()
  }

  fn limb(&self, i: usize) -> u64 {
    self.limbs[i]
  }
}

pub(crate) fn limbs<const N: usize>(d: &Dec) -> [u64; N] {
  let b = d.le(8 * N);
  core::array::from_fn(|i| u64::from_le_bytes(b[8 * i..8 * i + 8].try_into().unwrap()))
}

/// Every storage that holds this coefficient, handed over one by one.
pub(crate) fn stored_as(d: &Dec, f: &mut dyn FnMut(&str, Number<'_>)) {
  let (within, s) = (
    |signed, bits| {
      let (lo, hi) = Dec::ends(signed, bits);
      let c = Dec {
        scale: 0,
        ..d.clone()
      };
      c.cmp(&lo).is_ge() && c.cmp(&hi).is_le()
    },
    u16::try_from(d.scale).unwrap(),
  );
  if within(true, 128) {
    f(
      "i128",
      Number::int(i128::from_le_bytes(d.le(16).try_into().unwrap())).over(s),
    );
    f("Int<2>", Number::wide(&Int::<2>(limbs(d))).over(s))
  }
  if within(true, 256) {
    f("Int<4>", Number::wide(&Int::<4>(limbs(d))).over(s))
  }
  if within(false, 256) {
    f("Uint<4>", Number::wide(&Uint::<4>(limbs(d))).over(s))
  }
  if within(false, 264) {
    f(
      "Le<33>",
      Number::wide(&Le::<33>(d.le(33).try_into().unwrap())).over(s),
    )
  }
  if within(true, 320) {
    f("Trimmed", Number::wide(&Trimmed::new(d)).over(s))
  }
  heap! { f("text", NumberBuf::parse(&d.text(), u32::MAX).unwrap().as_number()) }
  if within(true, 264) {
    let (mut out, holds) = ([0; 40], Holds::signed(264));
    let wide = Int::<5>(limbs(d));
    let n = stored::write(Number::wide(&wide), holds, &mut out).unwrap();
    f("bytes", stored::read(&out[..n], holds).unwrap().over(s));
  }
}

/// The laws of a codec, over values in rising order: equal values lower alike, others do not, an
/// order is kept, `lift` undoes `lower`, and every other kind is refused.
pub(crate) fn codec<S: Lift<Value: PartialEq + core::fmt::Debug>>(rising: &[S::Value]) {
  fn low<S: Scalar>(v: &S::Value) -> ValueRef<'_> {
    S::lower(v).into()
  }
  for (i, a) in rising.iter().enumerate() {
    assert_eq!(
      (
        S::storable(a),
        low::<S>(a).kind(),
        S::lift(low::<S>(a)).as_ref()
      ),
      (Ok(()), <S::Kind as Kind>::NAME, Ok(a))
    );
    assert_eq!(S::read(low::<S>(a)).as_ref(), Ok(a));
    if let (ValueRef::Number(n), HoldsForm::Integer(form)) = (low::<S>(a), S::HOLDS.form()) {
      assert!(n.is_within(form.signed(), form.bits(), None))
    }
    for (j, b) in rising.iter().enumerate() {
      assert_eq!(
        low::<S>(a).partial_cmp(&low::<S>(b)),
        Some(i.cmp(&j)),
        "{a:?} {b:?}"
      )
    }
  }
  let want = <S::Kind as Kind>::NAME;
  for v in ONE_OF_EACH.into_iter().filter(|v| v.kind() != want) {
    assert_eq!(
      S::lift(v).err(),
      Some(BadValue::Kind(BadKind::new(want, v.kind())))
    )
  }
}

pub(crate) const ONE_OF_EACH: [ValueRef<'static>; 6] = [
  ValueRef::Bool(true),
  ValueRef::Number(Number::int(1)),
  ValueRef::Float(1.0),
  ValueRef::Text("1"),
  ValueRef::Bytes(b"1"),
  ValueRef::Time(Nanos::new(1)),
];

pub(crate) fn n(v: i128, scale: u16) -> ValueRef<'static> {
  ValueRef::Number(Number::int(v).over(scale))
}

// Enums, as a derive will write them.
macro_rules! by_name {
  ($name:ident, $word:literal, [$($v:ident = $n:literal $neutral:literal),*] $(, $other:ident $held:ty)?) => {
    #[derive(Clone, Debug, PartialEq)]
    pub enum $name { $($v,)* $($other($held))? }
    impl $name {
      pub const META: &'static EnumMeta =
        &EnumMeta::by_name($word, &[$(EnumValue::new($neutral).with_number($n)),*])
          $(.with_unknown::<$held>())?;
      const ALL: &'static [Self] = &[$(Self::$v),*];
      fn meant(m: Meant<'_>) -> Result<Self, BadValue> {
        match m {
          Meant::Value(i) => Ok(Self::ALL[i].clone()),
          $(Meant::Unknown(Held::Name(n)) => <$held as UnknownIn<Heap>>::from_name_in(n, &Heap)?
            .map(Self::$other)
            .ok_or(BadValue::Unknown(Self::META)),)?
          _ => Err(BadValue::Unknown(Self::META)),
        }
      }
    }

    impl Scalar for $name {
      type Value = Self;
      type Kind = kind::Text;
      type Ops = ops::Equal;
      const LENGTH: Length = Self::META.length();
      const ENUM: Option<&'static EnumMeta> = Some(Self::META);
      fn lower(v: &Self) -> &str {
        match v {
          $(Self::$v => $neutral,)*
          $(Self::$other(h) => match <$held as Unknown>::held(h) {
            Held::Name(n) => n,
            Held::Number(_) => NO_NAME,
          })?
        }
      }

      fn storable(v: &Self) -> Result<(), Unstorable> {
        match v {
          $(Self::$other(h) => match <$held as Unknown>::held(h) {
            Held::Number(n) => Err(Unstorable::new($word, n)),
            Held::Name(_) => Ok(()),
          },)?
          _ => Ok(()),
        }
      }
    }
    lifts!($name);
  };
}

macro_rules! by_number {
  ($name:ident, $word:literal, [$($v:ident = $n:literal $neutral:literal),*] $(, $other:ident $held:ty)?) => {
    #[derive(Clone, Debug, PartialEq)]
    pub enum $name { $($v,)* $($other($held))? }
    impl $name {
      pub const META: &'static EnumMeta =
        &EnumMeta::by_number($word, &[$(EnumValue::new($neutral).with_number($n)),*])
          $(.with_unknown::<$held>())?;
      const ALL: &'static [Self] = &[$(Self::$v),*];
      fn meant(m: Meant<'_>) -> Result<Self, BadValue> {
        match m {
          Meant::Value(i) => Ok(Self::ALL[i].clone()),
          $(Meant::Unknown(Held::Number(n)) => {
            Ok(Self::$other(<$held as UnknownNumber>::from_number(n)))
          })?
          _ => Err(BadValue::Unknown(Self::META)),
        }
      }
    }

    impl Scalar for $name {
      type Value = Self;
      type Kind = kind::Number;
      type Ops = ops::Equal;
      const HOLDS: Holds = Holds::unsigned(32);
      const LENGTH: Length = Self::META.length();
      const ENUM: Option<&'static EnumMeta> = Some(Self::META);
      fn lower(v: &Self) -> Number<'_> {
        Number::int(match v {
          $(Self::$v => $n,)*
          $(Self::$other(h) => <$held as UnknownNumber>::number(h) as i128)?
        })
      }
    }
    lifts!($name);
  };
}

macro_rules! lifts {
  ($name:ident) => {
    impl Lift for $name {
      fn lift(v: ValueRef<'_>) -> Result<Self, BadValue> {
        Self::meant(Self::META.lift(v)?)
      }

      fn read(v: ValueRef<'_>) -> Result<Self, BadValue> {
        Self::meant(Self::META.read(v)?)
      }
    }
  };
}

/// The build before a value was known, and the one after.
pub(crate) mod old {
  use super::*;

  by_number!(Numbered, "numbered", [Todo = 1 "todo"], Other u32);

  by_name!(Name, "name", [Todo = 1 "todo"], Other u32);

  #[cfg(any(feature = "std", feature = "alloc"))]
  by_name!(HeldName, "held", [Todo = 1 "todo"], Other String);
}

pub(crate) mod new {
  use super::*;

  by_number!(Numbered, "numbered", [Todo = 1 "todo", Done = 2 "done"], Other u32);

  by_name!(Name, "name", [Todo = 1 "todo", Done = 2 "done"], Other u32);

  #[cfg(any(feature = "std", feature = "alloc"))]
  by_name!(HeldName, "held", [Todo = 1 "todo", Done = 2 "done"], Other String);
}

by_name!(Closed, "closed", [Todo = 1 "todo", Done = 2 "done"]);

by_number!(ClosedNumber, "closed_number", [Todo = 1 "todo", Done = 2 "done"]);

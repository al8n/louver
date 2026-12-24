use crate::{fixture::*, *};
use core::cmp::Ordering;

#[test]
fn every_codec_keeps_its_law() {
  use core::num::NonZero;
  codec::<bool>(&[false, true]);
  macro_rules! ints {
    ($($t:ident)*) => { $(
      let zero: &[$t] = if <$t>::MIN == 0 { &[] } else { &[0, 1] };
      codec::<$t>(&[&[<$t>::MIN, <$t>::MIN + 1], zero, &[<$t>::MAX - 1, <$t>::MAX]].concat());
      codec::<NonZero<$t>>(&[NonZero::<$t>::MIN, NonZero::<$t>::MAX]);
    )* };
  }
  ints!(i8 i16 i32 i64 i128 u8 u16 u32 u64 u128);
  codec::<char>(&['\0', 'A', 'a', 'é', '\u{D7FF}', '\u{E000}', char::MAX]);
  codec::<f64>(&[
    f64::NEG_INFINITY,
    f64::MIN,
    -1.0,
    -5e-324,
    0.0,
    5e-324,
    0.1,
    1.0,
    f64::MAX,
    f64::INFINITY,
  ]);
  codec::<f32>(&[
    f32::NEG_INFINITY,
    f32::MIN,
    -1.0,
    -1e-45,
    0.0,
    1e-45,
    0.1,
    1.0,
    f32::MAX,
    f32::INFINITY,
  ]);
  heap! {
    use std::string::String;
    let texts = ["", "\0", "%", "A", "a", "a\0", "a\0b", "aa", "é", "\u{10FFFF}"];
    codec::<String>(&texts.map(String::from));
    codec::<packvec::Utf8Bytes>(&texts.map(packvec::Utf8Bytes::copy_from_str));
    codec::<Blob>(&[&b""[..], b"\0", b"\0\xFF", b"\xFF", b"\xFF\xFF"].map(packvec::Bytes::from));
  }
  assert_eq!(ValueRef::from(<&str>::lower(&"a")), ValueRef::Text("a"));
}

#[test]
fn a_float_has_one_zero_and_one_nan() {
  let f = ValueRef::Float;
  let (nan, other) = (f64::NAN, -f64::from_bits(0x7FF0_0000_0000_0001));
  assert!(other.is_nan() && nan.to_bits() != other.to_bits());
  assert_eq!(
    [
      f(0.0).partial_cmp(&f(-0.0)),
      f(nan).partial_cmp(&f(other)),
      f(nan).partial_cmp(&f(f64::INFINITY)),
      f(-1.0).partial_cmp(&f(nan))
    ],
    [
      Some(Ordering::Equal),
      Some(Ordering::Equal),
      Some(Ordering::Greater),
      Some(Ordering::Less)
    ]
  );
  assert!(f64::lift(f(nan)).unwrap().is_nan() && f32::lift(f(other)).unwrap().is_nan());
  assert_eq!(
    [
      f32::lift(f(0.1)),
      f32::lift(f(1e300)),
      f32::lift(f(1e-300)),
      f32::lift(f(f32::MAX as f64))
    ],
    [
      Err(BadValue::Finer),
      Err(BadValue::Range),
      Err(BadValue::Finer),
      Ok(f32::MAX)
    ]
  );
}

#[test]
fn an_input_is_read_in_more_spellings_and_never_rounded() {
  let t = ValueRef::Text;
  assert_eq!(
    [
      i64::read(t("5")),
      i64::read(t("5.0")),
      i64::read(t("-0")),
      i64::read(t("-9223372036854775808")),
      i64::read(n(500, 2)),
      i64::lift(n(500, 2))
    ],
    [Ok(5), Ok(5), Ok(0), Ok(i64::MIN), Ok(5), Ok(5)]
  );
  assert_eq!(
    [
      i64::read(t("5.5")),
      i64::read(n(55, 1)),
      i64::lift(n(1, u32::MAX)),
      i64::read(t("9223372036854775808")),
      i64::lift(n(1 << 63, 0))
    ],
    [
      Err(BadValue::Finer),
      Err(BadValue::Finer),
      Err(BadValue::Finer),
      Err(BadValue::Range),
      Err(BadValue::Range)
    ]
  );
  for bad in ["", "-", "+5", "5.", ".5", "1e3", "0x5", " 5", "٣"] {
    assert_eq!(
      i64::read(t(bad)),
      Err(BadValue::Form("a plain decimal number")),
      "{bad:?}"
    )
  }
  assert_eq!(
    i64::lift(t("5")),
    Err(BadValue::Kind(BadKind::new(
      KindName::Number,
      KindName::Text
    )))
  );
  assert_eq!(
    [u8::lift(n(-1, 0)), u8::read(t("256")), u8::read(t("255"))],
    [Err(BadValue::Range), Err(BadValue::Range), Ok(255)]
  );
  assert_eq!(
    [
      u128::read(t("340282366920938463463374607431768211455")),
      u128::read(t("340282366920938463463374607431768211456")),
      u128::lift(ValueRef::Number(Number::wide(&u128::MAX)))
    ],
    [Ok(u128::MAX), Err(BadValue::Range), Ok(u128::MAX)]
  );
  assert_eq!(
    [
      i128::read(t("-170141183460469231731687303715884105728")),
      i128::read(t("-170141183460469231731687303715884105729")),
      i128::lift(ValueRef::Number(Number::wide(&(1u128 << 127))))
    ],
    [Ok(i128::MIN), Err(BadValue::Range), Err(BadValue::Range)]
  );
  assert_eq!(
    [
      core::num::NonZero::<u8>::read(t("0")).err(),
      core::num::NonZero::<u8>::lift(n(0, 3)).err()
    ],
    [Some(BadValue::Range); 2]
  );
  assert_eq!(
    [
      f64::read(n(3, 0)),
      f64::read(n(1 << 53, 0)),
      f64::read(n(-(1 << 100), 0)),
      f64::read(n((1 << 53) + 1, 0))
    ],
    [
      Ok(3.0),
      Ok(9007199254740992.0),
      Ok(-(2f64.powi(100))),
      Err(BadValue::Finer)
    ]
  );
  assert_eq!(
    [
      f32::read(n(1 << 24, 0)).ok(),
      f32::read(n((1 << 24) + 1, 0)).ok(),
      f32::read(ValueRef::Float(0.5)).ok()
    ],
    [Some(16777216.0), None, Some(0.5)]
  );
  let no_float = |got| Err(BadValue::Kind(BadKind::new(KindName::Float, got)));
  assert_eq!(
    [f64::read(n(5, 1)), f64::read(t("0.5")), f64::lift(n(3, 0))],
    [
      no_float(KindName::Number),
      no_float(KindName::Text),
      no_float(KindName::Number)
    ]
  );
  assert_eq!(
    [
      char::read(t("é")),
      char::read(n(0xE9, 0)),
      char::read(t("")),
      char::read(t("ab")),
      char::lift(n(0xD800, 0)),
      char::lift(n(0x11_0000, 0))
    ],
    [
      Ok('é'),
      Ok('é'),
      Err(BadValue::Form("one character")),
      Err(BadValue::Form("one character")),
      Err(BadValue::Range),
      Err(BadValue::Range)
    ]
  );
  assert_eq!(
    [bool::read(t("true")).err(), bool::read(n(1, 0)).err()],
    [
      Some(BadValue::Kind(BadKind::new(KindName::Bool, KindName::Text))),
      Some(BadValue::Kind(BadKind::new(
        KindName::Bool,
        KindName::Number
      )))
    ]
  );
}

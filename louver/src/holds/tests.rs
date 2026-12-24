use crate::{fixture::*, *};

/// A value of one length, and a type that holds one.
enum Digest {}

impl Scalar for Digest {
  type Value = [u8; 32];
  type Kind = kind::Bytes;
  type Ops = ops::Equal;
  const LENGTH: Length = Length::exactly(32);

  fn lower(v: &[u8; 32]) -> &[u8] {
    v
  }
}

impl Lift for Digest {
  fn lift(v: ValueRef<'_>) -> Result<[u8; 32], BadValue> {
    let ValueRef::Bytes(b) = v else {
      return Err(BadValue::Kind(BadKind::new(KindName::Bytes, v.kind())));
    };
    b.try_into().map_err(|_| BadValue::Form("32 bytes"))
  }
}

struct Short;

impl Scalar for Short {
  type Value = [u8; 32];
  type Kind = <Digest as Scalar>::Kind;
  type Ops = <Digest as Scalar>::Ops;
  const LENGTH: Length = Digest::LENGTH;

  fn lower(v: &[u8; 32]) -> &[u8] {
    Digest::lower(v)
  }
}

#[test]
fn what_two_types_hold_is_compared_whole() {
  let all = [
    Holds::UNSTATED,
    Holds::unsigned(64),
    Holds::signed(64),
    Holds::signed(65),
    Holds::decimal(18, 0),
    Holds::decimal(19, 0),
    Holds::decimal(18, 8),
    Holds::decimal_i128(0),
    Holds::decimal(38, 0),
    Holds::flags(7),
    Holds::flags(8),
    Holds::unsigned(63),
  ];
  for (i, a) in all.iter().enumerate() {
    for (j, b) in all.iter().enumerate() {
      assert_eq!((a == b, a.same(*b)), (i == j, i == j), "{a:?} {b:?}")
    }
  }
  assert_eq!(
    [
      i8::HOLDS,
      u8::HOLDS,
      u128::HOLDS,
      core::num::NonZero::<u16>::HOLDS,
      char::HOLDS,
      f64::HOLDS,
      <&str>::HOLDS
    ],
    [
      Holds::signed(8),
      Holds::unsigned(8),
      Holds::unsigned(128),
      Holds::unsigned(16),
      Holds::unsigned(21),
      Holds::UNSTATED,
      Holds::UNSTATED
    ]
  );
  assert_eq!(
    [
      Holds::flags(1 << 62).bits(),
      Holds::UNSTATED.bits(),
      Holds::decimal_i128(3).bits()
    ],
    [Some(63), None, Some(128)]
  );
}

#[test]
fn a_type_states_how_long_it_is() {
  const fn said<S: Scalar>(max: u32) -> Length {
    S::LENGTH.with_max(max)
  }

  const NAME: Length = said::<&str>(200);
  const ALL: Length = said::<Digest>(32);
  const LESS: Length = said::<Closed>(4);
  assert_eq!(
    [
      Closed::LENGTH,
      old::Name::LENGTH,
      ClosedNumber::LENGTH,
      Short::LENGTH,
      <&str>::LENGTH
    ],
    [
      Length::at_most(4),
      Length::at_most(4),
      Length::UNSTATED,
      Length::exactly(32),
      Length::UNSTATED
    ]
  );
  heap! {
    use std::string::String;
    assert_eq!((new::HeldName::LENGTH, String::LENGTH), (Length::UNSTATED, Length::UNSTATED));
  }
  assert_eq!(
    [NAME, ALL, LESS],
    [
      Length::at_most(200),
      Length::exactly(32),
      Length::at_most(4)
    ]
  );
  assert_eq!(
    [Length::exactly(3), Length::at_most(3), Length::UNSTATED].map(|l| (l.most(), l.is_exact())),
    [(Some(3), true), (Some(3), false), (None, false)]
  );
  codec::<Digest>(&[[0; 32], [1; 32], [255; 32]]);
  assert_eq!(
    Digest::lift(ValueRef::Bytes(&[0; 31])),
    Err(BadValue::Form("32 bytes"))
  );
}

//! Every codec over the shared values: what a type takes it gives back, and what it cannot hold
//! is refused by the same rule in every form.

use louver::{BadValue, Blob, Fit, Holds, Lift, Nanos, NumberBuf, Scalar, ValueRef, stored};
use louver_testkit::corpus;
use packvec::{Bytes, Utf8Bytes};

fn numbers() -> Vec<NumberBuf> {
  corpus::NUMBERS
    .iter()
    .map(|text| NumberBuf::parse(text, 100).unwrap())
    .collect()
}

fn low<S: Scalar>(value: &S::Value) -> ValueRef<'_> {
  S::lower(value).into()
}

/// How many of the numbers an integer type holds.
fn integer<S: Lift<Value: PartialEq + core::fmt::Debug>>() -> usize {
  let mut held = 0;
  for (text, number) in corpus::NUMBERS.iter().zip(numbers()) {
    let (given, fit) = (
      ValueRef::Number(number.as_number()),
      number.as_number().fit(S::HOLDS).unwrap(),
    );
    match S::lift(given) {
      Ok(value) => {
        held += 1;
        assert_eq!(low::<S>(&value), given, "{text}");
        assert!(matches!(fit, Fit::Exact(_)), "{text}: {fit:?}");
      }
      Err(BadValue::Range) => assert!(matches!(fit, Fit::Above | Fit::Below), "{text}: {fit:?}"),
      Err(BadValue::Finer) => assert!(!matches!(fit, Fit::Exact(_)), "{text}: {fit:?}"),
      Err(why) => panic!("{text}: {why}"),
    }
    assert_eq!(S::read(ValueRef::Text(text)), S::lift(given), "{text}");
  }
  held
}

#[test]
fn an_integer_takes_what_it_holds_and_refuses_the_rest() {
  let signed = [
    integer::<i8>(),
    integer::<i16>(),
    integer::<i32>(),
    integer::<i64>(),
  ];
  let unsigned = [
    integer::<u8>(),
    integer::<u16>(),
    integer::<u32>(),
    integer::<u64>(),
  ];
  assert_eq!((signed, integer::<i128>()), ([7, 13, 19, 27], 39));
  assert_eq!((unsigned, integer::<u128>()), ([7, 11, 15, 21], 28));
}

#[test]
fn stored_bytes_sort_as_their_numbers_and_read_back() {
  let types = [
    Holds::unsigned(64),
    Holds::unsigned(65),
    Holds::unsigned(256),
    Holds::signed(65),
    Holds::signed(128),
    Holds::signed(256),
    Holds::decimal(18, 8),
    Holds::decimal(20, 0),
    Holds::decimal(78, 2),
    Holds::decimal_i128(8),
  ];
  for holds in types {
    let mut written = Vec::new();
    for number in numbers() {
      let Fit::Exact(kept) = number.as_number().fit(holds).unwrap() else {
        continue;
      };
      let mut bytes = vec![0; stored::len(holds).unwrap()];
      if stored::write(kept.as_number(), holds, &mut bytes).is_ok() {
        assert_eq!(
          stored::read(&bytes, holds).unwrap(),
          number.as_number(),
          "{holds:?}"
        );
        written.push((bytes, number));
      }
    }
    assert!(written.len() > 5, "{holds:?}: {}", written.len());
    for (a, x) in &written {
      for (b, y) in &written {
        assert_eq!(a.cmp(b), x.cmp(y), "{holds:?}");
      }
    }
  }
}

#[test]
fn floats_texts_and_bytes_come_back() {
  for f in corpus::FLOATS {
    let value = f64::lift(ValueRef::Float(f)).unwrap();
    assert_eq!(low::<f64>(&value), ValueRef::Float(f));
  }
  for text in corpus::TEXTS {
    let given = ValueRef::Text(text);
    assert_eq!(low::<String>(&String::lift(given).unwrap()), given);
    assert_eq!(low::<Utf8Bytes>(&Utf8Bytes::lift(given).unwrap()), given);
  }
  for bytes in corpus::BYTES {
    let kept: Bytes = Blob::lift(ValueRef::Bytes(bytes)).unwrap();
    assert_eq!(low::<Blob>(&kept), ValueRef::Bytes(bytes));
  }
}

#[test]
fn an_instant_has_one_answer_in_every_unit() {
  for (unit, scale) in corpus::UNITS.into_iter().zip([0, 3, 6, 9]) {
    let holds = Holds::decimal(18, scale);
    for &nanos in corpus::INSTANTS {
      let (count, cut) = (nanos.div_euclid(unit), nanos.rem_euclid(unit) != 0);
      let kept = NumberBuf::try_from(louver::Number::int(count).over(scale)).unwrap();
      let within = |count: i128| i64::try_from(count).is_ok();
      let want = match (within(count), cut) {
        (true, false) => Fit::Exact(kept),
        (true, true) if within(count + 1) => Fit::Between(kept),
        _ if nanos < 0 => Fit::Below,
        _ => Fit::Above,
      };
      let given = louver::Number::int(Nanos::new(nanos).get()).over(9);
      assert_eq!(given.fit(holds), Ok(want), "{nanos} in units of {unit} ns");
    }
  }
}

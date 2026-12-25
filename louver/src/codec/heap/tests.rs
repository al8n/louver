use crate::{enums::UnknownIn, fixture::*, *};
use std::{alloc::Global, string::String, vec};

#[test]
fn a_value_too_long_for_the_target_is_an_error_and_no_panic() {
  use packvec::{Bytes, Utf8Bytes};
  // `--cfg packvec_no_atomic` is packvec's own switch for tests: it shares no storage then, as on a
  // target without pointer-wide atomics
  let shares = Bytes::try_copy_from_slice(&[0; 100]).is_ok();
  #[allow(unexpected_cfgs)]
  let off = cfg!(packvec_no_atomic);
  assert!(!(shares && off), "the switch has no effect");
  for n in [
    0,
    Bytes::INLINE_CAPACITY,
    Bytes::INLINE_CAPACITY + 1,
    100,
    5_000,
  ] {
    let (text, bytes, fits) = (
      "x".repeat(n),
      vec![7; n],
      shares || n <= Bytes::INLINE_CAPACITY,
    );
    let (t, b) = (ValueRef::Text(&text), ValueRef::Bytes(&bytes));
    assert_eq!(
      [Utf8Bytes::lift(t), Utf8Bytes::read(t)].map(|v| v.map(|v| v.as_str() == text)),
      [if fits { Ok(true) } else { Err(BadValue::Range) }; 2],
      "{n}"
    );
    assert_eq!(
      Blob::lift(b).map(|v| *v.as_ref() == *bytes),
      if fits { Ok(true) } else { Err(BadValue::Range) },
      "{n}"
    );
    assert_eq!(
      Utf8Bytes::from_name_in(&text, &Global).map(|v| v.unwrap().as_str() == text),
      if fits { Ok(true) } else { Err(BadValue::Range) },
      "{n}"
    );
    // what std keeps has no such limit, and neither has a number
    assert_eq!(
      (String::lift(t), String::from_name_in(&text, &Global)),
      (Ok(text.clone()), Ok(Some(text)))
    );
    let digits = "7".repeat(n + 1);
    assert_eq!(
      Dec::read(&NumberBuf::parse(&digits, 5_001).unwrap().as_number()).text(),
      digits
    );
  }
}

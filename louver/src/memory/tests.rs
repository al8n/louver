use crate::*;
use std::format;

#[test]
fn every_error_has_the_word_for_it() {
  let said = [
    format!("{OutOfMemory}"),
    format!("{}", BadNumber::from(OutOfMemory)),
    format!("{}", BadValue::from(OutOfMemory)),
    format!("{}", Rejection::from(OutOfMemory)),
  ];
  assert_eq!(
    said,
    [
      "no memory was left",
      "no memory was left",
      "no memory was left for it",
      "no memory was left for it",
    ]
  );
}

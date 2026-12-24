//! One case of each form, for the harness itself.
//!
//! case_with_a_code: E0308
//! case_with_words: "told without a code"
//! case_with_both: E0277, "the trait bound `u8: From<char>` is not satisfied"
//! fault_that_a_test_sees: fails when run
#![allow(unexpected_cfgs)]

const ONE: u8 = 1;

#[cfg(case_with_a_code)]
const TWO: u8 = "2";

#[cfg(case_with_words)]
compile_error!("told without a code");

#[cfg(case_with_both)]
const THREE: fn(char) -> u8 = <u8 as From<char>>::from;

#[test]
fn a_fault_is_seen() {
  let two = if cfg!(fault_that_a_test_sees) {
    ONE
  } else {
    ONE + 1
  };
  assert_eq!(two, 2);
}

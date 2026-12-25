use super::*;
use crate::*;
use std::{alloc::Global, format, vec};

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

#[test]
fn a_joined_list_has_the_one_and_then_the_other() {
  for (front, behind) in [(0, 0), (0, 5), (5, 0), (2, 9), (9, 2), (4, 4)] {
    let all: Vec<_> = (0..front + behind).collect();
    let mut list = all[..front].to_vec();
    list.join(all[front..].to_vec()).unwrap();
    assert_eq!(list, all);
    // the one with more room has them all
    let mut list = Vec::with_capacity(20);
    list.extend(&all[..front]);
    list.join(all[front..].to_vec()).unwrap();
    assert_eq!((list.capacity(), &list), (20, &all))
  }
}

#[test]
fn a_copy_has_as_many_or_is_none() {
  let of = vec![1, 2, 3];
  assert_eq!(copied(&of, |n| Ok(n + 1), &Global), Ok(vec![2, 3, 4]));
  let second = |n: &i32| if *n == 2 { Err(OutOfMemory) } else { Ok(*n) };
  assert_eq!(copied(&of, second, &Global), Err(OutOfMemory));
}

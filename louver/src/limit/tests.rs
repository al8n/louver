use super::*;
use std::{format, string::String, vec, vec::Vec};

/// Every one of them. A word that is added has to be added here.
fn limits() -> Vec<Limit> {
  use Limit::*;
  let all = vec![
    Nodes,
    Depth,
    Scopes,
    Work,
    Items,
    Operands,
    OperandBytes,
    NumberBytes,
    Bytes,
    KeyBytes,
    Pattern,
    Steps,
    Joins,
    SortKeys,
    PageSize,
    Token,
  ];
  for limit in &all {
    match limit {
      Nodes | Depth | Scopes | Work | Items | Operands | OperandBytes | NumberBytes | Bytes
      | KeyBytes | Pattern | Steps | Joins | SortKeys | PageSize | Token => {}
    }
  }
  all
}

#[test]
fn a_limit_is_never_above_its_cap() {
  let (ours, caps) = (Limits::untrusted(), Limits::caps());
  let mut names = vec![];
  for limit in limits() {
    assert_eq!(caps.get(limit), limit.cap());
    assert!(ours.get(limit) <= limit.cap(), "{limit}");
    names.push(format!("{limit}"));
    let one = ours.with(limit, 1);
    for other in limits() {
      let want = if other == limit { 1 } else { ours.get(other) };
      assert_eq!(one.get(other), want, "{limit}, {other}");
    }
    assert_eq!(ours.with(limit, u32::MAX), ours.with(limit, limit.cap()));
  }
  let mut once: Vec<String> = names.clone();
  once.sort();
  once.dedup();
  assert_eq!(once.len(), names.len());
  assert_eq!((ours.factor(), ours.with_factor(3).factor()), (10, 3));
}

#[test]
fn a_client_gets_these_numbers_where_a_service_says_nothing() {
  let ours = Limits::untrusted();
  let said: Vec<_> = limits().iter().map(|l| ours.get(*l)).collect();
  assert_eq!(
    said,
    [
      128, 8, 3, 2_000, 100, 500, 1_024, 1_024, 16_384, 16_384, 256, 8, 4, 3, 100, 1_024
    ]
  );
  let caps: Vec<_> = limits().iter().map(|l| l.cap()).collect();
  assert_eq!(
    caps,
    [
      10_000, 32, 8, 1_000_000, 65_536, 100_000, 1_048_576, 8_192, 16_777_216, 16_777_216, 4_096,
      8, 32, 8, 10_000, 65_536
    ]
  );
}

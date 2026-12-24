use super::*;
use std::collections::BTreeSet;

/// 2^n, by adding digits.
fn power(n: u32) -> String {
  let mut digits = vec![1u8];
  for _ in 0..n {
    let mut carry = 0;
    for d in &mut digits {
      carry += *d * 2;
      *d = carry % 10;
      carry /= 10;
    }
    if carry > 0 {
      digits.push(carry);
    }
  }
  digits.iter().rev().map(|d| (b'0' + d) as char).collect()
}

/// One less, for a power of two, whose last digit is never 0.
fn less(n: &str) -> String {
  let (front, last) = n.split_at(n.len() - 1);
  format!("{front}{}", last.parse::<u8>().unwrap() - 1)
}

/// One more, for a power of two, whose last digit is never 9.
fn more(n: &str) -> String {
  let (front, last) = n.split_at(n.len() - 1);
  format!("{front}{}", last.parse::<u8>().unwrap() + 1)
}

#[test]
fn both_ends_of_each_width_and_one_beyond_are_there() {
  let all: BTreeSet<&str> = NUMBERS.iter().copied().collect();
  for bits in WIDTHS {
    let (whole, half) = (power(bits), power(bits - 1));
    let ends = [
      less(&whole),
      whole,
      format!("-{half}"),
      format!("-{}", more(&half)),
      less(&half),
      half,
    ];
    for end in ends {
      assert!(all.contains(&*end), "{bits} bits: {end}");
    }
  }
}

#[test]
fn each_class_holds_what_it_promises() {
  let bits: BTreeSet<u64> = FLOATS.iter().map(|f| f.to_bits()).collect();
  assert_eq!(
    (bits.len(), FLOATS.iter().filter(|f| f.is_nan()).count()),
    (8, 2)
  );
  let texts: BTreeSet<&str> = TEXTS.iter().copied().collect();
  assert_eq!(
    (
      texts.len(),
      TEXTS.iter().filter(|t| t.contains('\0')).count()
    ),
    (18, 2)
  );
  assert_eq!(
    lists().iter().map(Vec::len).collect::<Vec<_>>(),
    [0, 1, 2, 2, 129]
  );
  assert_eq!(or_null(BYTES).iter().filter(|b| b.is_none()).count(), 1);
  assert_eq!(
    UNIQUE_WITH_NULLS.iter().filter(|r| r.1.is_none()).count(),
    3
  );
  assert_eq!(INSTANTS.iter().collect::<BTreeSet<_>>().len(), 13);
}

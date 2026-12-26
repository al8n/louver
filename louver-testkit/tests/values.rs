//! The values as another crate uses them: what must not compile, each beside a line that does, and
//! what must not allocate.
//!
//! case_a_64th_flag: E0080, "a set of flags has at most 63 bits"
//! case_a_scale_of_17_bits: "literal out of range for `u16`"
//! case_too_many_digits: E0080, "a decimal's coefficient has at most 2^32 - 8 bits"
//! case_longer_than_its_type: E0080, "`max` is above what the member's type allows"
//! case_longer_than_its_one_length: E0080, "`max` is above what the member's type allows"
//! case_cut_short: E0080, "`max` is under the one length that the member's type has"
//! case_a_value_without_its_number: E0080, "an enum that is stored by number has one for each value"
//! case_a_name_under_a_number: E0277, "this enum is stored by its number, and `String` cannot hold an unknown one"
//! case_a_catch_all_of_a_float: E0277, "a catch-all cannot hold `f32`"
//! case_text_on_a_number: E0277, "these operators do not exist on the kind"
//! case_flags_on_text: E0277, "these operators do not exist on the kind"
//! case_no_equality: E0277, "this type's operators do not include equality"
//! case_no_order: E0277, "this type's operators do not include an order"
//! case_no_text: E0277, "this type's operators do not include text search"
//! case_no_bits: E0277, "this type's operators do not include tests on bits"
//! case_no_regex: E0277, "this member has no regular expressions"
//! case_a_kind_of_ones_own: E0277, "Sealed"
//! case_a_width_that_the_platform_decides: E0277, "`usize` is no scalar"
//! case_a_text_that_nobody_owns: E0277, "Lift"
//! case_lower_that_makes: E0515
//! case_limbs_of_one_thread: E0277, "cannot be shared between threads safely"
//! case_every_reason_is_known: E0004
//! case_every_kind_is_known: E0004
#![allow(unexpected_cfgs, dead_code)]
use louver::{enums::*, kind, ops, *};
use std::{
  alloc::{GlobalAlloc, Layout, System},
  cell::Cell,
  cmp::Ordering,
};

const FLAGS: Holds = Holds::flags(1 << 62);

#[cfg(case_a_64th_flag)]
const ONE_MORE: Holds = Holds::flags(1 << 63);

const FINE: Holds = Holds::decimal(18, 65_535);

#[cfg(case_a_scale_of_17_bits)]
const FINER: Holds = Holds::decimal(18, 65_536);

const MANY: Holds = Holds::decimal(1_292_913_983, 0);

#[cfg(case_too_many_digits)]
const TOO_MANY: Holds = Holds::decimal(1_292_913_984, 0);

const LESS: Length = Length::at_most(4).with_max(3);

#[cfg(case_longer_than_its_type)]
const MORE: Length = Length::at_most(4).with_max(5);

const SAME: Length = Length::exactly(32).with_max(32);

#[cfg(case_longer_than_its_one_length)]
const OVER: Length = Length::exactly(32).with_max(33);

#[cfg(case_cut_short)]
const CUT: Length = Length::exactly(32).with_max(20);

const NUMBERED: EnumMeta = EnumMeta::by_number(
  "state",
  &[
    EnumValue::new("a").with_number(1),
    EnumValue::new("b").with_number(2),
  ],
);

#[cfg(case_a_value_without_its_number)]
const HALF: EnumMeta = EnumMeta::by_number(
  "state",
  &[EnumValue::new("a").with_number(1), EnumValue::new("b")],
);

fn numbered<T: UnknownNumber>() {}

fn held<T: Unknown>() {}

fn catch_alls() {
  numbered::<u32>();
  held::<u32>();
  held::<String>();
  #[cfg(case_a_name_under_a_number)]
  numbered::<String>();
  #[cfg(case_a_catch_all_of_a_float)]
  held::<f32>();
}

struct Mask(u64);

impl Scalar for Mask {
  type Value = Self;
  type Kind = kind::Number;
  type Ops = ops::Flags;
  const HOLDS: Holds = Holds::flags(7);

  fn lower(v: &Self) -> Number<'_> {
    Number::int(v.0 as i128)
  }
}

struct Secret(String);

impl Scalar for Secret {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Opaque;

  fn lower(v: &Self) -> &str {
    &v.0
  }
}

#[cfg(case_text_on_a_number)]
struct Wrong(u64);

#[cfg(case_text_on_a_number)]
impl Scalar for Wrong {
  type Value = Self;
  type Kind = kind::Number;
  type Ops = ops::Textual;

  fn lower(v: &Self) -> Number<'_> {
    Number::int(v.0 as i128)
  }
}

#[cfg(case_flags_on_text)]
struct Wrong(String);

#[cfg(case_flags_on_text)]
impl Scalar for Wrong {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Flags;

  fn lower(v: &Self) -> &str {
    &v.0
  }
}

#[cfg(case_lower_that_makes)]
struct Version(u8, u8);

#[cfg(case_lower_that_makes)]
impl Scalar for Version {
  type Value = Self;
  type Kind = kind::Text;
  type Ops = ops::Equal;

  fn lower(v: &Self) -> &str {
    &format!("{}.{}", v.0, v.1)
  }
}

fn eq<S: Scalar<Ops: ops::HasEq>>() {}

fn ord<S: Scalar<Ops: ops::HasOrd>>() {}

fn text<S: Scalar<Ops: ops::HasText>>() {}

fn bits<S: Scalar<Ops: ops::HasBits>>() {}

fn regex<O: ops::HasRegex>() {}

fn operators() {
  eq::<Mask>();
  ord::<i64>();
  text::<String>();
  bits::<Mask>();
  regex::<ops::Ops<true, true, true, false, true>>();
  #[cfg(case_no_equality)]
  eq::<Secret>();
  #[cfg(case_no_order)]
  ord::<Mask>();
  #[cfg(case_no_text)]
  text::<i64>();
  #[cfg(case_no_bits)]
  bits::<i64>();
  #[cfg(case_no_regex)]
  regex::<<String as Scalar>::Ops>();
}

#[cfg(case_a_kind_of_ones_own)]
enum Mine {}

#[cfg(case_a_kind_of_ones_own)]
impl Kind for Mine {
  type Ref<'a> = bool;
  const NAME: KindName = KindName::Bool;
}

fn scalar<S: Scalar>() {}

fn lifted<S: Lift>() {}

fn types() {
  scalar::<u64>();
  scalar::<&str>();
  lifted::<String>();
  #[cfg(case_a_width_that_the_platform_decides)]
  scalar::<usize>();
  #[cfg(case_a_text_that_nobody_owns)]
  lifted::<&str>();
}

struct Wide([u64; 4]);

impl Limbs for Wide {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    4
  }

  fn limb(&self, i: usize) -> u64 {
    self.0[i]
  }
}

#[cfg(case_limbs_of_one_thread)]
struct Lazy(Cell<u64>);

#[cfg(case_limbs_of_one_thread)]
impl Limbs for Lazy {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    1
  }

  fn limb(&self, _: usize) -> u64 {
    self.0.get()
  }
}

fn reason(why: BadValue) -> u8 {
  match why {
    BadValue::Kind(_) | BadValue::Unknown(_) | BadValue::Form(_) => 1,
    BadValue::Range | BadValue::Finer => 2,
    #[cfg(not(case_every_reason_is_known))]
    _ => 0,
  }
}

fn kinds(k: KindName) -> u8 {
  match k {
    KindName::Bool | KindName::Number | KindName::Float => 1,
    KindName::Text | KindName::Bytes | KindName::Time => 2,
    #[cfg(not(case_every_kind_is_known))]
    _ => 0,
  }
}

struct Counted;

thread_local! { static BLOCKS: Cell<usize> = const { Cell::new(0) }; }

// SAFETY: every call goes on to the system's allocator unchanged
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counted {
  unsafe fn alloc(&self, l: Layout) -> *mut u8 {
    let _ = BLOCKS.try_with(|n| n.set(n.get() + 1));
    unsafe { System.alloc(l) }
  }

  unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
    unsafe { System.dealloc(p, l) }
  }
}

#[global_allocator]
static COUNTED: Counted = Counted;

fn blocks(f: impl FnOnce()) -> usize {
  let before = BLOCKS.get();
  f();
  BLOCKS.get() - before
}

#[test]
fn a_row_costs_no_allocation() {
  assert!(blocks(|| drop(Box::new(1))) == 1);
  let (a, b) = (Wide([1, 2, 3, 4]), Wide([0, 2, 3, 4]));
  let (of, ends) = (Holds::decimal(77, 8), Holds::unsigned(256));
  let (mut cell, mut wide) = ([0; 35], [0; 32]);
  let n = blocks(|| {
    let (x, y) = (Number::wide(&a), Number::wide(&b));
    // the same scale, two scales, and scales that no number of 128 bits reaches
    assert!(
      x > y
        && x.over(8) > y.over(9)
        && x.over(400) < y.over(3)
        && Number::int(1).over(1) < x.over(59)
    );
    stored::write(x, ends, &mut wide).unwrap();
    assert!(stored::read(&wide, ends).unwrap() == x);
    // a coefficient above 128 bits, whose digits are counted
    stored::write(y.over(8), of, &mut cell).unwrap();
    assert!(stored::read(&cell, of).unwrap() == y.over(8));
    cell[2] = 0xFF;
    assert_eq!(stored::read(&cell, of), Err(stored::StoredError::Range));
    assert!(
      i64::read(ValueRef::Text("-12.0")) == Ok(-12)
        && u128::lift(ValueRef::Number(Number::wide(&u128::MAX))) == Ok(u128::MAX)
        && x.integer().is_none()
    );
  });
  assert_eq!(n, 0);
}

#[test]
fn a_short_operand_is_kept_without_a_heap() {
  // packvec keeps the bytes in place: 16 for each number of 128 bits, 25 here for the wide one
  let wide = Wide([1, 2, u64::MAX, 0]);
  let n = blocks(|| {
    assert!(matches!(
      Number::int(642_505).over(1).fit(Holds::decimal(18, 8)),
      Ok(Fit::Exact(_))
    ));
    assert!(matches!(
      Number::int(5).over(9).fit(Holds::decimal(18, 8)),
      Ok(Fit::Between(_))
    ));
    assert!(matches!(
      Number::wide(&wide).fit(Holds::unsigned(256)),
      Ok(Fit::Exact(_))
    ));
  });
  assert_eq!(n, 0);
}

#[test]
fn a_needle_that_is_too_long_is_not_copied() {
  let title = Path::<(), String>::new(0);
  let cap = Limit::OperandBytes.cap() as usize;
  let asked = |n: usize| {
    let needle = "a".repeat(n);
    let of = title.ascii_ci();
    let mut out = [const { None }; 6];
    let n = blocks(|| {
      out = [
        title.starts_with(&needle),
        title.ends_with(&needle),
        title.contains(&needle),
        of.starts_with(&needle),
        of.ends_with(&needle),
        of.contains(&needle),
      ]
      .map(Some)
    });
    (n, out.map(|f| format!("{f:?}")))
  };
  assert!(asked(cap).0 >= 6);
  let too_long = "Some([too many bytes in an operand])";
  assert_eq!(asked(cap + 1), (0, [too_long; 6].map(String::from)));
}

#[test]
fn a_small_stack_is_enough_for_the_largest_scale() {
  let n = std::thread::Builder::new()
    .stack_size(1 << 20)
    .spawn(|| {
      // a coefficient of 70,000 digits against whole numbers, at the largest scale of a column
      let long = NumberBuf::parse(&"9".repeat(70_000), 70_000).unwrap();
      let long = long.as_number().over(65_535);
      let one = NumberBuf::parse(&"9".repeat(4_465), 70_000).unwrap();
      (
        long > one.as_number(),
        long
          < NumberBuf::parse(&format!("1{}", "0".repeat(4_465)), 70_000)
            .unwrap()
            .as_number(),
      )
    })
    .unwrap()
    .join()
    .unwrap();
  assert_eq!(n, (true, true));
}

/// A number whose limbs are all the same but for the top one, which is 1.
struct Long(usize, u64);

impl Limbs for Long {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    self.0
  }

  fn limb(&self, i: usize) -> u64 {
    if i + 1 == self.0 { 1 } else { self.1 }
  }
}

/// The size of a number decides, or its last bits do, wherever they can. Else it is divided.
#[test]
fn a_number_of_32_mib_does_not_reach_the_stack() {
  let body = || {
    let (odd, even) = (Long(1 << 22, u64::MAX), Long(1 << 22, 0));
    let of = [&odd, &even].map(|n| Number::wide(n).over(65_535));
    assert_eq!(of.map(|n| n.integer()), [None, None]);
    let read = of.map(|n| u128::lift(ValueRef::Number(n)));
    assert_eq!(read, [Err(BadValue::Finer), Err(BadValue::Range)]);
    assert!(of.iter().all(|n| *n > Number::int(i128::MAX)));
    assert!(of.iter().all(|n| Number::int(1) < *n));
    let fit = of.map(|n| n.fit(Holds::signed(64)).unwrap());
    assert_eq!(fit, [Fit::Above, Fit::Above]);
    // 2^217728 over 10^65535, about 2^25
    let near = Long(3_403, 0);
    let fit = Number::wide(&near).over(65_535).fit(Holds::signed(64));
    assert!(matches!(fit, Ok(Fit::Between(_))), "{fit:?}");
  };
  let small = std::thread::Builder::new().stack_size(128 << 10);
  small.spawn(body).unwrap().join().unwrap()
}

/// A scale is counted in 16 bits, and the digits of a whole number are not.
#[test]
fn digits_after_the_point_are_no_more_than_a_scale_counts() {
  let read = |whole: usize, part: usize| {
    let text = format!("{}.{}", "1".repeat(whole), "1".repeat(part));
    NumberBuf::parse(&text, u32::MAX).map(|n| n.as_number().scale())
  };
  assert_eq!(read(1, 65_535), Ok(65_535));
  assert_eq!(read(1, 65_536), Err(BadNumber::Digits));
  assert_eq!(read(65_536, 1), Ok(1));
}

/// A type may state more digits than a scale counts.
#[test]
fn a_coefficient_is_held_to_its_digits_however_many() {
  let of = Holds::decimal(65_551, 0);
  let mut out = vec![0; stored::len(of).unwrap()];
  let mut write = |text: &str| {
    let n = NumberBuf::parse(text, 70_000).unwrap();
    stored::write(n.as_number(), of, &mut out).map(drop)
  };
  assert_eq!(write(&"9".repeat(65_551)), Ok(()));
  assert_eq!(
    write(&format!("1{}", "0".repeat(65_551))),
    Err(stored::StoredError::Range)
  );
}

/// A power of ten and its neighbours, where only the whole division can tell them apart.
#[test]
fn a_number_beside_a_power_of_ten_is_told_from_it() {
  let body = || {
    let one = Number::int(1);
    for k in [19, 152, 153, 2_432, 2_433, 65_535] {
      let zeros = "0".repeat(k - 1);
      let texts = [
        "9".repeat(k),
        format!("1{zeros}0"),
        format!("1{zeros}1"),
        format!("11{zeros}"),
      ];
      let of = texts.map(|text| NumberBuf::parse(&text, 70_000).unwrap());
      let of = of.each_ref().map(|n| n.as_number().over(k as u16));
      let order = [
        Ordering::Less,
        Ordering::Equal,
        Ordering::Greater,
        Ordering::Greater,
      ];
      assert_eq!(of.map(|n| n.cmp(&one)), order, "{k}");
      assert_eq!(of.map(|n| n.integer()), [None, Some(1), None, None], "{k}");
      let is_one = |n: Number<'_>| match n.fit(Holds::unsigned(8)).unwrap() {
        Fit::Exact(n) => (true, n.as_number().integer()),
        Fit::Between(n) => (false, n.as_number().integer()),
        _ => unreachable!(),
      };
      let fits = [
        (false, Some(0)),
        (true, Some(1)),
        (false, Some(1)),
        (false, Some(1)),
      ];
      assert_eq!(of.map(is_one), fits, "{k}");
    }
  };
  let small = std::thread::Builder::new().stack_size(128 << 10);
  small.spawn(body).unwrap().join().unwrap()
}

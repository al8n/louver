use crate::{fixture::*, *};
use std::vec;

#[test]
fn a_number_has_one_answer_in_every_storage() {
  fn compared(a: &Dec, b: &Dec) {
    let want = a.cmp(b);
    stored_as(a, &mut |how, x| {
      stored_as(b, &mut |its, y| {
        assert_eq!(
          (x.cmp(&y), y.cmp(&x), x == y),
          (want, want.reverse(), want.is_eq()),
          "{} as {how}, {} as {its}",
          a.text(),
          b.text()
        );
      })
    });
  }
  let mut rng = Rng(11);
  for round in 0..1500 {
    let (most, scales) = if round % 3 == 0 { (3, 3) } else { (79, 40) };
    let a = rng.dec(most, scales);
    // the same, one more, the same or a hundredth more at a finer scale, any other
    let finer = |last| Dec {
      digits: a.digits.iter().copied().chain([0, last]).collect(),
      scale: a.scale + 2,
      ..a.clone()
    };
    let b = match rng.below(5) {
      0 => a.clone(),
      1 => a.up(),
      2 => finer(0),
      3 => finer(1),
      _ => rng.dec(most, scales),
    };
    compared(&a, &b);
    stored_as(&a, &mut |how, x| {
      assert_eq!(Dec::read(&x), a, "{how}");
      heap! { assert_eq!(Dec::read(&NumberBuf::try_from(x).unwrap().as_number()), a, "{how}") }
    });
  }
  // below zero and nothing but zeros in its limbs: the size has one limb more than was lent
  for bits in [65, 129, 193, 257] {
    let low = Dec::ends(true, bits).0;
    for b in [
      "-1",
      "0",
      "-0.1",
      "-18446744073709551616",
      "-340282366920938463463374607431768211456",
    ]
    .map(Dec::new)
    .into_iter()
    .chain([low.clone(), low.up()])
    {
      for scale in [0, 1, 19, 40] {
        compared(
          &Dec {
            scale,
            ..low.clone()
          },
          &b,
        )
      }
    }
    assert_eq!(
      Number::wide(&Trimmed::new(&low)).integer(),
      if bits == 65 { Some(-(1 << 64)) } else { None }
    );
  }
  assert_eq!(
    (
      [0, -1].map(|v| Number::wide(&Trimmed {
        negative: v < 0,
        limbs: vec![]
      }) == Number::int(v)),
      Number::wide(&Uint([u64::MAX; 2])).coefficient(),
      Number::wide(&Int([u64::MAX; 9])).coefficient()
    ),
    ([true; 2], None, Some(-1))
  );
}

#[test]
fn numbers_of_two_scales_compare_by_value() {
  for (sa, sb) in (0..4u16).flat_map(|a| (0..6u16).map(move |b| (a, b))) {
    for a in -40i128..=40 {
      for b in -1300i128..=1300 {
        let want = (a * 10i128.pow(sb.into())).cmp(&(b * 10i128.pow(sa.into())));
        assert_eq!(
          Number::int(a).over(sa).cmp(&Number::int(b).over(sb)),
          want,
          "{a}@{sa} {b}@{sb}"
        );
      }
    }
  }
  // no multiplication can overflow: a sign decides, or a size that the scale swallows
  let scales = [0, 28, 38, 39, 400, u16::MAX];
  for x in [i128::MIN, -1, 0, 1, i128::MAX] {
    for y in [i128::MIN, -1, 0, 1, i128::MAX] {
      for (i, &s) in scales.iter().enumerate() {
        for (j, &t) in scales.iter().enumerate() {
          // the size as a power of ten, near enough: MIN and MAX are 1.7e38
          let size = |v: i128, s: u16| {
            if v == 0 {
              i64::MIN
            } else {
              (if v.unsigned_abs() > 1 { 38 } else { 0 }) - s as i64
            }
          };
          let want = x
            .signum()
            .cmp(&y.signum())
            .then_with(|| {
              let c = size(x, s).cmp(&size(y, t));
              if x < 0 { c.reverse() } else { c }
            })
            .then_with(|| x.cmp(&y));
          assert_eq!(
            Number::int(x).over(s).cmp(&Number::int(y).over(t)),
            want,
            "{x}@{s} {y}@{t} {i}{j}"
          );
        }
      }
    }
  }
}

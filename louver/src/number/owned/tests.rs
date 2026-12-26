use crate::{fixture::*, *};
use std::{alloc::Global, format};

#[test]
fn an_operand_is_fitted_and_never_rounded() {
  // every operand near a small type, under every operator, against every value that the type's
  // column can have
  let mut n = 0;
  let types = (0..=6)
    .flat_map(|b| {
      [
        (Holds::unsigned(b), 0, (1i128 << b) - 1),
        (
          Holds::signed(b),
          if b == 0 { 0 } else { -(1 << (b - 1)) },
          if b == 0 { 0 } else { (1 << (b - 1)) - 1 },
        ),
      ]
    })
    .chain((0..=2).map(|s| (Holds::decimal(2, s), -128, 127)))
    .chain([(Holds::flags(5), 0, 200)]);
  for (of, lo, hi) in types {
    let s = of.scale();
    for t in 0..4u16 {
      for v in -150i128..=150 {
        let fit = Number::int(v).over(t).fit(of).unwrap();
        for x in lo..=hi {
          // x / 10^s against v / 10^t
          let want = (x * 10i128.pow(t.into())).cmp(&(v * 10i128.pow(s.into())));
          let at = |b: &NumberBuf| {
            assert_eq!(b.as_number().scale(), s);
            x.cmp(&b.as_number().coefficient().unwrap())
          };
          let (eq, lt, le, gt, ge) = match &fit {
            Fit::Exact(b) => {
              let c = at(b);
              (c.is_eq(), c.is_lt(), c.is_le(), c.is_gt(), c.is_ge())
            }
            Fit::Between(b) => {
              let c = at(b);
              (false, c.is_le(), c.is_le(), c.is_gt(), c.is_gt())
            }
            Fit::Above => (false, true, true, false, false),
            Fit::Below => (false, false, false, true, true),
          };
          assert_eq!(
            (eq, lt, le, gt, ge),
            (
              want.is_eq(),
              want.is_lt(),
              want.is_le(),
              want.is_gt(),
              want.is_ge()
            ),
            "{x} of {of:?} against {v}@{t}: {fit:?}"
          );
          n += 5;
        }
      }
    }
  }
  assert_eq!(n, 7_362_460, "the answers that were compared");
}

#[test]
fn a_wide_operand_is_fitted_like_a_narrow_one() {
  let mut rng = Rng(13);
  let types = [
    (Holds::unsigned(64), false, 64, 0),
    (Holds::signed(65), true, 65, 0),
    (Holds::unsigned(256), false, 256, 0),
    (Holds::decimal(18, 8), true, 64, 8),
    (Holds::decimal(38, 10), true, 128, 10),
    (Holds::decimal(39, 0), true, 136, 0),
    (Holds::decimal_i128(28), true, 128, 28),
    (Holds::decimal(20, 300), true, 72, 300),
    (Holds::signed(257), true, 257, 0),
  ];
  let mut seen = [0; 4];
  for round in 0..4000 {
    let (of, signed, bits, to) = types[round % types.len()];
    let (lo, hi) = Dec::ends(signed, bits);
    let v = match rng.below(6) {
      // near an end of the type
      0 | 1 => {
        let e = if rng.below(2) == 0 { &lo } else { &hi };
        let mut d = Dec {
          scale: to,
          ..e.clone()
        };
        if rng.below(2) == 0 {
          d.digits.push(rng.below(3) as u8);
          d.scale += 1
        }
        if rng.below(2) == 0 {
          d = d.up()
        }
        d
      }
      // below zero, and nothing but zeros in its limbs
      2 => Dec {
        scale: rng.below(60) as usize,
        ..Dec::ends(true, [65, 129, 193, 257][rng.below(4) as usize]).0
      },
      _ => rng.dec(80, 60),
    };
    // the floor at the type's scale, by the digits
    let (mut digits, mut cut) = (v.digits.clone(), false);
    if v.scale <= to {
      digits.extend(core::iter::repeat_n(0, to - v.scale))
    } else {
      for _ in 0..v.scale - to {
        cut |= digits.pop().unwrap_or(0) > 0
      }
    }
    let mut floor = Dec::of(v.negative, digits, 0);
    if cut && v.negative {
      floor = Dec {
        negative: true,
        ..floor.up()
      }
    }
    let want = if floor.cmp(&hi).is_gt() || (floor.cmp(&hi).is_eq() && cut) {
      Fit::Above
    } else if floor.cmp(&lo).is_lt() {
      Fit::Below
    } else if cut {
      Fit::Between(floor.clone())
    } else {
      Fit::Exact(floor.clone())
    };
    seen[match want {
      Fit::Exact(_) => 0,
      Fit::Between(_) => 1,
      Fit::Above => 2,
      Fit::Below => 3,
    }] += 1;
    stored_as(&v, &mut |how, n| {
      let got = match n.fit(of).unwrap() {
        Fit::Exact(b) => Fit::Exact(Dec {
          scale: 0,
          ..Dec::read(&b.as_number())
        }),
        Fit::Between(b) => Fit::Between(Dec {
          scale: 0,
          ..Dec::read(&b.as_number())
        }),
        Fit::Above => Fit::Above,
        Fit::Below => Fit::Below,
      };
      assert_eq!(got, want, "{} as {how} in {of:?}", v.text());
    });
  }
  assert!(seen.iter().all(|n| *n > 200), "{seen:?}");
}

#[test]
fn a_decimal_is_fitted_at_the_ends_of_its_bytes() {
  let of = Holds::decimal(20, 8);
  let fit = |text: &str| match NumberBuf::parse(text, 99)
    .unwrap()
    .as_number()
    .over(8)
    .fit(of)
    .unwrap()
  {
    Fit::Exact(b) => format!(
      "exact {}",
      Dec {
        scale: 0,
        ..Dec::read(&b.as_number())
      }
      .text()
    ),
    other => format!("{other:?}"),
  };
  // 10^20 has 21 digits, and lies within the nine bytes: another writer may have put it there. 2^71
  // does not
  assert_eq!(
    [
      fit("100000000000000000000"),
      fit("2361183241434822606847"),
      fit("2361183241434822606848"),
      fit("-2361183241434822606848"),
      fit("-2361183241434822606849")
    ],
    [
      "exact 100000000000000000000",
      "exact 2361183241434822606847",
      "Above",
      "exact -2361183241434822606848",
      "Below"
    ]
  );
  // the two numbers of the documentation, end to end
  let price = Holds::decimal(18, 8);
  let at = |text: &str, of| {
    NumberBuf::parse(text, 99)
      .unwrap()
      .as_number()
      .fit(of)
      .unwrap()
  };
  assert_eq!(
    at("64250.5", price),
    Fit::Exact(NumberBuf::parse("64250.50000000", 99).unwrap())
  );
  assert_eq!(
    [at("0.000000005", price), at("-0.000000005", price)],
    [
      Fit::Between(NumberBuf::parse("0", 9).unwrap()),
      Fit::Between(NumberBuf::parse("-0.00000001", 9).unwrap())
    ]
  );
  let amount = Holds::unsigned(256);
  let top = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
  assert_eq!(
    [
      at(top, amount),
      at(&top.replace("935", "936"), amount),
      at("-1", amount),
      at("-0.5", amount),
      at("0.5", Holds::unsigned(0))
    ],
    [
      Fit::Exact(NumberBuf::parse(top, 99).unwrap()),
      Fit::Above,
      Fit::Below,
      Fit::Below,
      Fit::Above
    ]
  );
  // a type that does not say what it holds takes a number as it is
  assert_eq!(
    at("0.33", Holds::UNSTATED),
    Fit::Exact(NumberBuf::parse("0.33", 9).unwrap())
  );
  // the largest scale costs nothing
  assert_eq!(
    [
      Number::int(1).over(u16::MAX).fit(price).unwrap(),
      Number::int(-1).over(u16::MAX).fit(price).unwrap(),
      Number::int(7).fit(Holds::decimal(20, 65_535)).unwrap()
    ],
    [
      Fit::Between(NumberBuf::parse("0", 9).unwrap()),
      Fit::Between(NumberBuf::parse("-0.00000001", 9).unwrap()),
      Fit::Above
    ]
  );
}

#[test]
fn an_instant_is_fitted_to_the_unit_of_its_column() {
  // nanoseconds are a number of scale 9, and a column of 64 bits holds one of scale 0, 3, 6 or 9
  let fit = |nanos: i128, scale| {
    Number::int(nanos)
      .over(9)
      .fit(Holds::decimal(18, scale))
      .unwrap()
  };
  let whole = |v: i128, scale| NumberBuf::try_from(Number::int(v).over(scale)).unwrap();
  assert_eq!(
    [fit(1_500, 6), fit(-1, 6), fit(1_000, 6), fit(1_500, 9)],
    [
      Fit::Between(whole(1, 6)),
      Fit::Between(whole(-1, 6)),
      Fit::Exact(whole(1, 6)),
      Fit::Exact(whole(1_500, 9))
    ]
  );
  let last = i64::MAX as i128;
  assert_eq!(
    [
      fit(last * 1_000, 6),
      fit(last * 1_000 + 1, 6),
      fit(-(last + 1) * 1_000, 6),
      fit(-(last + 1) * 1_000 - 1, 6),
      fit(i128::MAX, 0)
    ],
    [
      Fit::Exact(whole(last, 6)),
      Fit::Above,
      Fit::Exact(whole(-last - 1, 6)),
      Fit::Below,
      Fit::Above
    ]
  );
}

/// What is held against a limit is what is kept later.
#[test]
fn a_number_is_measured_as_it_is_kept() {
  let (mut rng, mut seen) = (Rng(29), 0);
  let mut check = |d: &Dec| {
    stored_as(d, &mut |how, n| {
      let kept = NumberBuf::try_from(n).unwrap();
      assert_eq!(n.len(), kept.be.len(), "{} as {how}", d.text());
      seen += 1
    })
  };
  // around each place where one byte more is needed
  for bits in (1..=257).step_by(8).chain([64, 65, 128, 256]) {
    let (lo, hi) = Dec::ends(true, bits);
    for end in [lo, hi] {
      check(&end);
      check(&end.up())
    }
  }
  for _ in 0..2000 {
    check(&rng.dec(80, 3))
  }
  assert!(seen > 5_000, "{seen}");
}

#[test]
fn a_text_is_read_as_it_is_written() {
  let read = |t: &str| {
    NumberBuf::parse(t, 2466).map(|n| (n.as_number().coefficient().unwrap(), n.as_number().scale()))
  };
  assert_eq!(
    [
      read("0"),
      read("-0.0"),
      read("1.50"),
      read("007"),
      read("-12.345"),
      read("0.000")
    ],
    [
      Ok((0, 0)),
      Ok((0, 1)),
      Ok((150, 2)),
      Ok((7, 0)),
      Ok((-12345, 3)),
      Ok((0, 3))
    ]
  );
  for bad in [
    "",
    "-",
    ".",
    "1.",
    ".5",
    "1e3",
    "٣",
    "+1",
    "0x1",
    "1.2.3",
    " 1",
    "1 ",
    "--1",
    "1,5",
    "NaN",
    "\u{2212}1",
    "1\0",
  ] {
    assert_eq!(read(bad), Err(BadNumber::Form), "{bad:?}");
  }
  // an integer reads its text without a heap, by a grammar of its own: the two take the same texts
  for t in [
    "0", "-0.0", "1.50", "007", "-12.345", "0.000", "", "-", "-.", ".", "1.", ".5", "-1.", "-.5",
    "1e3", "٣", "+1", "0x1", "1.2.3", " 1", "1 ", "--1", "1,5", "NaN", "1\0",
  ] {
    let form = BadValue::Form("a plain decimal number");
    assert_eq!(
      i128::read(ValueRef::Text(t)).err() == Some(form),
      read(t).is_err(),
      "{t:?}"
    );
  }
  assert_eq!(
    [
      NumberBuf::parse(&"9".repeat(2467), 2466).err(),
      NumberBuf::parse(&"x".repeat(2467), 2466).err(),
      NumberBuf::parse("12.34", 3).err(),
      NumberBuf::parse("-1", 0).err()
    ],
    [Some(BadNumber::Digits); 4]
  );
  assert_eq!(
    Dec::read(
      &NumberBuf::parse(&"9".repeat(2466), 2466)
        .unwrap()
        .as_number()
    )
    .text(),
    "9".repeat(2466)
  );
}

/// As many limbs as it says, each the same, and none of them kept.
struct Said(usize, u64);

impl Limbs for Said {
  fn negative(&self) -> bool {
    false
  }

  fn limbs(&self) -> usize {
    self.0
  }

  fn limb(&self, _: usize) -> u64 {
    self.1
  }
}

/// It never becomes a shorter one, and nothing is counted past the end of a `usize`.
#[test]
fn a_number_that_no_memory_holds_has_a_size_nevertheless() {
  for limbs in [
    usize::MAX / 8,
    usize::MAX / 8 + 2,
    usize::MAX / 2 + 1,
    usize::MAX,
  ] {
    let of = Said(limbs, u64::MAX);
    let n = Number::wide(&of);
    assert!(n.len() > usize::MAX / 2, "{limbs}");
    assert!(matches!(NumberBuf::copy_in(n, Global), Err(OutOfMemory)));
    assert!(n > Number::int(1) && n.over(1) > Number::int(1));
    for holds in [Holds::signed(8), Holds::decimal(20, 8)] {
      assert!(matches!(n.over(1).fit(holds), Ok(Fit::Above)));
      assert!(matches!(n.over(20).fit(holds), Ok(Fit::Above)))
    }
  }
}

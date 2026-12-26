use crate::{fixture::*, stored::StoredError, *};
use std::{vec, vec::Vec};

const VECTORS: &str = include_str!("../stored_vectors.txt");

fn holds(word: &str) -> Holds {
  let (name, args) = word.trim_end_matches(')').split_once('(').unwrap();
  let a: Vec<u32> = args.split(',').map(|n| n.parse().unwrap()).collect();
  match (name, &*a) {
    ("unsigned", [n]) => Holds::unsigned(*n),
    ("signed", [n]) => Holds::signed(*n),
    ("decimal", [p, s]) => Holds::decimal(*p, u16::try_from(*s).unwrap()),
    ("decimal_i128", [s]) => Holds::decimal_i128(u16::try_from(*s).unwrap()),
    _ => panic!("{word}"),
  }
}

#[test]
fn every_vector_is_written_and_read() {
  let mut n = 0;
  for line in VECTORS.lines() {
    let mut w = line.split_whitespace();
    let (of, value) = (holds(w.next().unwrap()), Dec::new(w.next().unwrap()));
    let bytes: Vec<u8> = w.map(|h| u8::from_str_radix(h, 16).unwrap()).collect();
    assert_eq!(stored::len(of), Some(bytes.len()), "{line}");
    let read = stored::read(&bytes, of).unwrap();
    assert_eq!(
      Dec::read(&read),
      Dec {
        scale: of.scale() as usize,
        ..value.clone()
      },
      "{line}"
    );
    stored_as(
      &Dec {
        scale: of.scale() as usize,
        ..value
      },
      &mut |how, v| {
        let mut out = [0xAA; 40];
        assert_eq!(
          stored::write(v, of, &mut out),
          Ok(bytes.len()),
          "{line} from {how}"
        );
        assert_eq!(
          (&out[..bytes.len()], &out[bytes.len()..]),
          (&*bytes, &[0xAA; 40][bytes.len()..]),
          "{line} from {how}"
        );
      },
    );
    n += 1;
  }
  assert_eq!(n, 45);
}

#[test]
fn a_coefficient_has_the_fewest_whole_bytes() {
  let table = [
    (2, 1),
    (4, 2),
    (6, 3),
    (9, 4),
    (11, 5),
    (14, 6),
    (16, 7),
    (18, 8),
    (21, 9),
    (23, 10),
    (26, 11),
    (28, 12),
    (31, 13),
    (33, 14),
    (35, 15),
    (38, 16),
    (40, 17),
    (43, 18),
    (45, 19),
    (47, 20),
    (50, 21),
    (52, 22),
    (55, 23),
    (57, 24),
    (59, 25),
    (62, 26),
    (64, 27),
    (67, 28),
    (69, 29),
    (71, 30),
    (74, 31),
    (76, 32),
    (79, 33),
  ];
  for p in 0..=79 {
    let bytes = table.iter().find(|t| p <= t.0).unwrap().1;
    assert_eq!(
      (
        Holds::decimal(p, 0).bits(),
        stored::len(Holds::decimal(p, 7))
      ),
      (Some(8 * bytes), Some(bytes as usize + 2)),
      "{p}"
    );
  }
  heap! { for p in (80..2467).step_by(7) {
    let nines = NumberBuf::parse(&"9".repeat(p as usize), 2466).unwrap();
    let bits = Holds::decimal(p, 0).bits().unwrap();
    assert!(nines.as_number().is_within(true, bits, None) && !nines.as_number().is_within(true, bits - 8, None), "{p}");
  } }
  // where log2 10 with 32 bits after the point first gives another bit, and another byte; and the
  // last count whose bits can be counted
  assert_eq!(crate::holds::log2_of_power(272_331), 904_664);
  assert_eq!(
    [761_726, 1_292_913_983].map(|p| Holds::decimal(p, 0).bits().unwrap()),
    [2_530_408, 4_294_967_288]
  );
  assert!(std::panic::catch_unwind(|| Holds::decimal(1_292_913_984, 0)).is_err());
}

#[test]
fn bytes_sort_like_the_numbers() {
  let mut rng = Rng(7);
  for bits in [1, 7, 8, 65, 71, 127, 128, 129, 200, 256, 260] {
    for signed in [false, true] {
      let (of, (lo, hi)) = (
        if signed {
          Holds::signed(bits)
        } else {
          Holds::unsigned(bits)
        },
        Dec::ends(signed, bits),
      );
      let mut all: Vec<Dec> = [
        "0",
        "1",
        "255",
        "256",
        "9223372036854775808",
        "-1",
        "-255",
        "-256",
        "-257",
      ]
      .map(Dec::new)
      .into();
      all.extend((0..40).map(|_| rng.dec(bits as u64 * 3 / 10, 1)));
      all.retain(|d| d.cmp(&lo).is_ge() && d.cmp(&hi).is_le());
      all.extend([lo, hi]);
      let written: Vec<(Dec, Vec<u8>)> = all
        .into_iter()
        .map(|d| {
          let mut out = vec![0; stored::len(of).unwrap()];
          let n = Int::<5>(limbs(&d));
          stored::write(Number::wide(&n), of, &mut out).unwrap();
          (d, out)
        })
        .collect();
      for a in &written {
        for b in &written {
          assert_eq!(a.1.cmp(&b.1), a.0.cmp(&b.0), "{of:?} {a:?} {b:?}")
        }
      }
    }
  }
  // the coefficients of one type share their scale, so whole cells sort too
  let of = Holds::decimal(18, 8);
  let cell = |v: i128| {
    let mut out = [0; 10];
    stored::write(Number::int(v).over(8), of, &mut out).unwrap();
    out
  };
  let v = [
    -999_999_999_999_999_999,
    -150_000_000,
    -1,
    0,
    1,
    150_000_000,
    999_999_999_999_999_999,
  ];
  assert!(v.map(cell).is_sorted() && v.is_sorted());
}

#[test]
fn reading_refuses_what_writing_never_made() {
  // every coefficient of a few digits, read as every other type of a few digits
  let types: Vec<(u32, u16)> = (1..=4).flat_map(|p| [0, 2, 300].map(|s| (p, s))).collect();
  for &(p, s) in &types {
    let of = Holds::decimal(p, s);
    let (most, width) = (10i128.pow(p) - 1, stored::len(of).unwrap());
    let end = 1i128 << (8 * (width - 2) - 1);
    for v in -end..end {
      let mut out = [0xAA; 4];
      let wrote = stored::write(Number::int(v).over(s), of, &mut out);
      assert_eq!(
        wrote,
        if v.abs() <= most {
          Ok(width)
        } else {
          Err(StoredError::Range)
        },
        "{v} in {of:?}"
      );
      assert!(
        wrote.is_ok() || out == [0xAA; 4],
        "nothing is written on an error"
      );
      // what another writer put beyond the digits
      out[..2].copy_from_slice(&s.to_be_bytes());
      let body = ((v as i16) as u16 ^ if width == 3 { 0x80 } else { 0x8000 }).to_be_bytes();
      out[2..width].copy_from_slice(&body[4 - width..]);
      for &(q, t) in &types {
        let want = if stored::len(Holds::decimal(q, t)) != Some(width) {
          Err(StoredError::Length)
        } else if t != s {
          Err(StoredError::Scale)
        } else if v.abs() >= 10i128.pow(q) {
          Err(StoredError::Range)
        } else {
          Ok((Some(v), s))
        };
        assert_eq!(
          stored::read(&out[..width], Holds::decimal(q, t)).map(|n| (n.coefficient(), n.scale())),
          want,
          "{v} of {of:?} as {q},{t}"
        );
      }
    }
  }
  // beyond an integer's bits, which are no whole bytes
  assert_eq!(
    stored::read(&[0x7F], Holds::unsigned(7)).unwrap().integer(),
    Some(127)
  );
  assert_eq!(
    [&[0x80u8][..], &[], &[0, 0]].map(|b| stored::read(b, Holds::unsigned(7)).err()),
    [
      Some(StoredError::Range),
      Some(StoredError::Length),
      Some(StoredError::Length)
    ]
  );
  assert_eq!(
    [0x7Fu8, 0x80, 0x7E, 0x81]
      .map(|b| stored::read(&[b], Holds::signed(1)).map(|n| n.coefficient())),
    [
      Ok(Some(-1)),
      Ok(Some(0)),
      Err(StoredError::Range),
      Err(StoredError::Range)
    ]
  );
  assert_eq!(
    [Holds::unsigned(0), Holds::signed(0)]
      .map(|h| (stored::len(h), stored::read(&[], h).unwrap().coefficient())),
    [(Some(0), Some(0)); 2]
  );
  // a 1.5 at scale 8 after its type went to scale 10, or got more digits; a text, and an integer,
  // in its place
  let cell = [0, 8, 0x80, 0, 0, 0, 0x08, 0xF0, 0xD1, 0x80];
  assert_eq!(
    stored::read(&cell, Holds::decimal(18, 8)).unwrap(),
    Number::int(15).over(1)
  );
  assert_eq!(
    [Holds::decimal(18, 10), Holds::decimal(30, 8)].map(|h| stored::read(&cell, h).err()),
    [Some(StoredError::Scale), Some(StoredError::Length)]
  );
  assert_eq!(
    [&b"5.0"[..], &5i64.to_be_bytes()].map(|b| stored::read(b, Holds::decimal(18, 8)).err()),
    [Some(StoredError::Length); 2]
  );
  // the first number beyond 20 digits, and beyond 39, where a coefficient is wider than 128 bits
  heap! {
    use std::format;
    let beyond = |digits: u32, scale: u16, text: &str| {
      let (of, n) = (Holds::decimal(digits, scale), NumberBuf::parse(text, 99).unwrap());
      stored::write(n.as_number().over(scale), of, &mut [0; 40])
    };
    let (nines, tens) = (format!("-{}", "9".repeat(39)), format!("-1{}", "0".repeat(39)));
    assert_eq!(beyond(20, 8, &"9".repeat(20)), Ok(11));
    assert_eq!(beyond(20, 8, "100000000000000000000"), Err(StoredError::Range));
    assert_eq!((beyond(39, 2, &nines), beyond(39, 2, &tens)), (Ok(19), Err(StoredError::Range)));
  }
  // no writer rounds, and none guesses
  let mut out = [0; 40];
  assert_eq!(
    stored::write(Number::int(15).over(1), Holds::decimal(18, 8), &mut out),
    Err(StoredError::Scale)
  );
  assert_eq!(
    stored::write(Number::int(1), Holds::signed(64), &mut out[..7]),
    Err(StoredError::Length)
  );
  assert_eq!(
    [Holds::UNSTATED, Holds::flags(7)].map(|h| (
      stored::len(h),
      stored::write(Number::int(1), h, &mut out).err(),
      stored::read(&[1], h).err()
    )),
    [(None, Some(StoredError::NoForm), Some(StoredError::NoForm)); 2]
  );
}

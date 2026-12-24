//! A model of the tests that are made of several, each against its plain meaning, over every small value:
//! (1) a compound value's `eq`, `ne`, `in` and `not in`, spread over its members, nulls included; (2) the three tests on ranges, as tests on `start` and
//! `end`, with instants and empty ranges; (3) flags under every mask, the empty one too; (4) null elements in a list; (5) decimals of two scales.
#![allow(clippy::all, unexpected_cfgs)]

// ------------------------------------------------------------------ the plan's two-valued tests on one member
type M = Option<u8>;

fn eq(x: M, v: u8) -> bool {
  x.is_some_and(|x| x == v)
} // x = ?

fn ne(x: M, v: u8) -> bool {
  x.is_some_and(|x| x != v)
} // x <> ?   (a null does not hold)

fn null(x: M) -> bool {
  x.is_none()
}

fn present(x: M) -> bool {
  x.is_some()
}

// (1) `a` is never null inside the value, so a null `a` column means that the whole value is null.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Tag {
  a: u8,
  b: M,
  c: M,
}

type Row = [M; 3];

fn store(t: Option<Tag>) -> Row {
  t.map_or([None; 3], |t| [Some(t.a), t.b, t.c])
}

/// One part equals the operand's part: a null operand part asks for a null column.
fn part_eq(x: M, v: M) -> bool {
  match v {
    Some(v) => eq(x, v),
    None => null(x),
  }
}

/// One part differs: a null column differs from a value, and has to be named.
fn part_ne(x: M, v: M) -> bool {
  match v {
    Some(v) => ne(x, v) || null(x),
    None => present(x),
  }
}

fn parts(t: &Tag) -> [M; 3] {
  [Some(t.a), t.b, t.c]
}

fn tag_eq(r: Row, t: &Tag) -> bool {
  (0..3).all(|i| part_eq(r[i], parts(t)[i]))
}

fn tag_ne(r: Row, t: &Tag) -> bool {
  present(r[0]) && (0..3).any(|i| part_ne(r[i], parts(t)[i]))
}

// (2) half-open ranges over small integers; an operand with equal ends is an instant
fn cells(s: i32, e: i32) -> std::collections::BTreeSet<i32> {
  // an instant, or an empty range, is the one cell at `s`
  if s == e {
    [2 * s].into()
  } else {
    (2 * s..2 * e).collect()
  }
}

fn overlaps(s: i32, e: i32, (a, b): (i32, i32)) -> bool {
  if a == b {
    s <= a && (e > a || s >= a)
  } else {
    s < b && (e > a || s >= a)
  }
}

fn encloses(s: i32, e: i32, (a, b): (i32, i32)) -> bool {
  if a == b {
    s <= a && (e > a || s >= a)
  } else {
    s <= a && e >= b
  }
}

fn enclosed_by(s: i32, e: i32, (a, b): (i32, i32)) -> bool {
  if a == b {
    s >= a && e <= a
  } else {
    s >= a && s < b && e <= b
  }
}

// (5) mantissa and scale; the integer parts first, then the fractions at one scale: nothing overflows up to scale 38
fn dec_cmp((m, s): (i128, u32), (n, t): (i128, u32)) -> std::cmp::Ordering {
  let ten = |k: u32| 10i128.pow(k);
  let (p, q) = (ten(s), ten(t));
  (m.div_euclid(p)).cmp(&n.div_euclid(q)).then_with(|| {
    let w = s.max(t);
    (m.rem_euclid(p) * ten(w - s)).cmp(&(n.rem_euclid(q) * ten(w - t)))
  })
}

#[test]
fn laws() {
  let ms: [M; 3] = [None, Some(0), Some(1)];
  let mut tags = Vec::new();
  for a in 0..2 {
    for b in ms {
      for c in ms {
        tags.push(Tag { a, b, c });
      }
    }
  }
  let rows: Vec<Option<Tag>> = std::iter::once(None)
    .chain(tags.iter().copied().map(Some))
    .collect();
  let mut n = 0u64;
  for row in &rows {
    let r = store(*row);
    for t in &tags {
      assert_eq!(tag_eq(r, t), *row == Some(*t));
      assert_eq!(tag_ne(r, t), row.is_some_and(|x| x != *t)); // a null value answers neither
      n += 2;
      for u in &tags {
        let list = [*t, *u];
        let isin = list.iter().any(|t| tag_eq(r, t));
        let notin = present(r[0])
          && list
            .iter()
            .all(|t| (0..3).any(|i| part_ne(r[i], parts(t)[i])));
        assert_eq!(isin, row.is_some_and(|x| list.contains(&x)));
        assert_eq!(notin, row.is_some_and(|x| !list.contains(&x)));
        n += 2;
      }
    }
  }
  // the two wrong spellings, to show that the test can see them
  let naive_ne = |r: Row, t: &Tag| (0..3).any(|i| parts(t)[i].is_some_and(|v| ne(r[i], v)));
  let per_part_in =
    |r: Row, l: &[Tag; 2]| (0..3).all(|i| l.iter().any(|t| part_eq(r[i], parts(t)[i])));
  let lost = tags
    .iter()
    .flat_map(|t| tags.iter().map(move |x| (t, x)))
    .filter(|(t, x)| x != t && !naive_ne(store(Some(**x)), t))
    .count();
  let extra = tags
    .iter()
    .filter(|x| {
      let l = [tags[0], tags[17]];
      per_part_in(store(Some(**x)), &l) && !l.contains(x)
    })
    .count();
  println!(
    "compound: {n} checks; without the null guard `ne` loses {lost} pairs, a list per part admits {extra} strangers"
  );

  let mut m = 0u64;
  for s in 0..6 {
    for e in s..6 {
      for a in 0..6 {
        for b in a..6 {
          let (row, x) = (cells(s, e), cells(a, b));
          assert_eq!(
            overlaps(s, e, (a, b)),
            !row.is_disjoint(&x),
            "[{s},{e}) overlaps [{a},{b})"
          );
          assert_eq!(
            encloses(s, e, (a, b)),
            row.is_superset(&x),
            "[{s},{e}) encloses [{a},{b})"
          );
          assert_eq!(
            enclosed_by(s, e, (a, b)),
            row.is_subset(&x),
            "[{s},{e}) in [{a},{b})"
          );
          m += 3;
        }
      }
    }
  }
  println!("ranges: {m} checks, instants and empty ranges included");

  for x in 0..16u8 {
    for mask in 0..16u8 {
      let (all, any) = (x & mask == mask, x & mask != 0);
      assert_eq!(all, (0..4).all(|b| mask >> b & 1 == 0 || x >> b & 1 == 1));
      assert_eq!(any, (0..4).any(|b| mask >> b & 1 == 1 && x >> b & 1 == 1));
      if mask == 0 {
        assert!(all && !any);
      } // folded: `has_all(0)` is "present", `has_any(0)` never
    }
  }

  // (4) every element counts, and a test about a value never holds for a null one
  let mut k = 0u64;
  for len in 0..5usize {
    for code in 0..3usize.pow(len as u32) {
      let list: Vec<M> = (0..len)
        .map(|i| ms[code / 3usize.pow(i as u32) % 3])
        .collect();
      let (nulls, ones) = (
        list.iter().filter(|e| e.is_none()).count(),
        list.iter().filter(|e| **e == Some(1)).count(),
      );
      let any = |p: fn(M) -> bool| list.iter().any(|e| p(*e));
      let all = |p: fn(M) -> bool| list.iter().all(|e| p(*e));
      assert_eq!(any(|e| eq(e, 1)), ones > 0); // has(1)
      assert_eq!(all(|e| eq(e, 1)), ones == list.len()); // a null element is not a 1
      assert_eq!(all(|e| ne(e, 1)), ones == 0 && nulls == 0); // nor is it "something else than 1"
      assert_eq!(!any(|e| eq(e, 1)), all(|e| ne(e, 1) || null(e))); // none(eq 1): a null does not stand in the way
      assert_eq!(
        list.len(),
        nulls + list.iter().filter(|e| present(**e)).count()
      ); // count counts nulls
      k += 5;
    }
  }
  println!("null elements: {k} checks");

  let mut d = 0u64;
  for m1 in -120..120i128 {
    for s1 in 0..3 {
      for m2 in -120..120i128 {
        for s2 in 0..3 {
          assert_eq!(
            dec_cmp((m1, s1), (m2, s2)),
            (m1 * 10i128.pow(2 - s1)).cmp(&(m2 * 10i128.pow(2 - s2)))
          );
          d += 1;
        }
      }
    }
  }
  assert!(
    dec_cmp(
      (79_228_162_514_264_337_593_543_950_335, 0),
      (79_228_162_514_264_337_593_543_950_335, 28)
    )
    .is_gt()
  ); // 96-bit extremes
  println!("decimals: {d} checks");
}

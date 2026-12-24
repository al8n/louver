//! A model of paging by a position over keys that may be null, and of operands that a column cannot hold.
#![allow(clippy::all, unexpected_cfgs)]
use std::cmp::Ordering::{self, *};

// ------------------------------------------------------------------------ order
#[derive(Clone, Copy, Debug)]
struct Key {
  desc: bool,
  first: bool,
} // `first`: nulls come first

type Row = ([Option<i8>; 2], u8); // two nullable keys and the unique id

#[derive(Clone, Copy, Debug)]
struct Order {
  k: [Key; 2],
  id_desc: bool,
}

fn one(k: Key, a: Option<i8>, b: Option<i8>) -> Ordering {
  match (a, b) {
    (None, None) => Equal,
    (None, _) => {
      if k.first {
        Less
      } else {
        Greater
      }
    }
    (_, None) => {
      if k.first {
        Greater
      } else {
        Less
      }
    }
    (Some(a), Some(b)) => {
      if k.desc {
        b.cmp(&a)
      } else {
        a.cmp(&b)
      }
    }
  }
}

fn cmp(o: Order, a: &Row, b: &Row) -> Ordering {
  one(o.k[0], a.0[0], b.0[0])
    .then(one(o.k[1], a.0[1], b.0[1]))
    .then(if o.id_desc {
      b.1.cmp(&a.1)
    } else {
      a.1.cmp(&b.1)
    })
}

/// The backward page reads the same rows with every direction and null placement flipped.
fn flip(o: Order) -> Order {
  Order {
    k: o.k.map(|k| Key {
      desc: !k.desc,
      first: !k.first,
    }),
    id_desc: !o.id_desc,
  }
}

// ---------------------------------- "comes after v" and "ties with v"
fn after(k: Key, r: Option<i8>, v: Option<i8>) -> bool {
  match (v, k.first) {
    (Some(v), false) => r.is_some_and(|r| if k.desc { r < v } else { r > v }) || r.is_none(),
    (Some(v), true) => r.is_some_and(|r| if k.desc { r < v } else { r > v }),
    (None, false) => false,
    (None, true) => r.is_some(),
  }
}

fn tie(r: Option<i8>, v: Option<i8>) -> bool {
  match v {
    Some(v) => r.is_some_and(|r| r == v),
    None => r.is_none(),
  }
}

fn seek(o: Order, r: &Row, c: &Row) -> bool {
  after(o.k[0], r.0[0], c.0[0])
    || (tie(r.0[0], c.0[0])
      && (after(o.k[1], r.0[1], c.0[1])
        || (tie(r.0[1], c.0[1]) && if o.id_desc { r.1 < c.1 } else { r.1 > c.1 })))
}

/// The redundant leading bound lets an index seek; valid unless nulls lie on the far side of a value.
fn lead(k: Key, r: Option<i8>, v: Option<i8>) -> Option<bool> {
  match (v, k.first) {
    (Some(v), true) => Some(r.is_some_and(|r| if k.desc { r <= v } else { r >= v })),
    _ => None,
  }
}

// ------------------------------------------------------------------- operand fit
enum Fit<T> {
  Exact(T),
  Between(T),
  Above,
  Below,
} // Between: the nearest storable value below

#[derive(Clone, Copy, Debug)]
enum Op {
  Lt,
  Le,
  Gt,
  Ge,
  Eq,
}

fn holds<T: PartialOrd>(op: Op, x: &T, v: &T) -> bool {
  match op {
    Op::Lt => x < v,
    Op::Le => x <= v,
    Op::Gt => x > v,
    Op::Ge => x >= v,
    Op::Eq => x == v,
  }
}

/// The rewritten leaf, over storable values only. `None` is a null.
fn rewritten<T: PartialOrd>(op: Op, neg: bool, x: &Option<T>, fit: &Fit<T>) -> bool {
  let Some(x) = x else { return false };
  let positive = match (fit, op) {
    (Fit::Exact(v), op) => holds(op, x, v),
    (Fit::Between(b), Op::Lt | Op::Le) => x <= b,
    (Fit::Between(b), Op::Gt | Op::Ge) => x > b,
    (Fit::Above, Op::Lt | Op::Le) | (Fit::Below, Op::Gt | Op::Ge) => true, // present
    (_, _) => false,                                                       // never
  };
  positive != neg
}

fn next(p: &str) -> Option<String> {
  // the least string above every string that starts with `p`
  let mut p = p.to_string();
  while let Some(c) = p.pop() {
    let up = if c == '\u{D7FF}' {
      Some('\u{E000}')
    } else {
      char::from_u32(c as u32 + 1)
    };
    if let Some(up) = up {
      p.push(up);
      return Some(p);
    }
  }
  None
}

fn strings(alphabet: &[char], max: usize) -> Vec<String> {
  let mut all = vec![String::new()];
  let mut last = all.clone();
  for _ in 0..max {
    last = last
      .iter()
      .flat_map(|s| alphabet.iter().map(move |c| format!("{s}{c}")))
      .collect();
    all.extend(last.iter().cloned());
  }
  all
}

#[test]
fn laws() {
  // Order, seek and pages.
  let values = [None, Some(0), Some(1), Some(2)];
  let mut rows: Vec<Row> = Vec::new();
  for a in values {
    for b in values {
      for _ in 0..2 {
        let id = (rows.len() as u8).wrapping_mul(37) % 101;
        rows.push(([a, b], id));
      }
    }
  }
  let flags = [false, true];
  let (mut pairs, mut pages) = (0, 0);
  for d0 in flags {
    for f0 in flags {
      for d1 in flags {
        for f1 in flags {
          let o = Order {
            k: [
              Key {
                desc: d0,
                first: f0,
              },
              Key {
                desc: d1,
                first: f1,
              },
            ],
            id_desc: d1,
          }; // the id follows the last key
          for r in &rows {
            for c in &rows {
              assert_eq!(seek(o, r, c), cmp(o, r, c) == Greater, "{o:?} {r:?} {c:?}");
              assert_eq!(cmp(flip(o), r, c), cmp(o, c, r));
              if let Some(lead) = lead(o.k[0], r.0[0], c.0[0]) {
                assert!(lead || !seek(o, r, c));
              }
              pairs += 1;
            }
          }
          let mut sorted = rows.clone();
          sorted.sort_by(|a, b| cmp(o, a, b));
          for size in 1..=rows.len() {
            for (o, want) in [
              (o, sorted.clone()),
              (flip(o), sorted.iter().rev().copied().collect()),
            ] {
              let (mut seen, mut from): (Vec<Row>, Option<Row>) = (Vec::new(), None);
              loop {
                let mut page: Vec<Row> = rows
                  .iter()
                  .filter(|r| from.is_none_or(|c| seek(o, r, &c)))
                  .copied()
                  .collect();
                page.sort_by(|a, b| cmp(o, a, b));
                let more = page.len() > size; // the backend reads size + 1
                page.truncate(size);
                from = page.last().copied();
                seen.extend(page);
                pages += 1;
                if !more {
                  break;
                }
              }
              assert_eq!(seen, want);
            }
          }
        }
      }
    }
  }
  // A row value equals the expansion for a run of never-null keys in one direction.
  for a in 0..4i8 {
    for b in 0..4i8 {
      for x in 0..4i8 {
        for y in 0..4i8 {
          assert_eq!((a, b) > (x, y), a > x || (a == x && b > y));
          assert_eq!((a, b) > (x, y), a >= x && (a > x || b > y));
        }
      }
    }
  }
  // A position the columns cannot hold: `k` holds whole tens, a token says 15. A row value is right only where every value fits exactly.
  let held: Vec<(i32, i32)> = [(10, 1), (10, 5), (20, 2), (20, 9), (30, 1), (30, 7)].into();
  let (mut exact, mut fitted, mut wrong) = (0, 0, 0);
  for k in 5..=35 {
    for id in 0..=10 {
      for desc in flags {
        for (rk, rid) in &held {
          let past = |a: i32, b: i32| if desc { a < b } else { a > b };
          let want = past(*rk, k) || (*rk == k && past(*rid, id));
          let below = k.div_euclid(10) * 10;
          if below == k {
            exact += 1;
            assert_eq!(
              want,
              if desc {
                (rk, rid) < (&k, &id)
              } else {
                (rk, rid) > (&k, &id)
              }
            )
          } else {
            // `k > 15` is `k > 10`, `k < 15` is `k <= 10`, and nothing ties
            fitted += 1;
            assert_eq!(want, if desc { *rk <= below } else { *rk > below });
            for near in [below, below + 10] {
              wrong += (want
                != if desc {
                  (rk, rid) < (&near, &id)
                } else {
                  (rk, rid) > (&near, &id)
                }) as u32
            }
          }
        }
      }
    }
  }
  println!(
    "positions: {exact} by a row value, {fitted} by the expansion with a fitted operand; a row value would have been wrong for {wrong} of them"
  );
  println!(
    "seek = order on {pairs} pairs over 16 orders; {pages} pages, forward and backward, joined to the sorted list"
  );

  // Fit, on a grid of tens (a clock with a coarser unit, or a narrower integer).
  let grid: Vec<Option<i32>> = std::iter::once(None)
    .chain((-5..=5).map(|x| Some(x * 10)))
    .collect();
  let ops = [Op::Lt, Op::Le, Op::Gt, Op::Ge, Op::Eq];
  let mut fits = 0;
  for v in -70..=70i32 {
    let fit = if v > 50 {
      Fit::Above
    } else if v < -50 {
      Fit::Below
    } else if v % 10 == 0 {
      Fit::Exact(v)
    } else {
      Fit::Between(v.div_euclid(10) * 10)
    };
    for op in ops {
      for neg in flags {
        for x in &grid {
          let exact = x.is_some_and(|x| holds(op, &x, &v) != neg);
          assert_eq!(rewritten(op, neg, x, &fit), exact, "{op:?} {neg} {x:?} {v}");
          fits += 1;
        }
      }
    }
  }
  // Text with a NUL, in a column that cannot store one: the neighbour below is the part before it.
  let storable = strings(&['\u{1}', 'a', 'b'], 3);
  for v in strings(&['\0', '\u{1}', 'a', 'b'], 3) {
    let fit = match v.find('\0') {
      Some(i) => Fit::Between(v[..i].to_string()),
      None => Fit::Exact(v.clone()),
    };
    for op in ops {
      for neg in flags {
        for x in &storable {
          assert_eq!(
            rewritten(op, neg, &Some(x.clone()), &fit),
            holds(op, x, &v) != neg,
            "{op:?} {x:?} {v:?}"
          );
          fits += 1;
        }
      }
    }
  }
  // `starts_with(p)` is the range from `p` to `next(p)`, at the edges of Unicode too.
  let words = strings(
    &['a', 'b', '\u{7F}', '\u{D7FF}', '\u{E000}', '\u{10FFFF}'],
    3,
  );
  let mut prefixes = 0;
  for p in words
    .iter()
    .filter(|p| !p.is_empty() && p.chars().count() < 3)
  {
    let end = next(p);
    for s in &words {
      assert_eq!(
        s.starts_with(p.as_str()),
        s >= p && end.as_ref().is_none_or(|e| s < e),
        "{p:?} {s:?}"
      );
      prefixes += 1;
    }
  }
  println!("operand rewriting exact on {fits} cases; prefix = range on {prefixes} pairs");
}

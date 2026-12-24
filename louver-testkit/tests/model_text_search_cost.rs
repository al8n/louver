//! A model of the text tests in memory. A searcher is made once for each needle, with the query; a row costs its text and the needle, whatever a client sent,
//! and allocates nothing. Comparing window by window would cost their product.
#![allow(clippy::all, unexpected_cfgs)]
use std::{
  alloc::{GlobalAlloc, Layout, System},
  time::Instant,
};

struct Count;

thread_local! { static ALLOCS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) } }

#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Count {
  unsafe fn alloc(&self, l: Layout) -> *mut u8 {
    let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
    unsafe { System.alloc(l) }
  }

  unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
    unsafe { System.dealloc(p, l) }
  }
}

#[global_allocator]
static GLOBAL: Count = Count;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
  Prefix,
  Infix,
  Suffix,
}

/// The needle, folded if the test is, and for `contains` how far to fall back after a mismatch.
struct Searcher {
  needle: Vec<u8>,
  back: Vec<u32>,
  folded: bool,
}

impl Searcher {
  fn new(needle: &str, folded: bool) -> Self {
    let needle: Vec<u8> = if folded {
      needle.to_ascii_lowercase().into()
    } else {
      needle.into()
    };
    let (mut back, mut k) = (vec![0u32; needle.len()], 0usize);
    for i in 1..needle.len() {
      while k > 0 && needle[i] != needle[k] {
        k = back[k - 1] as usize
      }
      if needle[i] == needle[k] {
        k += 1
      }
      back[i] = k as u32
    }
    Searcher {
      needle,
      back,
      folded,
    }
  }

  fn holds(&self, op: Op, text: &str) -> bool {
    let (t, n) = (text.as_bytes(), &self.needle[..]);
    let same = |a: &[u8]| {
      if self.folded {
        a.eq_ignore_ascii_case(n)
      } else {
        a == n
      }
    };
    match op {
      Op::Prefix => t.len() >= n.len() && same(&t[..n.len()]),
      Op::Suffix => t.len() >= n.len() && same(&t[t.len() - n.len()..]),
      Op::Infix if n.is_empty() => true,
      Op::Infix => {
        let mut k = 0;
        for b in t {
          let b = if self.folded {
            b.to_ascii_lowercase()
          } else {
            *b
          };
          while k > 0 && b != n[k] {
            k = self.back[k - 1] as usize
          }
          if b == n[k] {
            k += 1;
            if k == n.len() {
              return true;
            }
          }
        }
        false
      }
    }
  }
}

fn windows(text: &str, lowered: &str) -> bool {
  text
    .as_bytes()
    .windows(lowered.len())
    .any(|w| w.eq_ignore_ascii_case(lowered.as_bytes()))
}

struct Rng(u64);

impl Rng {
  fn below(&mut self, n: usize) -> usize {
    self.0 ^= self.0 << 13;
    self.0 ^= self.0 >> 7;
    self.0 ^= self.0 << 17;
    (self.0 % n as u64) as usize
  }
}

#[test]
fn laws() {
  let parts = [
    "a", "A", "b", "B", "ab", "é", "É", "日", "\0", "%", "_", "[", "@", "`", "{",
  ];
  let mut g = Rng(0xD1B5_4A32_D192_ED03);
  let make = |n: usize, g: &mut Rng| -> String {
    (0..g.below(n))
      .map(|_| parts[g.below(parts.len())])
      .collect()
  };
  let (mut n, mut hits) = (0, 0);
  for _ in 0..300_000 {
    let (t, q) = (make(12, &mut g), make(4, &mut g));
    for folded in [false, true] {
      let (s, tt, qq) = (
        Searcher::new(&q, folded),
        if folded {
          t.to_ascii_lowercase()
        } else {
          t.clone()
        },
        if folded {
          q.to_ascii_lowercase()
        } else {
          q.clone()
        },
      );
      for (op, want) in [
        (Op::Prefix, tt.starts_with(&qq)),
        (Op::Infix, tt.contains(&qq)),
        (Op::Suffix, tt.ends_with(&qq)),
      ] {
        let before = ALLOCS.get();
        let got = s.holds(op, &t);
        assert_eq!(ALLOCS.get(), before);
        assert_eq!(got, want, "{op:?} {t:?} {q:?}");
        n += 1;
        hits += got as u32;
      }
    }
  }
  println!(
    "{n} text tests, {hits} hold: as the standard library says, nothing allocated; the empty needle and the empty text among them"
  );
  let (text, needle) = ("A".repeat(1 << 20), format!("{}b", "a".repeat(1023))); // the largest single operand, on 1 MiB
  let s = Searcher::new(&needle, true);
  let t = Instant::now();
  assert!(!s.holds(Op::Infix, &text));
  let fast = t.elapsed();
  let t = Instant::now();
  assert!(!windows(&text, &needle));
  println!(
    "one needle of 1 KiB on one text of 1 MiB: {fast:?}; window by window {:?}, and sixteen such needles fit one untrusted query",
    t.elapsed()
  );
}

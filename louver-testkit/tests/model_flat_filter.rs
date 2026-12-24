//! A model of the filter as a flat list with jumps, against a slow evaluator that knows three values. It states that
//! (1) `not`, pushed into the leaves, gives the answer of three values, collapsed at the root and at each element, for tests that no value decides too: an
//! empty needle, an empty mask, an operand that no column can hold; (2) asking a row allocates nothing; (3) widening a leaf widens the answer, unless a
//! negated quantifier stands above it; (4) a large flat filter clones and drops on a stack of 64 KiB.
//! `fault_fold_first` folds a test before `not` has reached it.
//!
//! fault_fold_first: fails when run
#![allow(clippy::all, unexpected_cfgs)]
use std::alloc::{GlobalAlloc, Layout, System};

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

// ------------------------------------------------------------- rows, through `dyn`
enum Cell<'a> {
  Null,
  Int(i8),
  Row(&'a dyn Row),
}

trait Row {
  fn cell(&self, member: u16) -> Cell<'_>;

  fn each(&self, member: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool>;
}

struct R {
  f: [Option<i8>; 2],
  kids: Option<Vec<R>>,
}

impl Row for R {
  fn cell(&self, m: u16) -> Cell<'_> {
    self.f[m as usize].map_or(Cell::Null, Cell::Int)
  }

  fn each(&self, _: u16, f: &mut dyn FnMut(Cell<'_>) -> bool) -> Option<bool> {
    self
      .kids
      .as_ref()
      .map(|k| k.iter().any(|r| f(Cell::Row(r))))
  }
}

// ------------------------------------------- the reference: three values, recursive
enum F {
  Eq(u16, i8),
  Lt(u16, i8),
  In(u16, Vec<i8>),
  /** a test that every present value passes, or none */
  Fold(u16, bool),
  Null(u16),
  And(Vec<F>),
  Or(Vec<F>),
  Not(Box<F>),
  Any(Box<F>),
  All(Box<F>),
}

fn k3(f: &F, r: &R) -> Option<bool> {
  let get = |m: &u16| r.f[*m as usize];
  match f {
    F::Eq(m, v) => get(m).map(|x| x == *v),
    F::Lt(m, v) => get(m).map(|x| x < *v),
    F::In(_, vs) if vs.is_empty() => Some(false),
    F::In(m, vs) => get(m).map(|x| vs.contains(&x)),
    F::Fold(m, passes) => get(m).map(|_| *passes),
    F::Null(m) => Some(get(m).is_none()),
    F::And(xs) => xs.iter().fold(Some(true), |a, x| match (a, k3(x, r)) {
      (Some(false), _) | (_, Some(false)) => Some(false),
      (Some(true), Some(true)) => Some(true),
      _ => None,
    }),
    F::Or(xs) => xs.iter().fold(Some(false), |a, x| match (a, k3(x, r)) {
      (Some(true), _) | (_, Some(true)) => Some(true),
      (Some(false), Some(false)) => Some(false),
      _ => None,
    }),
    F::Not(x) => k3(x, r).map(|b| !b),
    F::Any(p) => r
      .kids
      .as_ref()
      .map(|k| k.iter().any(|c| k3(p, c) == Some(true))),
    F::All(p) => r
      .kids
      .as_ref()
      .map(|k| k.iter().all(|c| k3(p, c) == Some(true))),
  }
}

// --------------------------------------------------- the filter: a flat postfix array
#[derive(Clone, Copy)]
enum N {
  Eq(u16, i8),
  Lt(u16, i8),
  In(u16, u32, u32),
  Fold(u16, bool),
  Null(u16),
  And,
  Or,
  Not,
  Any,
  All,
}

#[derive(Clone, Default)]
struct Filter {
  nodes: Vec<(N, u32)>,
  args: Vec<i8>,
} // a node with the size of its subtree

impl Filter {
  fn push(&mut self, n: N, from: usize) {
    let size = (self.nodes.len() - from + 1) as u32;
    self.nodes.push((n, size));
  }

  fn add(&mut self, f: &F) {
    let from = self.nodes.len();
    match f {
      F::Eq(m, v) => self.push(N::Eq(*m, *v), from),
      F::Lt(m, v) => self.push(N::Lt(*m, *v), from),
      F::In(m, vs) => {
        let a = self.args.len() as u32;
        self.args.extend(vs);
        self.push(N::In(*m, a, vs.len() as u32), from)
      }
      F::Fold(m, p) => self.push(N::Fold(*m, *p), from),
      F::Null(m) => self.push(N::Null(*m), from),
      F::And(xs) => {
        xs.iter().for_each(|x| self.add(x));
        self.push(N::And, from)
      }
      F::Or(xs) => {
        xs.iter().for_each(|x| self.add(x));
        self.push(N::Or, from)
      }
      F::Not(x) => {
        self.add(x);
        self.push(N::Not, from)
      }
      F::Any(x) => {
        self.add(x);
        self.push(N::Any, from)
      }
      F::All(x) => {
        self.add(x);
        self.push(N::All, from)
      }
    }
  }
}

// ------------------------------------------------------ the plan: no `not`, with jumps
const YES: u32 = u32::MAX;

const NO: u32 = u32::MAX - 1;

#[derive(Clone, Copy)]
enum P {
  Group,
  Const {
    v: bool,
    yes: u32,
    no: u32,
  },
  Test {
    op: N,
    neg: bool,
    yes: u32,
    no: u32,
  },
  Each {
    every: bool,
    neg: bool,
    end: u32,
    yes: u32,
    no: u32,
  },
}

/// Two passes over flat arrays and a work list; no recursion.
fn gate(f: &Filter) -> Vec<P> {
  let n = f.nodes.len();
  let mut size = vec![0u32; n]; // plan nodes of each subtree
  let children = |i: usize| {
    let low = i + 1 - f.nodes[i].1 as usize;
    let mut end = i; // walks the children from the last to the first
    std::iter::from_fn(move || {
      (end > low).then(|| {
        let c = end - 1;
        end -= f.nodes[c].1 as usize;
        c
      })
    })
  };
  for i in 0..n {
    let below: u32 = children(i).map(|c| size[c]).sum();
    size[i] = match f.nodes[i].0 {
      N::Not => below,
      _ => 1 + below,
    };
  }
  let mut plan = vec![P::Group; size[n - 1] as usize];
  let mut work = vec![(n - 1, false, 0u32, YES, NO)];
  while let Some((i, neg, at, yes, no)) = work.pop() {
    plan[at as usize] = match f.nodes[i].0 {
      N::Not => {
        work.push((i - 1, !neg, at, yes, no));
        continue;
      }
      N::In(_, _, 0) => P::Const { v: neg, yes, no }, // the one value test that gives `always`
      N::Fold(_, passes) if cfg!(fault_fold_first) => P::Const {
        v: passes != neg,
        yes,
        no,
      },
      N::Fold(m, passes) => {
        if passes != neg {
          P::Test {
            op: N::Null(m),
            neg: true,
            yes,
            no,
          }
        } else {
          P::Const { v: false, yes, no }
        }
      }
      op @ (N::And | N::Or) => {
        let all = matches!(op, N::And) != neg;
        let end = at + size[i];
        let mut next = end;
        for c in children(i) {
          let last = next == end;
          let (y, x) = match (all, last) {
            (_, true) => (yes, no),
            (true, _) => (next, no),
            (false, _) => (yes, next),
          };
          next -= size[c];
          work.push((c, neg, next, y, x));
        }
        if size[i] == 1 {
          P::Const { v: all, yes, no }
        } else {
          P::Group
        }
      }
      op @ (N::Any | N::All) => {
        work.push((i - 1, false, at + 1, YES, NO)); // the element collapses to true or not true
        P::Each {
          every: matches!(op, N::All),
          neg,
          end: at + size[i],
          yes,
          no,
        }
      }
      op => P::Test { op, neg, yes, no },
    };
  }
  plan
}

fn run(plan: &[P], args: &[i8], mut pc: u32, root: &dyn Row) -> bool {
  loop {
    let (holds, yes, no) = match plan[pc as usize] {
      P::Group => {
        pc += 1;
        continue;
      }
      P::Const { v, yes, no } => (v, yes, no),
      P::Test { op, neg, yes, no } => {
        let m = match op {
          N::Eq(m, _) | N::Lt(m, _) | N::In(m, ..) | N::Null(m) => m,
          _ => unreachable!(),
        };
        let holds = match (op, root.cell(m)) {
          (N::Null(_), c) => matches!(c, Cell::Null) != neg,
          (N::Eq(_, v), Cell::Int(x)) => (x == v) != neg,
          (N::Lt(_, v), Cell::Int(x)) => (x < v) != neg,
          (N::In(_, a, k), Cell::Int(x)) => args[a as usize..(a + k) as usize].contains(&x) != neg,
          _ => false, // a null holds for no test but the null test
        };
        (holds, yes, no)
      }
      P::Each {
        every,
        neg,
        yes,
        no,
        ..
      } => {
        let found = root.each(0, &mut |c| match c {
          Cell::Row(r) => run(plan, args, pc + 1, r) != every,
          _ => every,
        });
        (found.is_some_and(|found| (found != every) != neg), yes, no)
      }
    };
    match if holds { yes } else { no } {
      YES => return true,
      NO => return false,
      to => {
        assert!(to > pc);
        pc = to
      }
    }
  }
}

// ----------------------------------------------------------------- random input
struct Rng(u64);

impl Rng {
  fn below(&mut self, n: u64) -> u64 {
    self.0 ^= self.0 << 13;
    self.0 ^= self.0 >> 7;
    self.0 ^= self.0 << 17;
    self.0 % n
  }
}

fn formula(g: &mut Rng, depth: u32, nest: u32) -> F {
  let m = g.below(2) as u16;
  let v = g.below(3) as i8;
  match g.below(if depth == 0 { 4 } else { 9 }) {
    0 if g.below(3) == 0 => F::Fold(m, g.below(2) == 0),
    0 => F::Eq(m, v),
    1 => F::Lt(m, v),
    2 => F::In(m, (0..g.below(3)).map(|_| g.below(3) as i8).collect()),
    3 => F::Null(m),
    4 => F::And(
      (0..g.below(4))
        .map(|_| formula(g, depth - 1, nest))
        .collect(),
    ),
    5 => F::Or(
      (0..g.below(4))
        .map(|_| formula(g, depth - 1, nest))
        .collect(),
    ),
    6 => F::Not(Box::new(formula(g, depth - 1, nest))),
    k if nest > 0 => {
      let p = Box::new(formula(g, depth - 1, nest - 1));
      if k == 7 { F::Any(p) } else { F::All(p) }
    }
    _ => F::Not(Box::new(formula(g, depth - 1, nest))),
  }
}

fn row(g: &mut Rng, nest: u32) -> R {
  let mut v = || g.below(4).checked_sub(1).map(|x| x as i8);
  let f = [v(), v()];
  let kids = if nest == 0 || g.below(5) == 0 {
    None
  } else {
    Some((0..g.below(4)).map(|_| row(g, nest - 1)).collect())
  };
  R { f, kids }
}

#[test]
fn laws() {
  let mut g = Rng(0x9E37_79B9_7F4A_7C15);
  let rows: Vec<R> = (0..300).map(|_| row(&mut g, 2)).collect();
  let (mut checks, mut kept, mut unknown, mut widened, mut counter) =
    (0u64, 0u64, 0u64, 0u64, 0u64);
  for _ in 0..6000 {
    let f = formula(&mut g, 4, 2);
    let mut flat = Filter::default();
    flat.add(&f);
    let plan = gate(&flat);
    let before = ALLOCS.get();
    let mut got = [false; 300];
    for (r, out) in rows.iter().zip(&mut got) {
      *out = run(&plan, &flat.args, 0, r);
    }
    assert_eq!(ALLOCS.get(), before, "evaluating a row must not allocate");
    for (r, got) in rows.iter().zip(got) {
      let want = k3(&f, r);
      assert_eq!(got, want == Some(true));
      checks += 1;
      kept += got as u64;
      unknown += want.is_none() as u64;
    }
    // Widen one leaf to `always`, and see whether the answer only grows.
    let leaf = g.below(plan.len() as u64) as usize;
    if let P::Test { yes, no, .. } = plan[leaf] {
      let under_negation = plan[..leaf]
        .iter()
        .any(|p| matches!(p, P::Each { neg: true, end, .. } if *end as usize > leaf));
      let mut wide = plan.clone();
      wide[leaf] = P::Const { v: true, yes, no };
      let shrank = rows
        .iter()
        .zip(got)
        .any(|(r, got)| got && !run(&wide, &flat.args, 0, r));
      if under_negation {
        counter += shrank as u64
      } else {
        assert!(!shrank, "widening shrank the answer");
        widened += 1
      }
    }
  }
  println!(
    "three-valued = flat plan on {checks} pairs ({kept} kept, {unknown} unknown at the root); no allocation while evaluating"
  );
  println!(
    "widening one leaf never lost a row in {widened} plans; under a negated quantifier it did in {counter}"
  );

  // A million nodes: left-deep `and`, wrapped in a deep chain of `not`, on a small stack.
  std::thread::Builder::new()
    .stack_size(64 * 1024)
    .spawn(|| {
      let mut f = Filter::default();
      for i in 0..500_000 {
        f.push(N::Eq(0, (i % 3) as i8), i);
      }
      f.push(N::And, 0);
      for _ in 0..500_000 {
        f.push(N::Not, 0);
      }
      let copy = f.clone();
      let plan = gate(&copy);
      println!(
        "{} nodes checked, cloned and dropped on a 64 KiB stack; plan has {}",
        copy.nodes.len(),
        plan.len()
      );
    })
    .unwrap()
    .join()
    .unwrap();
}

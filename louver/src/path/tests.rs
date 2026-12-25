use super::*;
use core::any::TypeId;
use std::{vec, vec::Vec};

/// Every way of up to `most` steps over a few hops, as a plain list.
fn ways(most: usize) -> Vec<Vec<Hop>> {
  let hops = [
    Hop::Member(0),
    Hop::Member(32_767),
    Hop::Relation(0),
    Hop::Relation(32_767),
  ];
  let (mut all, mut last) = (vec![vec![]], vec![vec![]]);
  for _ in 0..most {
    let longer = |way: &Vec<Hop>| hops.map(|hop| [&way[..], &[hop]].concat());
    last = last.iter().flat_map(longer).collect();
    all.extend(last.iter().cloned());
  }
  all
}

fn steps(way: &[Hop]) -> Steps {
  way
    .iter()
    .fold(Steps::NONE, |s, hop| s.then(Steps::one(*hop)))
}

#[test]
fn steps_are_a_list_of_hops() {
  let ways = ways(3);
  for a in &ways {
    let s = steps(a);
    assert_eq!(s.iter().collect::<Vec<_>>(), *a);
    assert_eq!((s.len(), s.is_empty()), (a.len(), a.is_empty()));
    assert_eq!((s.get(a.len()), s.get(8)), (None, None));
    for b in &ways {
      let both = [&a[..], b].concat();
      assert_eq!(s.then(steps(b)), steps(&both));
      assert_eq!(s.starts_with(&steps(b)), a.starts_with(b), "{a:?} {b:?}");
      assert_eq!(s == steps(b), a == b);
    }
  }
  let eight = steps(&[Hop::Member(32_767); 8]);
  assert_eq!((eight.len(), eight.get(7)), (8, Some(Hop::Member(32_767))));
  assert_eq!(eight.then(Steps::NONE), eight);
}

#[test]
#[cfg(any(feature = "std", feature = "alloc"))]
fn a_ninth_step_is_none_when_the_program_runs() {
  let seven = steps(&[Hop::Relation(1); 7]);
  let eight = seven.and(Hop::Member(2)).unwrap();
  assert_eq!(eight.get(7), Some(Hop::Member(2)));
  assert_eq!(eight.and(Hop::Member(2)), None);
  assert_eq!(seven.join(steps(&[Hop::Member(2); 2])), None);
  assert_eq!(eight.join(Steps::NONE), Some(eight));
}

#[test]
fn a_path_can_be_null_where_a_step_of_it_can() {
  fn or<A: NullState, B: NullState + 'static, Is: NullState + 'static>()
  where
    A::Or<B>: 'static,
  {
    assert_eq!(TypeId::of::<A::Or<B>>(), TypeId::of::<Is>());
    assert_eq!(<A::Or<B>>::NULLABLE, A::NULLABLE || B::NULLABLE);
    assert_eq!(<A::Or<B>>::NULLABLE, Is::NULLABLE);
  }
  or::<Never, Never, Never>();
  or::<Never, Maybe, Maybe>();
  or::<Never, Far, Far>();
  or::<Maybe, Never, Maybe>();
  or::<Maybe, Maybe, Maybe>();
  or::<Maybe, Far, Far>();
  or::<Far, Never, Far>();
  or::<Far, Maybe, Far>();
  or::<Far, Far, Far>();
}

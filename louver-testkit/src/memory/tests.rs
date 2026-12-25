use super::*;
use std::{panic, thread};

#[global_allocator]
static HEAP: Heap = Heap;

/// Asks for 8 bytes, for 16 and for 32.
fn three(memory: &Metered) -> [bool; 3] {
  [1, 2, 4].map(|n| {
    let mut list = Vec::<u64, _>::new_in(memory);
    list.try_reserve_exact(n).is_ok()
  })
}

#[test]
fn memory_refuses_what_it_is_told_to() {
  let tried = |memory: Metered| (three(&memory), memory.asked(), memory.refused());
  assert_eq!(tried(Metered::granting_all()), ([true; 3], 3, 0));
  assert_eq!(tried(Metered::granting(1)), ([true, false, false], 3, 2));
  assert_eq!(tried(Metered::without(1)), ([true, false, true], 3, 1));
  assert_eq!(tried(Metered::up_to(16)), ([true, true, false], 3, 1));
}

#[test]
fn an_arena_gives_the_next_piece_until_its_end() {
  let arena = Arena::new(64);
  let (mut bytes, mut words) = (Vec::new_in(&arena), Vec::new_in(&arena));
  // three bytes, and then what cannot begin right behind them
  bytes.try_reserve_exact(3).unwrap();
  words.try_reserve_exact(3).unwrap();
  bytes.extend([1u8; 3]);
  words.extend([2u64; 3]);
  let used = arena.used();
  assert!((3 + 24..=3 + 7 + 24).contains(&used), "{used}");
  assert_eq!(words.as_ptr().align_offset(8), 0);
  assert!(words.try_reserve_exact(4).is_err() && arena.used() == used);
  assert_eq!(
    (bytes.as_slice(), words.as_slice()),
    (&[1; 3][..], &[2; 3][..])
  );
  let rest = arena.allocate(Layout::array::<u8>(64 - used).unwrap());
  assert!(rest.is_ok() && arena.used() == 64);
  assert!(arena.allocate(Layout::new::<u8>()).is_err());
  assert!(arena.allocate(Layout::new::<()>()).is_ok())
}

#[test]
#[should_panic = "left: 1"]
fn whoever_asks_the_heap_is_not_beside_it() {
  beside_the_heap(|| Vec::<u8>::new().try_reserve(1).is_ok());
}

#[test]
fn a_refusal_has_to_be_heard() {
  let heard = |memory: &Metered| match three(memory) {
    [true, true, true] => "made".into(),
    _ => "no memory was left".into(),
  };
  assert_eq!(whole_or_out_of_memory(heard), 3);
  assert_eq!(whole_or_out_of_memory(|_| "made".into()), 0);
}

#[test]
#[should_panic = "a refusal that nobody hears of"]
fn a_refusal_that_is_swallowed_breaks_the_law() {
  whole_or_out_of_memory(|memory| format!("{}", three(memory).len()));
}

#[test]
#[should_panic = "bytes are held for ever"]
fn what_is_kept_breaks_the_law() {
  whole_or_out_of_memory(|memory| {
    let kept = Vec::<u64, _>::with_capacity_in(1, memory);
    core::mem::forget(kept);
    "made".into()
  });
}

#[test]
fn the_heap_is_metered_where_a_test_says_so() {
  let has_room = || Vec::<u64>::new().try_reserve_exact(1).is_ok();
  let (none, one) = (Metered::granting(0), Metered::granting(1));
  let here = Heap::metered(&none, || {
    // another memory for a while, and then the first again
    let within = Heap::metered(&one, || [has_room(), has_room()]);
    (has_room(), within, has_room())
  });
  assert_eq!(here, (false, [true, false], false));
  assert_eq!((none.asked(), one.asked(), one.held()), (2, 2, 0));
  assert!(has_room());
  // a panic ends it too, and no other thread is asked about
  let all = Metered::granting_all();
  let panics = || Heap::metered(&all, || panic::panic_any(1));
  assert!(panic::catch_unwind(panic::AssertUnwindSafe(panics)).is_err());
  let asked = all.asked();
  assert!(has_room());
  Heap::metered(&all, || assert!(has_room()));
  assert_eq!(all.asked(), asked + 1);
  let other = thread::spawn(move || Heap::metered(&none, has_room));
  assert!(!other.join().unwrap() && has_room());
}

#[test]
fn what_is_made_on_the_heap_is_held_against_the_law() {
  let list = |n: usize| {
    let mut list = Vec::<u64>::new();
    let made = list.try_reserve_exact(n).map(|()| list);
    made.map_err(|_| "no memory was left")
  };
  assert_eq!(whole_or_out_of_heap(|| list(9)), 1);
  assert_eq!(whole_or_out_of_heap(|| list(0)), 0);
}

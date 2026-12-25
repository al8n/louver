use super::*;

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

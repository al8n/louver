use super::*;

/// Who may lead to whom, all of it: a cell that is open by mistake shows rows that a guard hides.
#[test]
fn rows_are_reached_where_one_context_guards_both() {
  struct Way<S, T>(PhantomData<(S, T)>);
  impl<S, T: ReachedFrom<S>> Way<S, T> {
    fn is_open(&self) -> bool {
      true
    }
  }
  // it is asked where the one above does not hold
  trait Closed {
    fn is_open(&self) -> bool {
      false
    }
  }

  impl<S, T> Closed for Way<S, T> {}
  enum A {}
  enum B {}
  macro_rules! ways {
    ($($S:ty)*) => { [$([
      Way::<$S, Ready>(PhantomData).is_open(),
      Way::<$S, Anywhere>(PhantomData).is_open(),
      Way::<$S, NeedsGuard<A>>(PhantomData).is_open(),
      Way::<$S, Inside<A>>(PhantomData).is_open(),
      Way::<$S, NeedsGuard<B>>(PhantomData).is_open(),
      Way::<$S, Inside<B>>(PhantomData).is_open(),
    ]),*] };
  }
  let none = [true, true, false, false, false, false];
  let of_a = [true, true, true, true, false, false];
  let of_b = [true, true, false, false, true, true];
  assert_eq!(
    ways!(Ready Anywhere NeedsGuard<A> Inside<A> NeedsGuard<B> Inside<B>),
    [none, none, of_a, of_a, of_b, of_b]
  );
}

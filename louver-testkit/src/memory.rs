//! Memory that can say no, and the law of whatever is made in the memory of a caller.

use std::{
  alloc::{AllocError, Allocator, GlobalAlloc, Layout, System},
  cell::Cell,
  fmt::Debug,
  ptr::{self, NonNull},
};
use vitrina::View;

#[cfg(test)]
mod tests;

/// Memory beside the program's heap. It counts what is asked of it, and refuses what it is told to.
#[derive(Debug, View)]
#[view(view = none, skip(get))]
pub struct Metered {
  /// How many requests are granted before all others are refused.
  granted: usize,
  /// The one request that is refused, counted from zero.
  without: Option<usize>,
  /// The most bytes that a request may ask for.
  most: usize,
  /// How many requests there were.
  #[view(get(type = usize, fn = Cell::get))]
  asked: Cell<usize>,
  /// How many of them were refused.
  #[view(get(type = usize, fn = Cell::get))]
  refused: Cell<usize>,
  /// How many bytes are held. One that takes back what it did not give wraps around.
  #[view(get(type = usize, fn = Cell::get))]
  held: Cell<usize>,
}

impl Metered {
  /// It refuses nothing.
  pub const fn granting_all() -> Self {
    Self {
      granted: usize::MAX,
      without: None,
      most: usize::MAX,
      asked: Cell::new(0),
      refused: Cell::new(0),
      held: Cell::new(0),
    }
  }

  /// It refuses every request behind the first `n`.
  pub const fn granting(n: usize) -> Self {
    Self {
      granted: n,
      ..Self::granting_all()
    }
  }

  /// It refuses the one behind the first `n`, and no other.
  pub const fn without(n: usize) -> Self {
    Self {
      without: Some(n),
      ..Self::granting_all()
    }
  }

  /// It refuses every request for more than so many bytes.
  pub const fn up_to(bytes: usize) -> Self {
    Self {
      most: bytes,
      ..Self::granting_all()
    }
  }
}

// SAFETY: every block is the system's, whose allocator has no state. So it stays valid when this
// moves, and goes back with the layout that it was given for.
#[allow(unsafe_code)]
unsafe impl Allocator for Metered {
  fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
    let n = self.asked.replace(self.asked.get() + 1);
    if n >= self.granted || self.without == Some(n) || layout.size() > self.most {
      self.refused.set(self.refused.get() + 1);
      return Err(AllocError);
    }
    let block = System.allocate(layout)?;
    self.held.set(self.held.get().wrapping_add(layout.size()));
    Ok(block)
  }

  unsafe fn deallocate(&self, block: NonNull<u8>, layout: Layout) {
    self.held.set(self.held.get().wrapping_sub(layout.size()));
    // SAFETY: the caller gives back a block of `allocate`, with its layout
    unsafe { System.deallocate(block, layout) }
  }
}

/// The program's heap, as a test wants it: `#[global_allocator] static HEAP: Heap = Heap;`. What
/// one thread asks of it can be metered. All else is the system's.
#[derive(Debug)]
pub struct Heap;

thread_local! {
  static METER: Cell<Option<NonNull<Metered>>> = const { Cell::new(None) };
}

impl Heap {
  /// What `f` gives. All that it asks of the heap on this thread is asked of `memory`.
  pub fn metered<T>(memory: &Metered, f: impl FnOnce() -> T) -> T {
    struct Before(Option<NonNull<Metered>>);

    // when `f` panics too
    impl Drop for Before {
      fn drop(&mut self) {
        METER.set(self.0)
      }
    }

    let _before = Before(METER.replace(Some(NonNull::from(memory))));
    f()
  }

  /// What `f` gives of the memory by which this thread is metered, if it is.
  fn meter<T>(f: impl FnOnce(&Metered) -> T) -> Option<T> {
    let memory = METER.get()?;
    // SAFETY: `metered` borrows it for as long as it stands there
    #[allow(unsafe_code)]
    Some(f(unsafe { memory.as_ref() }))
  }
}

// SAFETY: every block is the system's, metered or not. So it goes back there from either, with the
// layout that it was given for. A refusal is a null, and nothing here unwinds.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Heap {
  unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
    let block = Self::meter(|memory| match memory.allocate(layout) {
      Ok(block) => block.as_ptr().cast(),
      Err(AllocError) => ptr::null_mut(),
    });
    // SAFETY: the caller asks for a layout with a size
    block.unwrap_or_else(|| unsafe { System.alloc(layout) })
  }

  unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
    // SAFETY: the caller gives back a block of `alloc`, with its layout
    Self::meter(|memory| unsafe { memory.deallocate(NonNull::new_unchecked(block), layout) })
      .unwrap_or_else(|| unsafe { System.dealloc(block, layout) })
  }
}

/// [`whole_or_out_of_memory`] for what is made on the program's heap, which is [`Heap`]. What
/// `make` takes in has to lie elsewhere.
pub fn whole_or_out_of_heap<T: Debug>(make: impl Fn() -> T) -> usize {
  whole_or_out_of_memory(|memory| {
    let made = Heap::metered(memory, &make);
    let said = format!("{made:?}");
    Heap::metered(memory, || drop(made));
    said
  })
}

/// Holds what `make` prints against the law: where memory is refused, a thing is whole or says that
/// the memory ran out, and then nothing of it is held any more.
///
/// It is made once where nothing is refused, and then with every request refused in turn: all from
/// that one on, that one alone, and all above a size. Gives how many requests there were.
pub fn whole_or_out_of_memory(make: impl Fn(&Metered) -> String) -> usize {
  let out = |said: &str| said.contains("OutOfMemory") || said.contains("no memory was left");
  let made = |memory: &Metered| {
    let said = make(memory);
    assert_eq!(
      memory.held(),
      0,
      "bytes are held for ever. {memory:?}: {said}"
    );
    said
  };
  let all = Metered::granting_all();
  let whole = made(&all);
  assert!(!out(&whole), "{whole}");
  let tried = |memory: &Metered| {
    let said = made(memory);
    if memory.refused() > 0 {
      assert!(
        out(&said),
        "a refusal that nobody hears of. {memory:?}: {said}"
      )
    } else {
      assert_eq!(said, whole, "{memory:?}")
    }
    memory.refused() > 0
  };
  for n in 0..all.asked() {
    assert!(tried(&Metered::granting(n)) && tried(&Metered::without(n)));
  }
  let mut most = 0;
  while tried(&Metered::up_to(most)) {
    most = 2 * most + 1
  }
  all.asked()
}

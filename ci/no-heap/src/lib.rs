//! Links louver for a target without an operating system, with neither tier on. A library that
//! needs a heap compiles there too: only a final link without an allocator tells.
#![cfg_attr(target_os = "none", no_std)]

use louver as _;

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
  loop {}
}

//! `FirmwareHeap`, the allocator a firmware's `cdylib` declares for its heap to be measured, in one line:
//!
//! ```text
//! #[global_allocator]
//! static HEAP: FirmwareHeap = FirmwareHeap::new();
//! ```
//!
//! Without it the estimate of the heap says `not measured`.

use std::alloc::{GlobalAlloc, Layout, System};

/// The system's allocator, counting what is allocated on the firmware's thread.
#[derive(Default)]
pub struct FirmwareHeap;

impl FirmwareHeap {
    /// The allocator, its count at 0.
    pub const fn new() -> FirmwareHeap {
        FirmwareHeap
    }

    /// The most bytes the firmware held at once; `None` when the library does not declare the allocator.
    pub fn peak() -> Option<u64> {
        panic!("not built yet (mcu-toolkit T62): the peak of the firmware's heap")
    }
}

// SAFETY: each method hands its arguments, unchanged, to the system's allocator, whose contract is this trait's.
unsafe impl GlobalAlloc for FirmwareHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps the contract of `GlobalAlloc::alloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the caller keeps the contract of `GlobalAlloc::dealloc`, and the block is the system's.
        unsafe { System.dealloc(pointer, layout) }
    }
}

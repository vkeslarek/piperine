//! `FirmwareHeap`, the allocator a firmware's `cdylib` declares for its heap to be measured, in one line:
//!
//! ```text
//! #[global_allocator]
//! static HEAP: FirmwareHeap = FirmwareHeap::new();
//! ```
//!
//! Without it the estimate of the heap says `not measured`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the library declares the allocator: it has been asked for memory.
static DECLARED: AtomicBool = AtomicBool::new(false);

thread_local! {
    // `const` values with no destructor: an allocator may reach them at any time.
    /// Whether this thread is a firmware's.
    static COUNTED: Cell<bool> = const { Cell::new(false) };
    /// The bytes it holds.
    static LIVE: Cell<u64> = const { Cell::new(0) };
    /// The most it held.
    static PEAK: Cell<u64> = const { Cell::new(0) };
}

/// The system's allocator, counting what is allocated on the firmware's thread.
#[derive(Default)]
pub struct FirmwareHeap;

impl FirmwareHeap {
    /// The allocator, its count at 0.
    pub const fn new() -> FirmwareHeap {
        FirmwareHeap
    }

    /// The most bytes the firmware of this thread held at once; `None` when the library does not declare the allocator.
    pub fn peak() -> Option<u64> {
        DECLARED.load(Ordering::Relaxed).then(|| PEAK.get())
    }

    /// Counts what this thread allocates from now on.
    pub(crate) fn count_this_thread() {
        COUNTED.set(true);
        LIVE.set(0);
        PEAK.set(0);
    }
}

// SAFETY: each method hands its arguments, unchanged, to the system's allocator, whose contract is this trait's. The
// counting allocates nothing.
unsafe impl GlobalAlloc for FirmwareHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        DECLARED.store(true, Ordering::Relaxed);
        // SAFETY: the caller keeps the contract of `GlobalAlloc::alloc`.
        let block = unsafe { System.alloc(layout) };
        if !block.is_null() && COUNTED.get() {
            let live = LIVE.get().saturating_add(layout.size() as u64);
            LIVE.set(live);
            PEAK.set(PEAK.get().max(live));
        }
        block
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if COUNTED.get() {
            LIVE.set(LIVE.get().saturating_sub(layout.size() as u64));
        }
        // SAFETY: the caller keeps the contract of `GlobalAlloc::dealloc`, and the block is the system's.
        unsafe { System.dealloc(pointer, layout) }
    }
}

//! A counting allocator for the tests that bound a run's memory. The target that uses it
//! installs one `#[global_allocator]` static of `HeapCounter` and calls `begin` before the run it measures and
//! `peak_since` after it. A dev-only crate: no product crate depends on it.
//!
//! Data path: the run measured → `HeapCounter` → its peak of live bytes since `begin`.

#![deny(missing_docs)]


use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

/// `System` that counts the bytes live and the most that were live since `begin`.
pub struct HeapCounter {
    /// Bytes currently allocated through this counter.
    live: AtomicUsize,
    /// Highest observed live byte count since the measurement began.
    peak: AtomicUsize,
    /// Serializes measurements because allocations are counted process-wide.
    turn: Mutex<()>,
}

impl HeapCounter {
    /// A counter at zero.
    pub const fn new() -> HeapCounter {
        HeapCounter { live: AtomicUsize::new(0), peak: AtomicUsize::new(0), turn: Mutex::new(()) }
    }

    /// The measuring turn: the allocator counts the whole process, so a test that measures holds the turn for its whole
    /// body and no other measuring test allocates beside it.
    pub fn alone(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Starts a measurement: the peak restarts from what is live now, which is returned.
    pub fn begin(&self) -> usize {
        let live = self.live.load(Ordering::SeqCst);
        self.peak.store(live, Ordering::SeqCst);
        live
    }

    /// The most live bytes since `begin`, less the `base` that `begin` returned.
    pub fn peak_since(&self, base: usize) -> usize {
        self.peak.load(Ordering::SeqCst).saturating_sub(base)
    }

    /// Counts `by` more live bytes and raises the peak.
    fn grew(&self, by: usize) {
        let now = self.live.fetch_add(by, Ordering::SeqCst) + by;
        self.peak.fetch_max(now, Ordering::SeqCst);
    }
}

// SAFETY: every call forwards to `System`; the counters only observe the sizes.
unsafe impl GlobalAlloc for HeapCounter {
    /// Allocates through the system allocator and counts successful allocations.
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            self.grew(layout.size());
        }
        ptr
    }

    /// Allocates zeroed memory through the system allocator and counts successes.
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            self.grew(layout.size());
        }
        ptr
    }

    /// Releases memory through the system allocator and subtracts its size from the live count.
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        self.live.fetch_sub(layout.size(), Ordering::SeqCst);
    }

    /// Resizes a system allocation and updates the live and peak counts on success.
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new = unsafe { System.realloc(ptr, layout, new_size) };
        if !new.is_null() {
            if new_size >= layout.size() {
                self.grew(new_size - layout.size());
            } else {
                self.live.fetch_sub(layout.size() - new_size, Ordering::SeqCst);
            }
        }
        new
    }
}

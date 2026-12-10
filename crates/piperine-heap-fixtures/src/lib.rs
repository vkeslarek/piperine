//! A counting allocator for the tests that bound a run's memory. The target that uses it
//! installs one `#[global_allocator]` static of `HeapCounter` and calls `begin` before the run it measures and
//! `peak_since` (or `allocations_since`) after it. A dev-only crate: no product crate depends on it.
//!
//! Data path: the run measured → `HeapCounter` → its peak of live bytes since `begin`.

#![deny(missing_docs)]


use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

/// `System` that counts the bytes live, the most that were live since `begin`, and the allocations made.
pub struct HeapCounter {
    /// Bytes currently allocated through this counter.
    live: AtomicUsize,
    /// Highest observed live byte count since the measurement began.
    peak: AtomicUsize,
    /// Allocator calls that obtained memory (`alloc`, `alloc_zeroed`, `realloc`) since the process began.
    allocations: AtomicUsize,
    /// Serializes measurements because allocations are counted process-wide.
    turn: Mutex<()>,
}

impl HeapCounter {
    /// A counter at zero.
    pub const fn new() -> HeapCounter {
        HeapCounter { live: AtomicUsize::new(0), peak: AtomicUsize::new(0), allocations: AtomicUsize::new(0), turn: Mutex::new(()) }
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

    /// The allocation count now: the mark `allocations_since` is measured from.
    pub fn mark(&self) -> usize {
        self.allocations.load(Ordering::Relaxed)
    }

    /// The allocations made since `mark` (a call that obtained memory is one, whatever its size).
    pub fn allocations_since(&self, mark: usize) -> usize {
        self.mark().saturating_sub(mark)
    }

    /// Counts `by` more live bytes and raises the peak.
    fn grew(&self, by: usize) {
        self.allocations.fetch_add(1, Ordering::Relaxed);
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

#[cfg(test)]
mod tests {
    use super::HeapCounter;

    /// The allocator the tests of this crate run under.
    #[global_allocator]
    static COUNTER: HeapCounter = HeapCounter::new();

    #[test]
    fn the_counter_counts_allocations_and_keeps_the_peak_of_live_bytes() {
        // one test, so nothing else runs in the process while it counts: the test harness allocates on its own
        // thread when another test ends, and three tests beside each other counted its allocations now and then
        let _turn = COUNTER.alone();
        // a boxed value is one allocation
        let mark = COUNTER.mark();
        let boxed = Box::new(std::hint::black_box(7u64));
        assert_eq!(COUNTER.allocations_since(mark), 1);
        drop(boxed);
        // a reused vector is none
        let mut values: Vec<u64> = Vec::with_capacity(64);
        let mark = COUNTER.mark();
        for round in 0..10 {
            values.clear();
            values.extend((0..64).map(|value| value + round));
        }
        assert_eq!(COUNTER.allocations_since(mark), 0);
        // the peak of live bytes is unchanged by the count
        let base = COUNTER.begin();
        let block = vec![0u8; 4096];
        let held = COUNTER.peak_since(base);
        drop(block);
        assert!((4096..4096 + 512).contains(&held), "peak {held}");
        assert!(COUNTER.peak_since(base) >= 4096, "the peak stays after the release");
    }
}

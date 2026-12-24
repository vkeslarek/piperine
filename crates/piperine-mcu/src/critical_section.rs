//! The critical section of the crate `critical-section` on the simulated chip: the two symbols it calls, written by hand.
//!
//! A section does two things. It masks the interrupts of the firmware the calling thread runs, whose pending handlers run at
//! the end of the outermost one. And it holds `SectionLock`, a lock of the process: what a section protects may be a
//! `static`, which every firmware of the library shares, each on a thread of its own. On a thread that runs no firmware,
//! such as a unit test of a driver, a section is that lock alone.
//!
//! **While the firmware is parked** in a wait inside a section, the lock is lent (`SectionLock::lent`): two cores of one
//! library in one design run in turns, and the second would else wait for a lock the first cannot let go. What a section
//! still guarantees then: no handler and no other task of the same core runs until it ends, for they run on the parked
//! thread and the mask stays. Only another core of the library may enter a section meanwhile, never at the same time as
//! this one runs. So what two cores share through a `static` may change across a wait; what one core owns may not.

use std::cell::Cell;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use critical_section::RawRestoreState;

use crate::clock::FirmwareClock;

thread_local! {
    /// The sections this thread is inside.
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// The lock every critical section of this library holds, one thread at a time; the thread that holds it enters again
/// freely.
pub(crate) struct SectionLock {
    /// Whether a thread holds it.
    held: Mutex<bool>,
    /// Signalled when it is let go.
    free: Condvar,
}

/// The one lock of the library.
static SECTION_LOCK: SectionLock = SectionLock { held: Mutex::new(false), free: Condvar::new() };

impl SectionLock {
    /// Enters a section on this thread, the outermost waiting for the lock.
    fn enter() {
        if DEPTH.get() == 0 {
            SECTION_LOCK.hold();
        }
        DEPTH.set(DEPTH.get() + 1);
    }

    /// Leaves a section on this thread, the outermost letting the lock go. The end of a section that did not start is a
    /// panic: the lock would be another thread's.
    fn leave() {
        let Some(depth) = DEPTH.get().checked_sub(1) else {
            panic!("a critical section ended that did not start on this thread");
        };
        DEPTH.set(depth);
        if depth == 0 {
            SECTION_LOCK.let_go();
        }
    }

    /// Runs `act`, in which this thread is parked, with the lock lent to the other threads when this one holds it. It holds
    /// it again on return, and also when `act` unwinds: the end of the section that follows lets it go.
    pub(crate) fn lent<R>(act: impl FnOnce() -> R) -> R {
        if DEPTH.get() == 0 {
            return act();
        }
        SECTION_LOCK.let_go();
        let _loan = SectionLoan;
        act()
    }

    /// Waits for the lock and takes it.
    fn hold(&self) {
        let mut held = self.state();
        while *held {
            held = self.free.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
        *held = true;
    }

    /// Lets the lock go, to one thread that waits for it.
    fn let_go(&self) {
        *self.state() = false;
        self.free.notify_one();
    }

    /// Whether a thread holds the lock. Nothing panics while it is read, so a poisoned state is still right.
    fn state(&self) -> MutexGuard<'_, bool> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A lent lock, taken back when this is dropped.
struct SectionLoan;

impl Drop for SectionLoan {
    /// Waits for the lock and takes it.
    fn drop(&mut self) {
        SECTION_LOCK.hold();
    }
}

/// Enters a critical section.
// The name is the one `critical-section` 1.2 calls; no other item of the program defines it, since the feature `std` of
// that crate, which would, is off. The signature is the one it declares.
#[unsafe(no_mangle)]
extern "Rust" fn _critical_section_1_0_acquire() -> RawRestoreState {
    SectionLock::enter();
    if let Some(clock) = FirmwareClock::current() {
        clock.interrupts().borrow_mut().mask();
    }
}

/// Leaves a critical section; the outermost one then lets the pending handlers run.
// As above. The lock is let go before the handlers run: they enter sections of their own.
#[unsafe(no_mangle)]
extern "Rust" fn _critical_section_1_0_release(_state: RawRestoreState) {
    let clock = FirmwareClock::current();
    let outermost = clock.as_ref().is_some_and(|clock| clock.interrupts().borrow_mut().unmask());
    SectionLock::leave();
    if let Some(clock) = clock.filter(|_| outermost) {
        clock.deliver();
    }
}

/// The lock behind the critical sections of every core of one library.
pub(crate) struct SectionLock;

impl SectionLock {
    /// Runs `act` with the lock let go, when this thread holds it, and takes it back after it, also when `act` unwinds. The
    /// thread is parked in `act`, so nothing of its own core runs meanwhile.
    pub(crate) fn lent<R>(act: impl FnOnce() -> R) -> R {
        act()
    }
}

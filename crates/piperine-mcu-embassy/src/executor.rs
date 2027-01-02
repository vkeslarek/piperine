//! Embassy's executor on the firmware's thread.
//!
//! Embassy calls the pender whenever a task becomes ready. The flag it sets goes down just before the tasks are polled, so a
//! wake that comes during the poll leaves it up, and the wait asks it before the thread yields: no wake is lost.
//!
//! A task of Embassy lives in a `static`, and nothing takes it back when the run ends. A second transient in one process finds
//! the storage in use, and Embassy refuses the spawn (`SpawnError::Busy`); a firmware in a process of its own (`isolated`) does
//! not.

use std::sync::atomic::{AtomicBool, Ordering};

use embassy_executor::{Spawner, raw};
use piperine_mcu::clock::FirmwareClock;
use piperine_mcu::link::Stopped;
use piperine_mcu::peripheral::PadMask;
use piperine_mcu::tick::CallKind;

/// The executor of the firmware on this thread.
pub struct Executor;

impl Executor {
    /// Gives the spawner to `initialise`, then runs the tasks for ever; a pass over the ready tasks costs a poll. It is called
    /// from a firmware, once; on any other thread it is a panic.
    pub fn run(initialise: impl FnOnce(Spawner)) -> ! {
        let Some(clock) = FirmwareClock::current() else {
            panic!("Embassy's executor was started on a thread that runs no firmware");
        };
        // Embassy keeps both for ever: its wakers point at the executor, and may outlive the run.
        let ready: &'static AtomicBool = Box::leak(Box::new(AtomicBool::new(false)));
        let executor: &'static raw::Executor = Box::leak(Box::new(raw::Executor::new(std::ptr::from_ref(ready).cast_mut().cast())));
        initialise(executor.spawner());
        loop {
            clock.call(CallKind::Poll);
            ready.store(false, Ordering::Release);
            // SAFETY: the executor was made with a context the pender understands, and it is polled on this thread alone and
            // never from inside a task: this loop is the only caller.
            unsafe { executor.poll() };
            clock.block_until(None, PadMask::NONE, &mut |_| ready.load(Ordering::Acquire));
            if clock.is_released() {
                Executor::abandon();
            }
        }
    }

    /// Ends the thread of a firmware that goes on after the end of the run: by the unwind of the stop, or, when it already
    /// unwinds, by waiting until the simulator gives the thread up and says so.
    fn abandon() -> ! {
        if !std::thread::panicking() {
            std::panic::resume_unwind(Box::new(Stopped));
        }
        loop {
            std::thread::park();
        }
    }
}

/// What the raw executor calls when a task is ready.
#[unsafe(export_name = "__pender")]
extern "Rust" fn pender(context: *mut ()) {
    // SAFETY: `context` is the one `Executor::run` gave its raw executor, the only one of a program of this crate: a flag
    // that is never freed and is only used by atomic operations.
    let ready = unsafe { &*context.cast_const().cast::<AtomicBool>() };
    ready.store(true, Ordering::Release);
}

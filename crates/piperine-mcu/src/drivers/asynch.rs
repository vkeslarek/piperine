//! The async forms of the drivers, on the handles of the blocking ones and over the same peripherals.
//!
//! A future starts its transaction at its first poll, leaves its waker with the peripheral's interrupt source
//! (`FirmwareClock::wake_on`) and ends when the peripheral is done. Dropped half way it leaves the bus released.
//!
//! Two rules keep every wake. A future asks its peripheral first and leaves its waker after, with no call between, so
//! nothing can end in the gap. And it leaves the waker again at each poll that finds the work not done, since a source
//! forgets its wakers when it is raised.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use piperine_embedded::interrupt::InterruptSource;

use crate::drivers::DriverHandle;
use crate::peripheral::Peripheral;

pub mod adc;
pub mod delay;
pub mod gpio;
pub mod i2c;
pub mod spi;
pub mod uart;

/// The end of a peripheral's work, awaited: true when it is done, false when the run ended first and it never will be.
struct WorkEnd<'a, P, D> {
    /// The peripheral.
    handle: &'a DriverHandle<P>,
    /// The interrupt raised when the work may be done.
    source: InterruptSource,
    /// Whether it is.
    is_done: D,
}

impl<P: Peripheral, D: Fn(&P) -> bool + Unpin> Future for WorkEnd<'_, P, D> {
    type Output = bool;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<bool> {
        if self.handle.ask(|peripheral| (self.is_done)(peripheral)) {
            return Poll::Ready(true);
        }
        if self.handle.clock().is_released() {
            return Poll::Ready(false);
        }
        self.handle.clock().wake_on(self.source, context.waker().clone());
        Poll::Pending
    }
}

impl<P: Peripheral> DriverHandle<P> {
    /// Waits, as a task, until `is_done` holds, asked again whenever `source` is raised.
    fn end_of_work<D: Fn(&P) -> bool + Unpin>(&self, source: InterruptSource, is_done: D) -> WorkEnd<'_, P, D> {
        WorkEnd { handle: self, source, is_done }
    }
}

/// Work under way on a peripheral, undone when this is dropped before `finish`: a future dropped half way.
struct UnfinishedWork<'a, P: Peripheral, U: FnMut(&mut P)> {
    /// The peripheral.
    handle: &'a DriverHandle<P>,
    /// What undoes the work; `None` once it is finished.
    undo: Option<U>,
}

impl<'a, P: Peripheral, U: FnMut(&mut P)> UnfinishedWork<'a, P, U> {
    /// The work just started on `handle`.
    fn on(handle: &'a DriverHandle<P>, undo: U) -> UnfinishedWork<'a, P, U> {
        UnfinishedWork { handle, undo: Some(undo) }
    }

    /// The work is done: there is nothing to undo.
    fn finish(mut self) {
        self.undo = None;
    }
}

impl<P: Peripheral, U: FnMut(&mut P)> Drop for UnfinishedWork<'_, P, U> {
    /// Undoes the work, at the firmware time.
    fn drop(&mut self) {
        if let Some(undo) = self.undo.take() {
            self.handle.change(undo);
        }
    }
}

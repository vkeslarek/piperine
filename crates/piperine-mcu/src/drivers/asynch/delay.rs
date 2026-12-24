//! The delay, awaited.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use piperine_embedded::hal_async::delay::DelayNs;

use crate::clock::FirmwareClock;
use crate::simulated::{Simulated, SimulatedDelay};
use crate::tick::{Tick, TimeUnit};

/// An instant, awaited. It ends at once after the end of the run.
struct InstantReached<'a> {
    /// The firmware's clock.
    clock: &'a FirmwareClock,
    /// The instant.
    end: Tick,
    /// The waker the clock holds for the instant; it keeps it until then, whatever other polls come.
    left: Option<Waker>,
}

impl Future for InstantReached<'_> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        if self.clock.now() >= self.end || self.clock.is_released() {
            return Poll::Ready(());
        }
        if !self.left.as_ref().is_some_and(|left| left.will_wake(context.waker())) {
            self.clock.wake_at(self.end, context.waker().clone());
            self.left = Some(context.waker().clone());
        }
        Poll::Pending
    }
}

impl<'a> InstantReached<'a> {
    /// The instant `count` `unit`s from now, on the clock of `delay`.
    fn after(delay: &'a SimulatedDelay, count: u32, unit: TimeUnit) -> InstantReached<'a> {
        InstantReached { clock: &delay.clock, end: delay.end(count, unit), left: None }
    }
}

impl DelayNs for SimulatedDelay {
    /// Ends `ns` nanoseconds after its first poll.
    async fn delay_ns(&mut self, ns: u32) {
        InstantReached::after(self, ns, TimeUnit::Nanosecond).await;
    }

    /// Ends `us` microseconds after its first poll, rounded up once.
    async fn delay_us(&mut self, us: u32) {
        InstantReached::after(self, us, TimeUnit::Microsecond).await;
    }

    /// Ends `ms` milliseconds after its first poll, rounded up once.
    async fn delay_ms(&mut self, ms: u32) {
        InstantReached::after(self, ms, TimeUnit::Millisecond).await;
    }
}

impl DelayNs for Simulated {
    /// As the delay handle's.
    async fn delay_ns(&mut self, ns: u32) {
        DelayNs::delay_ns(&mut SimulatedDelay { clock: self.clock().clone() }, ns).await;
    }

    /// As the delay handle's.
    async fn delay_us(&mut self, us: u32) {
        DelayNs::delay_us(&mut SimulatedDelay { clock: self.clock().clone() }, us).await;
    }

    /// As the delay handle's.
    async fn delay_ms(&mut self, ms: u32) {
        DelayNs::delay_ms(&mut SimulatedDelay { clock: self.clock().clone() }, ms).await;
    }
}

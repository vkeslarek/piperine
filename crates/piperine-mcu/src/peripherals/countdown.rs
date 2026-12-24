//! A periodic timer.

use piperine_embedded::configuration::Duration;
use piperine_embedded::description::TimerId;
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, Peripheral, PeripheralBus};
use crate::peripherals::pwm_timer::count_clock::CountClock;
use crate::tick::{Tick, TickLength};

/// A period that ends again and again, each end at a whole count of periods from the start.
pub struct Countdown {
    /// The timer.
    timer: TimerId,
    /// The start of the first period.
    start: Tick,
    /// The clock that counts the periods.
    periods: CountClock,
    /// The periods ended at the last run.
    ended: u128,
    /// Whether one ended since the last `take`.
    is_done: bool,
}

impl Countdown {
    /// The timer `timer`, whose first period starts at `start`. A period of no tick is a panic of the firmware.
    pub fn new(timer: TimerId, start: Tick, period: Tick) -> Countdown {
        Countdown::counting(timer, start, CountClock::of_ticks(period))
    }

    /// The timer `timer` with the exact period `period`, which may be no whole number of ticks: each end is rounded on its
    /// own, so none adds to the next.
    pub(crate) fn every(timer: TimerId, start: Tick, period: Duration, resolution: TickLength) -> Countdown {
        Countdown::counting(timer, start, CountClock::at(1_000_000_000, period.nanoseconds, resolution))
    }

    /// The timer whose periods `periods` counts.
    fn counting(timer: TimerId, start: Tick, periods: CountClock) -> Countdown {
        Countdown { timer, start, periods, ended: 0, is_done: false }
    }

    /// Whether a period has ended since the last `take`.
    pub fn is_done(&self) -> bool {
        self.is_done
    }

    /// Forgets the ends so far; true when there was one.
    pub fn take(&mut self) -> bool {
        std::mem::take(&mut self.is_done)
    }

    /// The interrupt of the end of a period.
    pub fn source(&self) -> InterruptSource {
        InterruptSource::Timer(self.timer)
    }
}

impl Peripheral for Countdown {
    /// Ends a period and asks for the end of the next.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        let ended = self.periods.count_at(bus.now().since(self.start));
        if ended > self.ended {
            self.ended = ended;
            self.is_done = true;
            bus.raise(self.source());
        }
        let next = self.periods.instant(ended + 1).and_then(|span| self.start.0.checked_add(span.0));
        Attention { at: next.map(Tick), ..Attention::IDLE }
    }
}

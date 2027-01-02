//! Input capture: the count of a timer at the edges of a pin.

use piperine_embedded::capture::CaptureConfig;
use piperine_embedded::configuration::{Edge, Hertz};
use piperine_embedded::description::TimerId;
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, PadIndex, Peripheral, PeripheralBus};
use crate::peripherals::pwm_timer::count_clock::CountClock;
use crate::peripherals::pwm_timer::steady_pad::SteadyPad;
use crate::tick::{Tick, TickLength};

/// A capture channel. Its counts are those of the timer's clock over the prescale, from the start of the run; they wrap at
/// 2^32. The count of an instant is the last one whose own instant, to the nearest tick, is not after it.
pub struct InputCapture {
    /// The timer.
    timer: TimerId,
    /// The pin, with no filter.
    pad: SteadyPad,
    /// The edge that latches.
    edge: Edge,
    /// The counter.
    counter: CountClock,
    /// The count of the last edge latched, until it is taken.
    latched: Option<u32>,
    /// The count of the last rising edge.
    rise: Option<u32>,
    /// The count of the falling edge after it.
    fall: Option<u32>,
    /// The counts of the last whole period, and those of it the pin was high.
    period: Option<(u32, u32)>,
}

impl InputCapture {
    /// The channel of `timer` on `pad`, its timer clocked at `counter`. A prescale of 0 is a panic of the firmware.
    pub fn new(timer: TimerId, pad: PadIndex, config: &CaptureConfig, counter: Hertz, resolution: TickLength) -> InputCapture {
        InputCapture {
            timer,
            pad: SteadyPad::new(pad, Tick::ZERO),
            edge: config.edge,
            counter: CountClock::at(u64::from(counter.0), u64::from(config.prescale), resolution),
            latched: None,
            rise: None,
            fall: None,
            period: None,
        }
    }

    /// Whether an edge was latched since the last `take`.
    pub fn is_done(&self) -> bool {
        self.latched.is_some()
    }

    /// Takes the count of the last edge latched.
    pub fn take(&mut self) -> Option<u32> {
        self.latched.take()
    }

    /// The counts between the last two rising edges.
    pub fn period_counts(&self) -> Option<u32> {
        self.period.map(|(counts, _)| counts)
    }

    /// The counts the pin was high in the last whole period.
    pub fn high_counts(&self) -> Option<u32> {
        self.period.map(|(_, high)| high)
    }

    /// The interrupt of an edge latched.
    pub fn source(&self) -> InterruptSource {
        InterruptSource::Capture(self.timer)
    }

    /// One edge, rising or falling, at `count`: gives whether it is latched.
    fn cross(&mut self, is_rising: bool, count: u32) -> bool {
        if is_rising {
            if let (Some(rise), Some(fall)) = (self.rise, self.fall) {
                self.period = Some((count.wrapping_sub(rise), fall.wrapping_sub(rise)));
            }
            self.rise = Some(count);
            self.fall = None;
        } else {
            self.fall = Some(count);
        }
        let is_latched = match self.edge {
            Edge::Rising => is_rising,
            Edge::Falling => !is_rising,
            Edge::Any => true,
        };
        if is_latched {
            self.latched = Some(count);
        }
        is_latched
    }
}

impl Peripheral for InputCapture {
    /// Latches the count at the instant of each crossing.
    /// Latency 0: a capture is read from its edge, and a filtered pad asks for the instant it has held.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        let crossings = self.pad.observe(bus);
        if let Some(level) = self.pad.level() {
            let count = self.counter.count_at(bus.now()) as u32;
            // The last crossing gave the present level, and the one before it the other.
            for left in (0..crossings).rev() {
                if self.cross(level == (left % 2 == 0), count) {
                    bus.raise(self.source());
                }
            }
        }
        self.pad.attention(bus.now())
    }
}

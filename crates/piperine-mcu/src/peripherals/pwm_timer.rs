//! The timer behind the PWM channels and the power PWM: one counter, its outputs, and their edges committed ahead.

use piperine_embedded::configuration::{Hertz, Level};
use piperine_embedded::description::TimerId;
use piperine_embedded::interrupt::InterruptSource;
use piperine_embedded::power_pwm::{Alignment, IdleLevels, PwmEvent, UpdatePoint};

use crate::peripheral::{Attention, EventListener, PadIndex, Peripheral, PeripheralBus};
use crate::tick::{Tick, TickLength};

/// How the counter runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PwmTiming {
    /// The frequency of the period.
    pub frequency: Hertz,
    /// How a pulse sits in the period.
    pub alignment: Alignment,
    /// When a duty takes effect.
    pub update: UpdatePoint,
}

/// What an output drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PwmOutput {
    /// One pad, high for the duty.
    Single(PadIndex),
    /// Two pads, the second the complement of the first less the dead time.
    Pair {
        /// The high side.
        high: PadIndex,
        /// The low side.
        low: PadIndex,
        /// From the low side off to the high side on.
        rising: Tick,
        /// From the high side off to the low side on.
        falling: Tick,
        /// The levels while the outputs are disabled or the break holds.
        idle: IdleLevels,
    },
}

/// A pad that stops the outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakPad {
    /// The pad.
    pub pad: PadIndex,
    /// The level that stops them.
    pub active: Level,
    /// How long it must hold.
    pub filter: Tick,
}

/// One counter and its outputs, which share its period and phase. An output is named by the index `add` gave.
pub struct PwmTimer;

impl PwmTimer {
    /// The counter of `timer`, clocked at `counter`, stopped and with no output.
    pub fn new(_timer: TimerId, _counter: Hertz, _resolution: TickLength) -> PwmTimer {
        panic!("not built yet (mcu-toolkit T29): the timer of a PWM")
    }

    /// Sets how the counter runs; from the next period on when it already does.
    pub fn configure(&mut self, _timing: PwmTiming) {
        panic!("not built yet (mcu-toolkit T29): the frequency of a PWM")
    }

    /// How the counter runs; `None` before `configure`: the drivers of one timer must agree.
    pub fn timing(&self) -> Option<PwmTiming> {
        panic!("not built yet (mcu-toolkit T29): the timing of a PWM")
    }

    /// Adds an output, at duty 0, and gives its index. A single one runs at once, a pair after `enable`.
    pub fn add(&mut self, _output: PwmOutput) -> usize {
        panic!("not built yet (mcu-toolkit T29): an output of a PWM")
    }

    /// The counts of a period.
    pub fn period_counts(&self) -> u32 {
        panic!("not built yet (mcu-toolkit T29): the counts of a period")
    }

    /// Sets the duty of output `output` to `counts` of the period, at the update point.
    pub fn set_duty(&mut self, _output: usize, _counts: u32) {
        panic!("not built yet (mcu-toolkit T29): the duty of a PWM")
    }

    /// Lets the pairs switch, or puts them to their idle levels.
    pub fn enable(&mut self, _enabled: bool) {
        panic!("not built yet (mcu-toolkit T31): the outputs of a power PWM")
    }

    /// Tells `listener` of each `event` at its instant, from now on.
    pub fn subscribe(&mut self, _event: PwmEvent, _listener: Box<dyn EventListener>) {
        panic!("not built yet (mcu-toolkit T29): the events of a PWM")
    }

    /// Watches the break pad: while it holds its active level every pair is at its idle levels, and stays there until `clear`.
    pub fn watch_break(&mut self, _pad: BreakPad) {
        panic!("not built yet (mcu-toolkit T32): the break input")
    }

    /// Whether the break has tripped.
    pub fn tripped(&self) -> bool {
        panic!("not built yet (mcu-toolkit T32): the state of the break input")
    }

    /// Lets the pairs switch again after a break.
    pub fn clear(&mut self) {
        panic!("not built yet (mcu-toolkit T32): the clearing of the break input")
    }

    /// The interrupt of `event`.
    pub fn source(&self, _event: PwmEvent) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T29): the interrupt of a PWM")
    }
}

impl Peripheral for PwmTimer {
    /// Commits the edges up to the window, tells the listeners of the events, and serves the break.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T29): the edges of a PWM")
    }
}

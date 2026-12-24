//! A periodic timer.

use piperine_embedded::description::TimerId;
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, Peripheral, PeripheralBus};
use crate::tick::Tick;

/// A period that ends again and again, each end at a whole count of periods from the start.
pub struct Countdown;

impl Countdown {
    /// The timer `timer`, whose first period starts at `start`.
    pub fn new(_timer: TimerId, _start: Tick, _period: Tick) -> Countdown {
        panic!("not built yet (mcu-toolkit T34): the periodic timer")
    }

    /// Whether a period has ended since the last `take`.
    pub fn is_done(&self) -> bool {
        panic!("not built yet (mcu-toolkit T34): the end of a period")
    }

    /// Forgets the ends so far; true when there was one.
    pub fn take(&mut self) -> bool {
        panic!("not built yet (mcu-toolkit T34): the end of a period")
    }

    /// The interrupt of the end of a period.
    pub fn source(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T34): the interrupt of a timer")
    }
}

impl Peripheral for Countdown {
    /// Ends a period and asks for the end of the next.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T34): the periods of a timer")
    }
}

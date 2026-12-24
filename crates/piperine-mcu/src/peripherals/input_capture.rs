//! Input capture: the count of a timer at the edges of a pin.

use piperine_embedded::capture::CaptureConfig;
use piperine_embedded::configuration::Hertz;
use piperine_embedded::description::TimerId;
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, PadIndex, Peripheral, PeripheralBus};
use crate::tick::TickLength;

/// A capture channel. Its counts are those of the timer's clock over the prescale.
pub struct InputCapture;

impl InputCapture {
    /// The channel of `timer` on `pad`, its timer clocked at `counter`.
    pub fn new(_timer: TimerId, _pad: PadIndex, _config: &CaptureConfig, _counter: Hertz, _resolution: TickLength) -> InputCapture {
        panic!("not built yet (mcu-toolkit T34): input capture")
    }

    /// Whether an edge was latched since the last `take`.
    pub fn is_done(&self) -> bool {
        panic!("not built yet (mcu-toolkit T34): the edges of a capture channel")
    }

    /// Takes the count of the last edge latched.
    pub fn take(&mut self) -> Option<u32> {
        panic!("not built yet (mcu-toolkit T34): the count of an edge")
    }

    /// The counts between the last two rising edges.
    pub fn period_counts(&self) -> Option<u32> {
        panic!("not built yet (mcu-toolkit T34): the period of a captured wave")
    }

    /// The counts the pin was high in the last whole period.
    pub fn high_counts(&self) -> Option<u32> {
        panic!("not built yet (mcu-toolkit T34): the high time of a captured wave")
    }

    /// The interrupt of an edge latched.
    pub fn source(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T34): the interrupt of a capture channel")
    }
}

impl Peripheral for InputCapture {
    /// Latches the count at the instant of each crossing.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T34): the edges of a capture channel")
    }
}

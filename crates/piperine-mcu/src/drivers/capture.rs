//! Input capture.

use piperine_embedded::capture::{CaptureConfig, EdgeCapture};
use piperine_embedded::chip::ProvidesCapture;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::{PinId, TimerId};

use crate::simulated::Simulated;

/// A channel that latches the count of its timer at the edges of a pin.
pub struct SimulatedCapture;

impl EdgeCapture for SimulatedCapture {
    /// The count of the last edge not taken yet.
    fn edge(&mut self) -> Option<u32> {
        panic!("not built yet (mcu-toolkit T34): the count of an edge")
    }

    /// The counts between the last two rising edges.
    fn period_counts(&mut self) -> Option<u32> {
        panic!("not built yet (mcu-toolkit T34): the period of a captured wave")
    }

    /// The counts the pin was high in the last whole period.
    fn high_counts(&mut self) -> Option<u32> {
        panic!("not built yet (mcu-toolkit T34): the high time of a captured wave")
    }
}

impl ProvidesCapture for Simulated {
    type Capture = SimulatedCapture;

    /// Takes `timer` and `pin`.
    fn capture(&mut self, _timer: TimerId, _pin: PinId, _config: &CaptureConfig) -> Result<SimulatedCapture, ConfigError> {
        panic!("not built yet (mcu-toolkit T34): a capture channel")
    }
}

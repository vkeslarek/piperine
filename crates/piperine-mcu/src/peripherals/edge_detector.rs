//! The edge detector of a pin: it watches the pad and sees each crossing at its instant.

use piperine_embedded::configuration::Edge;
use piperine_embedded::description::PinId;
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, Peripheral, PeripheralBus};

/// The edges of one pin. It watches its pad only between `start` and `stop`.
pub struct EdgeDetector;

impl EdgeDetector {
    /// The detector of `pin`, stopped.
    pub fn new(_pin: PinId) -> EdgeDetector {
        panic!("not built yet (mcu-toolkit T22): the edge detector")
    }

    /// Watches for `edge` from now on; an edge seen before is forgotten.
    pub fn start(&mut self, _edge: Edge) {
        panic!("not built yet (mcu-toolkit T22): the start of an edge detector")
    }

    /// Watches no more.
    pub fn stop(&mut self) {
        panic!("not built yet (mcu-toolkit T22): the stop of an edge detector")
    }

    /// Whether an edge came since the last `take`.
    pub fn is_done(&self) -> bool {
        panic!("not built yet (mcu-toolkit T22): the edges of a pin")
    }

    /// Takes the first edge not taken yet: a rising or a falling one.
    pub fn take(&mut self) -> Option<Edge> {
        panic!("not built yet (mcu-toolkit T22): an edge of a pin")
    }

    /// The interrupt raised at each edge watched for.
    pub fn source(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T22): the interrupt of an edge")
    }
}

impl Peripheral for EdgeDetector {
    /// Counts the crossings since the last run by the pad's `edge` count, so one that came and went is seen.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T22): the crossings of a pin")
    }
}

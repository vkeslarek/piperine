//! The quadrature decoder: a count of the edges of an encoder.

use piperine_embedded::description::TimerId;

use crate::peripheral::{Attention, PadIndex, Peripheral, PeripheralBus};
use crate::tick::Tick;

/// An encoder's count, four to a cycle.
pub struct QuadratureDecoder;

impl QuadratureDecoder {
    /// The decoder of `timer` on the pads `a` and `b`; a level counts once it held for `filter`.
    pub fn new(_timer: TimerId, _a: PadIndex, _b: PadIndex, _filter: Tick) -> QuadratureDecoder {
        panic!("not built yet (mcu-toolkit T34): the quadrature decoder")
    }

    /// The count.
    pub fn count(&self) -> i32 {
        panic!("not built yet (mcu-toolkit T34): the count of an encoder")
    }

    /// Sets the count to 0.
    pub fn reset(&mut self) {
        panic!("not built yet (mcu-toolkit T34): the reset of an encoder")
    }

    /// The changes of both inputs at once, which count nothing.
    pub fn illegal_jumps(&self) -> u32 {
        panic!("not built yet (mcu-toolkit T34): the illegal jumps of an encoder")
    }
}

impl Peripheral for QuadratureDecoder {
    /// Counts the crossings by the order of the edges.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T34): the edges of an encoder")
    }
}

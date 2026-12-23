//! The row through which the host holds a node at a voltage: an ideal potential source from the node to `gnd` that is
//! there or not. The row has an unknown of its own, the current `i` through the source from the node to `gnd`.
//!
//! | The slot says | In the node's equation | The row |
//! | ------------- | ---------------------- | ------- |
//! | on            | `+ i`                  | `v(node) = value` |
//! | off           | nothing                | `i = 0` |
//!
//! Off, the row shares no value with the rest of the system: `i` is exactly 0 and the node's equation, its residual and
//! the scale of its tolerance are those of the circuit without the row. The positions are the same on and off, so one
//! symbolic analysis serves the whole run.

use crate::netlist::AnalogReference;

use super::cell::RealCell;

/// The row of one node the host may hold.
#[derive(Clone, Debug, PartialEq)]
pub struct ForceRow {
    /// The node held.
    node: AnalogReference,
    /// The unknown of the row: the current through the source, from the node to `gnd`.
    current: AnalogReference,
    /// The discrete slot that says whether the node is held, and at what voltage.
    slot: usize,
}

impl ForceRow {
    /// The bytes of the slot: the voltage, an `F64` at byte 0; whether the node is held, a byte at 8; zeros to the end.
    pub const SLOT_SIZE: usize = 16;
    /// Where the byte that says whether the node is held lies.
    const ON: usize = 8;

    /// The row that holds `node` with the unknown `current`, as discrete slot `slot` says.
    pub fn new(node: AnalogReference, current: AnalogReference, slot: u32) -> ForceRow {
        ForceRow { node, current, slot: slot as usize }
    }

    /// The voltage the bytes of a slot hold the node at; `None` when they do not hold it.
    pub fn held(bytes: &[u8]) -> Option<f64> {
        bytes.get(Self::ON).is_some_and(|on| *on != 0).then(|| RealCell::read(bytes))
    }

    /// The slot the row reads.
    pub(crate) fn slot(&self) -> usize {
        self.slot
    }

    /// The matrix positions of the row, whether it holds the node or not.
    pub(crate) fn positions(&self) -> [(AnalogReference, AnalogReference); 3] {
        let (node, current) = (&self.node, &self.current);
        [(node.clone(), current.clone()), (current.clone(), node.clone()), (current.clone(), current.clone())]
    }
}

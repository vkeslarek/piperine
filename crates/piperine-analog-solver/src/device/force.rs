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

use std::sync::Arc;
use crate::math::linear::{Stamp, StampList};
use crate::math::number::NumberScalar;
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

    /// The node, when the slot of the row in `slots` holds it.
    pub(crate) fn held_node(&self, slots: &[Arc<[u8]>]) -> Option<&AnalogReference> {
        Self::held(&slots[self.slot]).map(|_| &self.node)
    }

    /// The slot the row reads.
    pub(crate) fn slot(&self) -> usize {
        self.slot
    }

    /// The unknown of the row, whose equation holds the voltage.
    pub(crate) fn row(&self) -> &AnalogReference {
        &self.current
    }

    /// The matrix positions of the row, whether it holds the node or not.
    pub(crate) fn positions(&self) -> [(AnalogReference, AnalogReference); 3] {
        let (node, current) = (&self.node, &self.current);
        [(node.clone(), current.clone()), (current.clone(), node.clone()), (current.clone(), current.clone())]
    }

    /// Adds the row to a real solve: the voltage of the slot in `slots`, scaled as an independent source is by the
    /// continuation's `source_scale` (1 in every last solve of a sequence).
    pub(crate) fn stamp(&self, slots: &[Arc<[u8]>], source_scale: f64, out: &mut StampList<AnalogReference, f64>) {
        let held = Self::held(&slots[self.slot]);
        for (row, column, value) in self.matrix_entries(held.is_some()) {
            out.matrix(row, column, value);
        }
        out.right_hand_side(&self.current, held.map_or(0.0, |voltage| voltage * source_scale));
    }

    /// Adds the row to a small-signal system: a node held at a voltage has no small signal, `v(node) = 0`; one that is
    /// not held has the row `i = 0`. Neither has a right side.
    pub(crate) fn stamp_small_signal<E: NumberScalar>(&self, slots: &[Arc<[u8]>], matrix: &mut Vec<Stamp<AnalogReference, E>>) {
        let entries = self.matrix_entries(Self::held(&slots[self.slot]).is_some());
        matrix.extend(entries.map(|(row, column, value)| Stamp::Matrix(row.clone(), column.clone(), value)));
    }

    /// The matrix part. All three positions are stamped, a zero included, so the pattern never moves.
    fn matrix_entries<E: NumberScalar>(&self, on: bool) -> [(&AnalogReference, &AnalogReference, E); 3] {
        let (one, zero) = (num_traits::one::<E>(), num_traits::zero::<E>());
        let (coupling, own) = if on { (one, zero) } else { (zero, one) };
        let (node, current) = (&self.node, &self.current);
        [(node, current, coupling), (current, node, coupling), (current, current, own)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netlist::{AnalogNetlist, BranchIdentifier, NodeIdentifier};
    use num_complex::Complex64;

    /// The unknowns of the rows under test.
    const NODE: usize = 0;
    const CURRENT: usize = 1;

    /// One row over a netlist of a node and its force.
    struct OneRow;

    impl OneRow {
        /// The row, read from slot 0.
        fn row() -> ForceRow {
            let mut netlist = AnalogNetlist::new();
            let node = netlist.connect_node(NodeIdentifier::Anonymous(0));
            let current = netlist.connect_branch(BranchIdentifier::from("force(out)"));
            ForceRow::new(node, current, 0)
        }

        /// The slot that holds the node at `voltage`, or does not (`on`).
        fn slots(voltage: f64, on: bool) -> Vec<Arc<[u8]>> {
            let mut bytes = vec![0; ForceRow::SLOT_SIZE];
            bytes[..RealCell::WIDTH].copy_from_slice(&voltage.to_le_bytes());
            bytes[ForceRow::ON] = u8::from(on);
            vec![bytes.into()]
        }

        /// The matrix entries and the right side `stamps` add, in order.
        fn entries<E: NumberScalar>(stamps: &[Stamp<AnalogReference, E>]) -> (Vec<(usize, usize, E)>, Vec<(usize, E)>) {
            let (mut matrix, mut right) = (Vec::new(), Vec::new());
            for stamp in stamps {
                match stamp {
                    Stamp::Matrix(row, column, value) => matrix.push((row.index().expect("a row"), column.index().expect("a column"), *value)),
                    Stamp::RightHandSide(row, value) => right.push((row.index().expect("a row"), *value)),
                }
            }
            (matrix, right)
        }
    }

    #[test]
    fn a_held_node_is_at_the_voltage_through_the_current() {
        let mut stamps = StampList::default();
        OneRow::row().stamp(&OneRow::slots(2.5, true), 1.0, &mut stamps);
        let (matrix, right) = OneRow::entries(&stamps.to_vec());
        assert_eq!(matrix, [(NODE, CURRENT, 1.0), (CURRENT, NODE, 1.0), (CURRENT, CURRENT, 0.0)]);
        assert_eq!(right, [(CURRENT, 2.5)]);
    }

    #[test]
    fn a_node_not_held_shares_no_value_with_the_row() {
        let mut stamps = StampList::default();
        // the voltage of the last force is still in the slot
        OneRow::row().stamp(&OneRow::slots(2.5, false), 1.0, &mut stamps);
        let (matrix, right) = OneRow::entries(&stamps.to_vec());
        assert_eq!(matrix, [(NODE, CURRENT, 0.0), (CURRENT, NODE, 0.0), (CURRENT, CURRENT, 1.0)]);
        assert_eq!(right, [(CURRENT, 0.0)]);
    }

    #[test]
    fn the_voltage_follows_the_continuation_of_the_sources() {
        let mut stamps = StampList::default();
        OneRow::row().stamp(&OneRow::slots(2.0, true), 0.25, &mut stamps);
        assert_eq!(OneRow::entries(&stamps.to_vec()).1, [(CURRENT, 0.5)]);
    }

    #[test]
    fn a_small_signal_system_holds_the_node_at_zero_or_the_current_at_zero() {
        let (one, zero) = (Complex64::new(1.0, 0.0), Complex64::new(0.0, 0.0));
        for (on, coupling, own) in [(true, one, zero), (false, zero, one)] {
            let mut matrix: Vec<Stamp<AnalogReference, Complex64>> = Vec::new();
            OneRow::row().stamp_small_signal(&OneRow::slots(2.5, on), &mut matrix);
            let (entries, right) = OneRow::entries(&matrix);
            assert_eq!(entries, [(NODE, CURRENT, coupling), (CURRENT, NODE, coupling), (CURRENT, CURRENT, own)]);
            assert!(right.is_empty(), "a held node has no small signal");
        }
    }
}

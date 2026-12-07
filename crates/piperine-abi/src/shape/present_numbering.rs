//! The two numberings of pins while the raw layout still has one list of pins (step C of the migration, proposal
//! §7.2): the index of a pin in its table, which the reading view and the new vocabulary use, and the present pin
//! index it lowers to, which the raw cells and the per-pin bindings of the solvers use. Written to be deleted when the
//! raw layout flips (step D).
//!
//! A pin's row in its table is its rank among the present pins of its kind. The lowering writes each table's rows in
//! the order they were given, but for two moves: the parameters come first, and the ports take their places sorted
//! by position. So for a shape whose tables give their parameters first and their ports in position order, as every
//! producer of the tree does, the row is the one the builder gave.

use crate::raw::{RawShape, kind};
use crate::shape::index::{ContinuousPinIndex, DiscretePinIndex, EventPinIndex};

/// The row of one of the three pin tables a present pin is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PinRow {
    /// A row of the continuous pin table.
    Continuous(ContinuousPinIndex),
    /// A row of the discrete pin table.
    Discrete(DiscretePinIndex),
    /// A row of the event pin table.
    Event(EventPinIndex),
}

/// Both numberings of the pins of one present shape, with the translation each way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresentNumbering {
    /// The present index of each row of the continuous pin table.
    continuous: Vec<u32>,
    /// The present index of each row of the discrete pin table.
    discrete: Vec<u32>,
    /// The present index of each row of the event pin table.
    event: Vec<u32>,
    /// The row of each present pin; `None` for a pin of no known kind.
    rows: Vec<Option<PinRow>>,
}

impl PresentNumbering {
    /// The numberings of the pins of `shape`: each pin's row is its rank among the pins of its kind.
    pub fn of(shape: &RawShape<'_>) -> PresentNumbering {
        let mut numbering = PresentNumbering::default();
        for (present, pin) in shape.pins.iter().enumerate() {
            let row = numbering.next_row(pin.kind, present as u32);
            numbering.rows.push(row);
        }
        numbering
    }

    /// Gives the present pin `present` of `pin_kind` the next row of its table.
    fn next_row(&mut self, pin_kind: u32, present: u32) -> Option<PinRow> {
        let row = match pin_kind {
            kind::CONTINUOUS => PinRow::Continuous(ContinuousPinIndex::at(self.continuous.len() as u32)),
            kind::DISCRETE => PinRow::Discrete(DiscretePinIndex::at(self.discrete.len() as u32)),
            kind::EVENT => PinRow::Event(EventPinIndex::at(self.event.len() as u32)),
            _ => return None,
        };
        let table = match row {
            PinRow::Continuous(_) => &mut self.continuous,
            PinRow::Discrete(_) => &mut self.discrete,
            PinRow::Event(_) => &mut self.event,
        };
        table.push(present);
        Some(row)
    }

    /// The row of the present pin `present`; `None` past the list or for a pin of no known kind.
    pub fn row(&self, present: u32) -> Option<PinRow> {
        self.rows.get(present as usize).copied().flatten()
    }

    /// The continuous pin the present pin `present` is; `None` for a pin of another table, or none.
    pub fn continuous_pin_at(&self, present: u32) -> Option<ContinuousPinIndex> {
        match self.row(present) {
            Some(PinRow::Continuous(index)) => Some(index),
            _ => None,
        }
    }

    /// The discrete pin the present pin `present` is; `None` for a pin of another table, or none.
    pub fn discrete_pin_at(&self, present: u32) -> Option<DiscretePinIndex> {
        match self.row(present) {
            Some(PinRow::Discrete(index)) => Some(index),
            _ => None,
        }
    }

    /// The event pin the present pin `present` is; `None` for a pin of another table, or none.
    pub fn event_pin_at(&self, present: u32) -> Option<EventPinIndex> {
        match self.row(present) {
            Some(PinRow::Event(index)) => Some(index),
            _ => None,
        }
    }

    /// The present index of a row of a pin table; `None` past the end of its table.
    pub fn present(&self, row: PinRow) -> Option<u32> {
        match row {
            PinRow::Continuous(index) => self.continuous.get(index.position() as usize).copied(),
            PinRow::Discrete(index) => self.discrete.get(index.position() as usize).copied(),
            PinRow::Event(index) => self.event.get(index.position() as usize).copied(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{BIT, F64};
    use crate::shape::builder::ShapeBuilder;
    use crate::shape::specification::{ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, Linkage};

    #[test]
    fn a_pin_is_the_row_of_its_place_among_the_present_pins_of_its_kind_and_back() {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        builder.discrete_pin(DiscretePinSpecification::new("gain", &F64, Linkage::parameter()));
        builder.event_pin(EventPinSpecification::new("tick", Linkage::private()));
        builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(1)));
        builder.continuous_pin(ContinuousPinSpecification::new("inner", Linkage::private()));
        let shape = builder.freeze().expect("the shape freezes");
        let numbering = PresentNumbering::of(shape.raw());
        // Present order: gain, p, tick, q, inner.
        let rows = (0..5).map(|present| numbering.row(present)).collect::<Vec<_>>();
        let expected = [
            PinRow::Discrete(DiscretePinIndex::at(0)),
            PinRow::Continuous(ContinuousPinIndex::at(0)),
            PinRow::Event(EventPinIndex::at(0)),
            PinRow::Discrete(DiscretePinIndex::at(1)),
            PinRow::Continuous(ContinuousPinIndex::at(1)),
        ];
        assert_eq!(rows, expected.map(Some));
        for (present, row) in expected.into_iter().enumerate() {
            assert_eq!(numbering.present(row), Some(present as u32), "{row:?}");
        }
        assert_eq!((numbering.row(5), numbering.present(PinRow::Event(EventPinIndex::at(1)))), (None, None));
        let past = [PinRow::Continuous(ContinuousPinIndex::at(2)), PinRow::Discrete(DiscretePinIndex::at(2))];
        assert_eq!(past.map(|row| numbering.present(row)), [None, None]);
    }

    #[test]
    fn a_pin_is_found_only_in_its_own_table() {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        builder.discrete_pin(DiscretePinSpecification::new("d", &BIT, Linkage::private()));
        builder.event_pin(EventPinSpecification::new("e", Linkage::private()));
        let shape = builder.freeze().expect("the shape freezes");
        let numbering = PresentNumbering::of(shape.raw());
        assert_eq!((numbering.continuous_pin_at(0), numbering.discrete_pin_at(0), numbering.event_pin_at(0)), (Some(ContinuousPinIndex::at(0)), None, None));
        assert_eq!((numbering.continuous_pin_at(1), numbering.discrete_pin_at(1), numbering.event_pin_at(1)), (None, Some(DiscretePinIndex::at(0)), None));
        assert_eq!((numbering.continuous_pin_at(2), numbering.discrete_pin_at(2), numbering.event_pin_at(2)), (None, None, Some(EventPinIndex::at(0))));
    }
}

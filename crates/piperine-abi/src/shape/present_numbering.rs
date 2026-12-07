//! The two numberings of pins while the raw layout still has one list of pins (step C of the migration, proposal
//! §7.2): the index of a pin in its table, which the reading view and the new vocabulary use, and the present pin
//! index it lowers to, which the raw cells and the per-pin bindings of the solvers use. Written to be deleted when the
//! raw layout flips (step D).
//!
//! A pin's row in its table is its rank among the present pins of its kind. The lowering writes each table's rows in
//! the order they were given, but for two moves: the parameters come first, and the ports take their places sorted
//! by position. So for a shape whose tables give their parameters first and their ports in position order, as every
//! producer of the tree does, the row is the one the builder gave.
//!
//! [`PresentFrameMap`] is the other half of the scaffold: the solvers read what a function means through the
//! reading view, but still build its call frame of present cells, so the map gives, for each read, write and partial
//! position of a function, the present cell or cells it is, and for each row of an analog table its present input or
//! watch. Two rows are not one cell each: the strength of a stimulus is the two cells `RE` and `IM`, and a step bound
//! is a `CAP` watch, in no table. After the flip every position is its own cell, and the map is deleted with the
//! numbering.

use crate::raw::{RawShape, ShapeCell, ShapeFunction, cell, input, kind, part, watch};
use crate::shape::index::{
    ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, LimitIndex, OperatingPointVariableIndex, ReadPosition,
    SmallSignalSourceIndex, TraceIndex, WritePosition,
};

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

/// One present cell of a write, and the byte of the write where the cell starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameCell {
    /// The position of the cell in the present list of writes of the function.
    pub cell: u32,
    /// The byte of the write the cell starts at: 0, or 8 for the `IM` cell of a stimulus strength.
    pub byte_offset: u32,
}

/// The cells of one function's frame, by the positions of its reads, writes and partials.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct FunctionCells {
    /// The number of reads: a read position is its own cell.
    reads: u32,
    /// The present cells of each write, in write order.
    writes: Vec<Vec<FrameCell>>,
    /// The number of partials: a partial position is its own seed.
    partials: u32,
}

impl FunctionCells {
    /// The byte where the imaginary part of a stimulus strength starts.
    const IMAGINARY_OFFSET: u32 = 8;

    /// The cells of `function`: one per write, but two (`RE` then `IM` of one input) for a stimulus strength.
    fn of(function: &ShapeFunction<'_>) -> FunctionCells {
        let cells: Vec<&ShapeCell> = function.writes.iter().collect();
        let mut writes = Vec::new();
        let mut at = 0;
        while at < cells.len() {
            let written = cells[at];
            let imaginary = cells.get(at + 1).is_some_and(|next| {
                (written.kind, written.part) == (cell::INPUT, part::RE) && (next.kind, next.index, next.part) == (cell::INPUT, written.index, part::IM)
            });
            let mut write = vec![FrameCell { cell: at as u32, byte_offset: 0 }];
            if imaginary {
                write.push(FrameCell { cell: at as u32 + 1, byte_offset: Self::IMAGINARY_OFFSET });
            }
            at += write.len();
            writes.push(write);
        }
        FunctionCells { reads: function.reads.len() as u32, writes, partials: function.partials.len() as u32 }
    }
}

/// The present frame of every function and the present input or watch of every row of an analog table: the call
/// frames of the solvers, by the positions and rows of the reading view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresentFrameMap {
    /// The present input of each limit.
    limits: Vec<u32>,
    /// The present input of each small-signal source.
    small_signal_sources: Vec<u32>,
    /// The present watch of each crossing.
    crossings: Vec<u32>,
    /// The present watch of each operating-point variable.
    operating_point_variables: Vec<u32>,
    /// The present watch of each trace.
    traces: Vec<u32>,
    /// The `CAP` watch of each step-bound write: function, write position, watch.
    step_bounds: Vec<(u32, u32, u32)>,
    /// The cells of each function.
    functions: Vec<FunctionCells>,
}

impl PresentFrameMap {
    /// The frame map of `shape`: each analog row's present index is its place among the inputs or watches of its
    /// kind.
    pub fn of(shape: &RawShape<'_>) -> PresentFrameMap {
        let mut map = PresentFrameMap::default();
        for (present, item) in shape.inputs.iter().enumerate() {
            match item.kind {
                input::LIMIT => map.limits.push(present as u32),
                input::NOISE | input::STIM => map.small_signal_sources.push(present as u32),
                _ => {}
            }
        }
        for (present, item) in shape.watches.iter().enumerate() {
            match item.kind {
                watch::CROSS => map.crossings.push(present as u32),
                watch::VAR => map.operating_point_variables.push(present as u32),
                watch::TRACE => map.traces.push(present as u32),
                _ => {}
            }
        }
        for (function, item) in shape.functions.iter().enumerate() {
            let cells = FunctionCells::of(item);
            for (write, frame) in cells.writes.iter().enumerate() {
                let written = item.writes.get(frame[0].cell as usize);
                let cap = written.filter(|cell_written| cell_written.kind == cell::WATCH).map(|cell_written| cell_written.index);
                if let Some(watch_index) = cap.filter(|index| shape.watches.get(*index as usize).is_some_and(|w| w.kind == watch::CAP)) {
                    map.step_bounds.push((function as u32, write as u32, watch_index));
                }
            }
            map.functions.push(cells);
        }
        map
    }

    /// The present input of a limit; `None` past its table.
    pub fn limit_input(&self, limit: LimitIndex) -> Option<u32> {
        self.limits.get(limit.position() as usize).copied()
    }

    /// The present input of a small-signal source; `None` past its table.
    pub fn small_signal_source_input(&self, source: SmallSignalSourceIndex) -> Option<u32> {
        self.small_signal_sources.get(source.position() as usize).copied()
    }

    /// The present watch of a crossing; `None` past its table.
    pub fn crossing_watch(&self, crossing: CrossingIndex) -> Option<u32> {
        self.crossings.get(crossing.position() as usize).copied()
    }

    /// The present watch of an operating-point variable; `None` past its table.
    pub fn operating_point_variable_watch(&self, variable: OperatingPointVariableIndex) -> Option<u32> {
        self.operating_point_variables.get(variable.position() as usize).copied()
    }

    /// The present watch of a trace; `None` past its table.
    pub fn trace_watch(&self, trace: TraceIndex) -> Option<u32> {
        self.traces.get(trace.position() as usize).copied()
    }

    /// The `CAP` watch a function's step-bound write is; `None` for a write that is no step bound.
    pub fn step_bound_watch(&self, function: FunctionIndex, write: WritePosition) -> Option<u32> {
        let key = (function.position(), write.position());
        self.step_bounds.iter().find(|(f, w, _)| (*f, *w) == key).map(|(_, _, watch_index)| *watch_index)
    }

    /// The present read cell of a read position; `None` past the function's reads.
    pub fn read_cell(&self, function: FunctionIndex, read: ReadPosition) -> Option<u32> {
        let cells = self.functions.get(function.position() as usize)?;
        (read.position() < cells.reads).then_some(read.position())
    }

    /// The present write cells of a write position: one, or `RE` then `IM` for a stimulus strength.
    pub fn write_cells(&self, function: FunctionIndex, write: WritePosition) -> Option<&[FrameCell]> {
        self.functions.get(function.position() as usize)?.writes.get(write.position() as usize).map(Vec::as_slice)
    }

    /// The write position a present write cell belongs to, and the byte of the write where the cell starts.
    pub fn write_at_cell(&self, function: FunctionIndex, present: u32) -> Option<(WritePosition, u32)> {
        let cells = self.functions.get(function.position() as usize)?;
        cells.writes.iter().enumerate().find_map(|(write, frame)| {
            frame.iter().find(|frame_cell| frame_cell.cell == present).map(|frame_cell| (WritePosition::at(write as u32), frame_cell.byte_offset))
        })
    }

    /// The present seed of a partial position: the partials keep their order, so a position is its own seed.
    pub fn partial_seed(&self, function: FunctionIndex, partial: u32) -> Option<u32> {
        let cells = self.functions.get(function.position() as usize)?;
        (partial < cells.partials).then_some(partial)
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

    #[test]
    fn a_stimulus_strength_is_two_cells_and_a_step_bound_its_cap_watch_in_the_frame_map() {
        use crate::shape::lowering::Lowering;
        use crate::shape::specification::{
            CrossingSpecification, FunctionSpecification, LimitSpecification, Read, SmallSignalSourceKind, SmallSignalSourceSpecification,
            TermEnd, TermOperator, TermSpecification, Write,
        };
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let up = builder.event_pin(EventPinSpecification::new("up", Linkage::private()));
        let i = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let shot = builder.small_signal_source(SmallSignalSourceSpecification::new("shot", SmallSignalSourceKind::Noise));
        let vd = builder.limit(LimitSpecification::new("vd"));
        let drive = builder.small_signal_source(SmallSignalSourceSpecification::new("drive", SmallSignalSourceKind::Stimulus));
        let rise = builder.crossing(CrossingSpecification::new("rise", up));
        let mut function = FunctionSpecification::new("f");
        let v = function.read::<f64>(Read::continuous_pin_value(p));
        let strength = function.write_bytes(Write::small_signal_source_strength(drive), 16);
        let bound = function.write::<f64>(Write::step_bound());
        let current = function.write::<f64>(Write::term_value(i));
        function.write::<f64>(Write::small_signal_source_strength(shot));
        function.write::<f64>(Write::crossing_value(rise));
        function.partial_at(strength, 8, v, 0);
        function.partial(current, v);
        builder.function(function);
        let lowered = Lowering::of(&builder).expect("the shape lowers");
        let raw = lowered.buffer.shape();
        let map = PresentFrameMap::of(raw);
        let f = FunctionIndex::at(0);
        let cells = |write: WritePosition| map.write_cells(f, write).map(<[FrameCell]>::to_vec);
        assert_eq!(cells(strength), Some(vec![FrameCell { cell: 0, byte_offset: 0 }, FrameCell { cell: 1, byte_offset: 8 }]));
        assert_eq!(cells(bound), Some(vec![FrameCell { cell: 2, byte_offset: 0 }]));
        assert_eq!(cells(current), Some(vec![FrameCell { cell: 3, byte_offset: 0 }]));
        assert_eq!(cells(WritePosition::at(5)), None);
        assert_eq!((map.write_at_cell(f, 1), map.write_at_cell(f, 4), map.write_at_cell(f, 6)), (Some((strength, 8)), Some((WritePosition::at(3), 0)), None));
        // The partial on the imaginary byte is the raw partial on the `IM` cell, `to` 0; the later write moved by one.
        let raw_partials: Vec<(u32, u32)> = raw.functions.get(0).expect("f").partials.iter().map(|partial| (partial.write, partial.to)).collect();
        assert_eq!(raw_partials, [(1, 0), (3, 0)]);
        assert_eq!((map.partial_seed(f, 1), map.partial_seed(f, 2)), (Some(1), None));
        assert_eq!((map.read_cell(f, v), map.read_cell(f, ReadPosition::at(1))), (Some(0), None));
        // Inputs: the limit first, then the sources; watches: the crossing, then the `CAP` watch.
        assert_eq!((map.limit_input(vd), map.small_signal_source_input(shot), map.small_signal_source_input(drive)), (Some(0), Some(1), Some(2)));
        assert_eq!((map.crossing_watch(rise), map.step_bound_watch(f, bound), map.step_bound_watch(f, current)), (Some(0), Some(1), None));
        assert_eq!((map.operating_point_variable_watch(OperatingPointVariableIndex::at(0)), map.trace_watch(TraceIndex::at(0))), (None, None));
    }
}

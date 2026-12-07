//! The present call frames, by the positions of the reading view: written to be deleted when the call frames flip.
//!
//! A shape is the raw shape of the specification, but a call still passes the present frame: a list of read cells
//! and a list of write cells. Every read is its own cell, and so is every write but one: the strength of a stimulus
//! is the two cells `RE` and `IM`, so every write after it is one cell later than its position. The solvers also
//! keep their analog state by the present inputs and watches: the limits, then the small-signal sources, are the
//! inputs; the crossings, then one `CAP` watch per step-bound write (in function and write order), then the
//! operating-point variables, then the traces, are the watches. [`PresentFrameMap`] gives, for each position and row
//! of the view, its present cell, input or watch, and the byte length of every cell.

use crate::shape::index::{
    CrossingIndex, FunctionIndex, LimitIndex, OperatingPointVariableIndex, ReactionIndex, ReadPosition, SmallSignalSourceIndex, TraceIndex,
    WritePosition,
};
use crate::shape::specification::{Aspect, FunctionSpecification, SmallSignalSourceKind, TypedRead, TypedWrite};
use crate::shape::view::ShapeView;

/// One present cell of a write, and the byte of the write where the cell starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FrameCell {
    /// The position of the cell in the present list of writes of the function.
    pub cell: u32,
    /// The byte of the write the cell starts at: 0, or 8 for the `IM` cell of a stimulus strength.
    pub byte_offset: u32,
}

/// The cells of one function's frame, by the positions of its reads, writes and partials.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct FunctionCells {
    /// The byte length of each read cell: a read position is its own cell.
    reads: Vec<usize>,
    /// The present cells of each write, in write order.
    writes: Vec<Vec<FrameCell>>,
    /// The byte length of each write cell, in cell order.
    write_lengths: Vec<usize>,
    /// The number of partials: a partial position is its own seed.
    partials: u32,
}

impl FunctionCells {
    /// The byte where the imaginary part of a stimulus strength starts, and the length of each of its two cells.
    const IMAGINARY_OFFSET: u32 = 8;

    /// The byte length of each read cell of `reads`.
    fn read_lengths(reads: &[TypedRead]) -> Vec<usize> {
        reads.iter().map(|typed| typed.byte_length as usize).collect()
    }

    /// Whether `write` is the strength of a stimulus, which is two cells.
    fn is_stimulus_strength(view: &ShapeView<'_>, write: &TypedWrite) -> bool {
        write.write.aspect() == Aspect::SmallSignalSourceStrength
            && view.tables().small_signal_sources.get(write.write.index() as usize).is_some_and(|source| source.kind == SmallSignalSourceKind::Stimulus)
    }

    /// The cells of `function`: one per write, but two (`RE` then `IM`) for a stimulus strength.
    fn of(view: &ShapeView<'_>, function: &FunctionSpecification<'_>) -> FunctionCells {
        let mut cells = FunctionCells { reads: Self::read_lengths(&function.reads), partials: function.partials.len() as u32, ..FunctionCells::default() };
        for write in &function.writes {
            let at = cells.write_lengths.len() as u32;
            if Self::is_stimulus_strength(view, write) {
                cells.writes.push(vec![FrameCell { cell: at, byte_offset: 0 }, FrameCell { cell: at + 1, byte_offset: Self::IMAGINARY_OFFSET }]);
                cells.write_lengths.extend([Self::IMAGINARY_OFFSET as usize; 2]);
            } else {
                cells.writes.push(vec![FrameCell { cell: at, byte_offset: 0 }]);
                cells.write_lengths.push(write.byte_length as usize);
            }
        }
        cells
    }
}

/// The present frame of every function and reaction, and the present input or watch of every row of an analog
/// table: the call frames of the solvers, by the positions and rows of the reading view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresentFrameMap {
    /// The number of limits: the small-signal sources follow them among the inputs.
    limits: u32,
    /// The number of small-signal sources.
    small_signal_sources: u32,
    /// The number of crossings: the step bounds follow them among the watches.
    crossings: u32,
    /// The number of operating-point variables: the traces follow them.
    operating_point_variables: u32,
    /// The number of traces.
    traces: u32,
    /// The `CAP` watch of each step-bound write: function, write position, watch.
    step_bounds: Vec<(u32, u32, u32)>,
    /// The cells of each function.
    functions: Vec<FunctionCells>,
    /// The byte length of each read cell of each reaction.
    reactions: Vec<Vec<usize>>,
}

impl PresentFrameMap {
    /// The frame map of the shape `view` reads.
    pub fn of(view: &ShapeView<'_>) -> PresentFrameMap {
        let tables = view.tables();
        let mut map = PresentFrameMap {
            limits: tables.limits.len() as u32,
            small_signal_sources: tables.small_signal_sources.len() as u32,
            crossings: tables.crossings.len() as u32,
            operating_point_variables: tables.operating_point_variables.len() as u32,
            traces: tables.traces.len() as u32,
            ..PresentFrameMap::default()
        };
        for (function, specification) in tables.functions.iter().enumerate() {
            for (write, typed) in specification.writes.iter().enumerate() {
                if typed.write.aspect() == Aspect::StepBound {
                    let watch = map.crossings + map.step_bounds.len() as u32;
                    map.step_bounds.push((function as u32, write as u32, watch));
                }
            }
            map.functions.push(FunctionCells::of(view, specification));
        }
        map.reactions = tables.reactions.iter().map(|reaction| FunctionCells::read_lengths(&reaction.reads)).collect();
        map
    }

    /// The present input of a limit; `None` past its table.
    pub fn limit_input(&self, limit: LimitIndex) -> Option<u32> {
        (limit.position() < self.limits).then_some(limit.position())
    }

    /// The present input of a small-signal source; `None` past its table.
    pub fn small_signal_source_input(&self, source: SmallSignalSourceIndex) -> Option<u32> {
        (source.position() < self.small_signal_sources).then_some(self.limits + source.position())
    }

    /// The present watch of a crossing; `None` past its table.
    pub fn crossing_watch(&self, crossing: CrossingIndex) -> Option<u32> {
        (crossing.position() < self.crossings).then_some(crossing.position())
    }

    /// The present watch of an operating-point variable; `None` past its table.
    pub fn operating_point_variable_watch(&self, variable: OperatingPointVariableIndex) -> Option<u32> {
        let first = self.crossings + self.step_bounds.len() as u32;
        (variable.position() < self.operating_point_variables).then_some(first + variable.position())
    }

    /// The present watch of a trace; `None` past its table.
    pub fn trace_watch(&self, trace: TraceIndex) -> Option<u32> {
        let first = self.crossings + self.step_bounds.len() as u32 + self.operating_point_variables;
        (trace.position() < self.traces).then_some(first + trace.position())
    }

    /// The `CAP` watch a function's step-bound write is; `None` for a write that is no step bound.
    pub fn step_bound_watch(&self, function: FunctionIndex, write: WritePosition) -> Option<u32> {
        let key = (function.position(), write.position());
        self.step_bounds.iter().find(|(f, w, _)| (*f, *w) == key).map(|(_, _, watch_index)| *watch_index)
    }

    /// The present read cell of a read position; `None` past the function's reads.
    pub fn read_cell(&self, function: FunctionIndex, read: ReadPosition) -> Option<u32> {
        let cells = self.functions.get(function.position() as usize)?;
        ((read.position() as usize) < cells.reads.len()).then_some(read.position())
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

    /// The byte length of each read cell of a function; `None` past the function table.
    pub fn read_lengths(&self, function: FunctionIndex) -> Option<&[usize]> {
        self.functions.get(function.position() as usize).map(|cells| cells.reads.as_slice())
    }

    /// The byte length of each write cell of a function, in cell order; `None` past the function table.
    pub fn write_lengths(&self, function: FunctionIndex) -> Option<&[usize]> {
        self.functions.get(function.position() as usize).map(|cells| cells.write_lengths.as_slice())
    }

    /// The byte length of each read cell of a reaction; `None` past the reaction table.
    pub fn reaction_read_lengths(&self, reaction: ReactionIndex) -> Option<&[usize]> {
        self.reactions.get(reaction.position() as usize).map(Vec::as_slice)
    }

    /// The present cell where each write of a function starts: the first cell of each write.
    pub fn write_starts(&self, function: FunctionIndex) -> Option<Vec<u32>> {
        let cells = self.functions.get(function.position() as usize)?;
        Some(cells.writes.iter().map(|write| write[0].cell).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::builder::ShapeBuilder;
    use crate::shape::specification::{
        ContinuousPinSpecification, CrossingSpecification, EventPinSpecification, LimitSpecification, Linkage, Read, SmallSignalSourceSpecification,
        TermEnd, TermOperator, TermSpecification, Write,
    };

    #[test]
    fn a_stimulus_strength_is_two_cells_and_a_step_bound_its_cap_watch_in_the_frame_map() {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let up = builder.event_pin(EventPinSpecification::new("up", Linkage::private()));
        let i = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let vd = builder.limit(LimitSpecification::new("vd"));
        let shot = builder.small_signal_source(SmallSignalSourceSpecification::new("shot", SmallSignalSourceKind::Noise));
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
        let shared = builder.freeze().expect("the shape freezes");
        let view = ShapeView::of(shared.raw()).expect("the view reads the shape");
        let map = PresentFrameMap::of(&view);
        let f = FunctionIndex::at(0);
        let cells = |write: WritePosition| map.write_cells(f, write).map(<[FrameCell]>::to_vec);
        assert_eq!(cells(strength), Some(vec![FrameCell { cell: 0, byte_offset: 0 }, FrameCell { cell: 1, byte_offset: 8 }]));
        assert_eq!(cells(bound), Some(vec![FrameCell { cell: 2, byte_offset: 0 }]));
        assert_eq!(cells(current), Some(vec![FrameCell { cell: 3, byte_offset: 0 }]));
        assert_eq!(cells(WritePosition::at(5)), None);
        assert_eq!((map.write_at_cell(f, 1), map.write_at_cell(f, 4), map.write_at_cell(f, 6)), (Some((strength, 8)), Some((WritePosition::at(3), 0)), None));
        assert_eq!(map.write_lengths(f), Some([8, 8, 8, 8, 8, 8].as_slice()));
        assert_eq!(map.write_starts(f), Some(vec![0, 2, 3, 4, 5]));
        assert_eq!((map.partial_seed(f, 1), map.partial_seed(f, 2)), (Some(1), None));
        assert_eq!((map.read_cell(f, v), map.read_cell(f, ReadPosition::at(1))), (Some(0), None));
        // Inputs: the limit first, then the sources; watches: the crossing, then the `CAP` watch.
        assert_eq!((map.limit_input(vd), map.small_signal_source_input(shot), map.small_signal_source_input(drive)), (Some(0), Some(1), Some(2)));
        assert_eq!((map.crossing_watch(rise), map.step_bound_watch(f, bound), map.step_bound_watch(f, current)), (Some(0), Some(1), None));
        assert_eq!((map.operating_point_variable_watch(OperatingPointVariableIndex::at(0)), map.trace_watch(TraceIndex::at(0))), (None, None));
    }
}

//! The reading view over the shapes of the fixtures: the view of each worked example's frozen shape lists the
//! tables its builder was given, and the two numberings of pins translate one into the other and back on every
//! fixture's shape, and the present frame map reaches every present cell, input and watch once.

use piperine_abi::raw::RawShape;
use piperine_abi::shape::builder::ShapeBuilder;
use piperine_abi::shape::present_numbering::{FrameCell, PinRow, PresentFrameMap, PresentNumbering};
use piperine_abi::shape::index::{
    ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, LimitIndex, OperatingPointVariableIndex, ReadPosition,
    SmallSignalSourceIndex, TraceIndex, WritePosition,
};
use piperine_abi::shape::view::ShapeView;
use piperine_device_fixtures::analog::FixtureModules;
use piperine_device_fixtures::circuit::{Capacitor, Resistor};
use piperine_device_fixtures::digital::DataFlipFlop;
use piperine_device_fixtures::examples::{DigitalToAnalog, LimitingDiode};
use piperine_device_fixtures::mixed_design::Comparator;

/// The worked examples of ABI §11 and the checks the view of their shapes is held to.
struct WorkedExamples;

impl WorkedExamples {
    /// The builder of each of the six examples, by name.
    fn each() -> [(&'static str, ShapeBuilder); 6] {
        [
            ("resistor", Resistor::builder()),
            ("diode", LimitingDiode::builder()),
            ("capacitor", Capacitor::builder()),
            ("flip-flop", DataFlipFlop::builder()),
            ("comparator", Comparator::builder()),
            ("converter", DigitalToAnalog::builder()),
        ]
    }

    /// Every pin of `shape` translates to its row and back, every row of the three tables to its pin and back, and
    /// the tables together hold as many rows as the shape holds pins.
    fn assert_bijection(name: &str, shape: &RawShape<'_>) {
        let numbering = PresentNumbering::of(shape);
        for present in 0..shape.pins.len() as u32 {
            let row = numbering.row(present).unwrap_or_else(|| panic!("{name}: pin {present} is a row of a table"));
            assert_eq!(numbering.present(row), Some(present), "{name}: {row:?}");
        }
        assert_eq!(numbering.row(shape.pins.len() as u32), None, "{name}: no row past the last pin");
        let tables: [fn(u32) -> PinRow; 3] = [
            |row| PinRow::Continuous(ContinuousPinIndex::at(row)),
            |row| PinRow::Discrete(DiscretePinIndex::at(row)),
            |row| PinRow::Event(EventPinIndex::at(row)),
        ];
        let mut rows = 0;
        for table in tables {
            let mut next = 0;
            while let Some(present) = numbering.present(table(next)) {
                assert_eq!(numbering.row(present), Some(table(next)), "{name}: pin {present}");
                next += 1;
            }
            rows += next as usize;
        }
        assert_eq!(rows, shape.pins.len(), "{name}: every pin is in one table");
    }
}

#[test]
fn the_view_of_each_worked_example_lists_what_its_builder_was_given() {
    for (name, builder) in WorkedExamples::each() {
        let shape = builder.freeze().unwrap_or_else(|refused| panic!("{name} freezes: {refused}"));
        let view = ShapeView::of(shape.raw()).unwrap_or_else(|refused| panic!("the view reads the {name}: {refused}"));
        let given = builder.tables();
        assert!(!given.functions.is_empty() || !given.reactions.is_empty(), "{name} has code");
        assert_eq!(view.tables(), &given, "the tables of the {name}");
    }
}

#[test]
fn the_numbering_of_pins_is_a_bijection_on_every_fixture_shape() {
    for module in FixtureModules::all().each() {
        WorkedExamples::assert_bijection(module.name().as_str(), module.prototype());
    }
    for (name, builder) in WorkedExamples::each() {
        let shape = builder.freeze().unwrap_or_else(|refused| panic!("{name} freezes: {refused}"));
        WorkedExamples::assert_bijection(name, shape.raw());
    }
}

/// The checks the present frame map of one shape is held to.
struct FrameMapCheck;

impl FrameMapCheck {
    /// The indices `present` gives for rows 0, 1, … until the first row past its table.
    fn rows(present: impl Fn(u32) -> Option<u32>) -> Vec<u32> {
        (0..).map_while(present).collect()
    }

    /// The map of `shape` covers every present read, write cell, partial, input and watch exactly once, and each
    /// raw partial, moved to its write and back, is itself; returns how many two-cell writes and step bounds it saw.
    fn assert_bijection(name: &str, shape: &RawShape<'_>) -> (usize, usize) {
        let map = PresentFrameMap::of(shape);
        let (mut strengths, mut bounds) = (0, 0);
        for (position, function) in shape.functions.iter().enumerate() {
            let index = FunctionIndex::at(position as u32);
            let reads = Self::rows(|read| map.read_cell(index, ReadPosition::at(read)));
            assert_eq!(reads, (0..function.reads.len() as u32).collect::<Vec<_>>(), "{name}: reads of function {position}");
            let seeds = Self::rows(|partial| map.partial_seed(index, partial));
            assert_eq!(seeds, (0..function.partials.len() as u32).collect::<Vec<_>>(), "{name}: partials of function {position}");
            let writes: Vec<Vec<FrameCell>> = (0..).map_while(|write| map.write_cells(index, WritePosition::at(write)).map(<[FrameCell]>::to_vec)).collect();
            let cells: Vec<u32> = writes.iter().flatten().map(|frame_cell| frame_cell.cell).collect();
            assert_eq!(cells, (0..function.writes.len() as u32).collect::<Vec<_>>(), "{name}: write cells of function {position}");
            strengths += writes.iter().filter(|write| write.len() == 2).count();
            bounds += (0..writes.len() as u32).filter(|write| map.step_bound_watch(index, WritePosition::at(*write)).is_some()).count();
            for partial in function.partials.iter() {
                let (write, offset) = map.write_at_cell(index, partial.write).unwrap_or_else(|| panic!("{name}: a partial's cell is a write"));
                let back = map.write_cells(index, write).and_then(|frame| frame.iter().find(|frame_cell| frame_cell.byte_offset == offset));
                assert_eq!(back.map(|frame_cell| frame_cell.cell), Some(partial.write), "{name}: function {position}");
            }
        }
        let mut inputs = Self::rows(|row| map.limit_input(LimitIndex::at(row)));
        inputs.extend(Self::rows(|row| map.small_signal_source_input(SmallSignalSourceIndex::at(row))));
        inputs.sort_unstable();
        assert_eq!(inputs, (0..shape.inputs.len() as u32).collect::<Vec<_>>(), "{name}: inputs");
        let mut watches = Self::rows(|row| map.crossing_watch(CrossingIndex::at(row)));
        watches.extend(Self::rows(|row| map.operating_point_variable_watch(OperatingPointVariableIndex::at(row))));
        watches.extend(Self::rows(|row| map.trace_watch(TraceIndex::at(row))));
        for (position, function) in shape.functions.iter().enumerate() {
            let index = FunctionIndex::at(position as u32);
            watches.extend((0..function.writes.len() as u32).filter_map(|write| map.step_bound_watch(index, WritePosition::at(write))));
        }
        watches.sort_unstable();
        assert_eq!(watches, (0..shape.watches.len() as u32).collect::<Vec<_>>(), "{name}: watches");
        (strengths, bounds)
    }
}

#[test]
fn the_frame_map_is_a_bijection_onto_the_present_cells_of_every_fixture_shape() {
    let (mut strengths, mut bounds) = (0, 0);
    for module in FixtureModules::all().each() {
        let (two_cells, step_bounds) = FrameMapCheck::assert_bijection(module.name().as_str(), module.prototype());
        (strengths, bounds) = (strengths + two_cells, bounds + step_bounds);
    }
    for (name, builder) in WorkedExamples::each() {
        let shape = builder.freeze().unwrap_or_else(|refused| panic!("{name} freezes: {refused}"));
        FrameMapCheck::assert_bijection(name, shape.raw());
    }
    assert!(strengths > 0 && bounds > 0, "a stimulus strength ({strengths}) and a step bound ({bounds}) are among the shapes");
}

#[test]
fn a_partial_of_the_view_reaches_the_present_partial_through_the_frame_map() {
    for module in FixtureModules::all().each() {
        let shape = module.prototype();
        let Ok(view) = ShapeView::of(shape) else { continue };
        let map = PresentFrameMap::of(shape);
        for ((index, function), present) in view.functions().zip(shape.functions.iter()) {
            for (specification, partial) in function.partials.iter().zip(present.partials.iter()) {
                let frame = map.write_cells(index, specification.write).expect("the write has cells");
                let reached = frame.iter().rev().find(|frame_cell| frame_cell.byte_offset <= specification.write_offset).expect("a cell starts the write");
                assert_eq!((reached.cell, specification.write_offset - reached.byte_offset), (partial.write, partial.to), "{}", module.name().as_str());
                assert_eq!(map.read_cell(index, specification.read), Some(partial.read));
            }
        }
    }
}

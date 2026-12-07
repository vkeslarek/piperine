//! The reading view over the shapes of the fixtures: the view of each worked example's frozen shape lists the
//! tables its builder was given, and the present frame map reaches every present cell, input and watch once.

use piperine_abi::raw::RawShape;
use piperine_abi::shape::builder::ShapeBuilder;
use piperine_abi::shape::present_frames::{FrameCell, PresentFrameMap};
use piperine_abi::shape::index::{
    CrossingIndex, LimitIndex, OperatingPointVariableIndex, ReadPosition, SmallSignalSourceIndex, TraceIndex, WritePosition,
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

/// The checks the present frame map of one shape is held to.
struct FrameMapCheck;

impl FrameMapCheck {
    /// The indices `present` gives for rows 0, 1, … until the first row past its table.
    fn rows(present: impl Fn(u32) -> Option<u32>) -> Vec<u32> {
        (0..).map_while(present).collect()
    }

    /// The map of `shape` gives each function's reads, write cells and partials the present cells 0, 1, … in order,
    /// each limit and small-signal source one input and each crossing, step bound, operating-point variable and trace
    /// one watch; returns how many two-cell writes and step bounds it saw.
    fn assert_bijection(name: &str, shape: &RawShape<'_>) -> (usize, usize) {
        let view = ShapeView::of(shape).unwrap_or_else(|refused| panic!("the view reads the {name}: {refused}"));
        let map = PresentFrameMap::of(&view);
        let (mut strengths, mut bounds, mut step_watches) = (0, 0, Vec::new());
        for (index, function) in view.functions() {
            let position = index.position();
            let reads = Self::rows(|read| map.read_cell(index, ReadPosition::at(read)));
            assert_eq!(reads, (0..function.reads.len() as u32).collect::<Vec<_>>(), "{name}: reads of function {position}");
            let seeds = Self::rows(|partial| map.partial_seed(index, partial));
            assert_eq!(seeds, (0..function.partials.len() as u32).collect::<Vec<_>>(), "{name}: partials of function {position}");
            let writes: Vec<Vec<FrameCell>> = (0..).map_while(|write| map.write_cells(index, WritePosition::at(write)).map(<[FrameCell]>::to_vec)).collect();
            assert_eq!(writes.len(), function.writes.len(), "{name}: writes of function {position}");
            let cells: Vec<u32> = writes.iter().flatten().map(|frame_cell| frame_cell.cell).collect();
            assert_eq!(cells, (0..cells.len() as u32).collect::<Vec<_>>(), "{name}: write cells of function {position}");
            for cell in cells {
                let (write, offset) = map.write_at_cell(index, cell).unwrap_or_else(|| panic!("{name}: cell {cell} is a write"));
                let back = map.write_cells(index, write).and_then(|frame| frame.iter().find(|frame_cell| frame_cell.byte_offset == offset));
                assert_eq!(back.map(|frame_cell| frame_cell.cell), Some(cell), "{name}: function {position}");
            }
            strengths += writes.iter().filter(|write| write.len() == 2).count();
            let function_bounds: Vec<u32> = (0..writes.len() as u32).filter_map(|write| map.step_bound_watch(index, WritePosition::at(write))).collect();
            bounds += function_bounds.len();
            step_watches.extend(function_bounds);
        }
        let mut inputs = Self::rows(|row| map.limit_input(LimitIndex::at(row)));
        inputs.extend(Self::rows(|row| map.small_signal_source_input(SmallSignalSourceIndex::at(row))));
        inputs.sort_unstable();
        assert_eq!(inputs, (0..(shape.limits.len() + shape.small_signal_sources.len()) as u32).collect::<Vec<_>>(), "{name}: inputs");
        let mut watches = Self::rows(|row| map.crossing_watch(CrossingIndex::at(row)));
        watches.extend(Self::rows(|row| map.operating_point_variable_watch(OperatingPointVariableIndex::at(row))));
        watches.extend(Self::rows(|row| map.trace_watch(TraceIndex::at(row))));
        watches.extend(step_watches.iter().copied());
        watches.sort_unstable();
        let expected = shape.crossings.len() + step_watches.len() + shape.operating_point_variables.len() + shape.traces.len();
        assert_eq!(watches, (0..expected as u32).collect::<Vec<_>>(), "{name}: watches");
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

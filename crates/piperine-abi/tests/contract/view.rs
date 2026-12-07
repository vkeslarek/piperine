//! The reading view over the shapes of the fixtures: the view of each worked example's frozen shape lists the
//! tables its builder was given, and the frame lengths give one buffer per read and per write of every fixture shape.

use piperine_abi::raw::RawShape;
use piperine_abi::shape::builder::ShapeBuilder;
use piperine_abi::shape::frame_lengths::FrameLengths;
use piperine_abi::shape::specification::Aspect;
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

/// The checks the frame lengths of one shape are held to.
struct FrameLengthsCheck;

impl FrameLengthsCheck {
    /// The frame lengths of `shape` give each function one buffer per read and one per write, in the shape's own
    /// order, each of the length the view gives its aspect, and each reaction one buffer per read; returns how many
    /// stimulus strengths (one write of 16 bytes) and step bounds it saw.
    fn assert_one_buffer_per_entry(name: &str, shape: &RawShape<'_>) -> (usize, usize) {
        let view = ShapeView::of(shape).unwrap_or_else(|refused| panic!("the view reads the {name}: {refused}"));
        let lengths = FrameLengths::of(&view);
        let (mut strengths, mut bounds) = (0, 0);
        for (index, function) in view.functions() {
            let position = index.position();
            let reads: Vec<usize> = function.reads.iter().map(|typed| view.read_length(typed.read).expect("a read's row exists") as usize).collect();
            assert_eq!(lengths.read_lengths_of(index), Some(reads.as_slice()), "{name}: reads of function {position}");
            let writes: Vec<usize> = function.writes.iter().map(|typed| view.write_length(typed.write).expect("a write's row exists") as usize).collect();
            assert_eq!(lengths.write_lengths_of(index), Some(writes.as_slice()), "{name}: writes of function {position}");
            assert_eq!(lengths.partials_of(index), Some(function.partials.len()), "{name}: partials of function {position}");
            strengths += function.writes.iter().zip(&writes).filter(|(typed, length)| typed.write.aspect() == Aspect::SmallSignalSourceStrength && **length == 16).count();
            bounds += function.writes.iter().filter(|typed| typed.write.aspect() == Aspect::StepBound).count();
        }
        for (index, reaction) in view.reactions() {
            let reads: Vec<usize> = reaction.reads.iter().map(|typed| view.read_length(typed.read).expect("a read's row exists") as usize).collect();
            assert_eq!(lengths.reaction_read_lengths_of(index), Some(reads.as_slice()), "{name}: reads of reaction {}", index.position());
        }
        (strengths, bounds)
    }
}

#[test]
fn the_frame_lengths_give_one_buffer_per_read_and_write_of_every_fixture_shape() {
    let (mut strengths, mut bounds) = (0, 0);
    for device_type in FixtureModules::all().each() {
        let (sixteen_bytes, step_bounds) = FrameLengthsCheck::assert_one_buffer_per_entry(device_type.name().as_str(), device_type.default_shape());
        (strengths, bounds) = (strengths + sixteen_bytes, bounds + step_bounds);
    }
    for (name, builder) in WorkedExamples::each() {
        let shape = builder.freeze().unwrap_or_else(|refused| panic!("{name} freezes: {refused}"));
        FrameLengthsCheck::assert_one_buffer_per_entry(name, shape.raw());
    }
    assert!(strengths > 0 && bounds > 0, "a stimulus strength ({strengths}) and a step bound ({bounds}) are among the shapes");
}

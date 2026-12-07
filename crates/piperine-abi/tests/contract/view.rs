//! The reading view over the shapes of the fixtures: the view of each worked example's frozen shape lists the
//! tables its builder was given, and the two numberings of pins translate one into the other and back on every
//! fixture's shape.

use piperine_abi::raw::RawShape;
use piperine_abi::shape::builder::ShapeBuilder;
use piperine_abi::shape::present_numbering::{PinRow, PresentNumbering};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, EventPinIndex};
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

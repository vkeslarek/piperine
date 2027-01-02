//! `ShapePrinter`: the statements of a `shape()`. The rows the plan made, which grow with a design, are records of the
//! table file (`TableWriter::shape` writes them, `runtime/shape_table.rs` reads them), so the source holds one statement
//! that declares them all and the frozen shape as the value: `rustc` pays nothing per row (design.md §6.1).

use std::collections::BTreeSet;

use crate::print::{LibraryPrinter, Text};
use crate::runtime::tables::TableSection;

/// Prints the statements that build a shape from the table file and records the ABI items they name.
#[derive(Debug, Default)]
pub struct ShapePrinter {
    uses: BTreeSet<&'static str>,
}

impl ShapePrinter {
    /// A shape printer with no recorded imports.
    pub fn new() -> ShapePrinter {
        ShapePrinter::default()
    }

    /// The paths of every ABI item a printed shape names, sorted: what its file imports.
    pub fn uses(&self) -> &BTreeSet<&'static str> {
        &self.uses
    }

    /// The statements of the shape that `owner` (a body or a unit, `TableSection`) owns: a new builder, the rows of the
    /// table file declared into it, and the frozen shape as the value.
    pub fn prototype(&mut self, owner: u32) -> String {
        self.uses.insert("piperine_abi::shape::builder::ShapeBuilder");
        let mut t = Text::new();
        t.line("let mut s = ShapeBuilder::new();");
        t.line(&format!("// the rows of the shape @ the table file, {}", TableSection::new(owner, TableSection::SHAPE)));
        t.line(&format!(
            "runtime::shape_table::ShapeRecord::declare({}(), {owner}, &mut s).unwrap_or_else(|fault| panic!(\"the shape of the table file is refused: {{}}\", fault.message));",
            Text::generated(LibraryPrinter::TABLES)
        ));
        t.line("s.freeze().unwrap_or_else(|refused| panic!(\"the shape the plan froze is refused: {refused}\"))");
        let mut text = t.finish();
        text.pop();
        text
    }
}

#[cfg(test)]
mod tests {
    use crate::runtime::shape_table::ShapeRecord;
    use piperine_abi::layout::{BIT, F64};
    use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str, leaf};
    use piperine_abi::shape::builder::ShapeBuilder;
    use piperine_abi::shape::specification::{
        CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification, Linkage, Read,
        ReactionSpecification,
    };
    use piperine_ir::IrBuilder;
    use piperine_plan::BodyPlan;

    use crate::print::TableWriter;
    use crate::runtime::tables::LibraryTables;
    use piperine_ir_fixtures::devices::Devices;

    /// A builder written to a table file and read back.
    struct ShapeRoundTrip;

    impl ShapeRoundTrip {
        /// The builder the table of `builder` declares holds every row of `builder`, field by field, in its order.
        fn holds_every_row(what: &str, builder: &ShapeBuilder) {
            let mut writer = TableWriter::new();
            writer.shape(3, builder);
            let bytes = writer.finish();
            let tables = LibraryTables::open(&bytes).unwrap_or_else(|fault| panic!("{}", fault.message));
            let mut read = ShapeBuilder::new();
            ShapeRecord::declare(&tables, 3, &mut read).unwrap_or_else(|fault| panic!("{}", fault.message));
            let (pins, expected) = (read.tables(), builder.tables());
            assert_eq!(pins.continuous_pins, expected.continuous_pins, "{what}: continuous pins");
            assert_eq!(pins.discrete_pins, expected.discrete_pins, "{what}: discrete pins");
            assert_eq!(pins.event_pins, expected.event_pins, "{what}: event pins");
            assert_eq!(read.terms(), builder.terms(), "{what}: terms");
            assert_eq!(read.limits(), builder.limits(), "{what}: limits");
            assert_eq!(read.small_signal_sources(), builder.small_signal_sources(), "{what}: sources");
            assert_eq!(read.crossings(), builder.crossings(), "{what}: crossings");
            assert_eq!(read.operating_point_variables(), builder.operating_point_variables(), "{what}: variables");
            assert_eq!(read.traces(), builder.traces(), "{what}: traces");
            assert_eq!(read.functions(), builder.functions(), "{what}: functions");
            assert_eq!(read.reactions(), builder.reactions(), "{what}: reactions");
        }
    }

    #[test]
    fn the_rows_of_the_table_build_the_shape_of_the_plan() {
        let mut b = IrBuilder::new();
        let diode = Devices::diode(&mut b);
        let vsource = Devices::voltage_source(&mut b);
        let top = Devices::alone(&mut b, diode, "D", 1, vec![1e-14, 1.0, 0.0]);
        let ir = b.finish(top);
        for body in [diode, vsource] {
            let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
            let shape = plan.shape();
            // the diode: 3 params, 2 nodes, the temperature `vt()` reads and whether the run set it, 3 check pins; flow and
            // charge terms; one limit; the limit, terms and 3 check functions; and the pin and the function of the values
            // the params alone give, `prepared:values`, which this body has. The source: 2
            // params, 2 nodes, a branch flow pin; two FLOW terms; one stimulus; stim and terms
            let pins = shape.continuous_pins.len() + shape.discrete_pins.len() + shape.event_pins.len();
            let inputs = shape.limits.len() + shape.small_signal_sources.len();
            let counts = (pins, shape.terms.len(), inputs, shape.functions.len());
            let expected = if body == diode { (11, 2, 1, 6) } else { (5, 2, 1, 2) };
            assert_eq!(counts, expected, "{}", ir.body(body).name());
            ShapeRoundTrip::holds_every_row(ir.body(body).name(), plan.builder());
        }

        // a shape with what M1 shapes lack: an event pin, a custom layout, a crossing, a reaction
        let u9_fields = [ShapeField { name: Str::from_static("v"), leaf: leaf::U16, offset: 0, count: 1 }];
        let u9 = ShapeLayout { size: 2, align: 2, fields: List::from_slice(&u9_fields) };
        let mut s = ShapeBuilder::new();
        let clk = s.discrete_pin(DiscretePinSpecification::new("clk", &BIT, Linkage::port(0)).origin("dff.msl:1:20"));
        s.discrete_pin(DiscretePinSpecification::new("count", &u9, Linkage::private()).origin("dff.msl:2:5"));
        let x = s.continuous_pin(ContinuousPinSpecification::new("x", Linkage::port(1)).origin("dff.msl:1:40").unit("V").hold_potential(1.5).flow_tolerance(1e-12));
        let ev = s.event_pin(EventPinSpecification::new("event:0", Linkage::private()).origin("dff.msl:3:5"));
        s.crossing(CrossingSpecification::new("cross:0", ev).origin("dff.msl:3:9"));
        let least = s.discrete_pin(DiscretePinSpecification::new("after:0", &F64, Linkage::private()).origin("dff.msl:4:9"));
        let mut reaction = ReactionSpecification::new("on clk").origin("dff.msl:4:5");
        reaction.triggered_by(ev);
        reaction.read::<f64>(Read::continuous_pin_value(x));
        reaction.commit_site(CommitSiteSpecification::discrete_pin(clk, 0, 1).minimum_delay(least).replaces_pending());
        reaction.irreversible();
        s.reaction(reaction);
        ShapeRoundTrip::holds_every_row("the D flip-flop", &s);
    }
}

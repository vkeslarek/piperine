//! The type items a body's analog functions build: a real param is read
//! without the design's table of type items; the first composite param that holds a real builds it,
//! once per printer.

use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyPlan, PlanMode};
use piperine_transpile::print::{AnalogPrinter, PrintFacts, TypeItems};

/// The two designs of the test, as source, and the count of tables of type items a body's printer builds.
struct ParamBodies;

impl ParamBodies {
    /// The number of `f64` params of the plain body.
    const REAL_PARAMS: usize = 200;

    /// A module of `REAL_PARAMS` `f64` params whose `analog` block sums them all into one source.
    fn reals() -> String {
        let params: Vec<String> = (0..Self::REAL_PARAMS).map(|index| format!("p{index}: f64 = {index}.0;")).collect();
        let sum: Vec<String> = (0..Self::REAL_PARAMS).map(|index| format!("v(p, gnd) +> p{index};")).collect();
        format!(
            "module Many(p: Electrical) {{ {} }}\nanalog for Many {{ {} }}\nmodule Bench() {{ signal a: Electrical; let many = Many(a); }}",
            params.join(" "),
            sum.join(" ")
        )
    }

    /// A module with one struct param that holds a real, read by its `analog` block, beside a real param.
    fn composite() -> String {
        [
            "#[derive(Repr, PartialEq)]",
            "struct Gains { a: u8, b: f64 }",
            "module Source(p: Electrical) { g: Gains = Gains { a: 1, b: 0.25 }; r: f64 = 2.0; }",
            "analog for Source { v(p, gnd) +> g.b * r; }",
            "module Bench() { signal a: Electrical; let source = Source(a); }",
        ]
        .join("\n")
    }

    /// The tables of type items the printer of body `name` builds as it prints every `terms` function of its plan.
    fn tables(ir: &Ir, name: &str) -> usize {
        let body = ir.bodies().find(|body| body.name() == name).unwrap_or_else(|| panic!("a body named {name}"));
        let plan = BodyPlan::build(body).unwrap_or_else(|error| panic!("{name} plans: {error:?}"));
        let printer = AnalogPrinter::new(body, &plan);
        assert_eq!(printer.type_item_tables(), 0, "{name}: a printer builds no table before it prints");
        let terms: Vec<usize> = (0..plan.functions().len()).filter(|&k| plan.functions()[k].mode == PlanMode::Terms).collect();
        assert!(!terms.is_empty(), "{name} has a terms function");
        for k in terms {
            printer.terms(k).unwrap_or_else(|error| panic!("{name}, function {k}: {error}"));
        }
        printer.type_item_tables()
    }
}

#[test]
fn a_body_of_real_params_prints_without_the_type_items() {
    // FS-27 (T55): the `terms` function of a body of 200 `f64` params reads each of them and builds no
    // table of type items; a body whose `analog` block reads a struct param that holds a real builds one,
    // once for every `terms` function of the printer
    let reals = SourceElaboration::ir(&ParamBodies::reals(), "Bench");
    assert_eq!(ParamBodies::tables(&reals, "Many"), 0, "a body of real params builds no table of type items");
    let composite = SourceElaboration::ir(&ParamBodies::composite(), "Bench");
    assert_eq!(ParamBodies::tables(&composite, "Source"), 1, "a composite param that holds a real builds the table once");
}

#[test]
fn the_carried_impl_of_a_tuple_is_printed_for_the_part_counts_a_design_holds() {
    // §2: a tuple concatenates its fields, `.0` lowest
    let ir = SourceElaboration::ir("module Bench() { signal d: Bit<(u8, bool)> = (3, true); }", "Bench");
    let items = TypeItems::new(&ir).items(&PrintFacts::of(&ir)).unwrap_or_else(|error| panic!("{error}"));
    let tuples: Vec<&String> = items.iter().filter(|item| item.contains("A tuple of")).collect();
    assert_eq!(tuples.len(), 1, "one arity, one impl: {items:?}");
    let text = tuples[0];
    assert!(text.contains("impl<T0_: runtime::pin::Carried, T1_: runtime::pin::Carried> runtime::pin::Carried for (T0_, T1_) {"), "{text}");
    assert!(text.contains("runtime::pin::PinField::write(self.0, out, &mut at);\n        runtime::pin::PinField::write(self.1, out, &mut at);"), "{text}");
    assert!(text.contains("runtime::pin::LevelWords::concatenate::<2>([runtime::pin::Carried::to_levels(self.0), runtime::pin::Carried::to_levels(self.1)])"), "{text}");
}

//! The device library holds the units (design.md §8.3, §8.5): every domain of the design's fusion plan is one module
//! of the library, named `fused:<domain>`, after the bodies' own, whose default shape is its plan's and which
//! `Modules::fused` supplies; a design with no domain prints the library it printed before, byte for byte; a design
//! with domains keeps the text of every body's module; and the interpreter (the analog subset) supplies no unit.

use std::collections::BTreeMap;
use std::sync::Arc;

use piperine_abi::shape::view::ShapeView;
use piperine_interpreter::Interpreter;
use piperine_ir::IrBuilder;
use piperine_ir_fixtures::devices::Devices;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_parity::digital_cases::BenchCases;
use piperine_plan::{FusionMode, Modules};
use piperine_transpile::Transpiler;
use piperine_transpile::print::LibraryPrinter;

use crate::fused_units::UnitLibrary;

/// The `pub mod` items of a printed library, by module name: each from its `pub mod` line to the line `}` that
/// closes it.
struct ModuleTexts;

impl ModuleTexts {
    /// The modules of `source`.
    fn of(source: &str) -> BTreeMap<String, String> {
        let mut modules = BTreeMap::new();
        let mut open: Option<(String, Vec<&str>)> = None;
        for line in source.lines() {
            if let Some((_, lines)) = open.as_mut() {
                lines.push(line);
                if line == "}" {
                    let (name, lines) = open.take().expect("an open module");
                    modules.insert(name, lines.join("\n"));
                }
                continue;
            }
            if let Some(rest) = line.strip_prefix("pub mod ").and_then(|rest| rest.strip_suffix(" {")) {
                open = Some((rest.to_string(), vec![line]));
            }
        }
        modules
    }
}

/// The designs with no domain: a clock alone (its delay keeps it on the engine) and a resistor (nothing digital).
struct UnfusedDesigns;

impl UnfusedDesigns {
    /// The designs, each with its name.
    fn all() -> Vec<(&'static str, Transpiler)> {
        let clock = "module Osc(out clk: Bit = false) {\n    f: f64 = 100M where f > 0.0;\n}\n\
digital for Osc {\n    on clk.changed() {\n        clk <- !clk after 0.5 / f;\n    }\n}\n\n\
module Top() {\n    signal clk: Bit;\n    let osc = Osc(clk);\n}\n";
        let mut b = IrBuilder::new();
        let body = Devices::resistor(&mut b);
        let top = Devices::alone(&mut b, body, "R", 1, vec![1000.0]);
        let resistor = b.finish(top);
        [("clock", SourceElaboration::ir(clock, "Top")), ("resistor", resistor)]
            .into_iter()
            .map(|(name, ir)| (name, Transpiler::new(Arc::new(ir)).unwrap_or_else(|e| panic!("{name}: {e}"))))
            .collect()
    }
}

#[test]
fn every_compiled_unit_has_the_shape_of_its_plan() {
    for name in ["counter64", "fsm", "dpwm", "pipeline100_require", "flops100", "pipeline100", "chain100"] {
        UnitLibrary::bench(name, |library| {
            let domains = library.design.fusion.domains.len();
            assert!(domains > 0, "{name}: a domain");
            for k in 0..domains {
                for (mode, named) in [(FusionMode::Full, format!("fused:{k}")), (FusionMode::Tracked, format!("fused:{k}:tracked"))] {
                    let module = library.compiled.fused(k, mode).unwrap_or_else(|| panic!("{name}: `Modules::fused` supplies no unit {k} in mode {}", mode.text()));
                    assert_eq!(module.name().as_str(), named, "{name}: unit {k}'s name in mode {}", mode.text());
                    let plan = library.unit_plan(k);
                    let expected = ShapeView::of(plan.shape.raw()).expect("the plan's shape reads");
                    let loaded = ShapeView::of(module.default_shape()).expect("the unit's shape reads");
                    assert_eq!(loaded.tables(), expected.tables(), "{name}: unit {k}'s shape is its plan's, table by table, in mode {}", mode.text());
                }
            }
            for mode in [FusionMode::Full, FusionMode::Tracked] {
                assert!(library.compiled.fused(domains, mode).is_none(), "{name}: no unit past the last domain");
            }
        });
    }
}

#[test]
fn a_design_with_no_domain_prints_the_library_of_before() {
    for (name, transpiler) in UnfusedDesigns::all() {
        assert!(transpiler.fusion().domains.is_empty(), "{name}: no domain");
        let before = LibraryPrinter::design(transpiler.ir(), transpiler.plans(), None).unwrap_or_else(|e| panic!("{name}: {e}"));
        let printed = transpiler.source().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(printed, before, "{name}: the library of before, byte for byte");
        assert!(!printed.contains("pub mod fused"), "{name}: no unit");
    }
    for case in ["counter64", "dpwm", "flops100"] {
        let bench = BenchCases::named(case).unwrap_or_else(|| panic!("no bench case {case}"));
        let transpiler = Transpiler::new(Arc::new(SourceElaboration::ir(&bench.source, bench.top))).unwrap_or_else(|e| panic!("{case}: {e}"));
        let before = ModuleTexts::of(&LibraryPrinter::design(transpiler.ir(), transpiler.plans(), None).unwrap_or_else(|e| panic!("{case}: {e}")));
        let printed = ModuleTexts::of(&transpiler.source().unwrap_or_else(|e| panic!("{case}: {e}")));
        let units = transpiler.fusion().domains.len();
        assert_eq!(printed.len(), before.len() + units, "{case}: one module more per domain");
        for (module, text) in &before {
            assert_eq!(printed.get(module), Some(text), "{case}: the module `{module}` of a body, unchanged");
        }
        for k in 0..units {
            assert!(printed.contains_key(&format!("fused{k}_")), "{case}: the module of unit {k}");
        }
    }
}

#[test]
fn the_interpreter_has_no_unit() {
    // the interpreter runs the analog subset: it refuses every design with a domain, and over a design it runs,
    // `Modules::fused` keeps its default and supplies no unit, so the netlist places every member
    for case in ["counter64", "dpwm", "flops100"] {
        let bench = BenchCases::named(case).unwrap_or_else(|| panic!("no bench case {case}"));
        let ir = Arc::new(SourceElaboration::ir(&bench.source, bench.top));
        assert!(!Transpiler::new(ir.clone()).unwrap_or_else(|e| panic!("{case}: {e}")).fusion().domains.is_empty(), "{case}: a domain");
        assert!(Interpreter::new(ir).is_err(), "{case}: the interpreter does not run a design with a domain");
    }
    let mut b = IrBuilder::new();
    let body = Devices::resistor(&mut b);
    let top = Devices::alone(&mut b, body, "R", 1, vec![1000.0]);
    let interpreter = Interpreter::new(Arc::new(b.finish(top))).unwrap_or_else(|r| panic!("{:?}", r.entries));
    for k in 0..4 {
        for mode in [FusionMode::Full, FusionMode::Tracked] {
            assert!(Modules::fused(&interpreter, k, mode).is_none(), "the interpreter supplies no unit {k}");
        }
    }
}

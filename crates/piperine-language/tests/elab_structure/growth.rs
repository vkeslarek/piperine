//! The work of the elaborator against the instances a module places, held on counts: the declarations read and the values of
//! choosing conditions computed.

use piperine_language::elaboration::{Elaborator, StructuralOverrides};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// A module that places a chain of resistors, one signal and two instances to a section.
struct Ladder;

impl Ladder {
    /// The declarations read by the elaboration of a ladder of `sections` sections.
    fn reads(sections: usize) -> usize {
        let mut source = String::from("module Res(p: Electrical, n: Electrical) { r: f64 = 1.0; }\nanalog for Res { i(p, n) +> v(p, n) / r; }\nmodule Top() {\n    signal a0: Electrical;\n");
        for section in 1..=sections {
            source.push_str(&format!("    signal a{section}: Electrical;\n    let s{section} = Res {{ r: 1000.0 }}(a{}, a{section});\n    let h{section} = Res(a{section}, gnd);\n", section - 1));
        }
        source.push_str("}\n");
        let design = SourceElaboration::design(&source);
        assert!(design.diagnostics().is_empty(), "the source is clean");
        let before = design.declaration_reads();
        Elaborator::new(&design).run("Top").expect("the ladder elaborates");
        design.declaration_reads() - before
    }
}

#[test]
fn placing_instances_reads_declarations_in_line_with_their_number() {
    let (small, middle, large) = (Ladder::reads(100), Ladder::reads(200), Ladder::reads(400));
    assert!(small > 0, "the count is taken in a build with debug assertions");
    // linear work: the second two hundred instances cost twice the first hundred, not four times
    assert!((large - middle) * 10 <= (middle - small) * 22, "declarations read: {small} for 100 sections, {middle} for 200, {large} for 400");
}

/// A module that places transistors of the standard library, whose conditions are read with every param bound, the
/// composite ones among them.
struct PlacedDevices;

impl PlacedDevices {
    /// The values of choosing conditions computed by the elaboration of `instances` transistors, each given the same params.
    fn evaluations(instances: usize) -> usize {
        let places: String = (0..instances).map(|at| format!("    let m{at} = Mos1 {{ vto: Some(0.7), kp: Some(4e-05) }}(d, g, gnd, gnd);\n")).collect();
        let source = format!("use std::spice::mosfet::Mos1;\n\nmodule Top() {{\n    signal d: Electrical;\n    signal g: Electrical;\n{places}}}\n");
        let design = SourceElaboration::design(&source);
        let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
        result.unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"));
        statistics.choices_evaluated
    }
}

#[test]
fn equal_composite_params_evaluate_a_condition_once_for_all_instances() {
    let (few, many) = (PlacedDevices::evaluations(2), PlacedDevices::evaluations(16));
    assert!(few > 0, "the condition is asked");
    assert_eq!(few, many, "conditions evaluated for 2 and for 16 instances");
}

/// A module that places transistors of the standard library, each with a threshold of its own.
struct DistinctDevices;

impl DistinctDevices {
    /// How many times the elaboration of `instances` transistors read what a condition may read.
    fn contexts_read(instances: usize) -> usize {
        let places: String = (0..instances).map(|at| format!("    let m{at} = Mos1 {{ vto: Some(0.7), kp: Some({at}.0e-05) }}(d, g, gnd, gnd);\n")).collect();
        let source = format!("use std::spice::mosfet::Mos1;\n\nmodule Top() {{\n    signal d: Electrical;\n    signal g: Electrical;\n{places}}}\n");
        let design = SourceElaboration::design(&source);
        let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
        result.unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"));
        statistics.choice_contexts_read
    }
}

#[test]
fn an_added_instance_reads_the_contexts_of_its_conditions_a_constant_number_of_times() {
    let (small, middle, large) = (DistinctDevices::contexts_read(4), DistinctDevices::contexts_read(8), DistinctDevices::contexts_read(16));
    assert!(small > 0, "the conditions are asked");
    // the second eight instances cost twice the second four: a list searched once for each instance would cost four times
    assert_eq!(large - middle, 2 * (middle - small), "contexts read: {small} for 4 transistors, {middle} for 8, {large} for 16");
}

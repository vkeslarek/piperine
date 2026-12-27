//! The work of the elaborator against the instances a module places, held on a count: the declarations read.

use piperine_language::elaboration::Elaborator;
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
fn placing_instances_reads_declarations_in_proportion_to_their_number() {
    let (small, middle, large) = (Ladder::reads(100), Ladder::reads(200), Ladder::reads(400));
    assert!(small > 0, "the count is taken in a build with debug assertions");
    // linear work: the second two hundred instances cost twice the first hundred, not four times
    assert!((large - middle) * 10 <= (middle - small) * 22, "declarations read: {small} for 100 sections, {middle} for 200, {large} for 400");
}

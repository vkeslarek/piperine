//! Structural params by the position table (Part III §8.1.2, Appendix B.2.1): a param read at a row marked † is
//! structural, no other read makes one, and a param that alone selects the kind of a branch with a potential contribution is
//! structural (§11 rule 3).

use piperine_language::pom::DeclarationKind;
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The structural params of a checked source.
struct StructuralSource;

impl StructuralSource {
    /// Whether the param named `name` of `src` (checked over the embedded library, `Top` clean) is structural.
    fn is_structural(src: &str, names: &[&str]) -> Vec<bool> {
        let design = CheckedSource::standard_design_of(src);
        let types = CheckedSource::checked(&design, src);
        names.iter().map(|name| types.is_structural_param(CheckedSource::declaration(&design, name, |kind| matches!(kind, DeclarationKind::Param(_))))).collect()
    }
}

#[test]
fn stage05_ac1_param_read_position_admits_only_const_row() {
    // STAGE-05 AC 1: a param read at a † row (an array length, the range of a generation `for`, the default of a later param) is structural; a param read by a body `let`, by an `if` of a reaction body or by nothing is not
    let src = "module Top() {\n\
               lanes: usize = 2; steps: usize = 2; base: usize = 1; follows: usize = base + 1; gain: f64 = 1.0; idle: f64 = 0.5;\n\
               signal rails: [Electrical; lanes];\n\
               for _ in 0..steps { signal each: Electrical; }\n\
               let scaled = gain * 2.0;\n\
               }";
    let found = StructuralSource::is_structural(src, &["lanes", "steps", "base", "follows", "gain", "idle"]);
    assert_eq!(found, [true, true, true, false, false, false], "lanes, steps and base (read by the default of `follows`) are structural; follows, gain and idle are read at no † row");
}

#[test]
fn stage05_ac2_selector_branch_has_potential_contribution_depends_params() {
    // STAGE-05 AC 2 (§11 rule 3, exception 11): the params every selector of a branch with a potential contribution depends on
    // are structural; a param that selects only between flow contributions is not
    let src = |analog: &str| format!("module M(p: Electrical, n: Electrical) {{ kind: f64 = 1.0; free: f64 = 1.0; }}\nanalog for M {{ {analog} }}\nmodule Top() {{ signal s: Electrical; let m = M {{ }}(s, gnd); }}");
    let structural = |analog: &str| {
        let ir = SourceElaboration::run(&src(analog), "Top").unwrap_or_else(|found| panic!("{found:?}"));
        let body = ir.bodies().find(|body| body.name().starts_with("M")).expect("a body of M");
        body.params().iter().filter(|param| param.structural).map(|param| param.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(structural("if kind > 0.5 { v(p, n) +> 1.0; } else { i(p, n) +> 1.0; }"), ["kind"]);
    assert!(structural("if free > 0.5 { i(p, n) +> 1.0; } else { i(p, n) +> 2.0; }").is_empty(), "between flow contributions of one branch the selector is no structure");
}

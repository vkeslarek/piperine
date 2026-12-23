//! Scope: the params a placement binds, elaborated (part III §8.1.16): an array param bound from a value that reads a param or a
//! body `let` of the placer is fixed at stage `param`. Each test states the rule it proves.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// Sources whose placer binds an array param with a value that reads its own params.
struct BoundParamSources;

impl BoundParamSources {
    /// The natures and the module every source places: `den` is an array param read by the analog block.
    const HEAD: &'static str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\nmodule Filter(p: E, n: E) { den: [f64; 2]; }\nanalog for Filter { i(p, n) +> v(p, n) * den[1] + den[0]; }\n";

    /// `top` after the head.
    fn source(top: &str) -> String {
        format!("{}{top}", Self::HEAD)
    }
}

#[test]
fn sm04_ac1_placement_binds_array_param_value_reads_param() {
    // SM-04 AC 1: `den: [1.0, r * c]` reads two params of the placer; the value is fixed at stage `param`, folded per placement
    let from_params = BoundParamSources::source("module Top() { r: f64 = 2.0; c: f64 = 3.0; signal a: E; let f = Filter(a, gnd) { den: [1.0, r * c] }; }");
    let printed = SourceElaboration::ir(&from_params, "Top").print_structural();
    assert!(printed.contains("[1.0, 6.0]"), "the array holds r * c folded:\n{printed}");
    // a body `let` of the placer is read the same way
    let from_let = BoundParamSources::source("module Top() { r: f64 = 2.0; signal a: E; let c = r * 4.0; let f = Filter(a, gnd) { den: [1.0, c] }; }");
    let printed = SourceElaboration::ir(&from_let, "Top").print_structural();
    assert!(printed.contains("[1.0, 8.0]"), "the array holds the body let folded:\n{printed}");
}

#[test]
fn sm06_ac1_module_const_generic_n_declares_c_f64() {
    // SM-06 AC 1: `c: [f64; N * (N + 1) / 2]` placed at `N = 3` with six values elaborates, the param holding the six values
    let source = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n\
                  module Tri<const N: usize>(p: E, n: E) { c: [f64; N * (N + 1) / 2]; }\n\
                  analog<N> for Tri<N> { i(p, n) +> v(p, n) * c[5] + c[0]; }\n\
                  module Top() { signal a: E; let t = Tri::<3>(a, gnd) { c: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0] }; }\n";
    let printed = SourceElaboration::ir(source, "Top").print_structural();
    assert!(printed.contains("[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]"), "the six values are the param:\n{printed}");
}

#[test]
fn chk01_ac5_param_fails_where_elaboration_report_e0317() {
    // CHK-01 AC 5: a param whose `where` is false for what a placement gives it, for its default, or for the params it reads
    let head = "module Held() { low: f64 = 1.0; r: f64 = 2.0 where r > low; }\n";
    for (placement, value) in [("Held() { r: 0.5 }", "0.5"), ("Held() { low: 3.0 }", "2.0")] {
        let source = format!("{head}module Top() {{ let h = {placement}; }}");
        let found = SourceElaboration::run(&source, "Top").expect_err("the `where` is false");
        assert_eq!(SourceElaboration::codes(&found), ["E0317"], "{source}");
        assert_eq!(found[0].diagnostic.message, format!("the `where` of the param `Top.h.r` is false for the value {value}"), "{source}");
    }
    SourceElaboration::ir(&format!("{head}module Top() {{ let h = Held() {{ r: 3.5 }}; }}"), "Top");
    // the top's own default
    let found = SourceElaboration::run("module Top() { r: f64 = -1.0 where r > 0.0; }", "Top").expect_err("the `where` is false");
    assert_eq!(SourceElaboration::codes(&found), ["E0317"]);
    assert_eq!(found[0].diagnostic.message, "the `where` of the param `Top.r` is false for the value -1.0");
}

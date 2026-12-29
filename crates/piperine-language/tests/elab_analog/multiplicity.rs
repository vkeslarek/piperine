//! The multiplicity of an instance (`InstanceMultiplicity`, Part III §8.5.6): what the IR of an instance that stands for
//! `M` copies holds, for its own code and for the code under it.

use piperine_ir::Ir;
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the tests.
struct Sources;

impl Sources {
    /// A resistor with a noise source and a charge that stands for `m` copies, placed once.
    const LEAF: &str = "module R(p: Electrical, n: Electrical) { signal q: Charge; r: f64 = 1k; m: f64 = 1.0; }\n\
        impl InstanceMultiplicity for R { fn count(self) -> f64 { self.m } }\n\
        analog for R { i(p, n) +> v(p, n) / r; i(p, n) +> noise(4.0 * r, \"thermal\"); charge(q) +> 2.0 * v(p, n); i(p, n) +> ddt(q); }\n\
        module Top() { signal a: Electrical; let r1 = R(a, gnd); }";

    /// A resistor that implements nothing, under a `Pair` of `count` copies.
    const NESTED: &str = "module R(p: Electrical, n: Electrical) { r: f64 = 1k; }\nanalog for R { i(p, n) +> v(p, n) / r; }\n\
        module Pair(p: Electrical, n: Electrical) { copies: f64 = 2.0; let inner = R(p, n); }\n\
        impl InstanceMultiplicity for Pair { fn count(self) -> f64 { self.copies } }\n\
        module Top() { signal a: Electrical; let x = Pair(a, gnd); let alone = R(a, gnd); }";

    /// The design `source` elaborated and checked, with its text.
    fn elaborated(source: &str) -> (Ir, String) {
        let ir = SourceElaboration::ir(source, "Top");
        let faults = ir.check();
        assert!(faults.is_empty(), "{faults:?}\n{ir}");
        let text = ir.to_string();
        (ir, text)
    }
}

#[test]
fn inst01_ac1_module_implements_instancemultiplicity_multiply_m_flow_noise() {
    // INST-01 AC 1: the flow and the charge are multiplied by `m`; the density is that of one copy over `m`, so the contribution,
    // multiplied by `m`, has the power of `m` uncorrelated copies
    let (_, text) = Sources::elaborated(Sources::LEAF);
    assert!(text.contains("+> direct (m * (probe(p, n) / r))"), "{text}");
    assert!(text.contains("+> direct (m * noise0.value)"), "{text}");
    assert!(text.contains("let q = (2.0 * probe(p, n))") && text.contains("+> ddt (m * q)"), "{text}");
    assert!(text.contains("noise0(((4.0 * r) / m), "), "{text}");
    // the count is judged before anything else of the `analog` code
    assert!(text.contains("let multiplicity = m"), "{text}");
    // what stands under an instance is multiplied by its count, and the same module placed elsewhere is not
    let (ir, text) = Sources::elaborated(Sources::NESTED);
    let inner = ir.instance_at("Top.x.inner").expect("the resistor of the pair");
    let alone = ir.instance_at("Top.alone").expect("the other resistor");
    assert_eq!(inner.body().name(), "R~copies=Pair", "{text}");
    assert_eq!(alone.body().name(), "R", "{text}");
    assert_eq!(inner.params().iter().map(|param| param.to_string()).collect::<Vec<_>>(), ["1000.0", "2.0"], "{text}");
    assert_eq!(alone.params().len(), 1, "{text}");
    assert!(text.contains("+> direct (copies0$param0 * (probe(p, n) / r))"), "{text}");
    assert!(text.contains("+> direct (probe(p, n) / r)"), "{text}");
}

#[test]
fn inst01_ac1_the_counts_of_an_instance_and_its_ancestors_multiply() {
    // `M` is the product over the instance and every ancestor that implements the trait, the outermost first
    let source = Sources::NESTED.replace("module Pair(", "impl InstanceMultiplicity for R { fn count(self) -> f64 { 3.0 } }\nmodule Pair(");
    let (_, text) = Sources::elaborated(&source);
    assert!(text.contains("+> direct ((copies0$param0 * 3.0) * (probe(p, n) / r))"), "{text}");
    assert!(text.contains("+> direct (3.0 * (probe(p, n) / r))"), "{text}");
}

#[test]
fn inst01_ac2_instance_probes_flow_own_potential_branch_one() {
    // INST-01 AC 2: the potential contribution is that of one copy, and the module reads the flow unknown over `m`
    let source = "module V(p: Electrical, n: Electrical, o: Electrical) { m: f64 = 2.0; }\n\
        impl InstanceMultiplicity for V { fn count(self) -> f64 { self.m } }\n\
        analog for V { v(p, n) +> 1.0; v(o, gnd) +> i(p, n); }\n\
        module Top() { signal a: Electrical; signal o: Electrical; let v1 = V(a, gnd, o); }";
    let (_, text) = Sources::elaborated(source);
    assert!(text.contains("potential +> direct 1.0"), "{text}");
    assert!(text.contains("potential +> direct (flow(b0) / m)"), "{text}");
    // `inflow()` is the flow into one copy
    let source = "module S(p: Electrical, o: Electrical) { m: f64 = 2.0; }\n\
        impl InstanceMultiplicity for S { fn count(self) -> f64 { self.m } }\n\
        analog for S { i(p, gnd) +> v(p, gnd); v(o, gnd) +> p.inflow(); }\n\
        module Top() { signal a: Electrical; signal o: Electrical; let s1 = S(a, o); }";
    let (_, text) = Sources::elaborated(source);
    assert!(text.contains(" / m)"), "{text}");
}

#[test]
fn a_count_that_reads_the_solution_is_e0321() {
    let source = "module R(p: Electrical, n: Electrical) {}\nfn late() -> f64 { now() }\n\
        impl InstanceMultiplicity for R { fn count(self) -> f64 { late() } }\nanalog for R { i(p, n) +> v(p, n); }";
    let found = CheckedSource::outcome(&format!("{source}\nmodule Top() {{ signal a: Electrical; let r1 = R(a, gnd); }}"));
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0321"], "{found:?}");
    assert!(found[0].1.contains("impl InstanceMultiplicity for R"), "{found:?}");
}

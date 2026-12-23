//! Scope: a closure over discrete carrier parameters bound to a param and called in a `digital` block (ELAB-13 AC 4).

use piperine_language_fixtures::elaboration::SourceElaboration;

#[test]
fn elab13_ac4_closure_discrete_carrier_parameter_digital_block() {
    let source = "module Gate<F: Fn(Bit, Bit) -> Bit>(in a: Bit, in b: Bit, out y: Bit = false) { f: F; }\n\
        digital for Gate { on a.changed() || b.changed() { y <- f(a, b); } }\n\
        module Top(in a: Bit, in b: Bit) { signal y: Bit = false; let g = Gate(a, b, y) { f: |d: Bit, en: Bit| d && en }; }\n";
    SourceElaboration::ir(source, "Top");
}

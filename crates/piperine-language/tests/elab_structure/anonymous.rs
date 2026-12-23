//! The path of an anonymous instance (GEN-03, §21 rule 3): `<module>#[<k>]`, `k` the position as written among the placements with no
//! `let` whose head has the name, the body first and the behavior blocks after it in file order; the indexes of the unrolled loops after it.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The modules the designs of this file place: a device, and two operators with a node of their own.
const MODULES: &str = "module Leaf(p: Electrical) { r: f64 = 1k; }\nanalog for Leaf { i(p, gnd) +> v(p, gnd) / r; }\n\
    module Lag(x: f64) -> f64 { signal y: State; potential(y) }\nanalog for Lag { flow(y) +> potential(y) - x; }\n\
    alias Slow = Lag;\n";

/// The paths the instances of a design take.
struct WrittenPaths;

impl WrittenPaths {
    /// The names of the operators of `Top`, in the order its body placed them, `Top` the text `top` after the modules of this file.
    fn operators(top: &str) -> Vec<String> {
        let ir = SourceElaboration::ir(&format!("{MODULES}{top}"), "Top");
        ir.top().body().hoisted().iter().map(|operator| operator.name.clone()).collect()
    }

    /// The paths of the instances below `Top` that are children of a body.
    fn children(top: &str) -> Vec<String> {
        let ir = SourceElaboration::ir(&format!("{MODULES}{top}"), "Top");
        ir.instances().map(|instance| instance.path().to_string()).filter(|path| path != "Top").collect()
    }
}

#[test]
fn gen03_ac1_placement_has_no_let_own_path_component() {
    // GEN-03 AC 1: `k` counts the anonymous placements of the name at the head, those of the body before those of the blocks; a
    // placement a `let` names, in the body or in a block, is not counted
    let top = "module Top() { signal a: Electrical; signal o: Electrical; let named = Lag(1.0); let sum = Lag(2.0) + Slow(3.0); }\n\
        analog for Top { let held = Lag(v(a)); v(o) +> named + sum + held + Lag(v(a)) + Slow(v(a)); }\n\
        analog for Top { v(a) +> Lag(5.0) + 1.0; }";
    let mut operators = WrittenPaths::operators(top);
    operators.sort_unstable();
    assert_eq!(operators, ["Lag#[0]", "Lag#[1]", "Lag#[2]", "Slow#[0]", "Slow#[1]", "held", "named"]);
    // an operator placed in the argument of another starts after it in the text
    let nested = WrittenPaths::operators("module Top() { signal o: Electrical; }\nanalog for Top { v(o) +> Lag(Lag(1.0)); }");
    assert!(nested.contains(&"Lag#[0]".to_string()) && nested.contains(&"Lag#[1]".to_string()), "{nested:?}");
    let children = "module Top() { signal s: Electrical; let a = { Leaf(s) }; let named = Leaf(s); let b = { Leaf(s) }; }";
    assert_eq!(WrittenPaths::children(children), ["Top.Leaf#[0]", "Top.named", "Top.Leaf#[1]"], "a `let` whose value is a block names no instance");
    // two `let`s of blocks with one name, and a `let` of a block with the name of a signal: the later instance is anonymous
    let taken = "module Top() { signal a: Electrical; signal o: Electrical; }\nanalog for Top { let a = Lag(1.0); let d = Lag(2.0); v(o) +> a + d; }\nanalog for Top { let d = Lag(3.0); v(a, gnd) +> 1.0 + d; }";
    let mut operators = WrittenPaths::operators(taken);
    operators.sort_unstable();
    assert_eq!(operators, ["Lag#[0]", "Lag#[1]", "d"]);
}

#[test]
fn edge5_module_holds_two_anonymous_placements_filter_x() {
    // edge case 5: the name is the last segment of the head, so `a::Filter` and `b::Filter` are counted together
    let source = "mod a { pub module Filter(x: f64) -> f64 { 2.0 * x } }\nmod b { pub module Filter(x: f64) -> f64 { 3.0 * x } }\n\
        module Top() { signal o: Electrical; }\nanalog for Top { v(o) +> a::Filter(1.0) + b::Filter(1.0); }";
    let ir = SourceElaboration::ir(source, "Top");
    let names: Vec<&str> = ir.top().body().hoisted().iter().map(|operator| operator.name.as_str()).collect();
    assert_eq!(names, ["Filter#[0]", "Filter#[1]"]);
}

#[test]
fn edge6_body_holds_let_idt_under_anonymous_idt() {
    // edge case 6: the first instance of the `let idt` of a loop is `idt[0]`, the first anonymous `idt` is `idt#[0]`
    let source = "module Top() { signal a: Electrical; signal o: Electrical; for k in 0..2 { let idt = Lag(1.0); } }\nanalog for Top { v(o) +> std::analog::idt(v(a), 0.0); }";
    let operators = WrittenPaths::operators(source);
    for name in ["idt[0]", "idt[1]", "idt#[0]"] {
        assert!(operators.iter().any(|operator| operator == name), "{name} in {operators:?}");
    }
}

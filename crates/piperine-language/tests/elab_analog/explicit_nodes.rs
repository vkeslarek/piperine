//! Scope: the explicit nodes of a module (Part II §6 rule 19): a signal-flow `signal` whose one potential contribution does not
//! read it is its expression, so the body has no node, no branch and no contribution for it. Each source is a module `M` placed
//! by `Top`; the node that keeps its unknown (it reads itself, or an instance compiled apart or the host reads it) is pinned beside it. An element
//! of an array of signals is judged as a signal is, each element apart.

use piperine_ir::{Ir, HistoryOperator};
use piperine_language::elaboration::{Elaborator, StructuralOverrides};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::observable_lines::ObservableLines;

/// The designs of the tests.
struct Signals;

impl Signals {
    /// The design that places `M` once: `M` over the nodes `a` and `o`, its body `items`, its `analog` block `block`.
    fn design(items: &str, block: &str) -> Ir {
        let source = format!(
            "module M(a: Electrical, o: Electrical) {{ c: f64 = 1p; {items} }}\nanalog for M {{ {block} }}\n\
             module Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}"
        );
        SourceElaboration::ir(&source, "Top")
    }

    /// The names of the nodes of the body `M`, in order.
    fn nodes(ir: &Ir) -> Vec<String> {
        Self::nodes_of(ir, "M")
    }

    /// The names of the nodes of the body `name`, in order.
    fn nodes_of(ir: &Ir, name: &str) -> Vec<String> {
        ir.bodies().find(|body| body.name() == name).expect("the body").nodes().iter().map(|node| node.name.clone()).collect()
    }

    /// The bodies and the instances of the design's structural print, without the natures it declares, one of which is that of the signal.
    fn solved_bodies(ir: &Ir) -> String {
        let solved = Self::solved(ir);
        let (_, bodies) = solved.split_once("\nbody ").expect("a body");
        bodies.to_string()
    }

    /// The design's structural print without its `observable` lines, which name the values and not what the solver holds.
    fn solved(ir: &Ir) -> String {
        ObservableLines::split(&ir.print_structural()).0
    }
}

#[test]
fn a_signal_the_host_names_keeps_its_unknown() {
    let source = "module M(a: Electrical) { signal q: VSignal; signal w: [VSignal; 2]; signal x: VSignal; }\n\
                  analog for M { v(q) +> 2.0 * v(a, gnd); v(w[0]) +> v(a, gnd); v(w[1]) +> 3.0 * v(a, gnd); v(x) +> 4.0 * v(a, gnd); }\n\
                  module Top() { signal a: Electrical; signal e: VSignal; let m = M(a); }\nanalog for Top { v(e) +> 2.0 * v(a, gnd); }";
    let nodes = |entries: &[&str]| -> (Vec<String>, Vec<String>) {
        let design = SourceElaboration::design(source);
        let overrides = StructuralOverrides::none().with_read_nodes(entries.iter().copied());
        let ir = Elaborator::new(&design).run_with("Top", &overrides).unwrap_or_else(|d| panic!("elaboration refused: {d:?}"));
        (Signals::nodes_of(&ir, "Top"), Signals::nodes_of(&ir, "M"))
    };
    let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    assert_eq!(nodes(&[]), (names(&["a"]), names(&["a"])), "no reader outside the solve");
    assert_eq!(nodes(&["Top.e"]), (names(&["a", "e"]), names(&["a"])), "the signal of the top, and none of a child");
    // a quantity of two paths names both, and an element its whole array
    assert_eq!(nodes(&["v(Top.m.q, e)"]), (names(&["a", "e"]), names(&["a", "q"])));
    assert_eq!(nodes(&["m.w[1]"]), (names(&["a"]), names(&["a", "w[0]", "w[1]"])));
}

#[test]
fn hist02_ac1_signal_flow_node_explicit_no_unknown() {
    let explicit = Signals::design("signal q: VSignal;", "v(q) +> c * v(a, o); i(a, o) +> ddt(q);");
    assert_eq!(Signals::nodes(&explicit), ["a", "o"], "the signal is no node of the body");
    let body = explicit.bodies().find(|body| body.name() == "M").expect("the body M");
    assert_eq!(body.branches().len(), 1, "the one branch is `(a, o)`: the definition of the signal is no row");
}

#[test]
fn hist02_ac2_defined_last_accepted_itself_explicit() {
    let past = Signals::design("signal q: VSignal;", "v(q) +> last_accepted(q).unwrap_or(0.0) + v(a, gnd); i(a, o) +> c * v(q);");
    assert_eq!(Signals::nodes(&past), ["a", "o"], "the last accepted value of the node is no read of it within the solve");
    let within = Signals::design("signal q: VSignal;", "v(q) +> 0.5 * v(q) + v(a, gnd); i(a, o) +> c * v(q);");
    assert_eq!(Signals::nodes(&within), ["a", "o", "q"], "a node that reads itself within the solve keeps its unknown");
    let mutual = Signals::design("signal q: VSignal; signal r: VSignal;", "v(q) +> 0.5 * v(r); v(r) +> v(q) + v(a, gnd); i(a, o) +> c * v(q);");
    assert_eq!(Signals::nodes(&mutual), ["a", "o", "q", "r"], "two nodes that read each other keep their unknowns");
    let through_a_let = Signals::design("signal q: VSignal; let half = 0.5 * v(q);", "v(q) +> half + v(a, gnd); i(a, o) +> c * half;");
    assert_eq!(Signals::nodes(&through_a_let), ["a", "o", "q"], "a `let` that reads the node is read through");
}

#[test]
fn hist02_ac3_signal_ddt_ir_equals_ddt_expression_main() {
    // the charge of a capacitor: `main` lowers `i(a, o) +> ddt(c * v(a, o))` to one `ddt` addend over the expression and nothing
    // else, and the signal gives the same rows, the state with the tolerance of its nature (`VSignal`, 1e-6) and its expression
    // held by the local of its name, bound once (T777)
    let rows = |ir: &Ir| -> Vec<String> { Signals::solved(ir).lines().map(str::trim).filter(|line| line.contains(".flow +>")).map(str::to_string).collect() };
    let signal = Signals::design("signal q: VSignal;", "v(q) +> c * v(a, o); i(a, o) +> ddt(q);");
    assert_eq!(rows(&signal), ["b0.flow +> ddt q"], "{}", Signals::solved(&signal));
    assert!(Signals::solved(&signal).contains("let q = (c * probe(a, o))"), "{}", Signals::solved(&signal));
    let body = signal.bodies().find(|body| body.name() == "M").expect("the body M");
    assert!(body.history_sites().of(HistoryOperator::Derivative).is_empty() && body.branches().len() == 1, "one branch and no site");
    // against the reference and reversed, the carrier is the value and its negation
    let reversed = Signals::design("signal q: VSignal;", "v(q, gnd) +> c * v(a, o); i(a, o) +> ddt(gnd, q);");
    assert_eq!(rows(&reversed), ["b0.flow +> ddt (-q)"], "{}", Signals::solved(&reversed));
    // over a `let` of the block, bound where it is contributed
    let bound = Signals::design("signal q: VSignal;", "let vd = v(a, o); let k = 2.0 * c; v(q) +> k * vd; i(a, o) +> ddt(q);");
    assert_eq!(rows(&bound), ["b0.flow +> ddt q"], "{}", Signals::solved(&bound));
    assert!(Signals::solved(&bound).contains("let q = (k * vd)"), "{}", Signals::solved(&bound));
}

#[test]
fn a_signal_over_a_let_of_its_block_read_twice_is_bound_once() {
    // the local of the name is the one a `let` of the same place gives, so the two designs hold the same IR
    let bound = Signals::design("", "let vd = v(a, o); let q = c * vd; i(a, o) +> q * vd + 1.0 * q;");
    let signal = Signals::design("signal q: VSignal;", "let vd = v(a, o); v(q) +> c * vd; i(a, o) +> v(q) * vd + 1.0 * v(q);");
    assert_eq!(Signals::solved_bodies(&signal), Signals::solved_bodies(&bound));
    // a `let` the block assigns after the contribution leaves the node the value it was contributed
    let assigned = Signals::design("", "let k = v(a, o); let q = c * k; k = 0.0; i(a, o) +> q + k;");
    let contributed = Signals::design("signal q: VSignal;", "let k = v(a, o); v(q) +> c * k; k = 0.0; i(a, o) +> v(q) + k;");
    assert_eq!(Signals::solved_bodies(&contributed), Signals::solved_bodies(&assigned));
}

#[test]
fn a_node_connected_to_an_instance_compiled_apart_keeps_its_unknown() {
    let source = "module Reader(q: VSignal, o: Electrical) { }\nanalog for Reader { v(o, gnd) +> v(q); }\n\
                  module M(a: Electrical, o: Electrical) { c: f64 = 1p; signal q: VSignal; let r = Reader(q, o); }\nanalog for M { v(q) +> c * v(a, gnd); }\n\
                  module Top() { signal a: Electrical; signal o: Electrical; let m = M { }(a, o); }";
    let ir = SourceElaboration::ir(source, "Top");
    assert_eq!(Signals::nodes(&ir), ["a", "o", "q"]);
}

#[test]
fn a_node_no_lowering_can_replace_keeps_its_unknown() {
    let derived = Signals::design("signal q: VSignal;", "v(q) +> v(a, gnd); i(a, o) +> ddx(v(q) * v(q), v(q));");
    assert_eq!(Signals::nodes(&derived), ["a", "o", "q"], "a derivative against the potential of the node needs it as an unknown");
    let started = Signals::design("signal q: VSignal = 0.5;", "v(q) +> v(a, gnd); i(a, o) +> c * v(q);");
    assert_eq!(Signals::nodes(&started), ["a", "o", "q"], "an initial value is that of an unknown");
    let before = Signals::design("signal q: VSignal;", "let k = 2.0 * v(a, gnd); i(a, o) +> c * v(q); v(q) +> k;");
    assert_eq!(Signals::nodes(&before), ["a", "o", "q"], "a node over a `let` of the block, read before its contribution");
    let source = "module M(a: Electrical, o: Electrical) { pub signal q: VSignal; }\nanalog for M { v(q) +> 2.0 * v(a, gnd); i(o, gnd) +> v(q); }\n\
                  module Top() { signal a: Electrical; signal o: Electrical; let m = M(a, o); let seen = v(m.q); }\nanalog for Top { i(o, gnd) +> 1n * seen; }";
    assert_eq!(Signals::nodes(&SourceElaboration::ir(source, "Top")), ["a", "o", "q"], "a parent that reads the node reads an unknown of the child");
}

#[test]
fn an_element_of_an_array_of_signals_is_explicit_as_a_signal_is() {
    // the same block over a signal and over the one element of an array: the bodies differ in the name of the value alone
    let block = |q: &str| format!("v({q}) +> 2.0 * v(a, gnd); i(a, o) +> c * ddx(v({q}) * v({q}), v(a, gnd));");
    let scalar = Signals::design("signal q: VSignal;", &block("q"));
    let element = Signals::design("signal q: [VSignal; 1];", &block("q[0]"));
    assert_eq!(Signals::nodes(&element), ["a", "o"], "the element is no node of the body");
    // a name that is no word is printed in quotes
    let named = Signals::solved_bodies(&element).replace("\"dq[0]\"", "dq").replace("\"q[0]\"", "q");
    assert_eq!(named, Signals::solved_bodies(&scalar));
}

#[test]
fn an_array_of_charges_contributed_in_a_loop_adds_no_unknown() {
    let bank = Signals::design("signal q: [Charge; 8];", "let total = 0.0; for k in 0..8 { charge(q[k]) +> c * (k as f64 + 1.0) * v(a, o); total += ddt(q[k]); } i(a, o) +> total;");
    assert_eq!(Signals::nodes(&bank), ["a", "o"], "none of the 8 charges is a node");
    let body = bank.bodies().find(|body| body.name() == "M").expect("the body M");
    assert_eq!(body.branches().len(), 1, "the one branch is `(a, o)`");
    // each element over the one before it, contributed by an earlier iteration
    let ladder = Signals::design("signal q: [VSignal; 4];", "v(q[0]) +> v(a, gnd); for k in 1..4 { v(q[k]) +> 2.0 * v(q[k - 1]); } i(a, o) +> c * v(q[3]);");
    assert_eq!(Signals::nodes(&ladder), ["a", "o"]);
}

#[test]
fn each_element_of_an_array_is_judged_apart() {
    let mixed = Signals::design("signal q: [VSignal; 3];", "v(q[0]) +> c * v(a, gnd); v(q[1]) +> 0.5 * v(q[1]) + v(a, gnd); v(q[2]) +> 2.0 * v(q[1]); i(a, o) +> c * (v(q[0]) + v(q[2]));");
    assert_eq!(Signals::nodes(&mixed), ["a", "o", "q[1]"], "the element that reads itself is the one that keeps its unknown");
    let mutual = Signals::design("signal q: [VSignal; 3];", "v(q[0]) +> 0.5 * v(q[1]); v(q[1]) +> v(q[0]) + v(a, gnd); v(q[2]) +> v(a, gnd); i(a, o) +> c * (v(q[0]) + v(q[2]));");
    assert_eq!(Signals::nodes(&mutual), ["a", "o", "q[0]", "q[1]"], "two elements that read each other keep their unknowns");
    let before = Signals::design("signal q: [VSignal; 2];", "for k in 0..2 { i(a, o) +> c * v(q[k]); let u = v(a, gnd); v(q[k]) +> u; }");
    assert_eq!(Signals::nodes(&before), ["a", "o", "q[0]", "q[1]"], "elements over a `let` of the block, read before their contributions");
}

#[test]
fn an_array_given_whole_to_an_instance_compiled_apart_keeps_its_unknowns() {
    let source = "module Reader(q: [VSignal; 2], o: Electrical) { }\nanalog for Reader { v(o, gnd) +> v(q[0]) + v(q[1]); }\n\
                  module M(a: Electrical, o: Electrical) { signal q: [VSignal; 2]; let r = Reader(q, o); }\nanalog for M { v(q[0]) +> 2.0 * v(a, gnd); v(q[1]) +> 3.0 * v(a, gnd); }\n\
                  module Top() { signal a: Electrical; signal o: Electrical; let m = M(a, o); }";
    assert_eq!(Signals::nodes(&SourceElaboration::ir(source, "Top")), ["a", "o", "q[0]", "q[1]"]);
}

#[test]
fn the_waves_of_a_coupled_line_add_no_unknown() {
    // the shape of a coupled line: the wave of each mode at each end is a sum the block accumulates over the potentials and the currents
    // of every line, contributed to an element of a nested array and read by a `delay` at the other end
    let source = "module M(near: [Electrical; 2], far: [Electrical; 2]) { signal near_end: [Electrical; 2]; signal far_end: [Electrical; 2]; signal wave: [[Tracked; 2]; 2]; }\n\
                  analog for M {\n\
                  for m in 0..2 { v(near[m], near_end[m]) +> 0.0; v(far[m], far_end[m]) +> 0.0; }\n\
                  let sum = [[0.0; 2]; 2];\n\
                  for m in 0..2 { for k in 0..2 {\n\
                  sum[0][m] += 0.5 * (v(near[k]) + 50.0 * i(near[k], near_end[k]));\n\
                  sum[1][m] += 0.5 * (v(far[k]) + 50.0 * i(far[k], far_end[k]));\n\
                  } }\n\
                  for end in 0..2 { for m in 0..2 { potential(wave[end][m]) +> sum[end][m]; } }\n\
                  for m in 0..2 { i(near_end[m]) +> (v(near_end[m]) - delay(wave[1][m], 1n)) / 50.0; i(far_end[m]) +> (v(far_end[m]) - delay(wave[0][m], 1n)) / 50.0; }\n\
                  }\n\
                  module Top() { signal n: [Electrical; 2]; signal f: [Electrical; 2]; let m = M(n, f); }";
    let ir = SourceElaboration::ir(source, "Top");
    assert_eq!(Signals::nodes(&ir), ["near[0]", "near[1]", "far[0]", "far[1]", "near_end[0]", "near_end[1]", "far_end[0]", "far_end[1]"], "none of the 4 waves is a node");
    let printed = ir.print_structural();
    for site in ["delay0", "delay1", "delay2", "delay3"] {
        assert!(printed.contains(&format!("\"{site}\"")), "{site}: {printed}");
    }
    assert!(!printed.contains("\"delay4\""), "one delay for each wave: {printed}");
}

#[test]
fn the_rate_of_a_signal_over_a_noise_reads_the_one_source() {
    // the correlated noise of a transistor: one source read along two paths, one through the `ddt` of a signal, both in an arm
    let block = "let shared = if c > 0.0 { white_noise(1e-18, \"corl\") } else { 0.0 }; v(q) +> shared; if v(a) > 0.5 { i(a, o) +> 2.0 * shared; i(o, gnd) +> 1e-9 * ddt(q); }";
    let ir = Signals::design("signal q: VSignal;", block);
    let body = ir.bodies().find(|body| body.name() == "M").expect("the body M");
    assert_eq!((body.noise_sources().len(), body.history_sites().of(HistoryOperator::Derivative).len()), (1, 1), "{}", Signals::solved(&ir));
}

#[test]
fn a_field_of_a_value_named_as_a_signal_adds_no_unknown() {
    // `at.seen` is the field of the struct `at` holds: no module reads the signal `seen` of another by it
    let source = "struct Point { seen: f64 }\nfn point(x: f64) -> Point { Point { seen: x } }\n\
                  module M(p: Electrical) { signal seen: Charge; let at = point(v(p)); }\n\
                  analog for M { charge(seen) +> 1e-9 * at.seen; i(p) +> ddt(seen); }\n\
                  module Top() { signal a: Electrical; let m = M(a); }";
    assert_eq!(Signals::nodes(&SourceElaboration::ir(source, "Top")), ["p"], "the one unknown is the port");
}

#[test]
fn a_signal_another_module_reads_keeps_its_unknown() {
    // §8.2.8, §8.4.8: `c.seen` names the signal in the source, `bank.c0.seen` only once elaboration knows what the template places
    let cell = "module Cell(p: Electrical) { pub signal seen: VSignal; }\nanalog for Cell { v(seen) +> 2.0 * v(p, gnd); i(p, gnd) +> ddt(seen); }\n\
                module Bank<C: Fn(Electrical)>(a: Electrical) { cell: C; pub let c0 = cell(a); }\n";
    let top = |placement: &str, read: &str| format!("{cell}module Top() {{ signal a: Electrical; signal o: Electrical; {placement} }}\nanalog for Top {{ v(a, gnd) +> 1.0; v(o, gnd) +> {read}; }}");
    let nodes = |placement: &str, read: &str| Signals::nodes_of(&SourceElaboration::ir(&top(placement, read), "Top"), "Cell");
    assert_eq!(nodes("let c = Cell(a);", "0.0"), ["p"], "nothing reads it");
    assert_eq!(nodes("let c = Cell(a);", "v(c.seen)"), ["p", "seen"], "read by the name of the instance");
    assert_eq!(nodes("let bank = Bank::<_>(a) { cell: Cell {} };", "v(bank.c0.seen)"), ["p", "seen"], "read through a template");
}

#[test]
fn a_signal_whose_past_another_module_reads_keeps_its_unknown() {
    // §8.2.25: `m.past` is evaluated in the reader's context, which reaches the node `q` of the placement for its last accepted value
    let source = "module M(a: Electrical) { signal q: VSignal; signal r: VSignal; pub let past = last_accepted(r).unwrap_or(0.0); }\n\
                  analog for M { v(q) +> 2.0 * v(a, gnd); v(r) +> 3.0 * v(a, gnd); i(a, gnd) +> 1m * (v(q) + v(r)); }\n\
                  module Top() { signal a: Electrical; signal o: Electrical; let m = M(a); }\nanalog for Top { v(a, gnd) +> 1.0; v(o, gnd) +> m.past; }";
    let ir = SourceElaboration::ir(source, "Top");
    assert_eq!(Signals::nodes(&ir), ["a", "r"], "`q` is read by its module alone");
    let top = ir.instance_at("Top").expect("the top");
    let reached = top.body().nodes().iter().position(|node| node.name == "m.r").expect("`Top` reaches `m.r`");
    assert_eq!(top.node(reached).expect("a bound node").path(), "Top.m.r");
}

#[test]
fn a_signal_a_let_of_a_generation_reads_keeps_its_unknown_for_a_parent() {
    // §8.2.23, §8.2.25: `m.s[1]` is evaluated in the reader's context, which reaches the node `q` of the placement; so is a name a
    // pattern takes out of a whole value, at any depth of generation
    let nodes = |item: &str, read: &str| {
        let source = format!(
            "fn pair(x: f64) -> (f64, f64) {{ (x, 2.0 * x) }}\nmodule M(a: Electrical) {{ signal q: VSignal; signal r: VSignal; {item} }}\n\
             analog for M {{ v(q) +> 2.0 * v(a, gnd); v(r) +> 3.0 * v(a, gnd); i(a, gnd) +> 1m * (v(q) + v(r)); }}\n\
             module Top() {{ signal a: Electrical; signal o: Electrical; let m = M(a); }}\nanalog for Top {{ v(a, gnd) +> 1.0; v(o, gnd) +> {read}; }}"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        let top = ir.instance_at("Top").expect("the top");
        assert!(top.body().nodes().iter().any(|node| node.name == "m.q"), "`Top` reaches `m.q`: {item}");
        Signals::nodes(&ir)
    };
    assert_eq!(nodes("for k in 0..2 { pub let s = v(q) * (k as f64 + 1.0); }", "m.s[1]"), ["a", "q"], "`r` is read by its module alone");
    assert_eq!(nodes("for k in 0..2 { if k == 1 { for j in 0..2 { pub let s = v(q) * (j as f64 + 1.0); } } }", "m.s[1][0]"), ["a", "q"]);
    assert_eq!(nodes("if true { pub let (x, y) = pair(v(q)); }", "m.y"), ["a", "q"]);
}

#[test]
fn a_signal_read_through_its_probe_lowers_to_the_term_of_its_expression() {
    // §6 rule 19: `v(q)` is the expression of its one contribution, computed once, so the body gives the row a `let` of that
    // expression gives
    let through = Signals::design("signal q: VSignal;", "v(q) +> c * v(a, o); i(a, o) +> v(q);");
    let written = Signals::design("", "let q = c * v(a, o); i(a, o) +> q;");
    assert_eq!(Signals::solved_bodies(&through), Signals::solved_bodies(&written));
}

#[test]
fn a_signal_a_carrier_or_the_time_moves_alone_is_explicit_for_the_solve_alone() {
    // read by the solve, the expression stands for the unknown; read by a reaction, or by nothing, the node keeps its unknown: the
    // reaction reads the value of the last solution (§17.2), and the change of the carrier is a time point
    let design = |items: &str, block: &str, reactions: &str| {
        let source = format!(
            "module M(a: Electrical, o: Electrical) {{ signal n: Bit<u8> = 0; signal seen: Bit<u8> = 0; {items} }}\nanalog for M {{ {block} }}\n\
             digital for M {{ on at(1n) {{ n <- 1; }} {reactions} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M(a, o); }}"
        );
        Signals::nodes(&SourceElaboration::ir(&source, "Top"))
    };
    let (alone, with) = (["a", "o"], ["a", "o", "q"]);
    let samples = "on at(2n) { if v(q) > 0.5 { seen <- 1; } }";
    for value in ["n as f64", "1e6 * now()", "n as f64 * v(a, gnd)"] {
        let defined = format!("v(q) +> {value};");
        let read = format!("{defined} i(a, o) +> 1n * v(q);");
        assert_eq!(design("signal q: VSignal;", &read, ""), alone, "`{value}`, read by the solve");
        assert_eq!(design("signal q: VSignal;", &defined, "on cross(q) { seen <- 1; }"), alone, "`{value}`, crossed");
        assert_eq!(design("signal q: VSignal;", &read, samples), with, "`{value}`, read by a reaction too");
        assert_eq!(design("signal q: VSignal;", &defined, ""), with, "`{value}`, read by nothing");
        // through a `let` of the module's body
        assert_eq!(design("signal q: VSignal; let twice = 2.0 * v(q);", &format!("{defined} i(a, o) +> 1n * twice;"), ""), alone, "`{value}`, read by the solve through a `let`");
        assert_eq!(design("signal q: VSignal; let twice = 2.0 * v(q);", &defined, "on at(2n) { if twice > 0.5 { seen <- 1; } }"), with, "`{value}`, read by a reaction through a `let`");
    }
    // one that moves with unknowns alone has the value of the unknown wherever it is read
    assert_eq!(design("signal q: VSignal;", "v(q) +> 2.0 * v(a, gnd);", samples), alone);
    // each element of an array is judged by the same rule
    let elements = design("signal q: [VSignal; 3];", "v(q[0]) +> n as f64; v(q[1]) +> 2.0 * v(q[0]); v(q[2]) +> n as f64; i(a, o) +> 1n * v(q[2]);", "on at(2n) { if v(q[1]) > 0.5 { seen <- 1; } }");
    assert_eq!(elements, ["a", "o", "q[1]"], "a reaction reads `q[1]`, and the solve reads the two others for it and for the current");
}

#[test]
fn a_signal_over_a_param_the_host_may_set_keeps_its_unknown_for_a_reader_outside_the_solve() {
    // a reaction at the instant of a `set` reads the new value of the param and the left value of the potential (§15.2)
    let design = |items: &str, block: &str, reactions: &str| {
        let source = format!(
            "module M(a: Electrical, o: Electrical) {{ gain: f64 = 2.0; signal seen: Bit<u8> = 0; {items} }}\nanalog for M {{ {block} }}\n\
             digital for M {{ {reactions} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M(a, o); }}"
        );
        Signals::nodes(&SourceElaboration::ir(&source, "Top"))
    };
    let samples = "on at(2n) { if v(q) > 0.5 { seen <- 1; } }";
    let defined = "v(q) +> gain * v(a, gnd);";
    assert_eq!(design("signal q: VSignal;", defined, samples), ["a", "o", "q"]);
    assert_eq!(design("signal q: VSignal;", &format!("{defined} i(a, o) +> 1n * v(q);"), "on cross(q) { seen <- 1; }"), ["a", "o"], "read by the solve alone");
    assert_eq!(design("signal q: VSignal;", defined, ""), ["a", "o"], "read by nothing");
    // each element of an array is judged by the same rule
    let elements = design("signal q: [VSignal; 2];", "v(q[0]) +> gain * v(a, gnd); v(q[1]) +> gain * v(a, gnd);", "on at(2n) { if v(q[1]) > 0.5 { seen <- 1; } }");
    assert_eq!(elements, ["a", "o", "q[1]"]);
}

#[test]
fn a_contribution_that_can_panic_is_evaluated_by_the_block_whether_or_not_anything_reads_it() {
    // §10 rule 10: an `analog` block is evaluated in every solve, the contribution to an explicit node with it
    let faults = |value: &str| {
        let ir = Signals::design("signal q: VSignal;", &format!("v(q) +> {value};"));
        assert_eq!(Signals::nodes(&ir), ["a", "o"], "`{value}` is explicit");
        ir.bodies().find(|body| body.name() == "M").expect("the body M").can_fault()
    };
    assert!(faults("if v(a, gnd) > 1.0 { panic(\"too high\") } else { 0.0 }"));
    assert!(!faults("2.0 * v(a, gnd)"), "a value that cannot fault adds nothing to a solve");
}

#[test]
fn a_signal_over_a_param_is_explicit_where_a_let_or_the_start_alone_reads_it() {
    // §12.1.12: what a `let` names is evaluated at its instant, with the params the `let` reads there; at the start no `set` has moved one
    let design = |items: &str, reactions: &str| {
        let source = format!(
            "fn crossed(n: VSignal) -> Event {{ cross(n) }}\nfn doubled(n: VSignal) -> f64 {{ 2.0 * v(n) }}\n\
             module Edge(a: VSignal) -> Event {{ cross(a) || (init() && v(a) > 0.0) }}\nmodule Sampler(a: VSignal) -> f64 {{ signal held: Bit<f64> = 0.0; held }}\n\
             digital for Sampler {{ on at(2n) {{ held <- v(a); }} }}\n\
             module M(a: Electrical, o: Electrical) {{ gain: f64 = 2.0; signal seen: Bit<u8> = 0; signal q: VSignal; {items} }}\nanalog for M {{ v(q) +> gain * v(a, gnd); }}\n\
             digital for M {{ {reactions} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M(a, o); }}"
        );
        Signals::nodes(&SourceElaboration::ir(&source, "Top"))
    };
    assert_eq!(design("let twice = 2.0 * v(q);", "on settle() { if twice > 0.5 { emit(\"high\", v: twice); } }"), ["a", "o"], "read through a `let`");
    assert_eq!(design("", "on Edge(q) { seen <- 1; }"), ["a", "o"], "an operator that reads it at the start alone");
    assert_eq!(design("let sampled = Sampler(q);", "on at(3n) { if sampled > 0.5 { seen <- 1; } }"), ["a", "o", "q"], "an operator whose reaction reads it");
    assert_eq!(design("", "on at(1n) { let rate = ddt(q); if rate > 0.5 { seen <- 1; } }"), ["a", "o"], "the rate is the one of the solution");
    assert_eq!(design("", "on at(1n) { if last_accepted(q).unwrap_or(0.0) > 0.5 { seen <- 1; } }"), ["a", "o"], "its past is kept by the solve");
    assert_eq!(design("", "on crossed(q) { seen <- 1; }"), ["a", "o"], "a function that locates its crossing");
    assert_eq!(design("", "on init() { if doubled(q) > 0.5 { seen <- 1; } }"), ["a", "o", "q"], "a function that reads its value");
    assert_eq!(design("", "on init() { if v(q) > 0.5 { seen <- 1; } }"), ["a", "o", "q"], "a reaction names it");
}

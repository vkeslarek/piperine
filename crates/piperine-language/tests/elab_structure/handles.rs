//! Scope: handle functions at elaboration (part I §3.1.5): a call of a function with a
//! handle parameter is inlined where it stands, so no IR function exists for it and its body is written out over the
//! carrier or node the caller passed.


use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The IR of a design whose `analog` block of `Top` is `statement`, after `items`.
struct HandleDesigns;

impl HandleDesigns {
    /// The elaborated `Top`, which must pass `Ir::check`.
    fn analog(items: &str, statement: &str) -> Ir {
        SourceElaboration::ir(&format!("{items}\nmodule Top() {{ signal o: Electrical; signal a: Electrical; signal t: Thermal; }}\nanalog for Top {{ {statement} }}\n"), "Top")
    }
}

#[test]
fn a_handle_call_lowers_to_its_written_out_body() {
    // GN-11 AC 1, GN-29 / D11: a handle function is no IR function; the call is its body over the node passed: the
    // probe is a probe of `a`, and `diff(a, gnd)` of `through` reads the same through two levels of handles
    let items = "fn level(x: Electrical) -> f64 { v(x) }\nfn through(x: Electrical) -> f64 { level(x) * 2.0 }\ntrait Celsius { fn celsius(self) -> f64; }\nimpl Celsius for Thermal { fn celsius(self) -> f64 { temp(self) - 273.15 } }\nfn generic<N: Continuous>(n: N) -> f64 { potential(n) }";
    let ir = HandleDesigns::analog(items, "v(o) +> through(a) + t.celsius() + generic(a) + generic(t);");
    assert_eq!(ir.functions().count(), 0, "no IR function for a handle function: {:?}", ir.functions().map(|f| f.name().to_string()).collect::<Vec<_>>());
    let text = ir.to_string();
    assert!(text.contains("probe"), "the body is written out: {text}");
}

#[test]
fn a_recursion_through_a_handle_function_is_e0126() {
    // GN-11 / D6: a handle function is inlined at its call, so a recursion through one is expanded and its depth is `const` (§3
    // rule 12): `again(a, 3)` is the read of `a`, and a depth the run decides is `E0126` naming the function, never an IR recursion
    let items = "fn again(x: Electrical, n: u8) -> f64 { if n == 0 { v(x) } else { again(x, n - 1) } }";
    let source = |depth: &str| format!("{items}\nmodule Top() {{ signal o: Electrical; signal a: Electrical; }}\nanalog for Top {{ v(o) +> again(a, {depth}); }}\n");
    let expanded = SourceElaboration::ir(&source("3"), "Top");
    assert_eq!(expanded.functions().count(), 0, "{expanded}");
    assert!(expanded.to_string().contains("probe(a, gnd)"), "{expanded}");
    let found = SourceElaboration::run(&source("if v(a) > 0.0 { 1 } else { 2 }"), "Top").err().expect("refused");
    assert!(found.iter().any(|d| d.diagnostic.code == "E0126" && d.diagnostic.message.contains("`again`")), "{:?}", found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>());
}

#[test]
fn a_let_bound_to_a_node_probes_the_node() {
    // §6 rule 4, §8.2.8, §8.4.8: a `let` bound to a node holds no value, its name stands for the node: `v(y)` lowers to the probe of
    // the node it was bound to, in a plain module, through a child placed by name and through a template
    let child = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\n";
    for (src, probe) in [
        ("module Top() { signal x: Electrical; signal p: Electrical; }\nanalog for Top { i(x, gnd) +> v(x, gnd); let y = x; i(p, gnd) +> v(y) - 1.0; }".to_string(), "(probe(x, gnd) - 1.0)"),
        (format!("{child}module Top() {{ signal x: Electrical; let c0 = Dram(x); signal p: Electrical; }}\nanalog for Top {{ let y = c0.sn; i(p, gnd) +> v(y); }}"), "direct probe(c0.sn, gnd)"),
        (format!("{child}module Bank<C: Fn(Electrical)>(a: Electrical) {{ cell: C; let c0 = cell(a); signal p: Electrical; }}\nanalog<C> for Bank<C> {{ let y = c0.sn; i(p, gnd) +> v(y); }}\nmodule Top() {{ signal x: Electrical; let bank = Bank::<_>(x) {{ cell: Dram {{ }} }}; }}"), "direct probe(c0.sn, gnd)"),
    ] {
        let printed = SourceElaboration::ir(&src, "Top").print_structural();
        assert!(printed.contains(probe), "{src}: {printed}");
    }
}

#[test]
fn a_contribution_through_a_let_bound_to_a_node_is_the_nodes() {
    // §6 rule 4, §11: `let y = x; v(y) +> 1.0;` lowers to the contribution `v(x) +> 1.0;` lowers to, and through a template the
    // potential of the reached node `c0.sn`
    let alias = SourceElaboration::ir("module Top() { signal x: Electrical; }\nanalog for Top { let y = x; v(y) +> 1.0; }", "Top").print_structural();
    let direct = SourceElaboration::ir("module Top() { signal x: Electrical; }\nanalog for Top { v(x) +> 1.0; }", "Top").print_structural();
    assert_eq!(alias, direct);
    let child = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\n";
    let template = SourceElaboration::ir(&format!("{child}module Bank<C: Fn(Electrical)>(a: Electrical) {{ cell: C; let c0 = cell(a); }}\nanalog<C> for Bank<C> {{ let y = c0.sn; v(y) +> 1.0; }}\nmodule Top() {{ signal x: Electrical; let bank = Bank::<_>(x) {{ cell: Dram {{ }} }}; }}"), "Top").print_structural();
    assert!(template.contains("branch b0 (c0.sn, gnd) potential") && template.contains("b0.potential +> direct 1.0"), "{template}");
}

#[test]
fn an_access_a_let_bound_nodes_nature_lacks_is_e0206() {
    // (the name keeps its proof row; `E0206` is retired and the code is now `E0187`)
    // §6 rule 4, §6 rule 10: `let y = t; v(y)` with `t: Thermal` is refused as `v(t)` is, `E0187` at the probe
    let src = "module Top() { signal t: Thermal; signal p: Electrical; }\nanalog for Top { let y = t; i(p, gnd) +> v(y); }";
    let diagnostics = SourceElaboration::run(src, "Top").expect_err("`Thermal` does not implement `Potential<Voltage>`");
    assert_eq!(SourceElaboration::codes(&diagnostics), ["E0187"]);
    assert!(diagnostics[0].diagnostic.message.contains("does not satisfy that bound"), "{diagnostics:?}");
}

#[test]
fn parentheses_around_a_node_argument_lower_to_the_node() {
    // §1.5, §6 rule 4: `v((x))`, `v((y))` with `let y = x;`, `v((c0.sn))` and `v((q)) +> 1.0` lower to the IR the forms without the
    // parentheses lower to
    let child = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\n";
    let design = |statements: &str| format!("{child}module Top() {{ signal x: Electrical; let c0 = Dram(x); signal p: Electrical; signal q: Electrical; }}\nanalog for Top {{ {statements} }}");
    let wrapped = SourceElaboration::ir(&design("let y = x; i(p, gnd) +> v((x)) + v((y)) + v((c0.sn)); v((q)) +> 1.0;"), "Top").print_structural();
    let bare = SourceElaboration::ir(&design("i(p, gnd) +> v(x) + v(x) + v(c0.sn); v(q) +> 1.0;"), "Top").print_structural();
    assert_eq!(wrapped, bare);
}

#[test]
fn a_node_chosen_at_run_time_is_e0133_not_an_elaboration_refusal() {
    // §1.4.7: `let y = if v(x) > 0.5 { x } else { p };` whose name is one end of a contribution is refused by the checker with `E0133` at
    // the `if`, never with the elaborator's `P0001` for a node argument that is not a name (re-pinned from the read `v(y)`, which is
    // accepted by the decision of 2026-12-24)
    let src = "module Top() { signal x: Electrical; signal p: Electrical; }\nanalog for Top { let y = if v(x) > 0.5 { x } else { p }; i(y, gnd) +> v(p); }";
    let diagnostics = SourceElaboration::run(src, "Top").expect_err("a node chosen at run time");
    assert_eq!(SourceElaboration::codes(&diagnostics), ["E0133"], "{:?}", diagnostics.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
    assert_eq!(&src[diagnostics[0].diagnostic.span().range()], "if v(x) > 0.5 { x } else { p }");
}

#[test]
fn a_node_chosen_at_a_probe_or_a_target_is_e0133_alone() {
    // §1.4.7: `v(if ..) +> ..` and `i(if ..) +> ..` make structure from two leaves and are refused with `E0133` at the `if`,
    // and no `P0001` follows
    for statement in ["v(if v(p) > 0.0 { x } else { p }) +> 1.0;", "i(if v(p) > 0.0 { x } else { p }) +> 1.0;"] {
        let src = format!("module Top() {{ signal x: Electrical; signal p: Electrical; }}\nanalog for Top {{ {statement} }}");
        let diagnostics = SourceElaboration::run(&src, "Top").expect_err("a node chosen at run time");
        assert_eq!(SourceElaboration::codes(&diagnostics), ["E0133"], "{statement}: {:?}", diagnostics.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
    }
}

#[test]
fn a_node_chosen_at_elaboration_folds_to_the_node() {
    // §1.4.7, §8.1.2 (user decision of 2026-11-24): `if k > 0.5 { a } else { b }` names `a` where `k` is 1 and `b` where it is 0, at a
    // probe, a contribution target and a placement's connection; `k` is structural, one body per value
    let src = "module R(a: Electrical, b: Electrical) { }\nanalog for R { i(a, b) +> v(a, b); }\n\
               module Pick(a: Electrical, b: Electrical, level: Electrical, t: Electrical) { k: f64 = 1.0; let r = R(level, if k > 0.5 { a } else { b }); }\n\
               analog for Pick { potential(level) +> v(if k > 0.5 { a } else { b }); v(if k > 0.5 { t } else { level }) +> 0.3; }\n\
               module Top() { signal a: Electrical; signal b: Electrical; signal l1: Electrical; signal l2: Electrical; signal t: Electrical; let one = Pick(a, b, l1, t) { k: 1.0 }; let zero = Pick(a, b, l2, t) { k: 0.0 }; }";
    let ir = SourceElaboration::ir(src, "Top");
    let printed = ir.print_structural();
    let body = |key: &str| printed.split("\nbody ").find(|body| body.starts_with(&format!("\"Pick~k={key}\""))).unwrap_or_else(|| panic!("no body Pick~k={key}: {printed}")).to_string();
    let (one, zero) = (body("1.0"), body("0.0"));
    assert!(one.contains("probe(a, gnd)") && one.contains("child r: R  nodes (level, a)") && one.contains("branch b1 (t, gnd) potential"), "{one}");
    assert!(zero.contains("probe(b, gnd)") && zero.contains("child r: R  nodes (level, b)") && zero.contains("(level, gnd) potential"), "{zero}");
}

#[test]
fn a_node_chosen_at_elaboration_connects_through_a_template() {
    // §1.4.7, §8.4.5: `cell(a, if k > 0.5 { b } else { gnd })` through `C: Fn(Electrical, Electrical)` places the template's module
    // on `b` where `k` is 1 and on ground where it is 0
    let src = "module R(a: Electrical, b: Electrical) { }\nanalog for R { i(a, b) +> v(a, b); }\n\
               module H<C: Fn(Electrical, Electrical)>(a: Electrical) { cell: C; signal b: Electrical; k: f64 = 1.0; let c = cell(a, if k > 0.5 { b } else { gnd }); }\n\
               module Top() { signal x: Electrical; let one = H::<_>(x) { cell: R { }, k: 1.0 }; let zero = H::<_>(x) { cell: R { }, k: 0.0 }; }";
    let ir = SourceElaboration::ir(src, "Top");
    let bindings = |path: &str| ir.instance_at(path).map(|instance| format!("{:?}", instance.bindings())).unwrap_or_else(|| panic!("no instance {path}"));
    let own_b = format!("{:?}", ir.instance_at("Top.one").expect("one").bindings()[1]);
    assert!(bindings("Top.one.c").contains(&own_b), "one places R on its own b: {} {own_b}", bindings("Top.one.c"));
    assert!(bindings("Top.zero.c").contains("Ground"), "zero places R on ground: {}", bindings("Top.zero.c"));
}

#[test]
fn a_node_chosen_through_a_function_that_reads_the_run_is_probed_by_arm() {
    // §1.4.7: `if late() { x } else { p }` and `match late() { .. }`, with `late()` reading `now()`, do not fold at elaboration;
    // at a probe each lowers to the choice over the probes of its arms. As a contribution target the choice makes structure:
    // `E0133` at the `if`
    let items = "fn late() -> bool { now() > 1.0 }\nmodule Top() { signal x: Electrical; signal p: Electrical; signal o: Electrical; }\n";
    for choice in ["if late() { x } else { p }", "match late() { true => x, false => p }"] {
        let src = format!("{items}analog for Top {{ i(x, gnd) +> v(x); i(p, gnd) +> v(p); i(o, gnd) +> v({choice}); }}");
        let text = SourceElaboration::ir(&src, "Top").print_structural();
        assert!(text.contains("probe(x, gnd)") && text.contains("probe(p, gnd)") && text.contains("b2.flow +>"), "{choice}: {text}");
    }
    let src = format!("{items}analog for Top {{ v(if late() {{ x }} else {{ p }}) +> 1.0; }}");
    let diagnostics = SourceElaboration::run(&src, "Top").expect_err("the choice is the run's");
    assert_eq!(SourceElaboration::codes(&diagnostics), ["E0133"], "{:?}", diagnostics.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
    assert_eq!(&src[diagnostics[0].diagnostic.span().range()], "if late() { x } else { p }");
}

#[test]
fn a_node_chosen_through_lets_and_arm_statements_folds_to_the_node() {
    // §1.4.7: statements in either arm and the `let`s a choice reads fold at elaboration: with `sel` false each form names `p`,
    // and with `let c = k * 2.0` (`k` 1) the `if c > 0.5` names `x`
    for (analog, node) in [
        ("let y = if sel { let z = 1.0; x } else { p }; i(q, gnd) +> v(y);", "p"),
        ("let y = if sel { x } else { let z = 1.0; p }; i(q, gnd) +> v(y);", "p"),
        ("let y = match sel { true => { let z = 1.0; x }, false => p }; i(q, gnd) +> v(y);", "p"),
        ("let y = { let s = sel; if s { x } else { p } }; i(q, gnd) +> v(y);", "p"),
        ("let c = k * 2.0; let y = if c > 0.5 { x } else { p }; i(q, gnd) +> v(y);", "x"),
    ] {
        let src = format!("module Top() {{ signal x: Electrical; signal p: Electrical; signal q: Electrical; sel: bool = false; k: f64 = 1.0; }}\nanalog for Top {{ i(x, gnd) +> v(x); i(p, gnd) +> v(p); {analog} }}");
        let printed = SourceElaboration::ir(&src, "Top").print_structural();
        assert!(printed.contains(&format!("b2.flow +> direct probe({node}, gnd)")), "{analog}: {printed}");
    }
}

#[test]
fn a_node_a_function_chooses_folds_to_the_node_it_gives() {
    // T881 (C123, §1.4.7): the body of the function is folded for the arguments of each call, an early `return`, a `let` and a call of
    // the same function among them; with `sel` false each form names `node`. Chosen by the run it is the probe of whichever node the
    // function gives, and `E0133` where it makes structure
    let items = "fn pick(s: bool, a: Electrical, b: Electrical) -> Electrical { if s { return a; } let t = s; let c = b; if t { a } else { c } }\n\
                 fn byindex(n: u8, a: Electrical, b: Electrical) -> Electrical { let m = n + 1; match m { 1 => a, k if k > 4 => a, _ => b } }\n\
                 module Top() { signal x: Electrical; signal p: Electrical; signal q: Electrical; sel: bool = false; }\nanalog for Top { i(x, gnd) +> v(x); i(p, gnd) +> v(p); ";
    for (read, node) in [
        ("v(pick(sel, x, p))", "p"),
        ("v(pick(!sel, x, p))", "x"),
        ("v(pick(sel, x, pick(!sel, x, p)))", "x"),
        ("v(byindex(0, x, p))", "x"),
        ("v(byindex(1, x, p))", "p"),
        ("{ let y = pick(sel, x, p); v(y) }", "p"),
    ] {
        let printed = SourceElaboration::ir(&format!("{items}i(q, gnd) +> {read}; }}"), "Top").print_structural();
        let contributed = printed.split_once("b2.flow +>").unwrap_or_else(|| panic!("no contribution to `q`: {printed}")).1.lines().next().unwrap_or_default();
        assert!(contributed.contains(&format!("probe({node}, gnd)")), "{read}: {printed}");
    }
    let dispatched = SourceElaboration::ir(&format!("{items}i(q, gnd) +> v(pick(v(q) > 0.5, x, p)); }}"), "Top").print_structural();
    assert_eq!(dispatched.matches("probe(q, gnd)").count(), 1, "the condition is read once: {dispatched}");
    let diagnostics = SourceElaboration::run(&format!("{items}v(pick(v(q) > 0.5, x, p)) +> 1.0; }}"), "Top").expect_err("the choice is the run's");
    assert_eq!(SourceElaboration::codes(&diagnostics), ["E0133"], "{:?}", diagnostics.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
}

#[test]
fn a_let_assigned_only_values_of_elaboration_folds_to_the_node_it_holds_there() {
    // §1.4.7 (coordinator ruling, finding 26): the statements before the choice run at elaboration, so with `sel` false and `k` 1
    // each `s` below holds the value written last where `if s` reads it, and the choice names `x` for true and `p` for false
    for (analog, node) in [
        ("let s = sel; s = !sel;", "x"),
        ("let s = sel; if k > 0.5 { s = !s; }", "x"),
        ("let s = sel; if k < 0.5 { s = !s; }", "p"),
        ("let s = sel; for j in 0..3 { s = !s; }", "x"),
        ("let s = sel; for j in 0..2 { s = !s; }", "p"),
        ("let s = sel; let w = v(x); s = !s;", "x"),
        ("let s = true; s = sel;", "p"),
        ("let t = !sel; let s = sel; s = t;", "x"),
    ] {
        let src = format!("module Top() {{ signal x: Electrical; signal p: Electrical; signal q: Electrical; sel: bool = false; k: f64 = 1.0; }}\nanalog for Top {{ i(x, gnd) +> v(x); i(p, gnd) +> v(p); {analog} let y = if s {{ x }} else {{ p }}; i(q, gnd) +> v(y); }}");
        let printed = SourceElaboration::ir(&src, "Top").print_structural();
        assert!(printed.contains(&format!("b2.flow +> direct probe({node}, gnd)")), "{analog}: {printed}");
    }
    // assigned from a probe: the checker's `E0133` naming the read, and nothing from the elaborator
    let src = "module Top() { signal x: Electrical; signal p: Electrical; sel: bool = false; }\nanalog for Top { let s = sel; s = v(x) > 0.5; let y = if s { x } else { p }; i(y, gnd) +> v(p); }";
    let diagnostics = SourceElaboration::run(src, "Top").expect_err("a node chosen at run time");
    assert_eq!(SourceElaboration::codes(&diagnostics), ["E0133"], "{:?}", diagnostics.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
    assert!(diagnostics[0].diagnostic.message.contains("the variable `s`, whose value depends on the run: it reads a probe"), "{}", diagnostics[0].diagnostic.message);
}

#[test]
fn a_choice_whose_condition_assigns_folds_and_ends() {
    // §1.4.7 (finding 28): an assignment inside a choice's condition folds at elaboration like one before it, and elaboration
    // ends: with `sel` false, `{ s = !s; s }` is true and names `x`; a condition block that loops on its own variable names `p`
    // once it ends; each form elaborates within a time bound, on a thread of its own
    for (analog, node) in [
        ("let s = sel; let y = if { s = !s; s } { x } else { p };", "x"),
        ("let s = sel; let y = if { s = !s; s = !s; s } { x } else { p };", "p"),
        ("let s = sel; let y = if { let t = !s; t } { x } else { p };", "x"),
        ("let s = sel; let y = match { s = !s; s } { true => x, false => p };", "x"),
        ("let n = 0; let y = if { while n < 3 { n = n + 1; } n == 3 } { x } else { p };", "x"),
        ("let s = sel; s = !s; let y = if { s = !s; s } { x } else { p };", "p"),
    ] {
        let src = format!("module Top() {{ signal x: Electrical; signal p: Electrical; signal q: Electrical; sel: bool = false; }}\nanalog for Top {{ i(x, gnd) +> v(x); i(p, gnd) +> v(p); {analog} i(q, gnd) +> v(y); }}");
        let printed = Bounded::elaborate(src.clone()).unwrap_or_else(|| panic!("{analog}: elaboration did not end within the bound"));
        assert!(printed.contains(&format!("b2.flow +> direct probe({node}, gnd)")), "{analog}: {printed}");
    }
    // an assignment of the run inside the condition does not fold: `E0133` alone, naming the read, within the bound too
    let src = "module Top() { signal x: Electrical; signal p: Electrical; sel: bool = false; }\nanalog for Top { let s = sel; let y = if { s = v(x) > 0.5; s } { x } else { p }; i(p, gnd) +> v(y); }".to_string();
    let refused = Bounded::refusal(src).expect("elaboration ends within the bound");
    assert_eq!(refused.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{refused:?}");
    assert!(refused[0].1.contains("a probe"), "{refused:?}");
}

/// Elaboration on a thread of its own, given a time bound: a fold that never ends fails the test instead of hanging it.
struct Bounded;

impl Bounded {
    /// The structural print of `Top`, or `None` when elaboration has not ended after 20 s.
    fn elaborate(src: String) -> Option<String> {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(SourceElaboration::ir(&src, "Top").print_structural());
        });
        receiver.recv_timeout(std::time::Duration::from_secs(20)).ok()
    }

    /// The codes and messages with which elaboration refuses `Top`, or `None` when it has not ended after 20 s.
    fn refusal(src: String) -> Option<Vec<(String, String)>> {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let refused = SourceElaboration::run(&src, "Top").err().unwrap_or_default();
            let _ = sender.send(refused.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect());
        });
        receiver.recv_timeout(std::time::Duration::from_secs(20)).ok()
    }
}

#[test]
fn a_node_of_a_child_connects_to_another_placement() {
    // §8.2.8, §8.1.10: `Th(c0.sn)` binds `Th`'s port to the storage node of `c0`, placed by name or through a template, and so
    // does `Th(if sel { c0.sn } else { t })` with `sel` true
    let modules = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); i(sn, gnd) +> v(sn, gnd); }\nmodule Th(a: Electrical) { }\nanalog for Th { i(a, gnd) +> v(a, gnd); }\n";
    for (top, path) in [
        ("module Top() { signal x: Electrical; let c0 = Dram(x); let th = Th(c0.sn); }", "Top"),
        ("module Bank<C: Fn(Electrical)>(a: Electrical) { cell: C; let c0 = cell(a); let th = Th(c0.sn); }\nmodule Top() { signal x: Electrical; let b = Bank::<_>(x) { cell: Dram { } }; }", "Top.b"),
        ("module Bank<C: Fn(Electrical)>(a: Electrical) { cell: C; sel: bool = true; signal t: Electrical; let c0 = cell(a); let th = Th(if sel { c0.sn } else { t }); }\nmodule Top() { signal x: Electrical; let b = Bank::<_>(x) { cell: Dram { } }; }", "Top.b"),
    ] {
        let ir = SourceElaboration::ir(&format!("{modules}{top}"), "Top");
        let binding = |at: &str| ir.instance_at(at).map(|instance| format!("{:?}", instance.bindings())).unwrap_or_else(|| panic!("no instance {at}"));
        let storage = format!("{:?}", ir.instance_at(&format!("{path}.c0")).expect("c0").bindings()[1]);
        assert!(binding(&format!("{path}.th")).contains(&storage), "{top}: th is on c0.sn ({storage}): {}", binding(&format!("{path}.th")));
    }
}

#[test]
fn a_placement_binds_the_node_of_a_child_written_after_it() {
    // §8.2, §8.2.14 (finding 24): `let q = D2(p.sn); let p = D2(x);` binds `q`'s port to `p`'s storage node as the forward order does
    let modules = "module D2(a: Electrical) { pub signal sn: Electrical; }\nanalog for D2 { i(a, sn) +> v(a, sn); i(sn, gnd) +> v(sn, gnd); }\n";
    let forward = SourceElaboration::ir(&format!("{modules}module Top() {{ signal x: Electrical; let p = D2(x); let q = D2(p.sn); }}"), "Top");
    let reverse = SourceElaboration::ir(&format!("{modules}module Top() {{ signal x: Electrical; let q = D2(p.sn); let p = D2(x); }}"), "Top");
    for ir in [&forward, &reverse] {
        assert_eq!(SourceElaboration::node_paths(ir, "Top.q"), ["Top.p.sn", "Top.q.sn"]);
        assert_eq!(SourceElaboration::node_paths(ir, "Top.p"), ["Top.x", "Top.p.sn"]);
    }
}

#[test]
fn a_cycle_of_node_connections_binds_each_port_to_the_node_it_names() {
    // §8.2.14, §8.3.5 (finding 25): a connection is hardware, so a cross-coupled pair, an instance wired to its own node and a
    // ring of three each bind every port to the storage node it names
    let modules = "module D2(a: Electrical) { pub signal sn: Electrical; }\nanalog for D2 { i(a, sn) +> v(a, sn); i(sn, gnd) +> v(sn, gnd); }\n";
    let pair = SourceElaboration::ir(&format!("{modules}module Top() {{ let p = D2(q.sn); let q = D2(p.sn); }}"), "Top");
    assert_eq!(SourceElaboration::node_paths(&pair, "Top.p"), ["Top.q.sn", "Top.p.sn"]);
    assert_eq!(SourceElaboration::node_paths(&pair, "Top.q"), ["Top.p.sn", "Top.q.sn"]);
    let own = SourceElaboration::ir(&format!("{modules}module Top() {{ let p = D2(p.sn); }}"), "Top");
    assert_eq!(SourceElaboration::node_paths(&own, "Top.p"), ["Top.p.sn", "Top.p.sn"]);
    let ring = SourceElaboration::ir(&format!("{modules}module Top() {{ let p = D2(r.sn); let q = D2(p.sn); let r = D2(q.sn); }}"), "Top");
    assert_eq!(SourceElaboration::node_paths(&ring, "Top.p"), ["Top.r.sn", "Top.p.sn"]);
    assert_eq!(SourceElaboration::node_paths(&ring, "Top.q"), ["Top.p.sn", "Top.q.sn"]);
    assert_eq!(SourceElaboration::node_paths(&ring, "Top.r"), ["Top.q.sn", "Top.r.sn"]);
    // through a child of a child (`b.c0.sn`), written before the bank and fed back into the bank itself
    let banks = format!("{modules}module Bank(a: Electrical) {{ pub let c0 = D2(a); }}\n");
    let later = SourceElaboration::ir(&format!("{banks}module Top() {{ signal x: Electrical; let q = D2(b.c0.sn); let b = Bank(x); }}"), "Top");
    assert_eq!(SourceElaboration::node_paths(&later, "Top.q"), ["Top.b.c0.sn", "Top.q.sn"]);
    let fed_back = SourceElaboration::ir(&format!("{banks}module Top() {{ let b = Bank(b.c0.sn); }}"), "Top");
    assert_eq!(SourceElaboration::node_paths(&fed_back, "Top.b.c0"), ["Top.b.c0.sn", "Top.b.c0.sn"]);
}

#[test]
fn a_cycle_of_node_connections_through_any_depth_of_reach_binds_each_port() {
    // §8.2.14, §8.3.5 (finding 27): through a template two levels deep and a generation, the cross pair binds
    // each bank's port to the other's cell node and the self-connection binds the bank's port to its own cell's node
    let modules = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, sn) +> v(a, sn); i(sn, gnd) +> v(sn, gnd); }\n\
                   module Bank<C: Fn(Electrical)>(a: Electrical) { cell: C; pub let c0 = cell(a); }\n\
                   module Row<C: Fn(Electrical)>(a: Electrical) { cell: C; for j in 0..2 { pub let cells = cell(a); } }\n\
                   module Plain(a: Electrical) { pub let c0 = Dram(a); }\nmodule Deep(a: Electrical) { pub let mid = Plain(a); }\n";
    let pair = SourceElaboration::ir(&format!("{modules}module Top() {{ let p = Bank::<_>(q.c0.sn) {{ cell: Dram {{ }} }}; let q = Bank::<_>(p.c0.sn) {{ cell: Dram {{ }} }}; }}"), "Top");
    assert_eq!(SourceElaboration::node_paths(&pair, "Top.p.c0"), ["Top.q.c0.sn", "Top.p.c0.sn"]);
    assert_eq!(SourceElaboration::node_paths(&pair, "Top.q.c0"), ["Top.p.c0.sn", "Top.q.c0.sn"]);
    let own = SourceElaboration::ir(&format!("{modules}module Top() {{ let p = Bank::<_>(p.c0.sn) {{ cell: Dram {{ }} }}; }}"), "Top");
    assert_eq!(SourceElaboration::node_paths(&own, "Top.p.c0"), ["Top.p.c0.sn", "Top.p.c0.sn"]);
    let row = SourceElaboration::ir(&format!("{modules}module Top() {{ let p = Row::<_>(q.cells[1].sn) {{ cell: Dram {{ }} }}; let q = Row::<_>(p.cells[0].sn) {{ cell: Dram {{ }} }}; }}"), "Top");
    assert_eq!(SourceElaboration::node_paths(&row, "Top.p.cells[0]"), ["Top.q.cells[1].sn", "Top.p.cells[0].sn"]);
    assert_eq!(SourceElaboration::node_paths(&row, "Top.q.cells[1]"), ["Top.p.cells[0].sn", "Top.q.cells[1].sn"]);
}

#[test]
fn a_body_written_in_reverse_order_elaborates_as_written_forward() {
    // §8.2: the items of a body appear in any order; a body whose placements and `let`s are written in reverse gives every
    // instance the same body, params and nodes as the forward one
    let modules = "module Dram(a: Electrical) { pub signal sn: Electrical; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); i(sn, gnd) +> v(sn, gnd); }\nmodule Th(a: Electrical) { g: f64 = 1.0; }\nanalog for Th { i(a, gnd) +> v(a, gnd) * g; }\n";
    let forward = SourceElaboration::ir(&format!("{modules}module Top() {{ k: f64 = 2.0; signal x: Electrical; let c0 = Dram(x); let g = k * 2.0; let th = Th(c0.sn) {{ g: g }}; }}"), "Top");
    let reverse = SourceElaboration::ir(&format!("{modules}module Top() {{ let th = Th(c0.sn) {{ g: g }}; let g = k * 2.0; let c0 = Dram(x); signal x: Electrical; k: f64 = 2.0; }}"), "Top");
    for path in ["Top.c0", "Top.th"] {
        let describe = |ir: &piperine_ir::Ir| {
            let instance = ir.instance_at(path).unwrap_or_else(|| panic!("no instance {path}"));
            let nodes: Vec<String> = instance.bindings().iter().map(|bound| match bound {
                piperine_ir::NodeRef::Node(id) => ir.node(*id).path().to_string(),
                other => format!("{other:?}"),
            }).collect();
            (instance.body().name().to_string(), instance.params().to_vec(), nodes)
        };
        assert_eq!(describe(&reverse), describe(&forward), "{path}");
    }
}

#[test]
fn elab02_ac1_a_node_chosen_at_run_time_is_probed_and_differentiated_by_arm() {
    // ELAB-02 AC 1, §1.4.7: a probe makes no structure, so of a node chosen at run time it is the choice of the probes of the
    // arms, and `ddx` against it the choice of the derivatives against them: `ddx(2 v(a), ..)` is 2 where `a` is taken and 0
    // where `b` is
    let src = "module Top() { signal a: Electrical; signal b: Electrical; signal o: Electrical; }\n\
               analog for Top { i(a, gnd) +> v(a); i(b, gnd) +> v(b); i(o, gnd) +> v(if v(o) > 0.5 { a } else { b }) + ddx(2.0 * v(a), v(if v(o) > 0.5 { a } else { b })); }";
    let text = SourceElaboration::ir(src, "Top").print_structural();
    let chosen = &text[text.find("b2.flow +>").unwrap_or_else(|| panic!("the contribution to `o`:\n{text}"))..];
    assert!(chosen.contains("probe(a, gnd)") && chosen.contains("probe(b, gnd)"), "{text}");
    assert_eq!(chosen.matches("if ").count(), 2, "one choice for the probe and one for the derivative:\n{text}");
}

#[test]
fn a_probe_of_the_name_of_a_node_chosen_at_run_time_is_the_probe_of_the_choice() {
    // §1.4.7 (decision of 2026-12-24): naming the choice changes nothing of what the probe reads, so the design is the one whose probe
    // holds the choice, for a `let` of the block, a second name, a `let` of the body and a function that gives the name
    let ir = |items: &str, body: &str, block: &str| {
        let src = format!("{items}module Top() {{ signal x: Electrical; signal p: Electrical; signal o: Electrical; {body} }}\nanalog for Top {{ i(x, gnd) +> v(x); i(p, gnd) +> v(p); {block} }}");
        SourceElaboration::ir(&src, "Top").print_structural()
    };
    const CHOICE: &str = "if v(x) > 0.5 { x } else { p }";
    let written = ir("", "", &format!("i(o, gnd) +> v({CHOICE});"));
    assert!(written.contains("probe(x, gnd)") && written.contains("probe(p, gnd)"), "{written}");
    for (items, body, block) in [
        ("", String::new(), format!("let y = {CHOICE}; i(o, gnd) +> v(y);")),
        ("", String::new(), format!("let y = {CHOICE}; let z = y; i(o, gnd) +> v(z);")),
        ("", format!("let y = {CHOICE};"), "i(o, gnd) +> v(y);".to_string()),
        ("fn chosen(x: Electrical, p: Electrical) -> Electrical { let y = if v(x) > 0.5 { x } else { p }; y }\n", String::new(), "i(o, gnd) +> v(chosen(x, p));".to_string()),
    ] {
        assert_eq!(ir(items, &body, &block), written, "{items}{body} {block}");
    }
    // the condition reads the local as the `let` left it: assigned again before the read, the choice is refused, never read anew
    let moved = "module Top() { signal x: Electrical; signal p: Electrical; }\nanalog for Top { let s = v(x) > 0.5; let y = if s { x } else { p }; s = true; i(p, gnd) +> v(y); }";
    let refused = SourceElaboration::run(moved, "Top").expect_err("a choice whose condition moved");
    assert_eq!(SourceElaboration::codes(&refused), ["E0133"]);
}

#[test]
fn a_param_read_through_a_body_let_by_a_probed_choice_stays_settable() {
    // ELAB-02 AC 6: the param still only chooses which node the probe reads when a `let` of the module body holds the condition
    let src = "module Top() { signal x: Electrical; signal p: Electrical; q: f64 = 1.0; let high = q > 0.0; }\nanalog for Top { i(p, gnd) +> v(if high { x } else { p }); }";
    let ir = SourceElaboration::ir(src, "Top");
    let top = ir.bodies().find(|body| body.name() == "Top").expect("the body Top");
    assert!(top.params().iter().any(|param| param.name == "q" && !param.is_structural()), "{}", ir.print_structural());
}

#[test]
fn a_let_of_a_run_chosen_node_in_a_function_names_it_with_or_without_its_type() {
    // §1.4.7: a `let` bound to a node names that node, so in the function that gives it `let z = y;` is `let z: Electrical = y;`, and
    // a node the run chose for `y` is probed through `z` by arm
    let ir = |binding: &str| {
        let src = format!(
            "fn passed(y: Electrical) -> Electrical {{ {binding} z }}\n\
             module Top() {{ signal a: Electrical; signal b: Electrical; signal o: Electrical; }}\n\
             analog for Top {{ v(a) +> 3.0; v(b) +> 5.0; v(o) +> v(passed(if v(a) > 4.0 {{ a }} else {{ b }})); }}"
        );
        SourceElaboration::ir(&src, "Top").print_structural()
    };
    let inferred = ir("let z = y;");
    assert!(inferred.contains("probe(b, gnd)"), "{inferred}");
    assert_eq!(inferred, ir("let z: Electrical = y;"));
}

#[test]
fn a_reference_given_by_a_recursion_names_no_carrier() {
    // T279 (§1.4.7, §3.1.5): a `loop` names the carriers its `break`s give, so a commit through it is one of each; a recursion and a
    // value a library function computes write none, `E0133` where the commit stands
    let items = "fn turn(n: u8, x: Bit<u8>, y: Bit<u8>) -> Bit<u8> { if n == 0 { x } else { turn(n - 1, y, x) } }\n";
    let refused = |statements: &str| {
        let source = format!("{items}module Top() {{ signal n: Bit<u8> = 3; signal a: Bit<u8> = 0; signal b: Bit<u8> = 0; }}\ndigital for Top {{ on n.changed() {{ {statements} }} }}\n");
        SourceElaboration::run(&source, "Top").err().map(|found| SourceElaboration::codes(&found)).unwrap_or_default()
    };
    let codes = |bound: &str| refused(&format!("let r: Bit<u8> = {bound}; r <- 1;"));
    assert_eq!(codes("loop { if n > 2 { break a; } else { break b; } }"), Vec::<String>::new());
    assert_eq!(codes("turn(n, a, b)"), ["E0133"]);
    // §3.1.6: an array written in place names its carriers in the text, an element at a constant and one the run picks alike; an
    // element a recursion gives names none
    let through = |array: &str, place: &str| refused(&format!("let r: [Bit<u8>; 2] = {array}; {place} <- 1;"));
    assert_eq!(through("[a, b]", "r[1]"), Vec::<String>::new());
    assert_eq!(through("[a, b]", "r[n as usize]"), Vec::<String>::new());
    assert_eq!(through("[turn(n, a, b), b]", "r[0]"), ["E0133"]);
    assert_eq!(through("[turn(n, a, b), b]", "r[n as usize]"), ["E0133"]);
}

#[test]
fn an_element_of_an_array_of_nodes_written_in_place_is_the_node_written_there() {
    // §3.1.6: `n` stands for `[a, b]`, so `n[0]` is `a` and `n[1]` is `b`; a node takes no index the run computes (`E0188`)
    let ir = |statements: &str| SourceElaboration::ir(&format!("module Top() {{ signal a: Electrical; signal b: Electrical; }}\nanalog for Top {{ {statements} }}"), "Top").print_structural();
    assert_eq!(ir("let n: [Electrical; 2] = [a, b]; i(a, gnd) +> v(n[0], n[1]);"), ir("i(a, gnd) +> v(a, b);"));
    let refused = SourceElaboration::run("module Top() { signal a: Electrical; signal b: Electrical; }\nanalog for Top { let n: [Electrical; 2] = [a, b]; let k: usize = if v(a) > 1.0 { 1 } else { 0 }; i(a, gnd) +> v(n[k], b); }", "Top").err().unwrap_or_default();
    assert_eq!(SourceElaboration::codes(&refused), ["E0188"]);
}

/// The designs whose nodes are named by a `let` of the body or chosen by the parameter of a function.
struct NamedNodes;

impl NamedNodes {
    /// `Top` with a node `a`, an array `nodes` of four and a structural param `n`, holding `items` in its body and `analog` as its block.
    fn source(items: &str, analog: &str) -> String {
        format!("module Leaf(x: Electrical) {{ g: f64 = 1.0; }}\nanalog for Leaf {{ i(x) +> g * v(x); }}\nmodule Top() {{ n: usize = 1; signal a: Electrical; signal nodes: [Electrical; 4]; signal sig: Bit<usize> = 0; {items} }}\nanalog for Top {{ {analog} }}")
    }

    /// The codes of the refusal of [`Self::source`].
    fn refused(items: &str, analog: &str) -> Vec<String> {
        let found = SourceElaboration::run(&Self::source(items, analog), "Top").expect_err("a node the run chooses, or none");
        SourceElaboration::codes(&found)
    }
}

#[test]
fn a_let_of_the_body_names_the_node_it_is_given() {
    // §8.2.12, §3.1.6: a node has no value, so a `let` of the body names it: every use reads what the name stands for, as one that writes
    // the node. Each was an internal error
    let written = |items: &str, analog: &str| SourceElaboration::ir(&NamedNodes::source(items, analog), "Top").to_string();
    for (items, analog, probe) in [
        ("let x = a;", "i(x) +> v(x);", "probe(a, gnd)"),
        ("let x = nodes[2];", "i(x) +> v(x);", "probe(\"nodes[2]\", gnd)"),
        ("let xs = [a, nodes[3]];", "i(xs[1]) +> v(xs[0]) + v(xs[n]);", "probe(\"nodes[3]\", gnd)"),
        ("let xs = nodes; let ys = xs;", "i(ys[3]) +> v(ys[n]);", "probe(\"nodes[1]\", gnd)"),
    ] {
        let text = written(items, analog);
        assert!(text.contains(probe), "{items} {analog}: {text}");
    }
    // a placement takes the node as one written there does: the same children
    for (named, plain) in [
        ("let x = a; let k = Leaf(x);", "let x = a; let k = Leaf(a);"),
        ("let xs = nodes; let k = Leaf(xs[n]);", "let xs = nodes; let k = Leaf(nodes[n]);"),
        ("let xs = [nodes[2], nodes[0]]; for j in 0..2 { let k = Leaf(xs[j]); }", "let xs = [nodes[2], nodes[0]]; for j in 0..2 { let k = Leaf([nodes[2], nodes[0]][j]); }"),
    ] {
        assert_eq!(written(named, ""), written(plain, ""), "{named}");
    }
}

#[test]
fn an_index_of_named_nodes_the_run_gives_or_past_the_end_has_its_code() {
    // Appendix B.2.1 row 4: `E0188` for an index later than `const`; §1.5: `E0104` for one past the end
    assert_eq!(NamedNodes::refused("let xs = [a, nodes[0]]; let k = Leaf(xs[sig]);", ""), ["E0188"]);
    assert_eq!(NamedNodes::refused("let xs = nodes;", "i(xs[sig]) +> 1.0;"), ["E0188"]);
    assert_eq!(NamedNodes::refused("let xs = [a, nodes[0]];", "i(xs[5]) +> 1.0;"), ["E0104"]);
}

#[test]
fn the_index_of_a_node_is_the_argument_the_function_is_given() {
    // §3.1.4, §3.1.5: a function that takes a node is written out where it is called, so an index it reads is the argument there: a
    // constant and a param fold, a param is structural (row 4 †), through a `let` and a second function too. Each was `E0188`
    let items = "fn pick(xs: [Electrical; 4], k: usize) -> f64 { let j = k + 1; v(xs[j]) }\nfn twice(xs: [Electrical; 4], m: usize) -> f64 { pick(xs, m) + pick(xs, 0) }\n";
    for (body, analog) in [("", "i(a) +> pick(nodes, 1);"), ("", "i(a) +> pick(nodes, n);"), ("", "i(a) +> twice(nodes, n);"), ("let y = pick(nodes, n);", "i(a) +> y;")] {
        let ir = SourceElaboration::ir(&format!("{items}{}", NamedNodes::source(body, analog)), "Top");
        assert!(ir.to_string().contains("probe(\"nodes[2]\", gnd)"), "{body} {analog}: {ir}");
        let top = ir.bodies().find(|body| body.name().starts_with("Top")).expect("a body of Top");
        let read = analog.contains(", n)") || body.contains(", n)");
        assert_eq!(top.params().iter().any(|param| param.name == "n" && param.is_structural()), read, "{body} {analog}");
    }
    // an argument the run gives still names no node
    let found = SourceElaboration::run(&format!("{items}{}", NamedNodes::source("", "i(a) +> pick(nodes, sig);")), "Top").expect_err("a node the run chooses");
    assert_eq!(SourceElaboration::codes(&found), ["E0188"]);
}

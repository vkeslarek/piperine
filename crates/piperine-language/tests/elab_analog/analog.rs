//! Scope: the analog block of `piperine_language::elaboration`: value code and functions lowered
//! to the IR node of the same form (each function once), probes and environment reads, sites
//! numbered in source order, and later branches and the split of a contribution.


use std::path::PathBuf;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::arena_paths::ArenaPaths;
use piperine_language_fixtures::charge_locals::ChargeLocals;
use piperine_language_fixtures::observable_lines::ObservableLines;


/// One function block of a golden text of `piperine-ir`: the `fn` line and its indented lines.
struct Golden;

impl Golden {
    fn function(file: &str, name: &str) -> String {
        let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "piperine-ir", "tests", "golden", file].iter().collect();
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let mut block = Vec::new();
        for line in text.lines().skip_while(|l| !l.starts_with(&format!("fn {name}("))) {
            if !block.is_empty() && !line.starts_with("  ") {
                break;
            }
            block.push(line);
        }
        assert!(!block.is_empty(), "no `fn {name}` in {file}");
        block.join("\n") + "\n"
    }
}

#[test]
fn value_code_lowers_to_the_same_forms_and_functions_once() {
    // Two bodies call `pnjlim` (std, §22.2): one function, however many callers.
    let src = "
module A() { }
analog for A { let y = pnjlim(1.0, 0.5, 0.026, 0.6); }
module B() { k: f64 = 2.0; }
analog for B { let z = pnjlim(k, 0.5, 0.026, 0.6) + 1.0; let w = if z > 1.0 { z } else { -z }; }
module Top() { let a = A { }(); let b = B { }(); }";
    let ir = SourceElaboration::ir(src, "Top");
    assert_eq!(ir.functions().filter(|f| f.name() == "pnjlim").count(), 1, "pnjlim is one FunctionId");
    assert_eq!(ir.functions().count(), 1);

    // The function is the form the hand-built golden of `piperine-ir` pins, line for line:
    // `if`/`else`, blocks with `let`s, `abs`/`ln` as `Math`, unary `-`, every local.
    let text = ir.print_structural();
    let golden = Golden::function("diode.txt", "pnjlim");
    assert!(text.contains(&golden), "the lowered pnjlim differs from the golden:\n{golden}\nin\n{text}");

    // The calls, the `if` expression and the locals of the bodies.
    assert!(text.contains("let y = pnjlim(1.0, 0.5, 0.026, 0.6)"), "{text}");
    assert!(text.contains("let z = (pnjlim(k, 0.5, 0.026, 0.6) + 1.0)"), "{text}");
    assert!(text.contains("let w = if (z > 1.0) { z } else { (-z) }"), "{text}");
}

#[test]
fn a_lowered_expression_carries_its_type_and_the_origin_of_its_construct() {
    let src = "module A() { }\nanalog for A { let y = pnjlim(1.0, 0.5, 0.026, 0.6); }\nmodule Top() { let a = A { }(); }";
    let ir = SourceElaboration::ir(src, "Top");
    let body = ir.bodies().find(|b| b.name() == "A").expect("body A");
    let first = body.analog().expect("an analog block")[0];
    let piperine_ir::Statement::Let { initial_value: init, .. } = ir.statement(first) else { panic!("a `let`") };
    let call_col = src.lines().nth(1).unwrap().find("pnjlim").unwrap() as u32 + 1;
    let origin = ir.expression_origin(*init);
    assert_eq!((&*origin.file, origin.line, origin.column), ("top.msl", 2, call_col), "the start of the call");
    assert_eq!(ir.expression_type(*init), &piperine_ir::ValueType::F64);
}

const PROBE_MODULE: &str = "
module M(a: Electrical, k: Electrical) { }
analog for M {
    let x = v(a);
    let y = v(a, k);
    let g = v(k, gnd);
    let e = temperature().unwrap_or(1.0) + gmin() * source_scale();
}
module Top() { signal s: Electrical; let m = M { }(s, gnd); }";

#[test]
fn probes_and_environment_lower_to_their_nodes() {
    let ir = SourceElaboration::ir(PROBE_MODULE, "Top");
    let text = ir.print_structural();
    assert!(text.contains("let x = probe(a, gnd)"), "`v(a)` is a probe to ground: {text}");
    assert!(text.contains("let y = probe(a, k)"), "`v(a, k)` is between two body nodes: {text}");
    assert!(text.contains("let g = probe(k, gnd)"), "{text}");
    // re-pinned by T250 (C148): `temperature()` is the `Option<f64>` enum the run gives and `unwrap_or` the call of its `std` method
    let text = ArenaPaths::named(&text);
    let temperature = "if temperature_given() { (\"Option<f64>\"::Some(temperature()) : type \"std::option::Option<f64>\") } else { (\"Option<f64>\"::None() : type \"std::option::Option<f64>\") }";
    assert!(text.contains(&format!("let e = (\"std::option::Option<T>.unwrap_or::<f64>\"({temperature}, 1.0) + (gmin() * source_scale()))")), "the environment reads: {text}");

    // The terminals are the body's node indices (ports in order), not names.
    let body = ir.bodies().find(|b| b.name() == "M").expect("body M");
    let stmts = body.analog().expect("an analog block");
    let probe_of = |i: usize| match ir.statement(stmts[i]) {
        piperine_ir::Statement::Let { initial_value: init, .. } => ir.expression(*init).clone(),
        other => panic!("a `let`, got {other:?}"),
    };
    assert_eq!(probe_of(0), piperine_ir::Expression::Probe { plus: piperine_ir::Terminal::Node(0), minus: piperine_ir::Terminal::Ground });
    assert_eq!(probe_of(1), piperine_ir::Expression::Probe { plus: piperine_ir::Terminal::Node(0), minus: piperine_ir::Terminal::Node(1) });
}

#[test]
fn sites_are_numbered_in_source_order_and_named() {
    let src = "
module D(a: Electrical, k: Electrical) { }
analog for D {
    let vcrit = 0.6;
    let vd = limit(a, |new, old| pnjlim(new, old, 0.026, vcrit), vcrit, b: k);
    let w = limit(a, |n, o| n);
    let hold = limit(k, |n, o| o) + 1.0;
    let s = ac_stim(1.0);
    let u = ac_stim(2.0, 0.5);
}
module Top() { let d = D { }(gnd, gnd); }";
    let ir = SourceElaboration::ir(src, "Top");
    let text = ir.print_structural();
    // The sites, in source order: the `let` names a `limit`; the first `ac_stim` is the analysis `ac`, a later one is numbered (`ac1`), so no two sites print alike.
    assert!(text.contains("  limit L0 \"vd\"\n  limit L1 \"w\"\n  limit L2 \"limit2\"\n  stim S0 \"ac\"\n  stim S1 \"ac1\"\n"), "{text}");
    // The diode's form, closure and seed included.
    assert!(text.contains("let vd = limit L0 (probe(a, k), |new, old| pnjlim(new, old, 0.026, vcrit), seed vcrit)"), "{text}");
    assert!(text.contains("let w = limit L1 (probe(a, gnd), |n, o| n)"), "no seed, no `seed`: {text}");
    assert!(text.contains("let s = ac_stim S0 (1.0)") && text.contains("let u = ac_stim S1 (2.0, phase 0.5)"), "{text}");
}

#[test]
fn two_sites_written_with_one_name_are_named_apart() {
    let src = "
module D(a: Electrical, k: Electrical) { sel: bool = true; }
analog for D {
    if sel {
        let vd = limit(a, |new, old| pnjlim(new, old, 0.026, 0.6), 0.6, b: k);
        i(a, k) +> vd;
    } else {
        let vd = limit(a, |new, old| pnjlim(new, old, 0.026, 0.7), 0.7, b: k);
        i(a, k) +> vd;
    }
}
module Top() { let d = D { }(gnd, gnd); }";
    let ir = SourceElaboration::ir(src, "Top");
    let body = ir.bodies().find(|b| b.name() == "D").expect("body D");
    let names: Vec<&str> = body.limits().iter().map(|site| site.name.as_str()).collect();
    assert_eq!(names, ["vd", "vd1"], "the first keeps the name, the later one is numbered");
}

#[test]
fn a_site_under_an_if_is_refused_not_incorrectly_lowered() {
    // analog-structure T21 lifted this refusal (AS-06 AC 1): a `limit` under an `if` is lowered with
    // the `enabled` of its condition, never as an unconditional site. Kept under its name; it
    // asserts the lowering.
    let src = "module D(a: Electrical) { }\nanalog for D { let x = if v(a) > 0.0 { limit(a, |n, o| n) } else { 0.0 }; }\nmodule Top() { let d = D { }(gnd); }";
    let ir = SourceElaboration::ir(src, "Top");
    let body = ir.bodies().find(|b| b.name() == "D").expect("body D");
    assert!(body.limits()[0].enabled.is_some(), "a guarded site carries its condition");
}

/// The block of `text` that starts with the line `head` and goes on over its indented lines.
struct Block;

impl Block {
    fn of(text: &str, head: &str) -> String {
        let mut block = Vec::new();
        for line in text.lines().skip_while(|l| *l != head && !l.starts_with(&format!("{head}("))) {
            if !block.is_empty() && !line.starts_with("  ") {
                break;
            }
            block.push(line);
        }
        assert!(!block.is_empty(), "no `{head}` in\n{text}");
        block.join("\n") + "\n"
    }

    /// The `+>` lines of the analog block of body `name`, in order.
    fn contributions(text: &str, name: &str) -> Vec<String> {
        Block::of(text, &format!("body {name}")).lines().filter(|l| l.contains(" +> ")).map(|l| l.trim().to_string()).collect()
    }

    /// The `branch` lines of body `name`, in order.
    fn branches(text: &str, name: &str) -> Vec<String> {
        Block::of(text, &format!("body {name}")).lines().filter(|l| l.trim_start().starts_with("branch ")).map(|l| l.trim().to_string()).collect()
    }
}

#[test]
fn a_branch_is_one_unordered_pair_with_its_kind() {
    // (a, k) twice, once reversed; (b, k) potential; `i(a)` and `i(a, gnd)` are one pair.
    let src = "
module M(a: Electrical, k: Electrical, b: Electrical) { }
analog for M {
    i(a, k) +> v(a, k);
    i(k, a) +> 1.0;
    v(b, k) +> 2.0;
    i(a) +> 3.0;
    i(a, gnd) +> 4.0;
    i(gnd, a) +> 5.0;
}
module Top() { signal s: Electrical; signal t: Electrical; let m = M { }(s, gnd, t); }";
    let ir = SourceElaboration::ir(src, "Top");
    let text = ir.print_structural();
    assert_eq!(Block::branches(&text, "M"), ["branch b0 (a, k) flow", "branch b1 (b, k) potential", "branch b2 (a, gnd) flow"], "{text}");
    assert_eq!(
        Block::contributions(&text, "M"),
        ["b0.flow +> direct probe(a, k)", "b0.flow +> neg direct 1.0", "b1.potential +> direct 2.0", "b2.flow +> direct 3.0", "b2.flow +> direct 4.0", "b2.flow +> neg direct 5.0"],
        "{text}"
    );
}

#[test]
fn a_sum_splits_into_direct_and_ddt_addends() {
    // The diode's contribution, as the spec's independent test writes it.
    let src = "
module D(a: Electrical, k: Electrical) { signal charge_of_d: Charge; cj0: f64 = 0.0; }
analog for D {
    let vd = v(a, k);
    let id = 1e-14 * ((vd / 0.026).exp() - 1.0);
    charge(charge_of_d) +> cj0 * vd;
    i(a, k) +> id + gmin() * vd + ddt(charge_of_d);
}
module S(p: Electrical, q: Electrical, r: Electrical, s: Electrical) { }
analog for S {
    let a = v(p);
    let b = v(q);
    let x = v(r);
    let y = v(s);
    i(p, q) +> a - (b + ddt(r));
    i(p, r) +> -ddt(r);
    i(p, s) +> ddt(r) + a - b + ddt(s);
    i(q, r) +> (ddt(r)) - a + b;
    i(q, s) +> -(a + ddt(s));
    i(r, s) +> a - (b + x) + ddt(s);
}
module Top() { signal n1: Electrical; signal n2: Electrical; signal n3: Electrical; let d = D { }(n1, gnd); let s = S { }(n1, n2, n3, gnd); }";
    let ir = SourceElaboration::ir(src, "Top");
    let text = ir.print_structural();
    assert_eq!(Block::contributions(&text, "D"), ["b0.flow +> direct (id + (gmin() * vd)), ddt charge_of_d"], "{text}");
    assert_eq!(
        Block::contributions(&text, "S"),
        [
            // The sign of `-` crosses the parentheses: `a - b` direct, then `-ddt(r)`; the state is the potential of the node.
            "b0.flow +> direct (a - b), neg ddt probe(r, gnd)",
            "b1.flow +> neg ddt probe(r, gnd)",
            // Each maximal run between two `ddt` leaves is one direct addend, in source order.
            "b2.flow +> ddt probe(r, gnd), direct (a - b), ddt probe(s, gnd)",
            // A run that starts negative is a negated addend over the run with its signs flipped.
            "b3.flow +> ddt probe(r, gnd), neg direct (a - b)",
            "b4.flow +> neg direct a, neg ddt probe(s, gnd)",
            // A sub-sum with no `ddt` in it is one leaf, kept as written.
            "b5.flow +> direct (a - (b + x)), ddt probe(s, gnd)",
        ],
        "{text}"
    );
}

#[test]
fn a_reversed_pair_negates_its_addends() {
    let src = "
module R(p: Electrical, n: Electrical) { }
analog for R {
    let x = v(p, n);
    let y = v(p);
    i(p, n) +> x;
    i(n, p) +> ddt(p, n);
    i(n, p) +> y + ddt(p, n);
    i(n, p) +> -ddt(p, n);
}
module Top() { signal s: Electrical; let r = R { }(s, gnd); }";
    let ir = SourceElaboration::ir(src, "Top");
    let text = ir.print_structural();
    assert_eq!(Block::branches(&text, "R"), ["branch b0 (p, n) flow"], "{text}");
    assert_eq!(
        Block::contributions(&text, "R"),
        ["b0.flow +> direct x", "b0.flow +> neg ddt probe(p, n)", "b0.flow +> neg direct y, neg ddt probe(p, n)", "b0.flow +> ddt probe(p, n)"],
        "`i(n, p) +> e` is `i(p, n) +> -e` (§11 rule 10): {text}"
    );
}

#[test]
fn a_branch_from_a_node_to_itself_is_e0241() {
    let src = "module M(a: Electrical) { }\nanalog for M { i(a, a) +> 1.0; }\nmodule Top() { signal s: Electrical; let m = M { }(s); }";
    let err = SourceElaboration::run(src, "Top").expect_err("a branch (a, a)");
    assert_eq!(SourceElaboration::codes(&err), ["E0241"]);
    let span = err[0].diagnostic.primary.0;
    assert_eq!(&src[span.start..span.end], "i(a, a)", "at the branch the contribution names");

    let src = "module M() { }\nanalog for M { potential(gnd, gnd) +> 1.0; }\nmodule Top() { let m = M { }(); }";
    let err = SourceElaboration::run(src, "Top").expect_err("a branch (gnd, gnd)");
    assert_eq!(SourceElaboration::codes(&err), ["E0241"]);
    let span = err[0].diagnostic.primary.0;
    assert_eq!(&src[span.start..span.end], "potential(gnd, gnd)");
}

#[test]
fn potential_and_flow_on_one_branch_is_e0415() {
    let src = "module M(a: Electrical, k: Electrical) { }\nanalog for M { i(a, k) +> 1.0; v(k, a) +> 2.0; }\nmodule Top() { signal s: Electrical; let m = M { }(s, gnd); }";
    let err = SourceElaboration::run(src, "Top").expect_err("potential and flow on (a, k)");
    assert_eq!(SourceElaboration::codes(&err), ["E0415"]);
    let span = err[0].diagnostic.primary.0;
    assert!(src[span.start..span.end].starts_with("v(k, a) +> 2.0"), "at the second contribution: {:?}", &src[span.start..span.end]);
}

#[test]
fn a_selector_with_a_match_runs() {
    // EVAL-05 (§11 rules 2 and 3): what selects a contribution is any expression of the block's stage: a `match` that gives the
    // condition of an `if`, with a guard and a name it binds, and a `match` whose arms contribute
    let design = |body: &str| {
        format!("module M(a: Electrical, k: Electrical, in c: Bit<u8>) {{ }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal s: Electrical; signal c: Bit<u8> = 0; let m = M {{ }}(s, gnd, c); }}")
    };
    let arms = "match c { 0 => { i(a, k) +> 1.0; } n if n < 9 => { v(a, k) +> 2.0; } _ => { i(a, k) +> 3.0; } }";
    for body in ["if match c { 0 => false, n if n < 9 => { let m = n + 1; m > 4 }, _ => false } { v(a, k) +> 1.0; } else { i(a, k) +> 0.0; }", arms] {
        let text = SourceElaboration::ir(&design(body), "Top").print_structural();
        assert_eq!(Block::branches(&text, "M"), ["branch b0 (a, k) switch"], "{body}\n{text}");
    }
    // one that reads a probe is no selector of a branch with a potential, wherever the `match` reads it
    for body in [
        "if match c { 0 => v(a) > 0.0, _ => false } { v(a, k) +> 1.0; } else { i(a, k) +> 0.0; }",
        "match v(a) > 0.0 { true => { v(a, k) +> 1.0; } false => { i(a, k) +> 0.0; } }",
    ] {
        let found = SourceElaboration::run(&design(body), "Top").expect_err(body);
        assert!(SourceElaboration::codes(&found).iter().all(|code| code == "E0414"), "{body}: {found:?}");
    }
}

#[test]
fn a_selector_reads_through_a_function_what_the_function_reads() {
    // §11 rule 3: a condition reads a probe when its value depends on one, through a function as anywhere: whether an `Option` is a
    // `Some` does not depend on the payload, whoever asks (`idt(x, Some(v(a)))`, §22.2.8 rule 4)
    let design = |body: &str| {
        format!(
            "fn given(x: Option<f64>) -> bool {{ if let None = x {{ return false; }} true }}\nfn over(x: Option<f64>) -> bool {{ if x.unwrap_or(0.0) > 1.0 {{ return true; }} false }}\n\
             module M(a: Electrical, k: Electrical) {{ }}\nanalog for M {{ let ic = Some(v(a)); {body} }}\nmodule Top() {{ signal s: Electrical; let m = M {{ }}(s, gnd); }}"
        )
    };
    for condition in ["ic.is_some()", "ic.is_none()", "given(ic)", "ic.is_some() && is_static()"] {
        SourceElaboration::ir(&design(&format!("if {condition} {{ v(a, k) +> 1.0; }} else {{ i(a, k) +> 0.0; }}")), "Top");
    }
    SourceElaboration::ir(&design("v(a, k) +> idt(0.0, ic);"), "Top");
    for condition in ["over(ic)", "ic.unwrap_or(0.0) > 0.0"] {
        let found = SourceElaboration::run(&design(&format!("if {condition} {{ v(a, k) +> 1.0; }} else {{ i(a, k) +> 0.0; }}")), "Top").expect_err(condition);
        assert_eq!(SourceElaboration::codes(&found), ["E0414", "E0414"], "{condition}: {found:?}");
    }
}

#[test]
fn a_single_addend_is_one_direct_addend() {
    let src = "
module M(p: Electrical, n: Electrical) { r: f64 = 1.0; }
analog for M { i(p, n) +> v(p, n) / r; }
module Top() { signal s: Electrical; let m = M { }(s, gnd); }";
    let ir = SourceElaboration::ir(src, "Top");
    let text = ir.print_structural();
    assert_eq!(Block::contributions(&text, "M"), ["b0.flow +> direct (probe(p, n) / r)"], "{text}");
}

#[test]
fn the_device_bodies_equal_the_structural_goldens() {
    // The five devices of the M1 library, placed once each, printed in structural form: each
    // body (and each function the diode calls) is the block `piperine-ir` pins byte for byte, the charge of the capacitor
    // and of the diode held by the local of its signal (T777).
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "tests", "e2e", "twins", "devices.msl"].iter().collect();
    let devices = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let top = "mod devices;\nuse devices::*;\nmodule Top() {\n    signal a: Electrical;\n    let r = Resistor { r: 1k }(a, gnd);\n    let c = Capacitor { c: 1e-12 }(a, gnd);\n    let v = Vsource { dc: 1.0 }(a, gnd);\n    let i = Isource { }(a, gnd);\n    let d = Diode { }(a, gnd);\n}\n";
    let design = piperine_language::pom::Design::builder().source("top.msl", top).source("devices.msl", devices).build();
    assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
    let ir = piperine_language::elaboration::Elaborator::new(&design).run("Top").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    let (text, observables) = ObservableLines::split(&ir.print_structural());
    assert_eq!(observables, ObservableLines::devices(), "the charge of the capacitor, the named `let`s of the diode and its charge");
    // a reference to the type arena is compared by the path of its type: the design holds the types of `std` its nets read
    // before the `Option<f64>` of the diode, the hand-built golden only that one (T250, C148)
    let text = ArenaPaths::named(&text);
    for (file, heads) in [
        ("resistor.txt", &["nature Electrical", "body Resistor"][..]),
        ("capacitor.txt", &["body Capacitor"][..]),
        ("vsource.txt", &["body Vsource"][..]),
        ("isource.txt", &["body Isource"][..]),
        ("diode.txt", &["body Diode", "fn pnjlim", "fn vt"][..]),
    ] {
        let golden_path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "piperine-ir", "tests", "golden", file].iter().collect();
        let golden = ArenaPaths::named(&ChargeLocals::named(&std::fs::read_to_string(&golden_path).unwrap_or_else(|e| panic!("{}: {e}", golden_path.display()))));
        for head in heads {
            assert_eq!(Block::of(&text, head), Block::of(&golden, head), "`{head}` of {file}");
        }
    }
}

#[test]
fn a_ddt_off_the_top_of_a_flow_contribution_is_refused() {
    // analog-structure T20 lifted these refusals (AS-07): each form is a derivative site now, its
    // rate read as `Expr::Derivative`, never lowered as if direct. Kept under its name; it asserts
    // the lowering.
    for body in [
        "i(p, n) +> 2.0 * ddt(p, n);",
        "v(p, n) +> 3.0 * ddt(p);",
        "let q = ddt(p); i(p, n) +> q;",
        "i(p, n) +> ddt(p) * v(p, n);",
    ] {
        let src = format!("module M(p: Electrical, n: Electrical) {{ }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal s: Electrical; let m = M {{ }}(s, gnd); }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let m = ir.bodies().find(|b| b.name() == "M").expect("the body M");
        assert_eq!(m.derivatives().len(), 1, "{body}");
    }
}

#[test]
fn two_analog_blocks_keep_their_locals_apart() {
    // FIX-08 AC 2 (§10 rule 7): two `analog` blocks of one module are one body in source order,
    // and the `x` of each is its own local.
    let src = "module A() { k: f64 = 2.0; }\nanalog for A { let x = k + 1.0; }\nanalog for A { let x = k * 3.0; }\nmodule Top() { let a = A { }(); }";
    let ir = SourceElaboration::ir(src, "Top");
    let body = ir.bodies().find(|b| b.name() == "A").expect("body A");
    let stmts = body.analog().expect("an analog block");
    assert_eq!(stmts.len(), 2, "both blocks are in the one body");
    let locals: Vec<u32> = stmts
        .iter()
        .map(|s| match ir.statement(*s) {
            piperine_ir::Statement::Let { local, .. } => *local,
            other => panic!("a `let`, got {other:?}"),
        })
        .collect();
    assert_ne!(locals[0], locals[1], "the two `x` are two locals");
    let text = ir.print_structural();
    let (first, second) = (text.find("let x = (k + 1.0)").expect("the first block's let"), text.find("let x = (k * 3.0)").expect("the second block's let"));
    assert!(first < second, "source order: {text}");
}

#[test]
fn frequency_analysis_and_bound_step_lower() {
    // FIX-09 to FIX-11 (§14.4, §14.10): `freq()` is the environment read `freq()` in the analog
    // block and the constant 0.0 in a reaction (§14.4.4); each kind of `analysis` is its own read;
    // each `bound_step(dt);` of the block's top level is a numbered statement.
    let src = "module A() { }\nanalog for A { let f = freq(); let d = analysis(Analysis::Dc); let t = analysis(Analysis::Transient); let a = analysis(Analysis::Ac); let n = analysis(Analysis::Noise); let s = is_static(); bound_step(1.0e-9); bound_step(f + 2.0e-9); }\n\
module R(out q: Bit<f64> = 0.0) { }\ndigital for R { on at(1.0e-9) { q <- freq(); } }\n\
module Top() { signal q: Bit<f64>; let a = A { }(); let r = R { }(q); }";
    let ir = SourceElaboration::ir(src, "Top");
    let text = ir.print_structural();
    assert!(text.contains("let f = freq()"), "{text}");
    assert!(text.contains("let d = analysis(Dc)"), "{text}");
    assert!(text.contains("let t = analysis(Transient)"), "{text}");
    assert!(text.contains("let a = analysis(Ac)"), "{text}");
    assert!(text.contains("let n = analysis(Noise)"), "{text}");
    assert!(text.contains("let s = static()"), "{text}");
    assert!(text.contains("bound_step(1e-9)") && text.contains("bound_step((f + 2e-9))"), "{text}");
    let body = ir.bodies().find(|b| b.name() == "A").expect("body A");
    let sites: Vec<u32> = body.analog().expect("an analog block").iter().filter_map(|s| match ir.statement(*s) {
        piperine_ir::Statement::BoundStep { site, .. } => Some(*site),
        _ => None,
    }).collect();
    assert_eq!(sites, [0, 1], "the sites follow the source");
    assert!(text.contains("q <- 0.0"), "freq() in a reaction is 0: {text}");
}

#[test]
fn bound_step_under_an_if_is_p0001() {
    // FIX-09 AC 4 (Q4) refused `bound_step` under an `if`, a `match` or in a nested block; analog-
    // structure T21 lifts it (AS-01 AC 5, §14.10.2): the call moves to the top of the analog block
    // and carries `when`, the conjunction of its conditions (none in a plain nested block). Kept
    // under its name; it asserts the lowering.
    for (body, guarded) in [("if v(a) > 0.0 { bound_step(1.0e-9); }", true), ("match v(a) > 0.0 { true => { bound_step(1.0e-9); } false => {} }", true), ("{ bound_step(1.0e-9); }", false)] {
        let src = format!("module D(a: Electrical) {{ }}\nanalog for D {{ {body} }}\nmodule Top() {{ let d = D {{ }}(gnd); }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let d = ir.bodies().find(|b| b.name() == "D").expect("body D");
        let steps: Vec<Option<piperine_ir::ExpressionId>> = d.analog().expect("a block").iter().filter_map(|s| match ir.statement(*s) {
            piperine_ir::Statement::BoundStep { when, .. } => Some(*when),
            _ => None,
        }).collect();
        assert_eq!(steps.len(), 1, "{body}: one call, at the top of the block");
        assert_eq!(steps[0].is_some(), guarded, "{body}");
    }
}

/// The nature `Heat` the capability-constant cases declare.
struct HeatNature;

impl HeatNature {
    /// A source of the nature `Heat` whose impls of `Potential<Energy>` and `Flow<Power>` hold `potential_constants` and
    /// `flow_constants`, reached by a top through a signal.
    fn source(potential_constants: &str, flow_constants: &str) -> String {
        format!(
            "struct Energy;\nconst NAME: str = \"J\";\nnature Heat;\nimpl Potential<Energy> for Heat {{ {potential_constants} }}\nimpl Flow<Power> for Heat {{ {flow_constants} }}\nmodule Leaf(t: Heat) {{ }}\nmodule Top() {{ signal t: Heat; let l = Leaf(t); }}"
        )
    }
}

#[test]
fn a_units_that_is_no_string_literal_is_e0204() {
    // Part II §4 rule 5: `UNITS` is metadata written as a string literal; a `UNITS` that is another const expression is `E0204`.
    let err = SourceElaboration::run(&HeatNature::source("const UNITS: str = NAME;", ""), "Top").expect_err("a `UNITS` read from a const");
    assert_eq!(SourceElaboration::codes(&err), ["E0204"], "{:?}", err.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert!(err[0].diagnostic.message.contains("`UNITS`") && err[0].diagnostic.message.contains("string literal"), "{}", err[0].diagnostic.message);
}

#[test]
fn a_non_positive_abstol_is_e0204() {
    // Part II §4 rule 5: an `ABSTOL` is `> 0`; zero and a negative value are `E0204`.
    for abstol in ["0.0", "-1.0"] {
        let err = SourceElaboration::run(&HeatNature::source(&format!("const ABSTOL: f64 = {abstol};"), ""), "Top").expect_err(abstol);
        assert_eq!(SourceElaboration::codes(&err), ["E0204"], "{abstol}");
        assert!(err[0].diagnostic.message.contains("`ABSTOL`") && err[0].diagnostic.message.contains("greater than zero"), "{}", err[0].diagnostic.message);
    }
}

#[test]
fn last_accepted_lowers_to_its_term() {
    // §14.15, ABI §6.1.2: one call is one site, whose input is the potential of the branch (§14 rule 3a) and whose value is the pin
    // `last_accepted<k>.value`; the `Option` is present in a transient analysis away from the equilibrium solve
    let src = "module M(a: Electrical, o: Electrical) {}\nanalog for M { let y = last_accepted(a, gnd); v(o, gnd) +> y.unwrap_or(0.0) + y.unwrap_or(1.0); }\nmodule Top() { signal a: Electrical; signal o: Electrical; let m = M {}(a, o); }";
    let ir = SourceElaboration::ir(src, "Top");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.last_accepted().len(), 1);
    let text = ir.to_string();
    assert!(text.contains("last_accepted0(probe(a, gnd))"), "{text}");
    assert!(text.contains("last_accepted0.value"), "{text}");
}

#[test]
fn an_option_local_assigned_in_analog_is_lowered_and_decides_the_max_by_flow() {
    // §3: a local of type `Option` is assigned as any local is, and the presence of the `max` it holds follows the flow to
    // the `delay`, which a structural param decides here
    let source = |k: &str| format!("module Top() {{ k: bool = {k}; signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ v(a) +> 1.0; let lm = Some(1u); if k {{ lm = None; }} v(o) +> delay(a, 1n, lm); }}");
    let maxima = |k: &str| -> Vec<bool> {
        let ir = SourceElaboration::ir(&source(k), "Top");
        let top = ir.top().body();
        assert!(top.params()[0].structural, "`k` decides whether the `max` is given");
        top.delays().iter().map(|site| site.maximum.is_some_and(|maximum| matches!(ir.expression(maximum), piperine_ir::Expression::Real(value) if value.get() == 1e-6))).collect()
    };
    assert_eq!(maxima("false"), [true]);
    assert_eq!(maxima("true"), [false]);
}

#[test]
fn the_max_a_local_holds_is_what_the_flow_left_where_the_delay_stands() {
    // §8.1.2: a `delay` reads the local as the statements before it left it: which params are structural, and the `max` of the site
    let site = |body: &str, k: &str| {
        let source = format!("module Top() {{ k: bool = {k}; r: f64 = 1.0; signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ v(a) +> 1.0; {body} }}");
        let ir = SourceElaboration::ir(&source, "Top");
        let top = ir.top().body();
        let structural: Vec<bool> = top.params().iter().map(|param| param.structural).collect();
        let maximum = top.delays()[0].maximum.map(|maximum| match ir.expression(maximum) {
            piperine_ir::Expression::Real(value) => value.get(),
            other => panic!("a constant `max`, found {other:?}"),
        });
        (structural, maximum)
    };
    // the contribution and the `if` over `r` choose nothing of the local, so `r` stays settable
    let assigned = "let lm = Some(1u); if r > 0.0 { i(a, o) +> v(a); } if k { lm = Some(2u); } else { lm = None; } v(o) +> delay(a, 1n, lm);";
    assert_eq!(site(assigned, "true"), (vec![true, false], Some(2e-6)));
    assert_eq!(site(assigned, "false"), (vec![true, false], None));
    // an assignment after the `delay` does not reach it
    assert_eq!(site("let lm = Some(1u); v(o) +> delay(a, 1n, lm); if k { lm = None; }", "true"), (vec![false, false], Some(1e-6)));
}

#[test]
fn a_guarded_limit_reading_a_limit_let_makes_one_site_per_call() {
    // §14.7.2a: the node the guarded `limit` names is written over the result of the first, which is its own site, never a second one
    let src = "fn keep(new: f64, old: f64) -> f64 { new }\nmodule D(a: Electrical) { signal low: Tracked; signal high: Tracked; }\nanalog for D { let x = limit(a, |n, o| n); let w = -limit(a, keep); potential(low) +> x - 1.0; potential(high) +> w + 1.0; if v(a) > 0.0 { let y = limit(low, keep); i(a) +> y; } else { let y = limit(high, keep); i(a) +> y; } }\nmodule Top() { let d = D { }(gnd); }";
    let ir = SourceElaboration::ir(src, "Top");
    let body = ir.bodies().find(|b| b.name() == "D").expect("body D");
    let names: Vec<&str> = body.limits().iter().map(|site| site.name.as_str()).collect();
    assert_eq!(names, ["x", "limit1", "y", "y3"], "one site per `limit` written");
    let guarded: Vec<bool> = body.limits().iter().map(|site| site.enabled.is_some()).collect();
    assert_eq!(guarded, [false, false, true, true], "each under a condition carries it");
}

#[test]
fn a_device_site_after_an_exit_held_by_a_flag_is_enabled_where_no_exit_was_taken() {
    // §11 rule 12 with §14.7: the `break` reads a local the loop assigns, so what follows it runs where the flag of the exit is not
    // set: the loop is unrolled, one `limit` per iteration, each with the condition it runs under
    let src = "module Top() { signal p: Electrical; let d = D(p); }\nmodule D(p: Electrical) {}\n\
               analog for D { let stop = false; let y = 0.0; for k in 0..2 { if stop { break; } y = y + limit(p, |new: f64, old: f64| new); stop = v(p) > 0.5; } i(p) +> y; }";
    let ir = SourceElaboration::ir(src, "Top");
    let body = ir.bodies().find(|body| body.name() == "D").expect("body D");
    assert_eq!(body.limits().len(), 2, "one site per iteration");
    assert!(body.limits().iter().all(|site| site.enabled.is_some()), "each carries its condition");
}

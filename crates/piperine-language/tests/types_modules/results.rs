//! Modules with a result, time and the analysis of `piperine_language::types`: `module name(inputs) -> T { items result }` and its placement in an
//! expression (part III §8.3), `now()` and `is_static()` (part IV §14.4), what an `analog`
//! block reads of a carrier (any expression, part I §3.3.6) and a `let` that reads itself. Sources
//! are written over the embedded standard library: `transition`, `above` and `init` are the
//! stdlib's own.

use piperine_language::pom::Reflect;
use piperine_language::types::{Callee, CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;

const TWICE: &str = "module twice(x: f64) -> f64 { 2.0 * x }\n";

#[test]
fn a_module_with_a_result_is_typed() {
    // DIG-06 AC 1 (§8 rule 3): a module with value inputs and `-> T` whose last expression has the
    // type `T`; any other type is `E0301`, at the result; no result is `E0301` at the module.
    let src = format!("{TWICE}module ev(x: Electrical) -> Event {{ cross(x) }}\nmodule Top() {{ let a = twice(1.0); }}");
    let design = CheckedSource::standard_design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    // A read of a value input has its type.
    assert!(CheckedSource::expressions_reading(&design, &types, &src, "x").iter().all(|e| types.value_type(*e) == Some(&CheckedType::F64)) || CheckedSource::expressions_reading(&design, &types, &src, "x").is_empty());
    for (module, at) in [
        ("module bad(x: f64) -> f64 { true }", "true"),
        ("module bad(x: f64) -> bool { x }", "x"),
        ("module bad(x: f64) -> Event { x }", "x"),
        ("module bad(x: f64) -> f64 { let y = x; }", "bad"),
    ] {
        let src = format!("{module}\nmodule Top() {{ let a = bad(1.0); }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0301"], "{module}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{module}");
    }
    // A value input takes no direction and no initial value (§8.1.5, §8.1.7).
    let src = "module mix(in x: f64) -> f64 { x }\nmodule Top() { let a = mix(1.0); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0310".to_string()], "f64"));
    let src = "module mix(x: f64 = 1.0) -> f64 { x }\nmodule Top() { let a = mix(1.0); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0311".to_string()], "1.0"));

    // `transition`, `above` and `init` of the stdlib, placed as the buck and `A2D` place them.
    let src = "module Top(in g: Bit, p: Electrical, out d: Bit) {\n    let gate = transition(if g { 1.0 } else { 0.0 }, 0.0, 5n, 5n);\n    let up = above(p);\n    let start = init();\n    let cmp = A2D(p, d) { vth: 0.74, hyst: 20m };\n}\nanalog for Top { v(p) +> gate; }\ndigital for Top { on up { } on start { } }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    assert_eq!([types.local(CheckedSource::root_binding(&design, "gate")), types.local(CheckedSource::root_binding(&design, "up")), types.local(CheckedSource::root_binding(&design, "start"))], [Some(&CheckedType::F64), Some(&CheckedType::Event), Some(&CheckedType::Event)]);
    let transition = design.module("transition").expect("std transition").declaration().id();
    assert!(types.reached().contains(&transition));
}

#[test]
fn a_placement_has_its_result_type() {
    // DIG-06 AC 2 (§8.3.4): a placement in a body `let`, an `analog` block, an event position and an
    // argument of another placement has the type of the result; a module without one, the module.
    let src = format!("{TWICE}module ev(x: Electrical) -> Event {{ cross(x) }}\nmodule Plain(a: Electrical) {{ }}\nmodule Top(p: Electrical) {{\n    let a = twice(1.0);\n    let nested = twice(twice(2.0));\n    let inst = Plain(p);\n}}\nanalog for Top {{ let b = twice(v(p)); }}\ndigital for Top {{ on ev(p) {{ }} }}");
    let design = CheckedSource::standard_design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    assert_eq!([types.local(CheckedSource::root_binding(&design, "a")), types.local(CheckedSource::root_binding(&design, "nested")), types.local(CheckedSource::root_binding(&design, "b"))], [Some(&CheckedType::F64), Some(&CheckedType::F64), Some(&CheckedType::F64)]);
    let plain = design.module("Plain").expect("Plain").declaration().id();
    assert_eq!(types.local(CheckedSource::root_binding(&design, "inst")), Some(&CheckedType::module(plain)));
    let head = CheckedSource::expressions_reading(&design, &types, &src, "ev(p)");
    assert_eq!(head.iter().map(|e| types.value_type(*e)).collect::<Vec<_>>(), [Some(&CheckedType::Event)]);
    let inner = CheckedSource::expressions_reading(&design, &types, &src, "twice(2.0)");
    let twice = design.module("twice").expect("twice").declaration().id();
    assert_eq!((types.value_type(inner[0]), types.callee(inner[0])), (Some(&CheckedType::F64), Some(Callee::Module(twice))));
    // A result placed in an event position outside one is `E0354` (§8.3.10), proved by
    // `an_event_result_outside_an_event_position_is_e0354`; it was `E0441`.
    let src = format!("module ev(x: Electrical) -> Event {{ cross(x) }}\nmodule Top(p: Electrical) {{ }}\nanalog for Top {{ let e = ev(p); }}");
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0354".to_string()], "ev(p)"));
}

#[test]
fn trailing_option_inputs_may_be_left_out() {
    // DIG-06 AC 3, 8 (§3.2, §8.3.7): `transition(x)` and `transition(x, 0.0, tr, tr)` are accepted,
    // `None` and `Some` too; a value for an `Option<T>` is `Some` of it; too few or too many
    // arguments are `E0141`, and so is a missing input before a trailing `Option`.
    let src = "module Top(in k: Bit<f64>) {\n    tr: f64 = 1n;\n    let a = transition(k);\n    let b = transition(k, 0.0, tr, tr);\n    let c = transition(k, None, Some(2n), tr);\n    let d = transition(k, 1n);\n}";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    let literals = CheckedSource::expressions_reading(&design, &types, src, "1n");
    assert!(literals.iter().any(|e| types.lifted(*e).is_some()), "a value for an `Option` input is `Some` of it");
    for (call, at) in [("transition()", "transition()"), ("transition(k, 0.0, 1n, 1n, 2n)", "transition(k, 0.0, 1n, 1n, 2n)")] {
        let src = format!("module Top(in k: Bit<f64>) {{ let a = {call}; }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0141"], "{call}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at);
    }
    let src = "module mix(a: Option<f64>, b: f64) -> f64 { b }\nmodule Top() { let r = mix(1.0); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0141".to_string()], "mix(1.0)"));
    // A plain module keeps its own code for a wrong count.
    let src = "module Plain(in a: Bit) { }\nmodule Top(in k: Bit) { let r = Plain(k, k); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0312"]);
    // An argument of the wrong type is a mismatch at the argument.
    let src = "module Top(in k: Bit<f64>) { let a = transition(k, true); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0180".to_string()], "true"));
}

#[test]
fn a_placement_in_a_const_context_is_e0352() {
    // DIG-06 AC 4 (§8.3.4): a placement in a param default, a `where`, a `const` item and a bound
    // param value is `E0352`, at the placement. Re-pinned: Appendix B.2.1 names `E0352` for the rows of a `const` (1), the default
    // of a param (7) and a bound param value (8) only; the `where` of a param is row 9, whose "Places" cell names no code, so
    // the placement there has the row's own, `E0318`.
    let items = format!("{TWICE}module Child() {{ x: f64 = 1.0; }}\n");
    for (rest, at, code) in [
        ("module Top() { d: f64 = twice(1.0); }", "twice(1.0)", "E0352"),
        ("module Top() { d: f64 = 1.0 where twice(d) > 0.0; }", "twice(d)", "E0318"),
        ("const C: f64 = twice(1.0);\nmodule Top() { d: f64 = C; }", "twice(1.0)", "E0352"),
        ("module Top() { let c = Child() { x: twice(2.0) }; }", "twice(2.0)", "E0352"),
        ("module Top() { let c = Child { x: twice(2.0) }(); }", "twice(2.0)", "E0352"),
        ("module Top(p: Electrical) { }\nanalog for Top { let a = 1.0; }\nmodule Other() { d: f64 = noise(1.0); }\nmodule Use() { let o = Other(); }", "noise(1.0)", "E0352"),
    ] {
        let src = format!("{items}{rest}");
        let design = CheckedSource::standard_design_of(&src);
        let top = if rest.contains("module Use") { "Use" } else { "Top" };
        let d = Types::check(&design, top).expect_err(rest);
        assert_eq!(CheckedSource::codes(&d), [code], "{rest}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{rest}");
    }
}

#[test]
fn now_and_analysis_static_are_typed() {
    // DIG-06 AC 5 (§14.4): `now()` is `f64` and `is_static()` is `bool` in a module body, an
    // `analog` block and a reaction; each is `E0323` in a param default; the other analysis kinds
    // are typed `bool` too since FIX-11 (they were `P0001` naming `analysis`).
    let src = "module Top(in clk: Bit, p: Electrical, out t: Bit<f64> = 0.0) {\n    let a = now();\n    let b = is_static();\n}\nanalog for Top { let c = now(); let d = is_static(); }\ndigital for Top { on clk.rise() { let e = now(); let f = is_static(); t <- e; } }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    let got: Vec<Option<&CheckedType>> = ["a", "b", "c", "d", "e", "f"].iter().map(|n| types.local(CheckedSource::root_binding(&design, n))).collect();
    assert_eq!(got, [Some(&CheckedType::F64), Some(&CheckedType::Bool), Some(&CheckedType::F64), Some(&CheckedType::Bool), Some(&CheckedType::F64), Some(&CheckedType::Bool)]);
    // re-pinned: `now()` and `is_static()` read the solve (§3 rule 10, stage `solve`), not the analysis, so the default of a
    // param (row 7 of T1) gives `E0321`, and `E0323` is left to a read of stage `analysis`
    for (default, at, code) in [("d: f64 = now();", "now()", "E0321"), ("d: bool = is_static();", "is_static()", "E0321")] {
        let src = format!("module Top() {{ {default} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), [code], "{default}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at);
    }
    for kind in ["Ac", "Dc", "Transient", "Noise"] {
        let src = format!("module Top() {{ let a = analysis(Analysis::{kind}); }}");
        let design = CheckedSource::standard_design_of(&src);
        let types = CheckedSource::checked(&design, &src);
        assert_eq!(types.local(CheckedSource::root_binding(&design, "a")), Some(&CheckedType::Bool), "{kind}");
        let src = format!("module Top() {{ d: bool = analysis(Analysis::{kind}); }}");
        assert_eq!(CheckedSource::codes(&CheckedSource::standard_expected_diagnostics(&src)), ["E0323"], "{kind} in a param default");
    }
}

#[test]
fn a_bare_analog_read_of_a_carrier_has_no_diagnostic() {
    // errors#1 of the Book (chapter 2) was `E0150` with a help line; §3.3.6 makes the source plain
    let src = "module Top(in c: Bit<f64>, p: Electrical) { }\nanalog for Top { v(p) +> c; }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn an_analog_read_of_a_carrier_is_the_value() {
    // DIG-06 AC 6 as §3.3.6 amends it: an `analog` block reads a discrete carrier like any
    // expression, a bare read, one through a `let`, one through an operand and one through a
    // result; the sources that were `E0150` are accepted. The operand is of a module with a result (`Amp` was a device that
    // listed `x: f64`, `E0324` since CALL-06 AC 1): the carrier read `c.prev()` is passed as the operand of `Amp`.
    let items = format!("{TWICE}module Amp(p: Electrical, x: f64) -> f64 {{ x }}\n");
    for (inside, analog) in [
        ("", "v(p) +> c;"),
        ("", "v(p) +> c + 1.0;"),
        ("", "v(p) +> c.prev();"),
        ("", "v(p) +> (c + 1.0);"),
        ("let k = c * 2.0;", "v(p) +> k;"),
        ("let a = Amp(p, c);", ""),
        ("let g = twice(c);", "v(p) +> g;"),
        ("", "let q = c; v(p) +> q;"),
        ("", "let q = c + 1.0; v(p) +> q + q;"),
    ] {
        let src = format!("{items}module Top(in c: Bit<f64>, in en: Bit, p: Electrical) {{ {inside} }}\nanalog for Top {{ {analog} }}");
        CheckedSource::checked(&CheckedSource::standard_design_of(&src), &src);
    }
    // A bare read beside the others.
    let src = format!("{items}module Top(in c: Bit<f64>, in en: Bit, p: Electrical) {{\n    let k = c * 2.0;\n    let g = twice(c);\n    let a = Amp(p, c);\n}}\nanalog for Top {{ v(p) +> k + g + c + if en {{ 1.0 }} else {{ 0.0 }}; }}");
    CheckedSource::checked(&CheckedSource::standard_design_of(&src), &src);
    // An expression at an `in` port is a definition of the parent and outside the rule.
    let src = "module Child(in a: Bit<f64>) { }\nmodule Top(in c: Bit<f64>) { let k = Child(c * 2.0); }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn a_let_that_reads_itself_is_e0332_or_e0353() {
    // DIG-06 AC 7 (§8.2.16, §8.3.5): `let a = a + 1.0;` is `E0332`; a cycle through a result that
    // depends directly on its input is `E0353`: `let y = twice(y);` with `module twice(x: f64) -> f64
    // { 2.0 * x }`, and through a core module.
    let src = "module Top() { let a = a + 1.0; }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0332"]);
    assert_eq!((CheckedSource::snippet(src, &d[0]), d[0].diagnostic.span().start), ("a", src.find("a + 1.0").unwrap()));
    for (items, body, arg) in [
        (TWICE, "let y = twice(y);", "(y)"),
        ("", "let y = noise(y, None);", "(y,"),
        (TWICE, "let y = twice(1.0 + twice(y));", "(y))"),
    ] {
        let src = format!("{items}module Top() {{ {body} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0353"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!((CheckedSource::snippet(&src, &d[0]), d[0].diagnostic.span().start), ("y", src.find(arg).unwrap() + 1), "{body}");
    }
    // A cycle through a result that reads only its own carriers is legal (`let y = idt(f(y))`,
    // §8.3.5): it types (the feedback test lives in `types_structure.rs`, analog-structure T25,
    // which lifted the `P0001` this row asserted).
    let src = "module integ(x: f64) -> f64 {\n    signal s: Bit<f64> = 0.0;\n    s\n}\nmodule Top() { let y = integ(y); }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn a_continuous_result_read_in_a_param_default_is_the_one_e0321() {
    // §8.3.10 (`E0354`): a continuous result read in a param default, where no probe may be written, is the one fault of that
    // position (row 7, `E0321`), naming the result in its chain; T655 re-pinned it from `E0354`, which said the same fault a
    // second time (`one_fault_once`). Rows 1, 7 and 9 win over §8.3.10: the only `E0354` left is the `Event` result outside an event
    // position (below). A discrete result is read there without a code.
    let src = "module Top() { signal a: Electrical; let g = ddt(a); q: f64 = g; }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0321".to_string()], "g"));
    assert!(d[0].diagnostic.message.contains("`g`"), "{}", d[0].diagnostic.message);
}

#[test]
fn an_event_result_outside_an_event_position_is_e0354() {
    // §8.3.10 (`E0354`): the `Event` result of a placement read where only a value may stand. An
    // core `cross` written there is a placement, not a result: accepted (§13 rule 10, re-pinned by T280).
    for body in ["analog for Top { let e = ev(p); }", "analog for Top { i(p) +> ev(p); }"] {
        let src = format!("module ev(x: Electrical) -> Event {{ cross(x) }}\nmodule Top(p: Electrical) {{ }}\n{body}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0354".to_string()], "ev(p)"), "{body}");
    }
    let src = "module Top(p: Electrical) { }\nanalog for Top { let e = cross(p); }";
    assert_eq!(CheckedSource::standard_findings(src), []);
}

#[test]
fn a_composite_param_of_a_module_with_a_result_checks_at_its_placement() {
    // part III §8.3.12: a placement's param block gives an array or a tuple param its value like any other param; the check
    // reads `c[1]` as an `f64` and the placement as the module's result type
    let src = "module Poly(x: f64) -> f64 { c: [f64; 2] = [1.0, 2.0]; x * c[1] }\nmodule Top() { let a = Poly(2.0) { c: [5.0, 7.0] }; }";
    let design = CheckedSource::standard_design_of(src);
    CheckedSource::checked(&design, src);
}

#[test]
fn a_module_with_a_result_takes_a_struct_operand() {
    // SM-19, CALL-06 AC 2: a module with a result takes an operand of any value type, a struct, a tuple or an array, and
    // reads its fields; the call binds it with a struct expression
    let src = "struct Environment { time: f64, hertz: f64 }\n\
        module law(x: f64, environment: Environment) -> f64 { x * environment.time + environment.hertz }\n\
        module pair(p: (f64, f64), q: [f64; 2]) -> f64 { p.0 + q[1] }\n\
        module Top() { let a = law(1.0, Environment { time: 2.0, hertz: 3.0 }); let b = pair((1.0, 2.0), [3.0, 4.0]); }";
    let design = CheckedSource::standard_design_of(src);
    CheckedSource::checked(&design, src);
}

#[test]
fn the_pattern_of_a_let_of_a_placement_is_a_name() {
    // §8.2.14: the `let` names the instance, so a pattern that takes the result apart, or names nothing, is `E0180` at the pattern,
    // for a module with a result and without, in the body and in an `analog` block
    let items = "module Pair(x: f64) -> (f64, f64) { (x, 2.0 * x) }\nmodule Plain(a: Electrical) { }\n";
    let body = |text: &str| format!("{items}module Top(p: Electrical) {{ {text} }}");
    let block = |text: &str| format!("{items}module Top(p: Electrical) {{ }}\nanalog for Top {{ {text} }}");
    for (src, at) in [
        (body("let (x, y) = Pair(1.0); let sum = x + y;"), "(x, y)"),
        (body("let (x, y) = (Pair(1.0));"), "(x, y)"),
        (body("let (x, y) = Plain(p);"), "(x, y)"),
        (body("let _ = Plain(p);"), "_"),
        (block("let (x, y) = Pair(1.0); i(p) +> x + y;"), "(x, y)"),
    ] {
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&found), ["E0180"], "{src}: {:?}", CheckedSource::messages(&found));
        assert_eq!(CheckedSource::snippet(&src, &found[0]), at, "{src}");
    }
    // the instance named, its result is taken apart as any tuple is
    CheckedSource::assert_standard_top_clean(&body("let pair = Pair(1.0); let (x, y) = pair; let sum = x + y;"), "Top");
}

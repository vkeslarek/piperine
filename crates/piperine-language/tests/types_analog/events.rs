//! Events, reactions and records of `piperine_language::types`: the
//! forms that make an `Event` (`changed`, `rise`, `fall`, `cross`, `at`, `||`, `&&` with a guard),
//! where one may stand (part IV §13) and the head of an `on` (`E0430`). Sources are written over
//! the embedded standard library.


use piperine_language::pom::{Design, BodyExpressionId, BodyExpressionKind};
use piperine_language::types::{Builtin, CheckedType, Types};
use piperine_language_fixtures::buck::BuckSource;
use piperine_language_fixtures::checked::CheckedSource;

/// The sources of reactions over a module `Top` (`HEAD`): empty reactions of given heads, and one reaction with a body.
struct ReactionSource;

impl ReactionSource {
    /// `Top` with `heads` as the heads of empty reactions.
    fn with_heads(heads: &[&str]) -> String {
        let reactions: String = heads.iter().map(|h| format!("on {h} {{ }}\n")).collect();
        format!("{HEAD}digital for Top {{\n{reactions}}}")
    }

    /// `Top` with one reaction on `head` whose body is `body`, over a `bool` carrier `q` and an `f64`
    /// carrier `x`.
    fn with_body(head: &str, body: &str) -> String {
        format!("module Top(in clk: Bit, in en: Bit, out q: Bit = false, out x: Bit<f64> = 0.0) {{ }}\ndigital for Top {{\non {head} {{ {body} }}\n}}")
    }
}

/// The buck's own modules written as sources of the event tests, over the buck's constants.
struct BuckReactions;

impl BuckReactions {
    /// The buck's `Dpwm` with the buck's own helper functions, minus the `Never` monitor it places (the monitor is a stdlib module with a `require`; reach it).
    fn dpwm() -> String {
        let module = BuckSource::module_with_digital("dpwm.msl", "Dpwm");
        let monitor = "    /// The two commands are never on together (SPEC §5.3, §10 S10).\n    let no_shoot_through = Never(clk, hs & ls);\n";
        assert!(module.contains(monitor), "the buck's Dpwm places Never");
        format!("{}\n{}\n{}\n{}", BuckSource::spec(), BuckSource::item("dpwm.msl", "fn rev3"), BuckSource::item("dpwm.msl", "fn dithered_width"), module.replace(monitor, ""))
    }

    /// The buck's constants and the module `name` of `file` with its `digital` block.
    fn buck_module(file: &str, name: &str) -> String {
        format!("{}\n{}", BuckSource::spec(), BuckSource::module_with_digital(file, name))
    }
}

const HEAD: &str = "module Top(in clk: Bit, in en: Bit, in k: Bit<f64>, p: Electrical) { }\n";

#[test]
fn event_expressions_are_typed() {
    // DIG-05 AC 1: `c.changed()`, `c.rise()`, `c.fall()`, `cross(a)`, `at(t)`, `a || b` and
    // `ev && guard` are an `Event`, in a body `let` and as the head of an `on`; a guard reads
    // anything a reaction reads, a probe included.
    let src = "module Top(in clk: Bit, in en: Bit, in k: Bit<f64>, p: Electrical) {\n    let a = clk.changed();\n    let b = clk.rise();\n    let c = clk.fall();\n    let d = cross(p);\n    let e = at(1u + k * 2.0);\n    let f = clk.rise() || clk.fall();\n    let g = clk.rise() && en;\n    let h = (clk.rise() || en.changed()) && v(p) > 0.2;\n}";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    for name in ["a", "b", "c", "d", "e", "f", "g", "h"] {
        assert_eq!(types.local(CheckedSource::binding(&design, name)), Some(&CheckedType::Event), "{name}");
    }
    let builtins_of = |name: &str| -> Vec<Option<Builtin>> { (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).filter(|e| types.value_type(*e).is_some() && matches!(&design.expression_node(*e).kind, BodyExpressionKind::MethodCall { method, .. } if method.text == name)).map(|e| types.builtin(e)).collect() };
    // the two written here and the one in each of the bodies of `rise` and `fall`
    assert_eq!(builtins_of("changed").iter().filter(|b| **b == Some(Builtin::Changed)).count(), 4);
    // `rise` and `fall` are `std` methods, compiled from their bodies: no built-in stands for them (S14).
    assert_eq!(builtins_of("rise").len(), 4);
    assert_eq!(builtins_of("fall").len(), 2);
    assert!(builtins_of("rise").into_iter().chain(builtins_of("fall")).all(|b| b.is_none()));

    // As the heads of reactions, a guard of any `bool` included.
    let src = ReactionSource::with_heads(&["clk.rise()", "cross(p)", "at(1.0)", "clk.rise() || en.fall()", "clk.rise() && en && v(p) > 0.0"]);
    let design = CheckedSource::standard_design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    for head in ["clk.rise()", "cross(p)", "at(1.0)", "clk.rise() || en.fall()", "clk.rise() && en && v(p) > 0.0"] {
        let found = CheckedSource::expressions_reading(&design, &types, &src, head);
        assert!(!found.is_empty() && found.iter().all(|e| types.value_type(*e) == Some(&CheckedType::Event)), "{head}: {found:?}");
    }

    // `rise` and `fall` are the edges of a `Bit` of `bool` (`impl Bit`) and of a `Bit<Logic>` (`std`): the lookup of §3.7.8 gives a `Bit<u8>` neither
    // (an `impl Bit<Logic>` is written for the carriers of `Logic` alone), so the name is no method of it, `E0161`; it was `E0180` while the
    // `impl Bit<Logic>` was read as written for every `Bit`. A node has no `changed`.
    let d = CheckedSource::standard_expected_diagnostics("module Top(in c: Bit<u8>) { let e = c.rise(); }");
    assert_eq!(CheckedSource::codes(&d), ["E0161"]);
    assert!(d[0].diagnostic.message.contains("Bit<u8>"), "{}", d[0].diagnostic.message);
    let src = "module Top(p: Electrical) { let e = p.changed(); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0230".to_string()], "p.changed()"));

    // `settle` is an `Event` since unknown-semantics-events T5 (`settle_is_an_event_in_every_event_position`).
    // (A tolerance given to `cross` types since `msl-fixes` T7, see
    // `cross_takes_ttol_and_etol_by_position_and_by_name`.)
    // No tolerance, or tolerances that are `None`, is the event the `Cross` node has.
    let src = ReactionSource::with_heads(&["cross(p)", "cross(p, gnd, None, None)"]);
    CheckedSource::checked(&CheckedSource::standard_design_of(&src), &src);
}

#[test]
fn settle_is_an_event_in_every_event_position() {
    // §13 rule 10: `settle()` is a core `Event` (a function of `std::core` since code-clarity T107); §13 rule 14: it
    // combines with `&&` and `||` like any event. It replaces the `P0001` "built-in `settle`" this test pinned (L52,
    // unknown-semantics-events UE-03).
    let heads = ["settle()", "settle() && en", "settle() || clk.rise()", "clk.rise() || settle()", "(settle() || clk.changed()) && en"];
    let src = ReactionSource::with_heads(&heads);
    let design = CheckedSource::standard_design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    for head in heads {
        let found = CheckedSource::expressions_reading(&design, &types, &src, head);
        assert!(!found.is_empty() && found.iter().all(|e| types.value_type(*e) == Some(&CheckedType::Event)), "{head}: {found:?}");
    }
    // a body `let` is an event position, and the name it binds stands in a head
    let src = "module Top(in clk: Bit, in en: Bit) { let s = settle(); let t = s || clk.fall(); }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    for name in ["s", "t"] {
        assert_eq!(types.local(CheckedSource::binding(&design, name)), Some(&CheckedType::Event), "{name}");
    }
}

#[test]
fn a_bare_settle_is_a_function_and_no_event_e0430() {
    // code-clarity T107 (user decision 2026-11-29): `settle` is `extern "intrinsic" fn settle() -> Event`, so the event is the
    // call `settle()`; the bare name is the function, `fn() -> Event`, and a head that is no `Event` is `E0430` (§12.1.10).
    let src = ReactionSource::with_heads(&["settle"]);
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0430".to_string()], "settle"));
    assert!(d[0].diagnostic.message.contains("fn() -> Event"), "{}", d[0].diagnostic.message);
}

#[test]
fn settle_outside_an_event_position_is_e0441() {
    // §13 rule 8, rule 10: `settle()` is an `Event` and is never carried, stored or passed
    let cases: [(&str, &str); 3] = [
        ("module Top(in clk: Bit, out q: Bit) { q = settle(); }", "settle()"),
        ("module Top(in clk: Bit) { }\nanalog for Top { let x = settle(); }", "settle()"),
        ("fn pick(e: bool) -> bool { e }\nmodule Top(in clk: Bit) { let y = pick(settle()); }", "settle()"),
    ];
    for (src, at) in cases {
        let d = CheckedSource::standard_expected_diagnostics(src);
        assert_eq!(CheckedSource::codes(&d), ["E0441"], "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(src, &d[0]), at, "{src}");
    }
}

#[test]
fn a_bool_head_is_e0430() {
    // DIG-05 AC 2 (§12.1.10): the head of an `on` is an `Event`. `on clk { .. }` with `clk: Bit` is
    // `E0430` at `clk`; so is any other `bool`, and any other type.
    for head in ["clk", "en && clk", "k > 0.0", "true", "k"] {
        let src = ReactionSource::with_heads(&[head]);
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0430"], "{head}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), head);
    }
    // An `||` of an event and a `bool` is a mismatch of its operand.
    let src = ReactionSource::with_heads(&["clk.rise() || en"]);
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0180".to_string()], "en"));
}

#[test]
fn a_misplaced_not_or_and_is_e0440() {
    // DIG-05 AC 3 (§13 rule 1): `!` applies to a `bool`, never to an `Event`; `&&` has the event on
    // the left and the guard on the right.
    for head in ["!clk.rise()", "(!clk.fall()) || clk.rise()", "en && clk.rise()", "clk.rise() || (en && clk.fall())"] {
        let src = ReactionSource::with_heads(&[head]);
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0180"], "{head}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        // re-pinned by T182: the code that named the misplaced operator is retired, the message names the missing impl
        assert!(d[0].diagnostic.message.contains("`Not`") || d[0].diagnostic.message.contains("LogicalAnd<Event>"), "{head}: {}", d[0].diagnostic.message);
    }
    let src = ReactionSource::with_heads(&["!clk.rise()"]);
    assert_eq!(CheckedSource::snippet(&src, &CheckedSource::standard_expected_diagnostics(&src)[0]), "!clk.rise()");
    let src = ReactionSource::with_heads(&["en && clk.rise()"]);
    assert_eq!(CheckedSource::snippet(&src, &CheckedSource::standard_expected_diagnostics(&src)[0]), "en && clk.rise()");
    // `!` on a `bool` guard is the ordinary `!`.
    let src = ReactionSource::with_heads(&["clk.rise() && !en"]);
    CheckedSource::checked(&CheckedSource::standard_design_of(&src), &src);
}

#[test]
fn an_event_outside_an_event_position_is_e0441() {
    // DIG-05 AC 4 (§13 rule 8): an `Event` in a definition, in an `analog` block, as an argument or
    // in a `fn` that does not return one is `E0441`, at the event. Its positions are the head of an
    // `on`, a body `let`, the result of a module and the value of a function that returns `Event`.
    let cases: [(&str, &str); 5] = [
        ("module Top(in clk: Bit, out q: Bit) { q = clk.rise(); }", "clk.rise()"),
        ("module Top(in clk: Bit, out q: Bit) { q = clk.rise() || clk.fall(); }", "clk.rise() || clk.fall()"),
        ("module Top(in clk: Bit) { }\nanalog for Top { let x = clk.changed(); }", "clk.changed()"),
        ("fn pick(e: bool) -> bool { e }\nmodule Top(in clk: Bit) { let y = pick(clk.rise()); }", "clk.rise()"),
        ("module Top(in clk: Bit) { }\nanalog for Top { let z = true && clk.fall(); }", "clk.fall()"),
    ];
    for (src, at) in cases {
        let d = CheckedSource::standard_expected_diagnostics(src);
        assert_eq!(CheckedSource::codes(&d), ["E0441"], "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(src, &d[0]), at, "{src}");
    }
    // An event position takes one: a body `let`, a function returning `Event`, an operand of `||`.
    let src = "module Top(in clk: Bit, in en: Bit) { let a = clk.rise(); let b = a || clk.fall(); }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn a_continuous_at_is_e0442() {
    // DIG-05 AC 5 (§13 rule 11): the argument of `at` is a discrete expression: no probe, no
    // `now()`, no `is_static()`, directly or through a `let`.
    for (body, at) in [
        ("let e = at(now() + 1n);", "now() + 1n"),
        ("let e = at(v(p));", "v(p)"),
        ("let t = v(p) * 2.0; let e = at(t);", "t"),
        ("let e = at(if is_static() { 1.0 } else { 2.0 });", "if is_static() { 1.0 } else { 2.0 }"),
    ] {
        let src = format!("module Top(p: Electrical) {{ {body} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0188"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
    // A time that reads carriers and params is discrete.
    let src = "module Top(in k: Bit<u8>) { half: f64 = 50n; let e = at(1u + k as f64 * half); }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn cross_or_at_as_a_value_outside_analog_is_e0441() {
    // §13 rules 8, 10 and 22: `at` is placed where a module is, `analog` included, and `cross` places nothing; the `Event` they
    // give is judged where it stands, so as a definition or an argument it is `E0441`, and a `cross` read as a `bool` in an
    // `analog` block or in a `fn` that gives none is what `clk.rise()` is there. Re-pinned by T280 (ELAB-06 AC 4), which retired
    // `E0443`, and by T498.
    for placed in ["let x = cross(p);", "let x = at(1.0);"] {
        let src = format!("module Top(p: Electrical) {{ }}\nanalog for Top {{ {placed} }}");
        assert_eq!(CheckedSource::standard_findings(&src), [], "{placed}");
    }
    let cases: [(&str, &str); 4] = [
        ("module Top(p: Electrical, out q: Bit) { q = cross(p); }", "cross(p)"),
        ("module Top(p: Electrical) { }\nanalog for Top { if cross(p) { i(p) +> 1.0; } }", "cross(p)"),
        ("module Top(p: Electrical) { }\nanalog for Top { let hit = true && cross(p); }", "cross(p)"),
        ("fn f(x: f64) -> bool { true }\nmodule Top(p: Electrical) { let a = f(cross(p)); }", "cross(p)"),
    ];
    for (src, at) in cases {
        let d = CheckedSource::standard_expected_diagnostics(src);
        assert_eq!(CheckedSource::codes(&d)[0], "E0441", "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(src, &d[0]), at, "{src}");
    }
    let src = "fn g() -> bool { let e = at(1.0); true }\nmodule Top() { let a = g(); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0350"], "{:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert_eq!(CheckedSource::snippet(src, &d[0]), "at(1.0)");
}

#[test]
fn a_reaction_body_is_typed() {
    // DIG-05 AC 7: a body with `let`, `if`, `match`, calls, commits with and without `after`, a probe
    // and `now()`. The reactions of `Dpwm`, `Pid`, `RefRamp`, `Adc` and `SetpointReg` of the buck
    // are the positive cases, read as written.
    CheckedSource::assert_standard_top_clean(&BuckReactions::dpwm(), "Dpwm");
    let pid = format!("{}\n{}", BuckReactions::buck_module(BuckSource::INTEGER_CONTROL, "Pid"), "module Top() { }");
    let design = CheckedSource::standard_design_of(&pid);
    let types = Types::check(&design, "Pid").unwrap_or_else(|d| panic!("Pid: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()));
    let got: Vec<Option<&CheckedType>> = ["e", "p", "u", "windup", "d"].iter().map(|n| types.local(CheckedSource::binding(&design, n))).collect();
    assert_eq!(got, [Some(&CheckedType::Integer(16)), Some(&CheckedType::Integer(32)), Some(&CheckedType::Integer(32)), Some(&CheckedType::Bool), Some(&CheckedType::Integer(32))]);
    let ramp = format!("{}\n{}", BuckReactions::buck_module("control.msl", "RefRamp"), "module Top() { }");
    CheckedSource::assert_standard_top_clean(&ramp, "RefRamp");
    CheckedSource::assert_standard_top_clean(&BuckReactions::buck_module("control.msl", "SetpointReg"), "SetpointReg");
    CheckedSource::assert_standard_top_clean(&BuckReactions::buck_module("sense.msl", "Adc"), "Adc");

    // A body of every statement kind, and the read of a carrier in a guard and in the body
    // (DIG-04 AC 3): `u9`.
    let src = "#[derive(Repr, PartialEq)]\nenum Phase { Idle, Run }\n\
module Top(in clk: Bit, in go: Bit, p: Electrical, out cnt: Bit<u9> = 0, out when: Bit<f64> = 0.0, out ph: Bit<Phase> = Phase::Idle) { gap: f64 = 5n; }\n\
digital for Top {\n    on clk.rise() && cnt > 3 {\n        let next = cnt + 1;\n        let level = v(p);\n        if go { cnt <- next; } else { cnt <- 0 after gap; }\n        match ph { Phase::Idle => { ph <- Phase::Run; } Phase::Run => { ph <- Phase::Idle after gap; } }\n        when <- now() + level;\n    }\n}";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    let cnts = CheckedSource::expressions_reading(&design, &types, src, "cnt");
    assert!(cnts.len() >= 3 && cnts.iter().all(|e| types.value_type(*e) == Some(&CheckedType::UnsignedInteger(9)) || matches!(types.value_type(*e), Some(CheckedType::UnsignedInteger(9)))), "{cnts:?}");
    assert_eq!(types.local(CheckedSource::binding(&design, "next")), Some(&CheckedType::UnsignedInteger(9)));
    assert_eq!(types.local(CheckedSource::binding(&design, "level")), Some(&CheckedType::F64));
}

#[test]
fn a_commit_of_another_type_is_e0432() {
    // DIG-05 AC 8 (§12.1.9): the committed expression has the value type of its target. An `Event`
    // committed where a type other than `bool` is expected is `E0441` (§13 rules 2 and 8, design D2;
    // onto a `bool` it is read, `an_event_committed_onto_a_bool_carrier_reads_as_a_bool`).
    for (body, at, code) in [
        ("count <- true;", "true", "E0432"),
        ("count <- 1.5;", "1.5", "E0432"),
        ("count <- wide;", "wide", "E0432"),
        ("count <- clk.rise();", "clk.rise()", "E0441"),
        ("count <- clk.rise() || clk.fall();", "clk.rise() || clk.fall()", "E0441"),
    ] {
        let src = format!("module Top(in clk: Bit, in wide: Bit<u12>, out count: Bit<u9> = 0, out flag: Bit = false) {{ }}\ndigital for Top {{ on clk.rise() {{ {body} }} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), [code], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
    // A literal takes the type of its target (a `<-` in an `analog` block is a parse error of the POM).
    let src = "module Top(in clk: Bit, out count: Bit<u9> = 0) { }\ndigital for Top { on clk.rise() { count <- 511; } }";
    CheckedSource::assert_standard_top_clean(src, "Top");
}

#[test]
fn an_operand_of_another_type_in_a_commit_is_e0432() {
    // digital~54ec4a1d of the Book (chapter 7, §12.1.9): `count <- count + 1.5` on an integer carrier
    // is `E0432` at the operand that is not the carrier's type, not the plain mismatch `E0180`
    let src = "module Top(in clk: Bit, out count: Bit<u9> = 0) { }\ndigital for Top { on clk.rise() { count <- count + 1.5; } }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0432"], "{:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert_eq!(CheckedSource::snippet(src, &d[0]), "1.5");
    let src = "module Top(in clk: Bit, out count: Bit<u9> = 0) { }\ndigital for Top { on clk.rise() { count <- count + 1; } }";
    CheckedSource::assert_standard_top_clean(src, "Top");
    // through a parenthesis, an `if` and a block the rule keeps its code
    for (value, operand) in [("(count + 1.5)", "1.5"), ("if true { count + 1.5 } else { count }", "1.5"), ("if true { count } else { count + 1.5 }", "1.5"), ("{ count + 1.5 }", "1.5")] {
        let src = format!("module Top(in clk: Bit, out count: Bit<u9> = 0) {{ }}\ndigital for Top {{ on clk.rise() {{ count <- {value}; }} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0432"], "{value}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), operand, "{value}");
    }
    // an operation whose operands are all of the other type is one mistake, said at the first of them
    for value in ["wide + 1.5", "(wide + wide) * wide"] {
        let src = format!("module Top(in clk: Bit, out count: Bit<u9> = 0) {{ }}\ndigital for Top {{ on clk.rise() {{ let wide: f64 = 1.5; count <- {value}; }} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0432"], "{value}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(d[0].diagnostic.span().start, src.find(value).expect("the value").wrapping_add(usize::from(value.starts_with('('))), "{value}");
    }
}

#[test]
fn a_delay_that_is_not_f64_is_e0433() {
    // DIG-05 AC 9 (§12.1.13, §8.2.22): the delay of a commit, and of a definition, is an `f64`.
    let src = "module Top(in clk: Bit, in d: Bit, out q: Bit = false) { }\ndigital for Top { on clk.rise() { q <- d after 5; } }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0433".to_string()], "5"));
    let src = "module Top(in clk: Bit, in d: Bit, out q: Bit = false) { }\ndigital for Top { on clk.rise() { q <- d after true; } }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0433".to_string()], "true"));
    let src = "module Top(in d: Bit, out q: Bit = false) { q = d after 1; }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0433".to_string()], "1"));
    // Seconds as an `f64`, a read of a carrier and a call included, type.
    let src = "module Top(in clk: Bit, in d: Bit, in w: Bit<f64>, out q: Bit = false) { tpd: f64 = 1n; }\ndigital for Top { on clk.rise() { q <- d after 5n; q <- d after tpd + w; } }";
    CheckedSource::assert_standard_top_clean(src, "Top");
}

#[test]
fn a_definition_and_a_commit_are_e0221() {
    // DIG-04 AC 10 (§5.2, §12.1.8): one module drives a carrier by one definition or by commits,
    // never both; the error is at the commit. A carrier a commit drives and a module hands to an
    // `out` port has a second drive (`E0220`, DIG-04 AC 11).
    let src = "module Top(in clk: Bit, in d: Bit, out q: Bit) { q = d; }\ndigital for Top { on clk.rise() { q <- d; } }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0221".to_string()], "q"));
    assert_eq!(d[0].diagnostic.span().start, src.rfind("q <- d").unwrap());
    // Two commits of one carrier are one drive.
    let src = "module Top(in clk: Bit, in d: Bit, out q: Bit = false) { }\ndigital for Top { on clk.rise() { q <- d; q <- !d after 1n; } on clk.fall() { q <- true; } }";
    CheckedSource::assert_standard_top_clean(src, "Top");
    // Commits and a hand-over of one carrier.
    let src = "module Source(out q: Bit = false) { }\nmodule Top(in clk: Bit, in d: Bit) { signal s: Bit; let a = Source(s); }\ndigital for Top { on clk.rise() { s <- d; } }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0220"]);
    assert_eq!(d[0].diagnostic.span().start, src.find("s)").unwrap());
}

#[test]
fn a_placement_in_a_reaction_is_e0350() {
    // DIG-05 AC 10 (§8.3.4): a module placed in a reaction body, in a `fn` or in a closure is
    // `E0350`, at the placement; a core module (`noise`) in a reaction body is too, and so is
    // `at` (Appendix B.2.1, rows 22 and 24: `E0443` is retired, T221 and T280). `cross` is a function over a carrier: it places
    // nothing, and a reaction reads it as it reads `clk.rise()` (§13 rules 2 and 22).
    let items = "module Child() { }\nmodule Top(in clk: Bit, p: Electrical) { }\n";
    for (body, at, code) in [
        ("let c = Child();", "Child()", "E0350"),
        ("let d = noise(1.0);", "noise(1.0)", "E0350"),
        ("let t = at(1.0);", "at(1.0)", "E0350"),
    ] {
        let src = format!("{items}digital for Top {{ on clk.rise() {{ {body} }} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), [code], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
    for body in ["let e = cross(p); if e { }", "if cross(p) { }", "let hit = !cross(p);"] {
        CheckedSource::assert_standard_top_clean(&format!("{items}digital for Top {{ on clk.rise() {{ {body} }} }}"), "Top");
    }
    for src in [
        "module Child() { }\nfn place() -> f64 { let c = Child(); 1.0 }\nmodule Top() { let x = place(); }",
        "module Child() { }\nmodule Top(p: Electrical) { }\nanalog for Top { let x = limit(p, |new, old| { let c = Child(); new }); }",
    ] {
        let d = CheckedSource::standard_expected_diagnostics(src);
        assert_eq!(CheckedSource::codes(&d), ["E0350"], "{src}");
        assert_eq!(CheckedSource::snippet(src, &d[0]), "Child()", "{src}");
    }
}

#[test]
fn a_call_of_a_function_that_places_an_event_source_in_a_reaction_is_e0350() {
    // §13 rule 10: a `fn` whose result is an `Event` places its `at` where it is called, and a reaction body admits no placement: at
    // the call, through another `fn`, as an operand and in a condition; an `at` that is an operand is no other. A `fn` that gives a
    // `cross` places nothing and is read as the `bool` of its event (rule 2), as one of an edge is, and a head and an `analog` block
    // admit both.
    let items = "fn timed(x: Electrical) -> Event { at(1u) }\nfn through(x: Electrical) -> Event { timed(x) }\nfn crossed(x: Electrical) -> Event { cross(x) }\nfn risen(c: Bit, e: Bit) -> Event { c.rise() && e }\nmodule Top(in clk: Bit, in en: Bit, p: Electrical, out q: Bit = false) { }\n";
    for (body, at) in [
        ("q <- timed(p);", "timed(p)"),
        ("let c = through(p); q <- c;", "through(p)"),
        ("if clk.rise() || timed(p) { q <- true; }", "timed(p)"),
        ("if clk.rise() || at(1u) { q <- true; }", "at(1u)"),
    ] {
        let src = format!("{items}digital for Top {{ on clk.rise() {{ {body} }} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0350"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
    for body in [
        "digital for Top { on clk.rise() { q <- risen(clk, en); } }",
        "digital for Top { on clk.rise() { q <- crossed(p); } }",
        "digital for Top { on clk.rise() { if clk.rise() || cross(p) { q <- true; } } }",
        "digital for Top { on through(p) { q <- true; } }",
        "analog for Top { let c = through(p); crossed(p); }",
    ] {
        CheckedSource::assert_standard_top_clean(&format!("{items}{body}"), "Top");
    }
}

#[test]
fn emit_is_typed_in_a_reaction() {
    // DIG-05 AC 11 (§19 rules 10 and 11): `emit("conv", code: q, ok: true)` in a reaction has the
    // fields of a value type; `log` and `require` of the stdlib type-check when a reaction calls
    // them, the buck's `Supervisor` and the stdlib's `Never` among them; a string literal is `&str`.
    let src = "fn twice(x: f64) -> f64 { x * 2.0 }\nmodule Top(in clk: Bit, in d: Bit<u10>) { }\ndigital for Top {\n    on clk.rise() {\n        let q = d;\n        emit(\"conv\", code: q, ok: true);\n        log(Severity::Warning, \"top: fault\");\n        require(\"in_range\", q < 1000);\n    }\n}";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    assert_eq!(types.value_type(CheckedSource::expressions_reading(&design, &types, src, "emit(\"conv\", code: q, ok: true)")[0]), Some(&CheckedType::Unit));
    assert_eq!(types.value_type(CheckedSource::expressions_reading(&design, &types, src, "\"top: fault\"")[0]), Some(&CheckedType::Str));
    let (log, require) = (CheckedSource::standard_function(&design, "log"), CheckedSource::standard_function(&design, "require"));
    // re-pinned (finding 40): the check answers whether a function emits, by the stage inference, and exports no stream table; the
    // streams `log` and `require` write are held by the run's records and by `E0603`
    assert!(types.function_emits(&design, log) && types.function_emits(&design, require));
    let silent = CheckedSource::declaration(&design, "twice", |kind| matches!(kind, piperine_language::pom::DeclarationKind::Fn(_)));
    assert!(!types.function_emits(&design, silent));
    assert!(types.reached().contains(&log) && types.reached().contains(&require));
    // The stdlib's own monitor places and checks: `Never` is `on clk.rise() { require(..) }`.
    let src = "module Top(in clk: Bit, in bad: Bit) { let n = Never(clk, bad); }";
    CheckedSource::assert_standard_top_clean(src, "Top");
    // The supervisor of the buck calls `log` from a reaction.
    let mut supervisor = String::new();
    supervisor += &BuckSource::spec();
    supervisor += "\n";
    supervisor += &BuckSource::item("supervisor.msl", "pub enum Mode");
    supervisor += "\n";
    supervisor += &BuckSource::item("supervisor.msl", "pub enum Fault");
    supervisor += "\n";
    supervisor += &BuckSource::item("supervisor.msl", "pub fn in_window");
    supervisor += "\n";
    supervisor += &BuckSource::item("supervisor.msl", "pub fn ovp_threshold");
    supervisor += "\n";
    supervisor += &BuckSource::module_with_digital("supervisor.msl", "Supervisor");
    CheckedSource::assert_standard_top_clean(&supervisor, "Supervisor");
    // Re-pinned (T607): a module-body `let` binds a string as any value, its reads standing for the text (§20 rule 1); it was the
    // `P0001` "a string literal bound by a `let`"
    assert!(CheckedSource::standard_outcome("module Top() { let s = \"a\"; }").is_empty());
}

#[test]
fn a_repeated_field_is_e0604_and_an_event_field_is_a_bool() {
    // DIG-05 AC 12 (§19 rule 11): a field name is distinct within one `emit`. The error is at the
    // field. An `Event` in a field position is read as a `bool` (§13), so it is no field of another kind.
    for (fields, at) in [("a: 1.0, a: 2.0", "a: 2.0"), ("a: 1.0, b: 2.0, a: true", "a: true")] {
        let src = format!("module Top(in clk: Bit) {{ }}\ndigital for Top {{ on clk.rise() {{ emit(\"s\", {fields}); }} }}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0604"], "{fields}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{fields}");
    }
    let event = "module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { emit(\"s\", e: clk.rise()); } }";
    CheckedSource::assert_standard_top_clean(event, "Top");
}

#[test]
fn a_field_type_conflict_is_e0605() {
    // DIG-05 AC 13 (§19 rule 12): one field with two types on one stream is `E0605`, also through a function the module calls. The stream is one for
    // the design, so two modules that write it are held to one type too (re-pinned: STRM-01 AC 2)
    for (src, at) in [
        ("module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { emit(\"conv\", x: 1.0); emit(\"conv\", x: true); } }", "true"),
        ("fn note(v: f64) { emit(\"conv\", x: v); }\nmodule Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { note(1.0); emit(\"conv\", x: true); } }", "true"),
    ] {
        let d = CheckedSource::standard_expected_diagnostics(src);
        assert_eq!(CheckedSource::codes(&d), ["E0605"], "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(src, &d[0]), at, "{src}");
    }
    let src = "module A(in clk: Bit) { }\ndigital for A { on clk.rise() { emit(\"conv\", x: 1.0); } }\nmodule Top(in clk: Bit) { let a = A(clk); }\ndigital for Top { on clk.rise() { emit(\"conv\", x: true); } }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0605"], "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    // The writers of the reserved streams, with every field they take, are fine.
    let src = "module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { check(\"cover\", \"hit\", pass: true, margin: 0.5); finish(failed: false, msg: \"done\"); } }";
    CheckedSource::assert_standard_top_clean(src, "Top");
}

#[test]
fn emit_where_it_is_not_allowed_is_e0601() {
    // DIG-05 AC 14 (§19 rule 10): `emit` reached from a definition, a module-body `let` or a const
    // context is `E0601`, at the emit; a function that calls it, at the call, is `E0601` too (the effect *emits* of
    // Appendix B.2.1, carried through calls: spec-closure T211; the library's `require` is a named function over `emit`).
    let items = "fn check(ok: bool) -> bool { require(\"c\", ok); ok }\n";
    for (src, at, code) in [
        (format!("{items}module Top(in a: Bit, out q: Bit) {{ q = check(a); }}"), "check(a)", "E0601"),
        (format!("{items}module Top(in a: Bit) {{ let x = check(a); }}"), "check(a)", "E0601"),
        (format!("{items}const C: bool = check(true);\nmodule Top() {{ k: bool = C; }}"), "check(true)", "E0601"),
        (format!("module Top(in a: Bit) {{ let x = emit(\"s\", f: 1.0); }}"), "emit(\"s\", f: 1.0)", "E0601"),
        // the operand is a `bool` function, so the only fault is the emission (with `require`'s `()` as the operand, the type fault
        // would come first and the emission at the same span would be dropped, one diagnostic per span)
        (format!("{items}module Top(in a: Bit, out q: Bit) {{ q = !check(true); }}"), "check(true)", "E0601"),
        // a closure written in a definition is called there or nowhere: what it would emit is written in the definition, called
        // or not (an uncalled one was the internal error `P0004`)
        (format!("{items}module Top() {{ signal a: Bit; a = {{ let f = |q: bool| -> bool {{ let y = check(q); y }}; true }}; }}"), "check(q)", "E0601"),
        (format!("module Top() {{ signal a: Bit; a = {{ let f = |q: u8| -> u8 {{ emit(\"t\", x: q); q }}; true }}; }}"), "emit(\"t\", x: q)", "E0601"),
    ] {
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d)[0], code, "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{src}");
    }
    // A function that reaches `emit` is callable from another one, and from a reaction.
    let src = "fn check(ok: bool) { require(\"c\", ok); }\nfn both(ok: bool) { check(ok); }\nmodule Top(in clk: Bit, in a: Bit) { }\ndigital for Top { on clk.rise() { both(a); } }";
    CheckedSource::assert_standard_top_clean(src, "Top");
}

#[test]
fn a_check_reached_from_analog_is_e0603() {
    // DIG-05 AC 15 (§19 rules 4 and 14): a site reached from `analog` that writes `sim` or `checks` is
    // `E0603`; the check follows calls (`require` in `analog`, or in a `fn` called from it). A trace
    // on another stream is no `E0603` (the M1 subset refuses it by name instead, edge case 7).
    let items = "fn guard(ok: bool) { require(\"g\", ok); }\n";
    for (src, at) in [
        (format!("module Top(p: Electrical) {{ }}\nanalog for Top {{ require(\"n\", v(p) < 1.0); }}"), "require(\"n\", v(p) < 1.0)"),
        (format!("{items}module Top(p: Electrical) {{ }}\nanalog for Top {{ guard(v(p) < 1.0); }}"), "guard(v(p) < 1.0)"),
        (format!("module Top(p: Electrical) {{ }}\nanalog for Top {{ emit(\"sim\", finish: true); }}"), "emit(\"sim\", finish: true)"),
        (format!("module Top(p: Electrical) {{ }}\nanalog for Top {{ emit(\"checks\", pass: true); }}"), "emit(\"checks\", pass: true)"),
    ] {
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0603"], "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{src}");
    }
    // analog-operators T23: an `emit` written in `analog` on another stream is a trace and checks; a `log` is a
    // call of a `fn` that emits, inlined where it is called (closing round, GAPS L72), and neither is an `E0603`.
    CheckedSource::assert_standard_top_clean("module Top(p: Electrical) { }\nanalog for Top { emit(\"trace\", vp: v(p)); log(Severity::Info, \"stepped\"); }", "Top");
}

#[test]
fn an_emit_reached_from_analog_through_a_fn_checks() {
    // Edge case 7 (verification F3), as the closing round of analog-operators leaves it (GAPS L72): an `emit` written
    // in `analog` is a trace (AO-09), and one reached through `log` or through a `fn` is the trace of the call, which
    // the elaborator inlines where it stands (§19 rule 10); only `sim` and `checks` are `E0603`.
    let items = "fn note(x: f64) { emit(\"trace\", x: x); }\n";
    CheckedSource::assert_standard_top_clean("module Top(p: Electrical) { }\nanalog for Top { log(Severity::Info, \"stepped\"); i(p) +> v(p); }", "Top");
    CheckedSource::assert_standard_top_clean(&format!("{items}module Top(p: Electrical) {{ }}\nanalog for Top {{ note(v(p)); i(p) +> v(p); }}"), "Top");
    CheckedSource::assert_standard_top_clean("module Top(p: Electrical) { }\nanalog for Top { emit(\"trace\", vp: v(p)); i(p) +> v(p); }", "Top");
    // The same `log` in a reaction checks.
    CheckedSource::assert_standard_top_clean("module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { log(Severity::Info, \"stepped\"); } }", "Top");
}

#[test]
fn cross_takes_ttol_and_etol_by_position_and_by_name() {
    // FIX-12 AC 1: `cross(a, b, ttol, etol)` with either tolerance left out, positionally or by
    // name (§3.2), is an `Event`; the binding of each call keeps its tolerance in its slot.
    let heads = [
        ("cross(p, ttol: 1p)", [Some("p"), None, Some("1p"), None]),
        ("cross(p, etol: 1u)", [Some("p"), None, None, Some("1u")]),
        ("cross(p, gnd, 1p, 1u)", [Some("p"), Some("gnd"), Some("1p"), Some("1u")]),
        ("cross(p, etol: 1u, ttol: 1p)", [Some("p"), None, Some("1p"), Some("1u")]),
        ("cross(p, gnd, None, Some(1u))", [Some("p"), Some("gnd"), Some("None"), Some("Some(1u)")]),
    ];
    for (head, wanted) in heads {
        let src = ReactionSource::with_heads(&[head]);
        let design = CheckedSource::standard_design_of(&src);
        let types = CheckedSource::checked(&design, &src);
        let call = (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).find(|e| &src[design.expression_node(*e).span.range()] == head).unwrap_or_else(|| panic!("no `{head}`"));
        assert_eq!(types.value_type(call), Some(&CheckedType::Event), "{head}");
        let bound: Vec<Option<&str>> = types.binding(call).unwrap_or_else(|| panic!("no binding for `{head}`")).iter().map(|s| s.map(|e| &src[design.expression_node(e).span.range()])).collect();
        assert_eq!(bound, wanted, "{head}");
    }
    // A name that is no parameter, one bound twice, `e` by name, and a count the declaration cannot take. The
    // names are `cross`'s declared parameters, so a name is judged where any function's named argument is, at resolution (`E0140` there), the count by the checker of a design
    // that resolves.
    for (head, code) in [("cross(p, atol: 1u)", "E0140"), ("cross(p, gnd, 1p, ttol: 2p)", "E0140"), ("cross(p, e: 1.0)", "E0140"), ("cross(p, gnd, 1p, 1u, 2u)", "E0141"), ("cross()", "E0141")] {
        let src = ReactionSource::with_heads(&[head]);
        let design = Design::builder().source("top.msl", &src).build();
        let codes: Vec<String> = match design.diagnostics() {
            [] => CheckedSource::codes(&CheckedSource::standard_expected_diagnostics(&src)),
            resolved => resolved.iter().map(|d| d.diagnostic.code.to_string()).collect(),
        };
        assert_eq!(codes, [code], "{head}");
    }
}

#[test]
fn an_event_reads_as_a_bool_in_a_reaction_body() {
    // UE-01 AC 1, §13 rule 2: an event used as a `bool` inside a reaction says whether it fired in
    // the microstep: `if clk.rise() { .. }`, `!ev`, `en && ev`, an event not in the head, a `let`
    // bound event. Each read is recorded and typed `bool`.
    for body in [
        "if clk.rise() { q <- true; }",
        "if !clk.fall() { q <- true; }",
        "if en && clk.rise() { q <- true; }",
        "if clk.rise() && en { q <- true; }",
        "if clk.rise() || clk.fall() { q <- true; }",
    ] {
        let src = ReactionSource::with_body("clk.changed()", body);
        let design = CheckedSource::standard_design_of(&src);
        let types = CheckedSource::checked(&design, &src);
        let reads: Vec<BodyExpressionId> = (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).filter(|e| CheckedSource::in_top(&design, *e) && types.event_read(*e)).collect();
        assert!(!reads.is_empty(), "{body}: an event read is recorded");
        assert!(reads.iter().all(|e| types.value_type(*e) == Some(&CheckedType::Bool)), "{body}: a read is typed bool: {reads:?}");
    }
    let src = ReactionSource::with_body("clk.changed()", "let up = clk.rise(); if up { q <- true; }");
    let design = CheckedSource::standard_design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    let reads = CheckedSource::expressions_reading(&design, &types, &src, "clk.rise()");
    assert!(reads.iter().all(|e| types.event_read(*e) && types.value_type(*e) == Some(&CheckedType::Bool)), "the value of a body `let` is read as a bool: {reads:?}");
}

#[test]
fn an_event_committed_onto_a_bool_carrier_reads_as_a_bool() {
    // UE-02 AC 5, §13 rule 2 and design D2: `on up || dn { q <- up; }` commits whether `up` fired
    // in this microstep, as the `Comparator` of §13 does. The event is read, typed `bool`.
    let src = "module Top(in clk: Bit, in en: Bit, out q: Bit = false) { let up = clk.rise(); let dn = clk.fall(); }\ndigital for Top { on up || dn { q <- up; } }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    let committed: Vec<BodyExpressionId> = CheckedSource::expressions_reading(&design, &types, src, "up").into_iter().filter(|e| types.event_read(*e)).collect();
    assert_eq!(committed.len(), 1, "the commit's value is the one event read");
    assert_eq!(types.value_type(committed[0]), Some(&CheckedType::Bool));
}

#[test]
fn an_event_where_another_type_is_expected_is_e0441() {
    // UE-02 AC 4, §13 rules 2 and 8: an event read is a `bool`; a commit onto a carrier of another
    // type is `E0441` at the event, and so is a read stored or carried outside any reaction.
    let src = ReactionSource::with_body("clk.rise()", "x <- clk.rise();");
    let d = CheckedSource::standard_expected_diagnostics(&src);
    assert_eq!(CheckedSource::codes(&d), ["E0441"], "{:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "clk.rise()");
    let src = "module Top(in clk: Bit, out q: Bit) { q = clk.rise(); }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(src, &d[0])), (vec!["E0441".to_string()], "clk.rise()"));
}

#[test]
fn a_guard_reads_an_event_as_a_bool() {
    // UE-02 AC 1 and 2, §13 rule 9: inside a guard an `Event` subexpression and `!ev` read as a
    // `bool`, as in a reaction body: `on d.changed() && en && !en.changed()`. Each read is recorded.
    let src = "module Top(in d: Bit, in en: Bit) { }\ndigital for Top { on d.changed() && en && !en.changed() { } }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    let negated = CheckedSource::expressions_reading(&design, &types, src, "en.changed()");
    assert_eq!(negated.len(), 1);
    assert!(types.event_read(negated[0]), "`en.changed()` under `!` in a guard is an event read");
    assert_eq!(types.value_type(negated[0]), Some(&CheckedType::Bool));
    // A guard that is itself an event expression (`ev && bool`) reads as a `bool` as a whole.
    let src = "module Top(in d: Bit, in en: Bit) { }\ndigital for Top { on d.changed() && (en.rise() && en) { } }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    let guard = CheckedSource::expressions_reading(&design, &types, src, "en.rise() && en");
    assert!(guard.iter().all(|e| types.event_read(*e) && types.value_type(*e) == Some(&CheckedType::Bool)), "{guard:?}");
    // The event of the head is no read: the head stays an `Event`.
    let head = CheckedSource::expressions_reading(&design, &types, src, "d.changed()");
    assert!(head.iter().all(|e| !types.event_read(*e)), "{head:?}");
}

#[test]
fn negating_an_event_outside_a_guard_or_body_is_e0440() {
    // UE-02 AC 3, §13 rule 1: `!` applies to a `bool`. Outside a guard and a reaction body (a head,
    // an operand of `||`, a body `let` of a module) it is `E0180` naming the missing `Not`, at the `!` expression.
    for (src, at) in [
        (ReactionSource::with_heads(&["!clk.rise()"]), "!clk.rise()"),
        (ReactionSource::with_heads(&["clk.rise() || !clk.fall()"]), "!clk.fall()"),
        ("module Top(in clk: Bit) { let e = !clk.rise(); }".to_string(), "!clk.rise()"),
    ] {
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0180"], "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{src}");
    }
}

#[test]
fn a_bool_and_an_event_in_an_event_position_is_e0440() {
    // UE-02 AC 3, §13 rule 1: `&&` has the event on the left, `ev && guard`; a `bool` on the left
    // and an `Event` on the right in an event position is `E0180` naming the missing `LogicalAnd<Event>`, at the `&&` expression.
    for head in ["en && clk.rise()", "clk.rise() || (en && clk.fall())"] {
        let src = ReactionSource::with_heads(&[head]);
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0180"], "{head}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    }
    // In a reaction body the same `&&` is an ordinary `bool` expression (§13 rule 2).
    let src = ReactionSource::with_body("clk.changed()", "if en && clk.rise() { q <- true; }");
    CheckedSource::checked(&CheckedSource::standard_design_of(&src), &src);
}

/// A function that returns `Event` (§13 rule 7) and the module that places it.
const HANDSHAKE: &str = "fn handshake(req: Bit, ack: Bit) -> Event { req.rise() && ack }\n";

#[test]
fn a_function_returning_event_is_accepted_in_every_event_position() {
    // UE-04 AC 1 and 2, §13 rule 7: a function returning `Event` is an `Event` in the head of an `on`, in a body `let`, as
    // the result of a module, as the return value of another such function and as an operand of `||` and `&&`
    for (what, body) in [
        ("a head", "digital for Top { on handshake(req, ack) { } }"),
        ("an operand of `||`", "digital for Top { on handshake(req, ack) || clk.rise() { } }"),
        ("an operand of `&&`", "digital for Top { on handshake(req, ack) && en { } }"),
        ("a body let", "digital for Top { on ready { } }"),
        ("another function's value", "fn twice(req: Bit, ack: Bit) -> Event { handshake(req, ack) || handshake(ack, req) }\ndigital for Top { on twice(req, ack) { } }"),
        ("a nested call", "fn gated(req: Bit, ack: Bit, en: Bit) -> Event { handshake(req, ack) && en }\ndigital for Top { on gated(req, ack, en) { } }"),
    ] {
        let src = format!("{HANDSHAKE}module Top(in clk: Bit, in req: Bit, in ack: Bit, in en: Bit) {{ let ready = handshake(req, ack); }}\n{body}");
        let design = CheckedSource::standard_design_of(&src);
        let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("{what}: {:?}\n{src}", d.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
        let calls = CheckedSource::expressions_reading(&design, &types, &src, "handshake(req, ack)");
        assert!(calls.iter().any(|call| types.value_type(*call) == Some(&CheckedType::Event)), "{what}: the call is an `Event`");
    }
}

#[test]
fn a_function_returning_event_is_the_result_of_a_module() {
    // UE-04 AC 1, §13: the call is the result of a module with an `Event` result, and a head places that module; no other
    // placement of the call is in the source
    let src = format!("{HANDSHAKE}module Ready(in req: Bit, in ack: Bit) -> Event {{ handshake(req, ack) }}\nmodule Top(in req: Bit, in ack: Bit) {{ }}\ndigital for Top {{ on Ready(req, ack) {{ }} }}");
    let design = CheckedSource::standard_design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    let calls = CheckedSource::expressions_reading(&design, &types, &src, "handshake(req, ack)");
    assert!(!calls.is_empty() && calls.iter().all(|call| types.value_type(*call) == Some(&CheckedType::Event)), "the module's result is an `Event`: {calls:?}");
}

#[test]
fn a_generic_function_returning_event_is_an_event_at_each_nature() {
    // UE-04 AC 1, §3.8: `crossed<N>` returns an `Event` whatever nature its argument has
    let src = "fn crossed<N: Continuous>(a: N) -> Event { cross(a) }\nmodule Top(a: Electrical, t: Thermal, out q: Bit = false) { }\ndigital for Top { on crossed(a) { q <- true; } on crossed(t) { q <- false; } }";
    let design = CheckedSource::standard_design_of(src);
    let types = CheckedSource::checked(&design, src);
    for call in ["crossed(a)", "crossed(t)"] {
        let reads = CheckedSource::expressions_reading(&design, &types, src, call);
        assert!(!reads.is_empty() && reads.iter().all(|read| types.value_type(*read) == Some(&CheckedType::Event)), "{call} is an `Event`: {reads:?}");
    }
}

#[test]
fn a_function_returning_event_outside_an_event_position_is_e0441() {
    // UE-04 AC 4, §13 rule 8: outside an event position, a guard and a reaction body an `Event` function's call is `E0441`
    // like any `Event`; inside a guard and a reaction body it reads as a `bool` (UE-01)
    for (body, at) in [
        ("module Top(in req: Bit, in ack: Bit, out q: Bit) { q = handshake(req, ack); }", "handshake(req, ack)"),
        ("module Top(in req: Bit, in ack: Bit) { let y = 1.0 + handshake(req, ack); }", "handshake(req, ack)"),
    ] {
        let src = format!("{HANDSHAKE}{body}");
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0441"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
    let src = format!("{HANDSHAKE}module Top(in clk: Bit, in req: Bit, in ack: Bit, out q: Bit = false) {{ }}\ndigital for Top {{ on clk.rise() {{ q <- handshake(req, ack); }} on clk.fall() && handshake(req, ack) {{ }} }}");
    let design = CheckedSource::standard_design_of(&src);
    let types = CheckedSource::checked(&design, &src);
    let reads = CheckedSource::expressions_reading(&design, &types, &src, "handshake(req, ack)");
    assert!(reads.iter().all(|call| types.event_read(*call) && types.value_type(*call) == Some(&CheckedType::Bool)), "read as a `bool` in a body and a guard: {reads:?}");
}

#[test]
fn an_emit_to_a_reserved_stream_is_e0603() {
    // §19 rule 4 (code-clarity T119): `sim` and `checks` are written by `finish` and `check` alone; `emit` is `E0603`
    // wherever it is written.
    for src in [
        "module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { emit(\"sim\", finish: true); } }",
        "module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { emit(\"checks\", pass: true); } }",
    ] {
        let d = CheckedSource::standard_expected_diagnostics(src);
        assert_eq!(CheckedSource::codes(&d), ["E0603"], "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    }
}

#[test]
fn name11_ac5_event_guard_reaction_body_receiver_operand_function() {
    // NAME-11 AC 5 (T181, H.10): `a || b` is `LogicalOr::logical_or(a, || b)` and `a && b` is `LogicalAnd::logical_and(a, || b)`.
    // An `Event` in a guard or in a reaction body takes the second rank of the lookup and is read as a `bool`, so as the receiver of the function it is the `bool` impl's; a struct with its own impl takes the operator from it, and its `Out` is the result
    let src = ReactionSource::with_body("clk.changed()", "if clk.changed() && en { q <- true; }");
    CheckedSource::checked(&CheckedSource::standard_design_of(&src), &src);
    let flag = "#[derive(Repr)] struct Flag { up: bool }\nimpl LogicalOr for Flag { fn logical_or<F: Fn() -> Flag>(self, rhs: F) -> Flag { self } }\nimpl LogicalAnd<Flag, bool> for Flag { fn logical_and<F: Fn() -> Flag>(self, rhs: F) -> bool { self.up } }\nfn flag() -> Flag { Flag { up: true } }\n";
    let source = CheckedSource::source(flag, "let either = flag() || flag(); let both = flag() && flag();");
    assert!(matches!(CheckedSource::local_type(&source, "either"), CheckedType::Struct(_)), "`||` takes the `Out` of its impl, a `Flag`");
    assert_eq!(CheckedSource::local_type(&source, "both"), CheckedType::Bool, "`&&` takes the `Out` of its impl, a `bool`");
    // no impl is `E0180` naming the trait; an impl whose `Rhs` the right operand does not have is `E0180` naming the operand
    let plain = CheckedSource::outcome(&CheckedSource::source("struct Plain { a: u4 }\nfn plain() -> Plain { Plain { a: 1_u4 } }\n", "let x = plain() || plain();"));
    assert!(plain.len() == 1 && plain[0].0 == "E0180" && plain[0].1.contains("LogicalOr") && plain[0].1.contains("`Plain`"), "{plain:?}");
    let wrong = CheckedSource::outcome(&CheckedSource::source(flag, "let x = flag() || true;"));
    assert!(wrong.len() == 1 && wrong[0].0 == "E0180" && wrong[0].1.contains("`bool`"), "{wrong:?}");
}

#[test]
fn a_logical_operator_through_a_bound_takes_the_trait_of_the_bound() {
    // NAME-11 (T181, H.10): `x || y` on a type parameter bounded by `LogicalOr<T, T>` is the call of that trait, as every other operator
    // through a bound is: it checks, its result is the bound's `Out`, and without the bound it is still `E0180` naming the bound to write
    let items = "#[derive(Repr)] struct W { a: f64 }\nimpl LogicalOr<W, W> for W { fn logical_or<F: Fn() -> W>(self, rhs: F) -> W { self } }\nimpl LogicalAnd<W, bool> for W { fn logical_and<F: Fn() -> W>(self, rhs: F) -> bool { true } }\n";
    for bound in ["LogicalOr<T, T>", "LogicalOr<T, T> + LogicalAnd<T, bool>"] {
        let function = format!("{items}fn either<T: {bound}>(x: T, y: T) -> T {{ x || y }}\nfn both<T: LogicalAnd<T, bool>>(x: T, y: T) -> bool {{ x && y }}\n");
        let body = format!("{function}module Top() {{ }}\nanalog for Top {{ let r = either(W {{ a: 1.0 }}, W {{ a: 2.0 }}); let b = both(W {{ a: 1.0 }}, W {{ a: 2.0 }}); }}");
        assert_eq!(CheckedSource::standard_findings(&body), Vec::<(String, String)>::new(), "in a body");
        let param = format!("{function}module Top() {{ k: f64 = either(W {{ a: 1.0 }}, W {{ a: 2.0 }}).a; }}");
        assert_eq!(CheckedSource::standard_findings(&param), Vec::<(String, String)>::new(), "in a param value");
    }
    let used = "module Top() { }\nanalog for Top { let r = either(W { a: 1.0 }, W { a: 2.0 }); }";
    let unbound = CheckedSource::standard_findings(&format!("{items}fn either<T>(x: T, y: T) -> T {{ x || y }}\n{used}"));
    assert!(unbound.len() == 1 && unbound[0].0 == "E0180" && unbound[0].1.contains("add `T: LogicalOr` to its bounds"), "{unbound:?}");
    // a bound whose `Rhs` the right operand does not have is `E0180` naming the operand
    let wrong = CheckedSource::standard_findings(&format!("{items}fn either<T: LogicalOr<bool, T>>(x: T, y: T) -> T {{ x || y }}\n{used}"));
    assert!(wrong.iter().any(|(code, message)| code == "E0180" && message.contains("`T`")), "{wrong:?}");
}

#[test]
fn name11_ac6_applied_event_joins_bool_left_event_outside() {
    // NAME-11 AC 6 (T182, H.10): `!` on an `Event` and `bool && Event` outside a guard and a reaction body are `E0180` naming the
    // missing impl (`Not for Event`, `LogicalAnd<Event> for bool`); the code `E0440` is retired and no check names the operators
    for (head, words) in [("!clk.rise()", "`Not`"), ("en && clk.rise()", "LogicalAnd<Event>")] {
        let src = ReactionSource::with_heads(&[head]);
        let d = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0180"], "{head}");
        assert!(d[0].diagnostic.message.contains(words), "{head}: {}", d[0].diagnostic.message);
    }
    // inside a reaction body both are the ordinary `bool` operators
    let src = ReactionSource::with_body("clk.changed()", "if !clk.rise() && en { q <- true; }");
    CheckedSource::checked(&CheckedSource::standard_design_of(&src), &src);
}

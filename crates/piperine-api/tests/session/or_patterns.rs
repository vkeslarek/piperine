//! The names of an or-pattern (§1.6.8): each takes its value from the first alternative that matches (§1.6.13), read only
//! once that one does, in digital, analog and `fn` bodies, in constants, in a drive and in every form that takes a pattern;
//! and beside them every pattern of a `let` of a module body (§1.6.11).
//! The values and the slopes are worked out by hand.
#![cfg(unix)]

use std::fmt::Write;

use piperine_api::{Failure, Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The runs of designs whose values come out of or-patterns.
struct OrPatterns;

impl OrPatterns {
    /// The items every digital design holds: an enum with fields, a struct and functions over an or-pattern.
    const ITEMS: &'static str = "enum P { A(u8, u8), C(u8), S { f: u8, g: u8 }, B }
struct Pair { l: u8, r: u8 }
const FIRST: u8 = match (1u8, 2u8) { (x, _) | (_, x) => x };
const SECOND: u8 = match (1u8, 5u8) { (1, x) | (x, 2) => x, _ => 77 };
const THIRD: u8 = match (4u8, 2u8) { (1, x) | (x, 2) => x, _ => 77 };
const PAYLOAD: u8 = match P::A(3, 6) { P::A(3, x) | P::C(x) => x, _ => 77 };
fn pick(t: (u8, u8)) -> u8 { match t { (1, x) | (x, 2) => x, _ => 77 } }
fn or_else(t: (u8, u8)) -> u8 { let ((1, x) | (x, 2)) = t else { return 88; }; x }
fn payload(p: P) -> u8 { if let P::A(3, x) | P::C(x) | P::S { f: _, g: x } = p { x } else { 77 } }
";

    /// The codes and messages of `failure`.
    fn message(failure: Failure) -> String {
        match failure {
            Failure::Diagnostics { found, .. } => found.iter().map(|one| format!("{}: {}", one.diagnostic.code, one.diagnostic.message)).collect::<Vec<_>>().join("\n"),
            other => other.to_string(),
        }
    }

    /// The session of `source` for `overrides`.
    fn session(source: &str, overrides: &RequestOverrides) -> Session {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("or_patterns.msl");
        std::fs::write(&file, source).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{source}: {failure}"));
        let spec = project.request(None, overrides).unwrap_or_else(|failure| panic!("{source}: {failure}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{source}: {}", OrPatterns::message(failure)))
    }

    /// Checks the value of the signal `s0`, `s1`, … of a top with the items `body`, each the value `expected` gives in
    /// order, after 4 ns.
    fn digital(body: &str, expected: &[u8]) {
        let source = format!("{}module Top() {{ {body}\n", OrPatterns::ITEMS);
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), print: (0..expected.len()).map(|at| format!("s{at}")).collect(), stop: Some(4e-9), ..RequestOverrides::default() };
        let mut session = OrPatterns::session(&source, &overrides);
        let table = session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{source}: {failure}"));
        let last = table.rows.last().expect("the last row");
        let found: Vec<TableCell> = last[last.len() - expected.len()..].to_vec();
        let expected: Vec<TableCell> = expected.iter().map(|value| TableCell::Integer(i128::from(*value))).collect();
        assert_eq!(found, expected, "{source}");
    }

    /// Checks each expression of `cases`, committed at the start under `setup`, against its value.
    fn values(setup: &str, cases: &[(&str, u8)]) {
        let (mut signals, mut commits) = (String::new(), String::new());
        for (at, (expression, _)) in cases.iter().enumerate() {
            write!(signals, "signal s{at}: Bit<u8> = 99; ").expect("a string");
            writeln!(commits, "s{at} <- {expression};").expect("a string");
        }
        let expected: Vec<u8> = cases.iter().map(|(_, value)| *value).collect();
        OrPatterns::digital(&format!("{signals} }}\ndigital for Top {{ on init() {{ {setup}\n{commits} }} }}"), &expected);
    }

    /// Checks the operating point and the small-signal gain of `level`, bound by `text` in an `analog` block that reads
    /// `v(x)`, at `v(x)` = 3 V and with the param `k` given.
    fn analog(k: u8, text: &str, value: f64, gain: f64) {
        // the charge node of `Stage` is at zero in a body that does not use it
        let charge = if text.contains("charge(c)") { "" } else { "charge(c) +> 0.0;" };
        let source = format!(
            "fn pick(k: u8, a: f64, b: f64) -> f64 {{ match (k, a, b) {{ (1, y, _) | (_, _, y) => y }} }}
module Src(p: Electrical, n: Electrical) {{}}
analog for Src {{ v(p, n) +> 3.0 + ac_stim(1.0, 0.0); }}
module Stage(o: Electrical, x: Electrical) {{ k: u8 = 1; signal c: Charge; }}
analog for Stage {{ {charge} {text} i(o, gnd) +> v(o); i(gnd, o) +> level; }}
module Top() {{ signal x: Electrical; signal o: Electrical; let s = Src(x, gnd); let t = Stage {{ k: {k} }}(o, x); }}
"
        );
        for (analysis, expected) in [("op", value), ("ac", gain)] {
            let frequency = (analysis == "ac").then_some(10.0);
            let overrides = RequestOverrides { analysis: Some(analysis.into()), top: Some("Top".into()), print: vec!["o".into()], from: frequency, to: frequency, per_decade: frequency.map(|_| 1), ..RequestOverrides::default() };
            let table = OrPatterns::session(&source, &overrides).run(&mut Ignore).unwrap_or_else(|failure| panic!("{source}: {failure}"));
            let TableCell::Real(found) = &table.rows[0][1] else { panic!("no real in {:?}", table.columns) };
            assert!((found - expected).abs() <= 1e-9 * expected.abs().max(1.0), "{text} with k = {k}: {analysis} gives {found:e}, by hand {expected:e}");
        }
    }
}

#[test]
fn a_name_takes_its_value_from_the_first_alternative_that_matches() {
    OrPatterns::values(
        "let t = (1u8, 5u8); let u = (4u8, 2u8); let both = (1u8, 2u8);",
        &[
            ("match (1u8, 5u8) { (1, x) | (x, 2) => x, _ => 77 }", 5),
            ("match t { (1, x) | (x, 2) => x, _ => 77 }", 5),
            ("match u { (1, x) | (x, 2) => x, _ => 77 }", 4),
            ("match both { (1, x) | (x, 2) => x, _ => 77 }", 2),
            ("match both { (x, 2) | (1, x) => x, _ => 77 }", 1),
            ("match (3u8, 3u8) { (1, x) | (x, 2) => x, _ => 77 }", 77),
            ("match (6u8, 7u8, 8u8) { (1, x, _) | (_, 7, x) | (x, _, _) => x }", 8),
        ],
    );
}

#[test]
fn an_alternative_that_matches_everything_stands_first_or_last() {
    OrPatterns::values(
        "let t = (1u8, 5u8); let u = (4u8, 5u8);",
        &[
            ("match t { (x, _) | (_, x) => x }", 1),
            ("match t { (_, x) | (x, _) => x }", 5),
            ("match t { (1, x) | (x, _) => x }", 5),
            ("match u { (1, x) | (x, _) => x }", 4),
            ("match t { (x, _) | (1, x) => x }", 1),
        ],
    );
}

#[test]
fn two_names_swap_places_between_the_alternatives() {
    OrPatterns::values(
        "let t = (1u8, 5u8, 6u8); let u = (2u8, 5u8, 6u8);",
        &[("match t { (1, x, y) | (_, y, x) => 10 * x + y }", 56), ("match u { (1, x, y) | (_, y, x) => 10 * x + y }", 65)],
    );
}

#[test]
fn nested_alternatives_and_enums_structs_and_options_read_only_what_matched() {
    OrPatterns::values(
        "let first: u8? = Some(4u8); let none: u8? = None; let pair = Pair { l: 3, r: 8 };",
        &[
            ("match P::A(3, 6) { P::A(3, x) | P::C(x) => x, _ => 77 }", 6),
            ("match P::C(9) { P::A(3, x) | P::C(x) => x, _ => 77 }", 9),
            ("match (P::S { f: 1, g: 2 }) { P::S { f: 1, g: x } | P::S { f: x, g: _ } => x, _ => 77 }", 2),
            ("match P::B { P::A(3, x) | P::C(x) => x, _ => 77 }", 77),
            ("match pair { Pair { l: 3, r: x } | Pair { l: x, r: _ } => x }", 8),
            ("match (first, none) { (Some(x), _) | (_, Some(x)) => x, _ => 77 }", 4),
            ("match (none, first) { (Some(x), _) | (_, Some(x)) => x, _ => 77 }", 4),
            ("match (none, none) { (Some(x), _) | (_, Some(x)) => x, _ => 77 }", 77),
            ("match (2u8, (1u8, 5u8)) { (2, (1, x) | (x, 2)) | (x, _) => x }", 5),
            ("match (2u8, (7u8, 2u8)) { (2, (1, x) | (x, 2)) | (x, _) => x }", 7),
            ("match (2u8, (7u8, 9u8)) { (2, (1, x) | (x, 2)) | (x, _) => x }", 2),
        ],
    );
}

#[test]
fn a_guard_if_let_let_else_and_while_let_read_the_name_that_matched() {
    OrPatterns::values(
        "let t = (1u8, 5u8); let left = (1u8, 3u8); let passes = 0u8;
         while let (1, x) | (x, 9) = left { passes += 1; left = if x == 0 { (0, 0) } else { (1, x - 1) }; }",
        &[
            ("match t { (1, x) | (x, 2) if x == 5 => x, _ => 77 }", 5),
            ("match t { (1, x) | (x, 2) if x == 1 => x, _ => 77 }", 77),
            ("if let (1, x) | (x, 2) = t { x } else { 77 }", 5),
            ("or_else(t)", 5),
            ("or_else((6, 2))", 6),
            ("or_else((6, 3))", 88),
            ("passes", 4),
        ],
    );
}

#[test]
fn a_subject_with_an_effect_is_read_once() {
    OrPatterns::values("let n = 0u8; let x = match { n += 1; (n, 5u8) } { (9, x) | (x, 5) | (_, x) => x };", &[("x", 1), ("n", 1)]);
}

#[test]
fn a_function_body_reads_the_name_that_matched() {
    OrPatterns::values(
        "",
        &[("pick((1, 5))", 5), ("pick((4, 2))", 4), ("payload(P::A(3, 6))", 6), ("payload(P::C(9))", 9), ("payload(P::S { f: 1, g: 2 })", 2), ("payload(P::A(1, 6))", 77)],
    );
}

#[test]
fn a_module_body_let_reads_the_name_that_matched() {
    // `a` is always the first part; `b` is the third part of `t` until `t` starts with `true`, then the second; `d` is 8, the second;
    // the parent reads 6 of the child; iteration 1 gives 1
    OrPatterns::digital(
        "k: bool = true; signal t: Bit<(bool, u8, u8)> = (false, 3, 4);
         let ((a, _) | (_, a)) = (1u8, 5u8); let ((true, b, _) | (_, _, b)) = t; let (c, ((true, d, _) | (_, _, d))) = (7u8, (k, 8u8, 9u8));
         let child = Child();
         for g in 0..2 { let ((e, _) | (_, e)) = (g as u8, 9u8); signal made: Bit<u8>; made = e; }
         signal s0: Bit<u8>; signal s1: Bit<u8>; signal s2: Bit<u8>; signal s3: Bit<u8> = 0; signal s4: Bit<u8>; signal s5: Bit<u8>;
         s0 = a; s1 = b; s2 = c + d; s4 = child.m; s5 = made[1]; }
module Child() { pub let ((m, _) | (_, m)) = (6u8, 2u8); }
digital for Top { on at(1n) { s3 <- b; } on at(2n) { t <- (true, 3, 4); } }",
        &[1, 3, 15, 4, 6, 1],
    );
}

#[test]
fn a_module_body_let_reads_the_parts_every_pattern_takes() {
    // `Half` of 40 is 20, placed in a struct, in an array and under `_`; the parent reads 6 + 2 and 2 + 3 of the child;
    // `t` is 40 until 2 ns and 60 after, so its half is 30 at the end
    OrPatterns::digital(
        "signal t: Bit<u8> = 40;
         let Pair { l: half, r } = Pair { l: Half(t), r: 3 }; let [first, .., last] = [Half(t), 5, r + 1]; let whole @ (a, (_, b)) = (7u8, (8u8, 9u8)); let _ = (Half(t), 1u8);
         let child = Child();
         signal s0: Bit<u8>; signal s1: Bit<u8>; signal s2: Bit<u8>; signal s3: Bit<u8>; signal s4: Bit<u8>; signal s5: Bit<u8>; signal s6: Bit<u8> = 0;
         s0 = half; s1 = first + last; s2 = a + b; s3 = whole.0 + whole.1.0; s4 = child.l + child.other; s5 = child.pair[0] + child.z; }
module Half(in x: Bit<u8>) -> u8 { x / 2 }
module Child() { pub let Pair { l, r: other } = Pair { l: 6, r: 2 }; pub let pair @ [_, z] = [2u8, 3u8]; }
digital for Top { on at(1n) { s6 <- half + r; } on at(2n) { t <- 60; } }",
        &[30, 34, 16, 15, 8, 5, 23],
    );
}

#[test]
fn a_name_a_pattern_takes_in_generation_is_the_array_of_its_iterations() {
    // iteration g gives e = g, f = 10 g + 1, l = g + 20, last = f, w = (f, 2), o = g + 40 and pair = [g, 7]; n is 10 i + j; only the even
    // iterations make p = g + 50; the child gives q = k + 60
    OrPatterns::digital(
        "for g in 0..3 {
             let (e, f) = (g as u8, (10 * g + 1) as u8); let Pair { l, r } = Pair { l: e + 20, r: 3 }; let [h, .., last] = [e, 9, f];
             let w @ (u, _) = (f, 2u8); let ((o, _) | (_, o)) = (e + 40, 9u8); let (pair, _) = ([e, 7u8], 0u8);
             signal inside: Bit<u8>; inside = e + f + pair[1];
         }
         for i in 0..2 { for j in 0..3 { let (n, _) = ((10 * i + j) as u8, 0u8); } let (row, _) = (n[2], 0u8); }
         for g in 0..4 { if g % 2 == 0 { let (p, _) = ((g + 50) as u8, 0u8); } }
         let made = Made(); signal at: Bit<u8> = 1; signal kept: Bit<u8>; let keep = Keep { base: f[2] }(kept);
         signal s0: Bit<u8>; signal s1: Bit<u8>; signal s2: Bit<u8>; signal s3: Bit<u8>; signal s4: Bit<u8>; signal s5: Bit<u8>; signal s6: Bit<u8>;
         signal s7: Bit<u8>; signal s8: Bit<u8>; signal s9: Bit<u8>; signal s10: Bit<u8>; signal s11: Bit<u8>; signal s12: Bit<u8>; signal s13: Bit<u8>;
         s0 = e[2]; s1 = f[1]; s2 = l[2] + r[0]; s3 = last[2] + h[1]; s4 = w[2].0 + u[0]; s5 = o[1]; s6 = n[1][2];
         s7 = p[2]; s8 = made.q[1]; s9 = inside[2]; s10 = pair[2][0]; s11 = f[at as usize]; s12 = kept; s13 = row[1]; }
module Made() { for k in 0..3 { pub let (q, _) = ((k + 60) as u8, 0u8); } }
module Keep(out o: Bit<u8>) { base: u8; o = base; }",
        &[2, 11, 25, 22, 22, 41, 12, 52, 61, 30, 2, 11, 21, 12],
    );
}

#[test]
fn a_pattern_that_names_an_item_binds_nothing_in_a_module_body() {
    // `Mark` is the unit struct in the pattern, in the value and after the `let`s, however many patterns name it
    OrPatterns::digital(
        "let (a, Mark) = (3u8, Mark); let (Mark, b) = (Mark, 4u8); let Mark = Mark; let [Lone, _] = [Lone, Lone]; signal s0: Bit<u8>; s0 = a + 10 * b; }
struct Mark;
enum Single { Lone }
use Single::*;",
        &[43],
    );
}

#[test]
fn a_constant_reads_the_name_that_matched() {
    OrPatterns::digital("signal s0: Bit<u8> = FIRST; signal s1: Bit<u8> = SECOND; signal s2: Bit<u8> = THIRD; signal s3: Bit<u8> = PAYLOAD; signal s4: Bit<u8> = pick((1, 5)); }", &[1, 5, 4, 6, 5]);
}

#[test]
fn a_drive_and_a_reaction_over_a_signal_read_the_name_that_matched() {
    OrPatterns::digital(
        "signal t: Bit<(u8, u8)> = (1, 5); signal u: Bit<(u8, u8)> = (4, 2); signal s0: Bit<u8>; signal s1: Bit<u8>; signal s2: Bit<u8> = 9;
         s0 = match t { (1, x) | (x, 2) => x, _ => 77 }; s1 = match u { (1, x) | (x, 2) => x, _ => 77 }; }
digital for Top { on at(1n) { s2 <- match t { (1, x) | (x, 2) => x, _ => 77 }; } }",
        &[5, 4, 5],
    );
}

#[test]
fn an_analog_body_reads_the_value_and_the_slope_of_the_alternative_that_matched() {
    let by_param = "let level = match (k, v(x), v(x) * v(x)) { (1, y, _) | (_, _, y) => y };";
    OrPatterns::analog(1, by_param, 3.0, 1.0);
    OrPatterns::analog(2, by_param, 9.0, 6.0);
    let by_function = "let level = pick(k, v(x), v(x) * v(x));";
    OrPatterns::analog(1, by_function, 3.0, 1.0);
    OrPatterns::analog(2, by_function, 9.0, 6.0);
    // the solve decides the alternative
    OrPatterns::analog(1, "let level = match (v(x) > 2.0, v(x), 5.0 * v(x)) { (true, y, _) | (_, _, y) => y };", 3.0, 1.0);
    OrPatterns::analog(1, "let level = match (v(x) > 4.0, v(x), 5.0 * v(x)) { (true, y, _) | (_, _, y) => y };", 15.0, 5.0);
}

#[test]
fn ddt_and_ddx_take_the_name_of_the_alternative_that_matched() {
    let omega = 2.0 * std::f64::consts::PI * 10.0;
    let charge = "charge(c) +> match (k, v(x), v(x) * v(x)) { (1, y, _) | (_, _, y) => y }; let level = ddt(c);";
    OrPatterns::analog(1, charge, 0.0, omega);
    OrPatterns::analog(2, charge, 0.0, 6.0 * omega);
    let slope = "let q = match (k, v(x), v(x) * v(x)) { (1, y, _) | (_, _, y) => y }; let level = ddx(q, v(x));";
    OrPatterns::analog(1, slope, 1.0, 0.0);
    OrPatterns::analog(2, slope, 6.0, 2.0);
}

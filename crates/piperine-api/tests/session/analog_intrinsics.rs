//! The analog intrinsics wherever a run-time value of the module is computed (Part IV §14.2.1, user-approved 2026-12-22):
//! a `ddx` in a module-body `let` is the partial derivative at the present iterate, read by the `analog` block, by a `let` that
//! `last_accepted` carries and by an outer `ddx` (the second derivative), and a `fn` that calls `ddx` gives the value the call
//! written inline gives. The device `D` draws `i = v(a)³ / 2` from the node `a` a source holds at 2 V, so every partial is a
//! small integer computed exactly: `3 v² / 2 = 6`, `3 v = 6`, and `carried = rate · v`, which `last_accepted` carries, holds
//! `6 · 2 = 12` while `v` does not move.


use piperine_api::{Failure, Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `D` and a source of 2 V on its node. The body of `D` binds the current, its first and second partials, the partial through a
/// `fn`, the charge `rate · v` and that charge as `last_accepted` carries it (its value at the last accepted point, the charge
/// itself at the operating point); the `analog` block binds the same first partial written there.
const SOURCE: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
fn cube_rate(a: Electrical) -> f64 { ddx(0.5 * v(a) * v(a) * v(a), v(a)) }
pub module D(a: Electrical) {
    signal held: Tracked;
    signal q: Charge;
    let current = 0.5 * v(a) * v(a) * v(a);
    let rate = ddx(current, v(a));
    let curvature = ddx(rate, v(a));
    let through = cube_rate(a);
    let carried = rate * v(a);
    let kept = match last_accepted(held) {
        Some(previous) => previous,
        None => carried,
    };
}
analog for D {
    let inline = ddx(current, v(a));
    potential(held) +> carried;
    charge(q) +> kept;
    i(a) +> current + ddt(q);
}
module Top() {
    signal a: Electrical;
    let v1 = Vsource(a, gnd) { dc: 2.0 };
    let d = D(a);
}
";

/// The runs of `SOURCE`.
struct IntrinsicRun;

impl IntrinsicRun {
    /// The table of a run of `SOURCE` under `overrides`, its top `Top`.
    fn table(overrides: RequestOverrides) -> Table {
        IntrinsicRun::table_of(SOURCE, overrides)
    }

    /// The table of a run of `source` under `overrides`, its top `Top`.
    fn table_of(source: &str, overrides: RequestOverrides) -> Table {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("intrinsics.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The values `op` gives the operating-point variables `names` of `Top.d`, in order.
    fn operating_point(names: &[&str]) -> Vec<TableCell> {
        let print = names.iter().map(|name| format!("Top.d.{name}")).collect();
        let table = IntrinsicRun::table(RequestOverrides { analysis: Some("op".into()), print, ..RequestOverrides::default() });
        table.rows.iter().map(|row| row[1].clone()).collect()
    }
}

#[test]
fn sm23_ac1_ddx_in_body_let_is_the_partial_at_the_iterate() {
    // SM-23 AC 1: `rate = ddx(current, v(a))` of the body is `3 v² / 2` at 2 V, 6, the value of the same `ddx` written in the
    // `analog` block
    assert_eq!(IntrinsicRun::operating_point(&["rate", "inline"]), [TableCell::Real(6.0), TableCell::Real(6.0)]);
}

#[test]
fn sm23_ac2_last_accepted_let_reads_ddx_outer_ddx_is_second() {
    // SM-23 AC 2: `curvature = ddx(rate, v(a))` is the second partial `3 v`, 6; `last_accepted` carries `carried`, which reads
    // `rate`, and the `analog` block integrates it (`ddt(q)`): the design elaborates and runs, and `carried` is `rate · v`
    // = 12 at the operating point and at every step of a transient where `v` holds
    assert_eq!(IntrinsicRun::operating_point(&["curvature", "carried"]), [TableCell::Real(6.0), TableCell::Real(12.0)]);
    let print = vec!["Top.d.carried".to_string(), "Top.d.curvature".to_string()];
    let table = IntrinsicRun::table(RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print, ..RequestOverrides::default() });
    assert_eq!(table.columns, ["time", "Top.d.carried", "Top.d.curvature"]);
    assert!(table.rows.len() > 1, "{table:?}");
    for row in &table.rows {
        assert_eq!((&row[1], &row[2]), (&TableCell::Real(12.0), &TableCell::Real(6.0)), "{row:?}");
    }
}

/// `held` is `1 + v(a)`, at or above 1 while the pulse on `a` runs from 0 to 1 V, and the current of `R` takes the root of
/// what `last_accepted` reads of it less a half: an iterate that read anything but the kept value (§14.15.6), the 0 of the
/// operating point among them, would be a `NaN` there.
const KEPT: &str = "use std::spice::source::{VoltageSource, pulse};
pub module Held(a: Electrical) {
    signal held: Tracked;
    signal seen: Electrical;
}
analog for Held {
    potential(held) +> 1.0 + v(a);
    let previous = last_accepted(held).unwrap_or(2.0);
    v(seen) +> previous;
    i(a) +> 1.0e-3 * (previous - 0.5).sqrt();
}
module Top() {
    signal a: Electrical;
    let v1 = VoltageSource(a, gnd) { dc: Some(0.0), waveform: pulse { v1: 0.0, v2: 1.0, td: 2.0e-9, tr: 1.0e-9, tf: 1.0e-9, pw: Some(3.0e-9), per: Some(1.0) } };
    let d = Held(a);
}
";

#[test]
fn every_iterate_of_a_transient_reads_the_kept_value_of_last_accepted() {
    // §14.15.6: at its time point n >= 1 the result is the value at the last solution of point n - 1, at the first iterate
    // of a step, of the stage inside a step and of the step after a corner as at any other
    let print = vec!["Top.d.seen".to_string(), "Top.d.held".to_string()];
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-8), max_step: Some(1e-9), print, ..RequestOverrides::default() };
    let table = IntrinsicRun::table_of(KEPT, overrides);
    assert!(table.rows.len() > 10, "{table:?}");
    let real = |cell: &TableCell| match cell {
        TableCell::Real(value) => *value,
        other => panic!("{other:?}"),
    };
    // the operating point reads `None`, the default
    assert_eq!(real(&table.rows[0][1]), 2.0, "{table:?}");
    // the first step reads the operating point, where `v(a)` is 0 (§14.15.6)
    assert_eq!(real(&table.rows[1][1]), 1.0, "{table:?}");
    for row in table.rows.iter().skip(1) {
        assert!((1.0..=2.0).contains(&real(&row[1])), "{row:?}");
    }
}

#[test]
fn sm23_ac3_fn_that_calls_ddx_gives_the_inline_value() {
    // SM-23 AC 3: `cube_rate(a)` calls `ddx` against a probe of the carrier it receives; read from a body `let` it is the
    // partial written inline, 6
    assert_eq!(IntrinsicRun::operating_point(&["through", "rate"]), [TableCell::Real(6.0), TableCell::Real(6.0)]);
}

/// What every design of the calls below shares: the source of 2 V and the functions, methods and structs that hold an analog
/// intrinsic. At 2 V `cube(a)` is 4 and `ddx(cube(a), v(a))` is 6.
const CALLEES: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
fn cube(a: Electrical) -> f64 { 0.5 * v(a) * v(a) * v(a) }
struct S { k: f64 }
impl S {
    fn rate(self, a: Electrical) -> f64 { self.k * ddx(cube(a), v(a)) }
    fn drive(self) -> f64 { ac_stim(self.k) }
    fn cap(self) { bound_step(self.k); }
    fn plain(self, a: Electrical) -> f64 { let u = self.k * cube(a); u }
}
fn scaled_rate(a: Electrical, g: f64) -> f64 { ddx(g * cube(a), v(a)) }
fn local_rate(a: Electrical, g: f64) -> f64 { let h = g * 2.0; let u = h * cube(a); ddx(u, v(a)) }
fn early_rate(a: Electrical, g: f64) -> f64 { if g > 100.0 { return 0.0; } ddx(cube(a), v(a)) }
fn run_early(a: Electrical) -> f64 { if v(a) > 1.0 { return ddx(cube(a), v(a)); } 1.0 }
fn struct_rate(s: S, a: Electrical) -> f64 { s.k * ddx(cube(a), v(a)) }
fn tuple_rate(t: (f64, f64), a: Electrical) -> f64 { t.0 * ddx(cube(a), v(a)) }
fn array_rate(t: [f64; 2], a: Electrical) -> f64 { t[1] * ddx(cube(a), v(a)) }
fn option_rate(t: Option<f64>, a: Electrical) -> f64 { let k = match t { Some(q) => q, None => 1.0 }; k * ddx(cube(a), v(a)) }
fn option_result(a: Electrical) -> Option<f64> { Some(ddx(cube(a), v(a))) }
fn loop_rate(a: Electrical) -> f64 { let n = 0.0; let s = 0.0; while n < v(a) { s += ddx(cube(a), v(a)); n += 1.0; } s }
fn option_plain(t: Option<f64>, a: Electrical) -> f64 { t.unwrap_or(1.0) * cube(a) }
fn stimulus(m: f64) -> f64 { ac_stim(m) }
fn option_stimulus(m: f64) -> Option<f64> { Some(ac_stim(m)) }
fn handed(f: fn(f64) -> f64, x: f64) -> f64 { f(x) }
";

/// The runs of a design over `CALLEES`.
struct CalleeRun;

impl CalleeRun {
    /// The outcome of a run of `items` after `CALLEES` under `overrides`, its top `Top`.
    fn run(items: &str, overrides: RequestOverrides) -> Result<Table, String> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("callees.msl");
        std::fs::write(&file, format!("{CALLEES}{items}")).expect("write");
        let project = Project::file(&file).map_err(Self::message)?;
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).map_err(Self::message)?;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).map_err(Self::message)?;
        session.run(&mut Ignore).map_err(Self::message)
    }

    /// What `failure` says: each diagnostic with its code, else its own words.
    fn message(failure: Failure) -> String {
        match failure {
            Failure::Diagnostics { found, .. } => found.iter().map(|d| format!("{}: {}", d.diagnostic.code, d.diagnostic.message)).collect::<Vec<_>>().join("\n"),
            other => other.to_string(),
        }
    }

    /// The reals `op` gives the paths `names`, in order.
    fn operating_point(items: &str, names: &[&str]) -> Vec<f64> {
        let print = names.iter().map(|name| (*name).to_string()).collect();
        let table = Self::run(items, RequestOverrides { analysis: Some("op".into()), print, ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{items}: {f}"));
        table.rows.iter().map(|row| Self::real(&row[1])).collect()
    }

    /// The real a cell holds.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, not {other:?}"),
        }
    }

    /// The number of steps of a transient of 100 us over a design whose `analog` block is `block`, under `items`.
    fn steps(items: &str, block: &str) -> usize {
        let design = format!("{items}pub module D(a: Electrical) {{ }}\nanalog for D {{ i(a) +> 1m * v(a); {block} }}\nmodule Top() {{ signal a: Electrical; let v1 = Vsource(a, gnd) {{ dc: 2.0 }}; let d = D(a); }}\n");
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-4), print: vec!["a".into()], ..RequestOverrides::default() };
        Self::run(&design, overrides).unwrap_or_else(|f| panic!("{design}: {f}")).rows.len()
    }
}

#[test]
fn sm23_a_function_that_differentiates_gives_its_value_from_a_body_let_and_from_analog() {
    // SM-23 AC 3 over the forms of a callee: an expression that reads a value parameter, locals, a struct, a tuple, an array,
    // an `Option`, a method's `self` and a loop, beside an early `return`, gives the partial written inline, read by the host
    // from a body `let` and computed in the `analog` block
    let design = "pub module D(a: Electrical, b: Electrical) {
    let s = S { k: 2.0 };
    let x1 = scaled_rate(a, 3.0);
    let x2 = local_rate(a, 3.0);
    let x3 = early_rate(a, 3.0);
    let x4 = early_rate(a, 200.0);
    let x5 = run_early(a);
    let x6 = s.rate(a);
    let x7 = struct_rate(S { k: 3.0 }, a);
    let x8 = tuple_rate((2.0, 9.0), a);
    let x9 = array_rate([9.0, 2.0], a);
    let x10 = option_rate(Some(2.0), a);
    let x11 = match option_result(a) { Some(q) => q, None => 0.0 };
    let x12 = loop_rate(a);
    let x13 = option_plain(Some(2.0), a);
    let x14 = s.plain(a);
    let closure = |x: f64| ddx(x * cube(a), v(a));
    let x15 = closure(3.0);
}
analog for D {
    let q = scaled_rate(a, 3.0);
    let r = local_rate(a, 3.0);
    let t = struct_rate(S { k: 5.0 }, a);
    let u = loop_rate(a);
    i(a) +> 1m * v(a);
    v(b) +> q + r + t + u;
}
module Top() { signal a: Electrical; signal b: Electrical; let v1 = Vsource(a, gnd) { dc: 2.0 }; let d = D(a, b); }
";
    let names = ["Top.d.x1", "Top.d.x2", "Top.d.x3", "Top.d.x4", "Top.d.x5", "Top.d.x6", "Top.d.x7", "Top.d.x8", "Top.d.x9", "Top.d.x10", "Top.d.x11", "Top.d.x12", "Top.d.x13", "Top.d.x14", "Top.d.x15", "b"];
    let expected = [18.0, 36.0, 6.0, 0.0, 6.0, 12.0, 18.0, 12.0, 12.0, 12.0, 6.0, 12.0, 8.0, 8.0, 18.0, 18.0 + 36.0 + 30.0 + 12.0];
    let found = CalleeRun::operating_point(design, &names);
    for ((name, found), expected) in names.iter().zip(found).zip(expected) {
        assert_eq!(found, expected, "{name}");
    }
}

#[test]
fn sm23_ac_stim_stands_in_a_body_let_a_function_a_method_and_a_closure() {
    // SM-23: each output is one form of `ac_stim`, of magnitude 2 (3 through the method, 4 handed to a function); a body `let`
    // the host reads holds its value at the operating point, 0 (§14.3.1)
    let design = "pub module D(o1: Electrical, o2: Electrical, o3: Electrical, o4: Electrical, o5: Electrical, o6: Electrical, o7: Electrical) {
    let s = ac_stim(2.0, 0.5);
    let unread = ac_stim(9.0);
    let shifted = 3.0 + stimulus(2.0);
    let m = S { k: 3.0 };
}
analog for D {
    let closure = |x: f64| ac_stim(x);
    v(o1) +> s;
    v(o2) +> stimulus(2.0);
    v(o3) +> m.drive();
    v(o4) +> closure(2.0);
    v(o5) +> handed(closure, 4.0);
    v(o6) +> match option_stimulus(2.0) { Some(q) => q, None => 0.0 };
    v(o7) +> ac_stim(2.0, phase: 0.5);
}
module Top() {
    signal o1: Electrical; signal o2: Electrical; signal o3: Electrical; signal o4: Electrical; signal o5: Electrical; signal o6: Electrical; signal o7: Electrical;
    let d = D(o1, o2, o3, o4, o5, o6, o7);
}
";
    let print: Vec<String> = (1..=7).map(|k| format!("o{k}")).collect();
    let overrides = RequestOverrides { analysis: Some("ac".into()), print, from: Some(1.0), to: Some(10.0), per_decade: Some(1), ..RequestOverrides::default() };
    let table = CalleeRun::run(design, overrides).unwrap_or_else(|f| panic!("{f}"));
    let magnitudes = [2.0, 2.0, 3.0, 2.0, 4.0, 2.0, 2.0];
    let radians: [f64; 7] = [0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5];
    assert!(!table.rows.is_empty());
    for row in &table.rows {
        for (output, (magnitude, phase)) in magnitudes.iter().zip(radians).enumerate() {
            let (found_magnitude, found_phase) = (CalleeRun::real(&row[1 + 2 * output]), CalleeRun::real(&row[2 + 2 * output]));
            assert!((found_magnitude - magnitude).abs() < 1e-12, "o{}: {row:?}", output + 1);
            assert!((found_phase - phase.to_degrees()).abs() < 1e-9, "o{}: {row:?}", output + 1);
        }
    }
    assert_eq!(CalleeRun::operating_point(design, &["Top.d.s", "Top.d.unread", "Top.d.shifted"]), [0.0, 0.0, 3.0]);
}

#[test]
fn sm23_bound_step_caps_the_step_from_a_function_a_method_and_a_closure() {
    // SM-23: a step of at most 100 ns over 100 us gives at least 1000 steps; the same design with the condition of the step false
    // takes far fewer, so the cap is the only source of them
    let helpers = "fn cap(dt: f64) { bound_step(dt); }\nfn carried(x: f64) -> f64 { bound_step(1.0e-7); x }\n\
        fn capped_above(x: f64, limit: f64) { if x > limit { bound_step(1.0e-7); } }\n";
    let free = CalleeRun::steps(helpers, "");
    assert!(free < 1000, "{free}");
    for block in [
        "cap(1.0e-7);",
        "i(a) +> 1p * carried(v(a));",
        "let m = S { k: 1.0e-7 }; m.cap();",
        "let step = |dt: f64| { bound_step(dt); dt }; i(a) +> step(1.0e-7);",
        "capped_above(v(a), 1.0);",
        "if v(a) > 1.0 { cap(1.0e-7); }",
    ] {
        let capped = CalleeRun::steps(helpers, block);
        assert!(capped >= 1000, "{block}: {capped}");
    }
    for block in ["capped_above(v(a), 3.0);", "if v(a) > 3.0 { cap(1.0e-7); }"] {
        assert_eq!(CalleeRun::steps(helpers, block), free, "{block}");
    }
}

#[test]
fn each_pass_of_a_counted_loop_adds_its_stimulus_and_caps_the_step() {
    // §14.2.1: 1 + 2 + 3 is the phasor of the sum; `Top` drives the node with it
    let design = "module D(o: Electrical) { count: i32 = 3; }
analog for D { let s = 0.0; for k in 0..count { s = s + ac_stim(1.0 + (k as f64)); } v(o) +> s; }
module Top() { signal o: Electrical; let d = D(o); }
";
    let overrides = RequestOverrides { analysis: Some("ac".into()), print: vec!["o".into()], from: Some(1.0), to: Some(1.0), per_decade: Some(1), ..RequestOverrides::default() };
    let table = CalleeRun::run(design, overrides).unwrap_or_else(|f| panic!("{f}"));
    assert!((CalleeRun::real(&table.rows[0][1]) - 6.0).abs() < 1e-12, "{:?}", table.rows);
    // the smallest of the three steps is 100 ns
    let capped = CalleeRun::steps("", "for k in 0..3 { bound_step(1.0e-7 * (1.0 + (k as f64))); }");
    assert!(capped >= 1000, "{capped}");
}

#[test]
fn a_step_bound_reads_every_value_of_the_environment_and_of_the_sources() {
    // §14.10: the step and the condition it stands under are computed by a function of their own, so each read stands in a site by itself.
    // Each step is 100 ns or less over the run of the test above; a noise source and a stimulus are 0 in a transient (§14.8, §14.3.1)
    let hiss = "let hiss = noise(1.0e-18);";
    for block in [
        "bound_step(1.0e-7 * (1.0 + hiss));",
        "bound_step(1.0e-7 * (1.0 + ac_stim(1.0)));",
        "bound_step(1.0e-7 * (1.0 + 0.0 * (now() + freq() + gmin())));",
        "bound_step(1.0e-7 * source_scale());",
        "bound_step(1.0e-7 * multiplicity().unwrap_or(1.0));",
        "if hiss < 1.0 { bound_step(1.0e-7); }",
        "if hiss + temperature().unwrap_or(300.0) > 1.0 { bound_step(1.0e-7); }",
        "if simparam(\"tuning\").is_none() { bound_step(1.0e-7); }",
    ] {
        let capped = CalleeRun::steps("", &format!("{hiss} {block}"));
        assert!(capped >= 1000, "{block}: {capped}");
    }
}

#[test]
fn sm23_a_function_that_holds_a_site_is_a_value() {
    // §14.2.1: a stimulus of magnitude 2 kept in a tuple and in an array, chosen by an `if` of the run, assigned, returned by a function
    // and handed to one that chooses it. The value chosen is 3 for the arm not taken, and `gain` captures 5 before it is assigned
    let design = "fn made(scale: f64) -> fn(f64) -> f64 { stimulus }
fn chosen_in<F: Fn(f64) -> f64>(first: F, x: f64) -> f64 { let run = first; run(x) }
pub module D(a: Electrical, o1: Electrical, o2: Electrical, o3: Electrical, o4: Electrical, o5: Electrical, o6: Electrical, o7: Electrical) { }
analog for D {
    v(a) +> 1.0;
    let held = (stimulus, 1.0);
    let kept = [stimulus, |x: f64| ac_stim(3.0 * x)];
    let chosen = if v(a) > 0.5 { |x: f64| ac_stim(x) } else { |x: f64| ac_stim(3.0) };
    let gain = 5.0;
    let assigned = |x: f64| x;
    if v(a) > 0.5 { assigned = |x: f64| ac_stim(gain * x); }
    gain = 7.0;
    v(o1) +> held.0(2.0);
    v(o2) +> kept[1](2.0);
    v(o3) +> chosen(2.0);
    v(o4) +> assigned(2.0);
    v(o5) +> (made(1.0))(2.0);
    v(o6) +> chosen_in(stimulus, 2.0);
    v(o7) +> kept[0](2.0) + gain * 0.0;
}
module Top() {
    signal a: Electrical; signal o1: Electrical; signal o2: Electrical; signal o3: Electrical; signal o4: Electrical; signal o5: Electrical; signal o6: Electrical; signal o7: Electrical;
    let d = D(a, o1, o2, o3, o4, o5, o6, o7);
}
";
    let print: Vec<String> = (1..=7).map(|k| format!("o{k}")).collect();
    let overrides = RequestOverrides { analysis: Some("ac".into()), print, from: Some(1.0), to: Some(10.0), per_decade: Some(1), ..RequestOverrides::default() };
    let table = CalleeRun::run(design, overrides).unwrap_or_else(|f| panic!("{f}"));
    assert!(!table.rows.is_empty());
    for row in &table.rows {
        for (output, magnitude) in [2.0, 6.0, 2.0, 10.0, 2.0, 2.0, 2.0].into_iter().enumerate() {
            assert!((CalleeRun::real(&row[1 + 2 * output]) - magnitude).abs() < 1e-12, "o{}: {row:?}", output + 1);
        }
    }
}

#[test]
fn a_closure_over_a_node_that_the_run_chooses_has_the_slope_of_the_arm_in_force() {
    // §3 rule 7, §14.2.3: `a` stands at 2 V under a stimulus of 1. The closure in force is 3 v(n), of slope 3, where the control is above
    // 1, and 0.5 v(n)^2 elsewhere, of slope v(n) = 2. `o3` is the one a function chooses and assigns, with the node it captured: v(a) v(n)
    // has the slope v(a) + v(n) = 4
    let design = "fn chosen(b: Electrical, c: f64) -> f64 { let g = if c > 1.0 { |n: Electrical| 3.0 * v(n) } else { |n: Electrical| 0.5 * v(n) * v(n) }; g(b) }
fn captured(b: Electrical, c: f64) -> f64 { let g = |n: Electrical| v(n); if c > 1.0 { g = |n: Electrical| v(b) * v(n); } g(b) }
pub module D(a: Electrical, c: Electrical, o1: Electrical, o2: Electrical, o3: Electrical) { }
analog for D { v(a) +> 2.0 + ac_stim(1.0); v(c) +> 5.0; v(o1) +> chosen(a, v(c)); v(o2) +> chosen(a, v(c) - 5.0); v(o3) +> captured(a, v(c)); }
module Top() { signal a: Electrical; signal c: Electrical; signal o1: Electrical; signal o2: Electrical; signal o3: Electrical; let d = D(a, c, o1, o2, o3); }
";
    let overrides = RequestOverrides { analysis: Some("ac".into()), print: vec!["o1".into(), "o2".into(), "o3".into()], from: Some(1.0), to: Some(10.0), per_decade: Some(1), ..RequestOverrides::default() };
    let table = CalleeRun::run(design, overrides).unwrap_or_else(|f| panic!("{f}"));
    assert!(!table.rows.is_empty());
    for row in &table.rows {
        for (output, magnitude) in [3.0, 2.0, 4.0].into_iter().enumerate() {
            assert!((CalleeRun::real(&row[1 + 2 * output]) - magnitude).abs() < 1e-12, "o{}: {row:?}", output + 1);
        }
    }
}

#[test]
fn sm23_a_function_value_that_holds_a_site_wraps_the_one_it_replaces() {
    // §14.2.1: `wrapped` captures the function `f` held before, so the stimulus is 1 + 2 = 3 of the magnitude given
    let design = "pub module D(o1: Electrical) { }
analog for D { let f = |x: f64| ac_stim(x); let before = f; f = |x: f64| before(x) + ac_stim(2.0 * x); v(o1) +> f(1.0); }
module Top() { signal o1: Electrical; let d = D(o1); }
";
    let overrides = RequestOverrides { analysis: Some("ac".into()), print: vec!["o1".into()], from: Some(1.0), to: Some(10.0), per_decade: Some(1), ..RequestOverrides::default() };
    let table = CalleeRun::run(design, overrides).unwrap_or_else(|f| panic!("{f}"));
    assert!(!table.rows.is_empty());
    for row in &table.rows {
        assert!((CalleeRun::real(&row[1]) - 3.0).abs() < 1e-12, "{row:?}");
    }
}

#[test]
fn sm23_a_function_that_holds_a_site_is_made_in_each_pass_of_a_loop_of_constant_count() {
    // §14.2.1, §11 rule 12: each pass wraps the function of the one before, so the stimulus is 1 + 2 + 3 = 6 of the magnitude given (by
    // hand), over constant bounds and over a param's
    for (param, bound) in [("", "4"), ("last: i32 = 4;", "last")] {
        let design = format!("pub module D(o1: Electrical) {{ {param} }}
analog for D {{ let sum = |x: f64| x; for k in 1..{bound} {{ let g = k as f64; let before = sum; sum = |x: f64| before(x) + ac_stim(g * x); }} v(o1) +> sum(1.0); }}
module Top() {{ signal o1: Electrical; let d = D(o1); }}
");
        let overrides = RequestOverrides { analysis: Some("ac".into()), print: vec!["o1".into()], from: Some(1.0), to: Some(10.0), per_decade: Some(1), ..RequestOverrides::default() };
        let table = CalleeRun::run(&design, overrides).unwrap_or_else(|f| panic!("{f}"));
        assert!(!table.rows.is_empty());
        for row in &table.rows {
            assert!((CalleeRun::real(&row[1]) - 6.0).abs() < 1e-12, "{bound}: {row:?}");
        }
    }
}

#[test]
fn sm23_a_function_that_holds_a_site_is_made_once_and_ends() {
    // §14.2.1: one that captures a value of each pass of a loop of the run is `E0416`, and one that calls itself through its value `E0126`
    let run = |items: &str, block: &str| {
        let design = format!("{items}pub module D(a: Electrical) {{ }}\nanalog for D {{ {block} i(a) +> 1m * v(a); }}\nmodule Top() {{ signal a: Electrical; let d = D(a); }}\n");
        CalleeRun::run(&design, RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() }).expect_err(block)
    };
    let looped = run("", "let f = |x: f64| x; let k = 0.0; while k < 3.0 { let g = k; f = |x: f64| ac_stim(x * g); k += 1.0; } i(a) +> f(1.0);");
    assert!(looped.contains("E0416"), "{looped}");
    let counted = run("", "let f = |x: f64| x; for k in 0..(v(a) as i32) { let g = k as f64; f = |x: f64| ac_stim(x * g); } i(a) +> f(1.0);");
    assert!(counted.contains("E0416"), "{counted}");
    let recursive = run("fn again(n: f64) -> f64 { let held = (again, 1.0); if n > 0.0 { held.0(n - 1.0) } else { ac_stim(1.0) } }\n", "i(a) +> again(v(a));");
    assert!(recursive.contains("E0126"), "{recursive}");
}

#[test]
fn the_passes_of_a_loop_of_the_run_cap_the_step_by_the_smallest_they_ask_for() {
    // §14.10.2: the steps are 300, 200 and 100 ns, in either order, so the cap is 100 ns; the count of passes is a value of the run
    // (`v(a)` is 2), so no pass is known at elaboration
    let helpers = "fn cap(dt: f64) { bound_step(dt); }\nfn capped_until(n: f64) { let k = 0.0; while true { k = k + 1.0; if k > n { return; } bound_step(1.0e-7 * k); } }\n";
    let free = CalleeRun::steps(helpers, "");
    for block in [
        "let k = 0.0; while k < v(a) + 1.0 { bound_step(1.0e-7 * (3.0 - k)); k = k + 1.0; }",
        "let k = 0.0; while k < v(a) + 1.0 { k = k + 1.0; cap(1.0e-7 * k); }",
        "for k in 0..(v(a) as i32) { bound_step(1.0e-7 * (1.0 + (k as f64))); }",
        "let k = 0.0; loop { k = k + 1.0; if k < 2.0 { continue; } bound_step(5.0e-8 * k); if k > v(a) { break; } }",
        "let k = 0.0; if v(a) > 1.0 { while k < v(a) { k = k + 1.0; bound_step(1.0e-7 * k); } }",
        "let k = 0.0; while k < v(a) { k = k + 1.0; let j = 0.0; while j < v(a) { j = j + 1.0; bound_step(1.0e-7 * k * j); } }",
        "capped_until(v(a));",
    ] {
        let capped = CalleeRun::steps(helpers, block);
        assert!((1000..2 * 1000).contains(&capped), "{block}: {capped}");
    }
    // no pass makes the call
    for block in ["let k = 0.0; while k < v(a) { k = k + 1.0; if k > 5.0 { bound_step(1.0e-7); } }", "for k in 0..(v(a) as i32 - 2) { bound_step(1.0e-7); }"] {
        assert_eq!(CalleeRun::steps(helpers, block), free, "{block}");
    }
}

#[test]
fn a_step_of_a_pass_that_is_no_bound_faults_whatever_the_other_passes_ask_for() {
    // §14.10: a step that is not finite and positive is `E0509`, the one of the second of three passes included
    for step in ["0.0", "-1.0e-7", "1.0 / 0.0"] {
        let design = format!("pub module D(a: Electrical) {{ }}\nanalog for D {{ i(a) +> 1m * v(a); let k = 0.0; while k < v(a) + 1.0 {{ k = k + 1.0; bound_step(if k == 2.0 {{ {step} }} else {{ 1.0e-7 }}); }} }}\nmodule Top() {{ signal a: Electrical; let v1 = Vsource(a, gnd) {{ dc: 2.0 }}; let d = D(a); }}\n");
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print: vec!["a".into()], ..RequestOverrides::default() };
        let refused = CalleeRun::run(&design, overrides).map(|_| ()).expect_err(step).to_string();
        assert!(refused.contains("E0509"), "{step}: {refused}");
    }
}

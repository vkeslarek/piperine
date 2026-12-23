//! A function where a site evaluates a value on its own, run (Appendix B.2.1, rows 15, 17 and 19): the tolerance of a
//! `cross`, the `td` and `max` of a `delay`, the tolerances of a `convolve`, written in place and given through a value input,
//! and a function of the solve in a delay's input. The generated design defines every function such a value calls, and
//! the run gives the values the function computes. A delay reads its history by the order it names, and a
//! convolution kernel whose step response is unbounded at lag 0 runs.
#![cfg(unix)]

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, ApiRecordField, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// One design of the tests: a ramp of 1 V/us on `p`, the items `items` and `Top`'s own lines.
struct RampDesign;

impl RampDesign {
    /// The items every design shares: the function of params and the ramp.
    const ITEMS: &'static str = "fn span(x: f64) -> f64 { x * 2.0 }\nmodule Ramp(p: Electrical) { }\nanalog for Ramp { v(p) +> 1e6 * now(); }\n";

    /// The `(time, field)` of every record of `stream` that a transient of 1 us over the design gives, `items` written after
    /// the shared ones and `top` the whole of `Top` and its blocks.
    fn records(items: &str, top: &str, stream: &str, field: &str) -> Vec<(f64, f64)> {
        let source = format!("{}{items}{top}", Self::ITEMS);
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("ramp.msl");
        std::fs::write(&file, &source).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(1e-6), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let kept = Rc::new(RefCell::new(Kept(Vec::new())));
        session.run(kept.clone()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let records = kept.borrow().0.clone();
        records
            .iter()
            .filter(|record| record.stream == stream)
            .map(|record| match record.fields.iter().find(|(name, _)| name == field) {
                Some((_, ApiRecordField::Real(value))) => (record.time, *value),
                other => panic!("{source}: a real `{field}`, found {other:?}"),
            })
            .collect()
    }
}

#[test]
fn a_cross_whose_tolerance_is_a_function_of_params_fires_at_the_crossing() {
    // row 17: `span(tol)` as the `ttol` of a `cross`, written in the head and given to a value input of `Det`: the design runs
    // and fires once, where the ramp crosses 0.5 V (500 ns), to the 2 ps the tolerance `span(1p)` allows
    let det = "module Det(a: Electrical, tt: f64) -> Event { signal over: Tracked; cross(potential(over), tt) }\nanalog for Det { potential(over) +> v(a) - 0.5; }\n";
    for head in ["cross(potential(over), span(tol))", "Det(p, span(tol))"] {
        let top = format!("module Top() {{ tol: f64 = 1p; signal p: Electrical; signal over: Tracked; let r = Ramp(p); }}\nanalog for Top {{ potential(over) +> v(p) - 0.5; }}\ndigital for Top {{ on {head} {{ emit(\"hit\", t: now()); }} }}\n");
        let hits = RampDesign::records(det, &top, "hit", "t");
        assert_eq!(hits.len(), 1, "{head}: {hits:?}");
        assert!((hits[0].1 - 500e-9).abs() <= 2e-12, "{head}: fired at {:e}", hits[0].1);
    }
}

/// A ramp of 1 V/ms on `a`, `b` driven by an expression of it, read at 1 ms.
struct DelayedRamp;

impl DelayedRamp {
    /// The functions of the designs: one of constants, one of the temperature, a pair of tolerances and one that varies.
    const ITEMS: &'static str = "fn span() -> f64 { 0.25m }\nfn warm() -> f64 { if temperature().unwrap_or(300.0) > 0.0 { 0.25m } else { 1m } }\n\
        fn rel() -> f64 { 1e-3 }\nfn abs() -> f64 { 1e-9 }\nfn twice(x: f64) -> f64 { 2.0 * x }\n\
        module Lag(x: f64, m: f64) -> f64 { signal held: Tracked; delay(potential(held), 0.5m, m) }\nanalog for Lag { potential(held) +> x; }\n\
        module Kernel(x: f64, r: f64) -> f64 { signal held: Tracked; convolve(potential(held), |lag| (lag - 0.25m).max(0.0), 1.0, |f| (1.0, 0.0), r, abs()) }\nanalog for Kernel { potential(held) +> x; }\n";

    /// `v(b)` at 1 ms, `b` driven by `value` over the ramp `v(a) = 1000 * now()`.
    fn at_one_millisecond(value: &str) -> f64 {
        Self::at_one_millisecond_over("v(a)", value)
    }

    /// `v(b)` at 1 ms, `b` driven by `value` over the ramp `v(a) = 1000 * now()` and over the signal `held` of `operand`.
    fn at_one_millisecond_over(operand: &str, value: &str) -> f64 {
        let top = format!("module Top() {{ signal a: Electrical; signal b: Electrical; signal held: Tracked; }}\nanalog for Top {{ v(a) +> 1000.0 * now(); potential(held) +> {operand}; v(b) +> {value}; }}\n");
        Self::run(&top, Vec::new())
    }

    /// `v(b)` at 1 ms of `Top` as `top` writes it (its nodes `a` and `b`, the ramp on `a`), with the host's `params` set.
    fn run(top: &str, params: Vec<(String, f64)>) -> f64 {
        let source = format!("{}{top}digital for Top {{ on at(1m) {{ emit(\"read\", b: v(b)); }} }}\n", Self::ITEMS);
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("look_back.msl");
        std::fs::write(&file, &source).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(1.1e-3), max_step: Some(1e-5), params, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let kept = Rc::new(RefCell::new(Kept(Vec::new())));
        session.run(kept.clone()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let records = kept.borrow().0.clone();
        let reads: Vec<f64> = records.iter().filter(|record| record.stream == "read").filter_map(|record| match record.fields.iter().find(|(name, _)| name == "b") {
            Some((_, ApiRecordField::Real(value))) => Some(*value),
            _ => None,
        }).collect();
        assert_eq!(reads.len(), 1, "{top}: {reads:?}");
        reads[0]
    }

    /// Asserts `v(b)` at 1 ms is `wanted`, for each of `values`.
    fn assert_reads(values: &[&str], wanted: f64) {
        for value in values {
            let found = Self::at_one_millisecond(value);
            assert!((found - wanted).abs() < 1e-9, "{value}: {found} at 1 ms, wanted {wanted}");
        }
    }
}

#[test]
fn a_delay_whose_bound_is_a_function_delays_by_it() {
    // row 15: a `max` of 0.25 ms beside a `td` of 0.5 ms limits the delay to 0.25 ms, so `b` at 1 ms is the ramp at 0.75 ms,
    // 0.75 V: written as a literal, as a function of constants, as a function of the temperature, given through a value
    // input; and the same functions as a `td` with no `max`
    DelayedRamp::assert_reads(
        &["delay(v(a), 0.5m, 0.25m)", "delay(v(a), 0.5m, span())", "delay(v(a), 0.5m, warm())", "Lag(v(a), span())", "Lag(v(a), warm())", "delay(v(a), span())", "delay(v(a), warm())"],
        0.75,
    );
}

#[test]
fn a_convolve_whose_tolerances_are_functions_runs() {
    // row 19: a kernel zero until 0.25 ms looks back 0.25 ms (0.75 V at 1 ms) with its tolerances written as literals, as
    // functions, and given through a value input
    DelayedRamp::assert_reads(
        &[
            "convolve(v(a), |lag| (lag - 0.25m).max(0.0), 1.0, |f| (1.0, 0.0), 1e-3, 1e-9)",
            "convolve(v(a), |lag| (lag - 0.25m).max(0.0), 1.0, |f| (1.0, 0.0), rel(), abs())",
            "Kernel(v(a), rel())",
        ],
        0.75,
    );
}

#[test]
fn a_function_inside_a_site_runs() {
    // a function of the solve inside what a site evaluates on its own (a delay's input), and a function of params as the
    // `td` of a `delay` beside the `max`: `twice(v(a))` 0.25 ms back is 1.5 V at 1 ms
    for value in ["delay(potential(held), 0.25m)", "delay(potential(held), span())"] {
        let found = DelayedRamp::at_one_millisecond_over("twice(v(a))", value);
        assert!((found - 1.5).abs() < 1e-9, "{value}: {found} at 1 ms, wanted 1.5");
    }
}

#[test]
fn a_host_set_of_a_param_a_delay_bound_reads_takes_effect() {
    // §13 rule 21, §23.1: a function of a param where a site reads a value once is computed by the run from the param's value,
    // never folded at elaboration, so a host `set` of the param takes effect: `twice(m)` as the `max` beside a `td` of 0.5 ms
    // looks back 0.25 ms (0.75 V) with the default `m` of 0.125 ms, and 0.125 ms (0.875 V) with `m` set to 62.5 us
    let top = "module Hold(a: Electrical, b: Electrical) { m: f64 = 0.125m; }\nanalog for Hold { v(b) +> delay(v(a), 0.5m, twice(m)); }\n\
        module Top() { signal a: Electrical; signal b: Electrical; let h = Hold(a, b); }\nanalog for Top { v(a) +> 1000.0 * now(); }\n";
    let held = DelayedRamp::run(top, Vec::new());
    assert!((held - 0.75).abs() < 1e-9, "the default m: {held}");
    let set = DelayedRamp::run(top, vec![("h.m".into(), 62.5e-6)]);
    assert!((set - 0.875).abs() < 1e-9, "m set to 62.5 us: {set}");
}

#[test]
fn sm25_ac4_delay_without_order_reads_as_before() {
    // SM-25 AC 4: a `delay` that leaves the order out, gives `None` or gives `Linear` reads the ramp 0.25 ms back, 0.75 V at
    // 1 ms, as `a_delay_whose_bound_is_a_function_delays_by_it` reads it with no order; the three read the same value, bit for bit
    let values = ["delay(v(a), 0.25m)", "delay(v(a), 0.25m, None, None)", "delay(v(a), 0.25m, None, Some(DelayInterpolation::Linear))"];
    let read: Vec<f64> = values.iter().map(|value| DelayedRamp::at_one_millisecond(value)).collect();
    assert!((read[0] - 0.75).abs() < 1e-9, "{read:?}");
    assert_eq!((read[0].to_bits(), read[0].to_bits()), (read[1].to_bits(), read[2].to_bits()), "{read:?}");
}

#[test]
fn a_quadratic_delay_reads_a_quadratic_input_back_in_a_run() {
    // SM-25 AC 2 in a run: `v(a)²` 0.25 ms back at 1 ms is 0.75² = 0.5625; the quadratic order reads it back to rounding from
    // accepted points 10 us apart at most, where the line is off by up to `h²/4` of the curvature, 5e-5; `Mixed` keeps the
    // quadratic, which never leaves the range of three points of a rising input
    for order in ["Quadratic", "Mixed"] {
        let found = DelayedRamp::at_one_millisecond_over("v(a) * v(a)", &format!("delay(potential(held), 0.25m, None, Some(DelayInterpolation::{order}))"));
        assert!((found - 0.5625).abs() < 1e-9, "{order}: {found} at 1 ms, wanted 0.5625");
    }
}

#[test]
fn sm26_ac1_kernel_with_unbounded_step_response_runs() {
    // SM-26 AC 1: the RC line's `h1'` kernel, `K(τ) = sqrt(4 cbyr τ / π)`, has the step response `K'` unbounded at lag 0 and
    // `steady = K'(∞) = 0`; written with a param `cbyr` of a model, it is accepted and runs; on the ramp of 1 V/ms, slope 1000,
    // it gives `1000 · K(1 ms)` at 1 ms
    let top = "module Line(a: Electrical, b: Electrical) { cbyr: f64 = 4.0; }\n\
        analog for Line { v(b) +> convolve(v(a), |lag| (4.0 * cbyr * lag / PI).sqrt(), 0.0, |f| { let w = PI * f * cbyr; (w.sqrt(), w.sqrt()) }); }\n\
        module Top() { signal a: Electrical; signal b: Electrical; let line = Line(a, b); }\nanalog for Top { v(a) +> 1000.0 * now(); }\n";
    let found = DelayedRamp::run(top, Vec::new());
    let wanted = 1000.0 * (4.0 * 4.0 * 1e-3 / std::f64::consts::PI).sqrt();
    assert!((found - wanted).abs() < 1e-9 * wanted, "{found} at 1 ms, wanted {wanted}");
}

#[test]
fn sm26_ac2_square_root_kernel_on_a_ramp_is_k_of_t() {
    // SM-26 AC 2: `K(τ) = 2 sqrt(τ / π)` convolves a ramp of slope 1 from the operating point (`v(a) / 1000`) into `K(t)`:
    // `2 sqrt(1 ms / π)` at 1 ms
    let found = DelayedRamp::at_one_millisecond_over("0.001 * v(a)", "convolve(potential(held), |lag| 2.0 * (lag / PI).sqrt(), 0.0, |f| ((PI * f).sqrt(), (PI * f).sqrt()))");
    let wanted = 2.0 * (1e-3 / std::f64::consts::PI).sqrt();
    assert!((found - wanted).abs() < 1e-9 * wanted, "{found} at 1 ms, wanted {wanted}");
}

/// A ramp of `v(a) = 1e6 t^2` read 0.23 ms back at 1 ms, in steps of 0.1 ms, where the orders of a delay give different
/// values: 0.595 between the accepted points by a line, 0.5929 = 0.77^2 by a parabola.
struct DelayedSquare;

impl DelayedSquare {
    /// `v(o)` at 1 ms of the module `L`, its `analog` block driving `o` with `value` over `v(a)`.
    fn at_one_millisecond(value: &str) -> f64 {
        let source = format!(
            "module L(a: Electrical, o: Electrical) {{ order: DelayInterpolation = DelayInterpolation::Quadratic; }}\nanalog for L {{ v(o) +> {value}; }}\n\
             module Top() {{ signal a: Electrical; signal o: Electrical; let q = L(a, o); }}\nanalog for Top {{ v(a) +> 1e6 * now() * now(); }}\n\
             digital for Top {{ on at(1m) {{ emit(\"read\", o: v(o)); }} }}\n"
        );
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("delayed.msl");
        std::fs::write(&file, &source).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(1e-3), max_step: Some(1e-4), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let kept = Rc::new(RefCell::new(Kept(Vec::new())));
        session.run(kept.clone()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let records = kept.borrow().0.clone();
        let read = records.iter().find(|record| record.stream == "read").expect("the record at 1 ms");
        match read.fields.iter().find(|(name, _)| name == "o") {
            Some((_, ApiRecordField::Real(value))) => *value,
            other => panic!("{source}: a real `o`, found {other:?}"),
        }
    }
}

#[test]
fn a_delay_reads_by_its_order_when_an_argument_before_it_is_left_out() {
    // §3.2: an argument left out in the middle leaves every later one in its place, positional, named or mixed, and a plain
    // variant is the `Some` of the `Option` order (§3.2.3)
    let quadratic = DelayedSquare::at_one_millisecond("delay(v(a), 0.23m, None, Some(DelayInterpolation::Quadratic))");
    assert!((quadratic - 0.5929).abs() < 1e-4, "{quadratic}");
    for value in [
        "delay(v(a), 0.23m, order: Some(DelayInterpolation::Quadratic))",
        "delay(v(a), 0.23m, order: DelayInterpolation::Quadratic)",
        "delay(v(a), 0.23m, order: order)",
        "delay(v(a), 0.23m, None, DelayInterpolation::Quadratic)",
        "delay(v(a), 0.23m, order: DelayInterpolation::Quadratic, max: 0.3m)",
        "delay(v(a), 0.23m, 0.3m, order: DelayInterpolation::Quadratic)",
        "delay(v(a), 0.23m, 0.3m, DelayInterpolation::Quadratic)",
    ] {
        assert_eq!(DelayedSquare::at_one_millisecond(value), quadratic, "{value}");
    }
    let linear = DelayedSquare::at_one_millisecond("delay(v(a), 0.23m)");
    assert!((linear - 0.595).abs() < 1e-3, "{linear}");
    for value in ["delay(v(a), 0.23m, order: None)", "delay(v(a), 0.23m, max: 0.3m)", "delay(v(a), 0.23m, order: DelayInterpolation::Linear)"] {
        assert_eq!(DelayedSquare::at_one_millisecond(value), linear, "{value}");
    }
}

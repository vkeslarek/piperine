//! The input of a site that reads what the code of a block computed, run (§14 rule 9, §14.2.3): the signal a `ddt`, a `delay`, a
//! `last_accepted`, a `convolve` or a `limit` reads holds what an arm, a loop that an exit leaves or a called function computed, and
//! the site stands in an arm; where the condition does not hold, the code raises no fault, repeats no effect and gives no state a
//! value that is not finite. A `ddx` of what the block computed is differentiated where it stands.
#![cfg(unix)]


use piperine_api::{Project, RecordField, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A ramp of 1 V/ms on `a`, and `b` driven by the `y` that a block computes from it: at 1 ms `v(a)` is 1 and the `ddt` of a
/// signal that holds `q * 1.0e-3` is the slope of `q` over `v(a)`.
struct RampedBlock;

impl RampedBlock {
    /// The functions the blocks call: a limiter that moves by half a volt at most, and a charge.
    const ITEMS: &'static str = "fn damp(new: f64, old: f64) -> f64 { if new > old + 0.5 { old + 0.5 } else if new < old - 0.5 { old - 0.5 } else { new } }\n\
        fn squared(x: f64) -> f64 { let y = x * x; y }\n";

    /// `v(b)` at 1 ms, `items` written before `Top` and `block` the code that computes `y`, over the signal `held` and the array of
    /// signals `parts` when it names them.
    fn at_one_millisecond(items: &str, block: &str) -> f64 {
        let held = if block.contains("held") { "signal held: Tracked; " } else { "" };
        let parts = if block.contains("parts") { "signal parts: [Tracked; 4]; " } else { "" };
        let source = format!(
            "{}{items}module Top() {{ signal a: Electrical; signal b: Electrical; {held}{parts}}}\nanalog for Top {{ v(a) +> 1000.0 * now(); {block} v(b) +> y; }}\n\
             digital for Top {{ on at(1m) {{ emit(\"read\", b: v(b)); }} }}\n",
            Self::ITEMS
        );
        Self::read_at_one_millisecond(&source)
    }

    /// The `b` that the design `source` reads at 1 ms.
    fn read_at_one_millisecond(source: &str) -> f64 {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("site_inputs.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(1.1e-3), max_step: Some(1e-5), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut kept = Kept(Vec::new());
        session.run(&mut kept).unwrap_or_else(|f| panic!("{source}: {f}"));
        let records = kept.0.clone();
        let reads: Vec<f64> = records.iter().filter(|record| record.stream == "read").filter_map(|record| match record.fields.iter().find(|(name, _)| name == "b") {
            Some((_, RecordField::Real(value))) => Some(*value),
            _ => None,
        }).collect();
        assert_eq!(reads.len(), 1, "{source}: {reads:?}");
        reads[0]
    }

    /// Asserts that each block of `cases` gives its value to `tolerance`, and names every one that does not.
    fn assert_gives(items: &str, cases: &[(&str, f64)], tolerance: f64) {
        let found: Vec<(&str, f64, f64)> = cases.iter().map(|(block, wanted)| (*block, Self::at_one_millisecond(items, block), *wanted)).collect();
        let wrong: Vec<_> = found.into_iter().filter(|(_, found, wanted)| (found - wanted).abs() > tolerance || found.is_nan()).collect();
        assert!(wrong.is_empty(), "(block, found, wanted): {wrong:#?}");
    }
}

#[test]
fn a_site_reads_the_local_of_the_arm_it_stands_in() {
    // the slope of `2 v(a)`, 0.25 ms back of it, the last value of a constant, a kernel that looks 0.25 ms back, and an arm of a `match`
    RampedBlock::assert_gives(
        "",
        &[
            ("let h = 0.0; if v(a) > 0.5 { let q = 2.0 * v(a); h = q * 1.0e-3; } potential(held) +> h; let y = 0.0; if v(a) > 0.5 { y = ddt(held); }", 2.0),
            ("let h = 0.0; if v(a) > 0.5 { let q = v(a); q = q * 2.0; q += v(a); h = q * 1.0e-3; } potential(held) +> h; let y = 0.0; if v(a) > 0.5 { y = ddt(held); }", 3.0),
            ("potential(held) +> if v(a) > 5.0 { 0.0 } else { let q = 2.0 * v(a); let r = q + v(a); r * 1.0e-3 }; let y = if v(a) > 5.0 { 0.0 } else { ddt(held) };", 3.0),
            ("let h = 0.0; if v(a) >= 0.0 { let q = 2.0 * v(a); h = q; } potential(held) +> h; let y = 0.0; if v(a) > 0.5 { y = delay(held, 0.25m); }", 1.5),
            ("let h = 0.0; if v(a) > 0.5 { let q = 3.0; h = q; } potential(held) +> h; let y = 0.0; if v(a) > 0.5 { y = last_accepted(held).unwrap_or(0.0); }", 3.0),
            ("let h = 0.0; if v(a) >= 0.0 { let q = 2.0 * v(a); h = q; } potential(held) +> h; let y = 0.0; if v(a) > 0.5 { y = convolve(held, |lag| (lag - 0.25m).max(0.0), 1.0, |f| (1.0, 0.0), 1e-3, 1e-9); }", 1.5),
            ("potential(held) +> match v(a) > 0.5 { true => { let q = 2.0 * v(a); q * 1.0e-3 }, false => 0.0 }; let y = match v(a) > 0.5 { true => ddt(held), false => 0.0 };", 2.0),
        ],
        1e-6,
    );
}

#[test]
fn a_convolution_in_an_arm_that_is_off_for_the_analysis_asks_for_no_kernel() {
    // §14 rule 9: with `k` zero the kernel, the gain and the response of the arm that is not taken are not finite, and none is asked for
    let source = "module Top() { k: f64 = 0.0; signal a: Electrical; signal b: Electrical; }\n\
        analog for Top { v(a) +> 1000.0 * now(); let y = if k > 0.5 { convolve(a, |lag| lag / k, 1.0 / k, |f| (1.0 / k, 0.0), 1e-3, 1e-9) } else { 2.0 * v(a) }; v(b) +> y; }\n\
        digital for Top { on at(1m) { emit(\"read\", b: v(b)); } }\n";
    let read = RampedBlock::read_at_one_millisecond(source);
    assert!((read - 2.0).abs() < 1e-6, "the arm that is taken: {read}");
}

#[test]
fn a_delay_reads_the_time_and_the_bound_the_block_computed() {
    // the time and the longest time of a delay are read where the block ends and have no partial: each `let` behind them
    // stays in the written block, outside an arm and in one, when it is an expression, and when it is the value of a call
    // that has a tangent
    RampedBlock::assert_gives(
        "",
        &[
            ("potential(held) +> 2.0 * v(a); let t = 0.25m * v(a); let y = delay_within(held, t, 0.5m);", 1.5),
            ("potential(held) +> 2.0 * v(a); let t = 0.25m * v(a); let y = delay_within(held, 1.0 * t, 0.5m);", 1.5),
            ("potential(held) +> 2.0 * v(a); let t = squared(v(a)) * 0.25m; let y = delay_within(held, t, 0.5m);", 1.5),
            ("potential(held) +> 2.0 * v(a); let t = 0.25m * v(a); let m = 0.5m; let y = 0.0; if v(a) > 0.5 { y = delay_within(held, t, m); }", 1.5),
            ("potential(held) +> 2.0 * v(a); let t = 0.125m; let y = delay(held, 2.0 * t);", 1.5),
        ],
        1e-6,
    );
}

#[test]
fn a_delay_in_an_arm_keeps_the_time_it_was_given() {
    // the time of a `delay` with no `max`, and its `max`, are fixed before the run whatever the arm reads (§14.6.2): under a
    // condition over the time, with a time that is a local of the arm, and with a time that moves below its `max`
    RampedBlock::assert_gives(
        "",
        &[
            ("potential(held) +> 2.0 * v(a); let y = if now() < 0.5m { 1.0 } else { delay(held, 0.25m) };", 1.5),
            ("potential(held) +> 2.0 * v(a); let y = 0.0; if v(a) > 0.5 { let t = 0.125m; y = delay(held, 2.0 * t); }", 1.5),
            ("potential(held) +> 2.0 * v(a); let y = 0.0; if v(a) > 0.5 { let t = 0.25m * v(a); y = delay_within(held, t, 0.5m); }", 1.5),
        ],
        1e-6,
    );
}

#[test]
fn a_filter_reads_the_local_its_placement_was_given() {
    // `1 / (1 + s tau)` behind a ramp of 1000 V/s is `1000 (t - tau)` once `exp(-t / tau)` is gone: 0.99 at 1 ms with tau = 10 us. The
    // input is a local of an arm, one assigned again after the placement, and one that holds a site
    let filter = "laplace_nd::<1, 2>(x) { num: [1.0], den: [1.0, 1.0e-5] }";
    RampedBlock::assert_gives(
        "",
        &[
            (format!("let y = 0.0; if now() >= 0.0 {{ let x = v(a); y = {filter}; }}").as_str(), 0.99),
            (format!("let y = 0.0; if v(a) > 0.5 {{ let x = v(a) * 2.0; y = {filter}; }}").as_str(), 1.98),
            (format!("let x = v(a); let y = {filter}; x = 5.0;").as_str(), 0.99),
        ],
        1e-3,
    );
}

#[test]
fn a_limiter_reads_a_body_let_that_is_a_limit() {
    // both limits give their inputs at the solution: 1 V, and twice that
    let design = "module Top() { signal a: Electrical; signal b: Electrical; signal held: Tracked; let rise = limit(a, |new, old| new.min(old + 0.4), 0.0); }\n\
        analog for Top { v(a) +> 1.0; potential(held) +> 2.0 * v(a); let x = limit(held, |new, old| new.min(old + rise), 0.0); v(b) +> x; }\n\
        digital for Top { on at(1m) { emit(\"read\", b: v(b)); } }\n";
    let read = RampedBlock::read_at_one_millisecond(design);
    assert!((read - 2.0).abs() < 1e-6, "{read}");
}

#[test]
fn a_site_in_a_loop_with_exits_reads_what_its_pass_computed() {
    // slopes 2, 4, 8 and 16 with no exit taken; the `break` before the third pass leaves 2 + 4; the `continue` skips the second
    RampedBlock::assert_gives(
        "",
        &[
            ("let w = v(a); let h = [0.0; 4]; for k in 0..4 { if w > 90.0 { break; } w = w * 2.0; h[k] = w * 1.0e-3; } for k in 0..4 { potential(parts[k]) +> h[k]; } let y = 0.0; for k in 0..4 { y += ddt(parts[k]); }", 30.0),
            ("let w = v(a); let h = [0.0; 4]; for k in 0..4 { if v(a) > 0.5 && k == 2 { break; } w = w * 2.0; h[k] = w * 1.0e-3; } for k in 0..4 { potential(parts[k]) +> h[k]; } let y = 0.0; for k in 0..4 { y += ddt(parts[k]); }", 6.0),
            ("let w = v(a); let h = [0.0; 4]; for k in 0..3 { w = w * 2.0; if v(a) > 0.5 && k == 1 { continue; } h[k] = w * 1.0e-3; } for k in 0..4 { potential(parts[k]) +> h[k]; } let y = 0.0; for k in 0..4 { y += ddt(parts[k]); }", 10.0),
            ("let w = v(a); for k in 0..4 { if v(a) > 0.5 && k == 2 { break; } w = w * 2.0; } potential(held) +> w * 1.0e-3; let y = ddt(held);", 4.0),
        ],
        1e-6,
    );
}

#[test]
fn a_site_in_a_called_function_reads_its_locals() {
    // a `fn` admits a `ddx` and no instance (§14.2.1): `d (g v^2) / dv = 2 g` at 1 V, in a function called twice, in one that returns
    // early, in one that calls another and under a condition
    RampedBlock::assert_gives(
        "fn slope(a: Electrical, g: f64) -> f64 { let q = g * v(a); ddx(q * v(a), v(a)) }\n\
         fn early(a: Electrical, g: f64) -> f64 { let q = g * v(a); if q > 1.5 { return ddx(q * v(a), v(a)); } 0.0 }\n\
         fn both(a: Electrical) -> f64 { let r = 1.0; slope(a, r) + slope(a, 2.0 * r) }\n",
        &[
            ("let y = slope(a, 2.0) + slope(a, 3.0);", 10.0),
            ("let y = early(a, 2.0);", 4.0),
            ("let y = both(a);", 6.0),
            ("let y = 0.0; if v(a) > 0.5 { let h = 2.0 * v(a); y = h * both(a); }", 12.0),
            ("let q = 0.0; if v(a) > 0.5 { let h = slope(a, 1.0); q = h * 1.0e-3; } potential(held) +> q; let y = 0.0; if v(a) > 0.5 { y = ddt(held); }", 2.0),
        ],
        1e-6,
    );
}

#[test]
fn code_an_arm_that_is_off_computes_for_a_site_raises_no_fault() {
    // each arm is off for the whole run, and computes something that ends a run: a division of integers by zero, an index out of range,
    // an `unwrap` of nothing, a `panic`
    RampedBlock::assert_gives(
        "fn checked(x: f64) -> f64 { if x < 5.0 { panic(\"below\"); } x }\n",
        &[
            ("let n = if v(a) > 10.0 { 1 } else { 0 }; let h = 0.0; if n > 0 { let m = 10 / n; h = (m as f64) * v(a); } potential(held) +> h; let y = 4.0; if n > 0 { y = ddt(held); }", 4.0),
            ("let table = [1.0, 2.0]; let n: usize = if v(a) > 10.0 { 1 } else { 7 }; let h = 0.0; if n < 2 { let m = table[n]; h = m * v(a); } potential(held) +> h; let y = 4.0; if n < 2 { y = ddt(held); }", 4.0),
            ("let some: Option<f64> = if v(a) > 10.0 { Some(1.0) } else { None }; let h = 0.0; if v(a) > 10.0 { let m = some.unwrap(); h = m * v(a); } potential(held) +> h; let y = 4.0; if v(a) > 10.0 { y = ddt(held); }", 4.0),
            ("let h = 0.0; if v(a) > 10.0 { let m = checked(v(a)); h = m * 1.0e-3; } potential(held) +> h; let y = 4.0; if v(a) > 10.0 { y = ddt(held); }", 4.0),
        ],
        1e-9,
    );
}

#[test]
fn a_value_an_arm_that_is_off_cannot_compute_reaches_no_state() {
    // a power of a negative number while the arm is off, then a true charge: `d (v - 0.4)^1.5 / dv = 1.5 sqrt(0.6)` at 1 V;
    // an overflow in an arm that stays off leaves the run alone
    RampedBlock::assert_gives(
        "",
        &[
            ("let h = 0.0; if v(a) > 0.5 { let r = (v(a) - 0.4).powf(1.5); h = r * 1.0e-3; } potential(held) +> h; let y = 0.0; if v(a) > 0.5 { y = ddt(held); }", 1.5 * 0.6_f64.sqrt()),
            ("let h = 0.0; if v(a) > 5.0 { let r = (v(a) * 1.0e300) * 1.0e300; h = r; } potential(held) +> h; let y = 4.0; if v(a) > 5.0 { y = ddt(held); }", 4.0),
            ("let h = 0.0; if v(a) > 5.0 { let r = (v(a) - 5.0).ln(); h = r; } potential(held) +> h; let y = 4.0; if v(a) > 5.0 { y = delay(held, 0.25m); }", 4.0),
        ],
        1e-4,
    );
}

#[test]
fn a_limit_in_both_arms_reads_a_local_of_its_arm() {
    // the form of `bsim1.msl`: the signal and the limiter of each guarded `limit` read a local of its arm
    let input = "potential(held) +> if v(a) > 0.0 { let half = v(a) * 0.5; half * 2.0 } else { let mirrored = -v(a); mirrored };";
    let limited = format!("{input} let y = if v(a) > 0.0 {{ limit(held, |new, old| {{ let step = 0.5; damp(new, old) * (step + 0.5) }}, 0.0) }} \
                   else {{ -limit(held, |new, old| {{ let step = 0.5; damp(new, old) * (step + 0.5) }}, 0.0) }};");
    let assigned = format!("{input} let y = 0.0; if v(a) > 0.0 {{ y = limit(held, |new, old| damp(new, old), 0.0); }} else {{ y = -limit(held, |new, old| damp(new, old), 0.0); }}");
    RampedBlock::assert_gives("", &[(limited.as_str(), 1.0), (assigned.as_str(), 1.0)], 1e-6);
}

#[test]
fn a_ddt_of_a_value_that_depends_on_a_limit_and_a_ddx_of_a_function_run() {
    // the forms of `diode.msl`: a charge over the limited voltage, and the `ddx` of a function only the `ddx` calls
    RampedBlock::assert_gives(
        "fn nested(x: f64) -> f64 { squared(x) * x }\n",
        &[
            ("let vd = limit(a, |new, old| damp(new, old), 0.0); let q = 2.0 * vd; potential(held) +> q * 1.0e-3; let y = ddt(held);", 2.0),
            ("let vd = limit(a, |new, old| damp(new, old), 0.0); let h = 0.0; if v(a) > 0.5 { let q = 2.0 * vd; h = q * 1.0e-3; } potential(held) +> h; let y = 0.0; if v(a) > 0.5 { y = ddt(held); }", 2.0),
            ("let y = ddx(squared(v(a)), v(a));", 2.0),
            ("let q = nested(v(a)); let y = ddx(q, v(a));", 3.0),
            ("let vd = limit(a, |new, old| damp(new, old), 0.0); let q = nested(vd); let y = ddx(q, v(a));", 3.0),
        ],
        1e-6,
    );
}

#[test]
fn a_ddx_through_a_chosen_closure_and_a_recursion_is_the_derivative() {
    // the closure an `if` chose is dispatched where it is called, with an argument that moves; a recursive function has a recursive
    // tangent (§14.2.3)
    RampedBlock::assert_gives(
        "fn power(x: f64, n: u32) -> f64 { if n == 0 { 1.0 } else { x * power(x, n - 1) } }\n",
        &[
            ("let k = 3.0; let f = if v(a) > 0.5 { |z: f64| z * k } else { |z: f64| z * z }; let y = ddx(f(v(a) * v(a)), v(a));", 6.0),
            ("let k = 3.0; let f = if v(a) > 5.0 { |z: f64| z * k } else { |z: f64| z * z }; let y = ddx(f(v(a) * v(a)), v(a));", 4.0),
            ("let y = ddx(power(v(a), 4), v(a));", 4.0),
        ],
        1e-6,
    );
}

#[test]
fn a_signal_that_reads_itself_through_last_accepted_is_read_in_both_arms() {
    // the running maximum of `v(a)`, first read in each arm of a choice (§14.15.3)
    // at 1 ms it is 1, and the last accepted one is no more
    let peak = "module Peak(a: Electrical) -> f64 {\n    signal top: Tracked;\n    let read = if v(a) > 0.25 { potential(top) } else { potential(top) * 2.0 };\n    read\n}\nanalog for Peak { potential(top) +> last_accepted(top).unwrap_or(0.0).max(v(a)); }\n";
    RampedBlock::assert_gives(peak, &[("let y = Peak(a);", 1.0)], 1e-6);
}

#[test]
fn a_compound_assignment_a_site_of_its_arm_reads_takes_its_operands_in_order() {
    // `y op= value` is `y = y op value`, its left operand first (§1.5.12, §1.5.18): at 1 ms `y` is 4 `v(a)`, twice so in the loop, and
    // `h[0]` is 2 `v(a)`²; the slope of `v(a)` is 1 per ms
    RampedBlock::assert_gives(
        "",
        &[
            ("let y = v(a); let z = 0.0; if v(a) > -1.0 { y += { y *= 3.0; y }; z = y; y = ddt(held); } potential(held) +> 1.0e-3 * z;", 4.0),
            ("let y = v(a); let z = 0.0; if v(a) > -1.0 { for i in 0..2 { y += { y *= 3.0; y }; } z = y; y = ddt(held); } potential(held) +> 1.0e-3 * z;", 16.0),
            ("let y = v(a); if v(a) > -1.0 { let h = [v(a), 1.0]; let m = v(a); h[{ m = 2.0 * v(a); 0 }] *= m; y = limit(a, |new, old| new, 0.0) * 0.0 + h[0]; }", 2.0),
        ],
        1e-6,
    );
}

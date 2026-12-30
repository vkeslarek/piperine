//! Where the call of a site stands in an `analog` block (Part IV §11 rule 12, §14 rules 3a and 5): one a loop of the run repeats is refused by
//! name (`E0416`), but a `bound_step`, whose passes ask for one cap (§14.10.2); one written
//! in a closure called through its value is `P0001` (GAPS L122), and a body `let` the closure or the loop reads is bound outside it.

use piperine_ir::{DependencyTarget, HistoryOperator, Statement};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The designs of the tests: `M` over the node `a` a source holds.
struct SiteDesign;

impl SiteDesign {
    /// A call of `convolve` on the node of `M`.
    const CONVOLVE: &'static str = "convolve(a, |t: f64| t, 1.0, |f: f64| (1.0, 0.0))";

    /// Loops whose trip count is not known at elaboration, `CALL` standing for a call each pass makes.
    const UNCOUNTED: [&'static str; 3] = ["while n < 2 { n = n + 1; CALL }", "loop { n = n + 1; if n < 3 { continue; } CALL break; }", "for k in 0..(v(a) as i32) { n = n + 1; CALL }"];

    /// `M` with the body `lets` and the `analog` block `block`, after the functions `items`.
    fn source(items: &str, lets: &str, block: &str) -> String {
        format!("{items}\nmodule M(a: Electrical, o: Electrical) {{ {lets} }}\nanalog for M {{ {block} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M(a, o); }}\nanalog for Top {{ v(a) +> 1.0; }}")
    }

    /// Asserts that `source` is refused with one diagnostic of `code` whose message names `form`.
    fn assert_refused(source: &str, code: &str, form: &str) {
        let found = SourceElaboration::run(source, "Top").map(|_| ()).expect_err(source);
        let messages: Vec<&str> = found.iter().map(|found| found.diagnostic.message.as_str()).collect();
        assert_eq!(SourceElaboration::codes(&found), [code], "{source}: {messages:?}");
        assert!(messages[0].contains(&format!("`{form}`")), "{source}: {messages:?}");
    }
}

#[test]
fn a_site_in_the_condition_of_a_loop_of_the_run_is_refused_by_name() {
    for (call, form) in [("delay(a, 1n)", "delay"), (SiteDesign::CONVOLVE, "convolve"), ("limit(a, |new, old| new)", "limit")] {
        SiteDesign::assert_refused(&SiteDesign::source("", "", &format!("let n = 0; while n < 2 && {call} > 0.5 {{ n = n + 1; }}")), "E0416", form);
    }
    // in a function the condition calls
    SiteDesign::assert_refused(&SiteDesign::source("fn late(x: Electrical) -> f64 { delay(x, 1n) }", "", "let n = 0; while n < 2 && late(a) > 0.5 { n = n + 1; }"), "E0416", "delay");
    SiteDesign::assert_refused(&SiteDesign::source("", "", "let n = 0; while n < 2 && ac_stim(1.0) < 0.5 { n = n + 1; }"), "E0416", "ac_stim");
}

#[test]
fn a_stimulus_in_a_loop_of_no_known_count_is_refused_and_a_step_bound_there_is_one_cap() {
    // §11 rule 12 names `ac_stim` (re-pinned from `P0001`, question 58) and not `bound_step`: the calls of the passes are one site after
    // the loop, reached where a pass made one
    for looped in SiteDesign::UNCOUNTED {
        let block = |call: &str| SiteDesign::source("", "", &format!("let n = 0; let s = 0.0; {} i(o) +> s + v(o);", looped.replace("CALL", call)));
        SiteDesign::assert_refused(&block("s = s + ac_stim(1.0);"), "E0416", "ac_stim");
        for call in ["bound_step(1n);", "if n > 1 { bound_step(1n * (n as f64)); }"] {
            let ir = SourceElaboration::ir(&block(call), "Top");
            let body = ir.bodies().find(|body| body.name().starts_with('M')).expect("the body M");
            let guards: Vec<bool> = body.analog().expect("a block").iter().filter_map(|statement| match ir.statement(*statement) {
                Statement::BoundStep { when, .. } => Some(when.is_some()),
                _ => None,
            }).collect();
            assert_eq!(guards, [true], "{looped}, {call}: {ir}");
        }
    }
}

#[test]
fn a_loop_of_known_count_has_a_stimulus_and_a_step_bound_for_each_pass() {
    let source = SiteDesign::source("", "count: i32 = 3;", "let s = 0.0; for k in 0..count { s = s + ac_stim(1.0); bound_step(1n); } i(o) +> s + v(o);");
    let ir = SourceElaboration::ir(&source, "Top");
    let body = ir.bodies().find(|body| body.name().starts_with('M')).expect("the body M");
    assert_eq!(body.stimuli().len(), 3, "{ir}");
    // the sites themselves: the text of the IR names each one again in its arenas
    let bounds = body.targets().into_iter().filter(|target| matches!(target, DependencyTarget::BoundStep(_)));
    assert_eq!(bounds.collect::<Vec<_>>(), [0, 1, 2].map(DependencyTarget::BoundStep), "{ir}");
}

#[test]
fn the_bounds_of_a_loop_hold_a_site() {
    // the bounds are read once, before the first pass, whatever the count of passes; the passes write a local a second site reads
    for block in ["let s = 0.0; for k in 0..(delay(a, 1n) as i32) { s = s + 1.0; } i(o) +> s + v(o);", "let s = 0.0; if v(a) > 0.0 { for k in 0..(delay(a, 1n) as i32) { s = s + 1.0; } i(o) +> delay_within(a, 1n * s, 9n) + v(o); }"] {
        SourceElaboration::ir(&SiteDesign::source("", "", block), "Top");
    }
}

#[test]
fn a_site_written_in_a_limiter_is_refused_by_name() {
    for (call, form) in [("delay(a, 1n)", "delay"), (SiteDesign::CONVOLVE, "convolve"), ("limit(o, |x, y| x)", "limit"), ("ac_stim(1.0)", "ac_stim")] {
        SiteDesign::assert_refused(&SiteDesign::source("", "", &format!("i(o) +> limit(a, |new, old| new + 0.0 * {call});")), "P0001", form);
    }
    SiteDesign::assert_refused(&SiteDesign::source("", "", "i(o) +> limit(a, |new, old| { bound_step(1n); new });"), "P0001", "bound_step");
}

#[test]
fn a_limiter_reads_a_body_let_that_holds_a_site() {
    // §1.5.14: a closure holds what a name held where the closure is made, so the site is of the block
    let through = "fn late(x: Electrical) -> f64 { delay(x, 1n) }";
    for held in ["delay(a, 1n)", SiteDesign::CONVOLVE, "limit(o, |x, y| x)", "ac_stim(1.0)", "noise(1.0e-18)", "late(a)"] {
        let ir = SourceElaboration::ir(&SiteDesign::source(through, &format!("let held = {held};"), "i(o) +> v(o) + limit(a, |new, old| if new > old + 1.0 + held { old + 1.0 + held } else { new });"), "Top");
        assert!(ir.to_string().contains("let held ="), "{held}: {ir}");
    }
}

#[test]
fn a_loop_of_the_run_reads_a_body_let_that_holds_a_site() {
    // §14.7.2a: the result is a named value, which every pass reads: one site, bound ahead of the loop
    let loops = [
        "while s < 2.0 { s = s + 1.0 + held; }",
        "while s < 2.0 && held < 3.0 { s = s + 1.0; }",
        "loop { s = s + 1.0; if s > 2.0 { s = s + held; break; } }",
        "for x in [1.0, 2.0] { if x > 1.0 { s = s + x * held; } }",
        "s = [1.0, 2.0].iter().map(|x| if x > 1.0 { x * held } else { x }).sum();",
        "while s < 2.0 { let t = 0.0; while t < 2.0 { t = t + 1.0 + twice; } s = s + t; }",
        "if v(a) > 0.0 { while s < 2.0 { s = s + 1.0 + held; } }",
    ];
    for held in ["limit(a, |x, y| x)", "ac_stim(1.0)", "delay(a, 1n)"] {
        for looped in loops {
            let source = SiteDesign::source("", &format!("let held = {held}; let twice = 2.0 * held;"), &format!("let s = 0.0; {looped} i(o) +> s + v(o);"));
            let text = SourceElaboration::ir(&source, "Top").to_string();
            assert_eq!(text.matches("let held =").count(), 1, "{held}, {looped}: {text}");
        }
    }
}

#[test]
fn a_site_a_loop_of_the_run_may_not_evaluate_ahead_of_it_is_refused_by_name() {
    // a value that can fault runs only where a pass reads it
    let held = "let held = { let k = v(a) as i32; [1.0, 2.0][k] * limit(a, |x, y| x) };";
    let source = SiteDesign::source("", held, "let s = 0.0; while s < v(a) { s = s + 1.0 + held; } i(o) +> s + v(o);");
    SiteDesign::assert_refused(&source, "E0416", "limit");
    let found = SourceElaboration::run(&source, "Top").map(|_| ()).expect_err("a value that can fault");
    assert!(found[0].diagnostic.message.contains("is read inside a loop"), "{}", found[0].diagnostic.message);
}

/// How many sites each kind of state has in the body `M` of `source`: `limit`, `ac_stim`, `delay`, `convolve`, noise sources and `ddt`.
struct SiteCounts;

impl SiteCounts {
    fn of(source: &str) -> [usize; 6] {
        let ir = SourceElaboration::ir(source, "Top");
        let body = ir.bodies().find(|body| body.name() == "M").expect("the body M");
        let history = |operator| body.history_sites().of(operator).len();
        [body.limits().len(), body.stimuli().len(), history(HistoryOperator::Delay), history(HistoryOperator::Convolution), body.noise_sources().len(), history(HistoryOperator::Derivative)]
    }
}

#[test]
fn a_body_let_that_keeps_a_state_is_one_site_however_many_arms_read_it() {
    // §14.7.2a: "The result is a named value. It may be read by any number of expressions, and every read is the same value"; "equal
    // calls are one site". The `let` is written outside every arm, so the arms that read it make no site of their own.
    let arms = "let s = 0.0; if v(a) > 0.0 { s = held; } else if v(a) < -1.0 { s = 2.0 * held; } else { s = -held; } if v(o) > 0.0 { s = s + held; } i(o) +> s;";
    let through = "let s = 0.0; if v(a) > 0.0 { s = twice; } else { s = once + twice; } if v(o) > 0.0 { s = s + once; } i(o) +> s;";
    let kept = [("limit(a, |x, y| x)", 0), ("ac_stim(1.0)", 1), ("delay(a, 1n)", 2), (SiteDesign::CONVOLVE, 3), ("noise(1.0e-18)", 4), ("ddt(a)", 5)];
    for (held, kind) in kept {
        for (lets, block) in [(format!("let held = {held};"), arms), (format!("let held = {held}; let once = 2.0 * held; let twice = once + held;"), through)] {
            let mut expected = [0; 6];
            expected[kind] = 1;
            assert_eq!(SiteCounts::of(&SiteDesign::source("", &lets, block)), expected, "{lets} {block}");
        }
    }
}

#[test]
fn a_body_let_of_two_guarded_limits_read_in_arms_is_two_sites() {
    // the arms written in the `let` keep each their condition; the arms that read the `let` add none
    let lets = "let held = if v(a) >= 0.0 { limit(a, |x, y| x) } else { -limit(o, |x, y| x) };";
    let block = "let s = 0.0; if v(a) > 1.0 { s = held; } else { s = -held; } if v(o) > 0.0 { s = s + held; } i(o) +> s;";
    let ir = SourceElaboration::ir(&SiteDesign::source("", lets, block), "Top");
    let body = ir.bodies().find(|body| body.name() == "M").expect("the body M");
    let guarded: Vec<bool> = body.limits().iter().map(|site| site.enabled.is_some()).collect();
    assert_eq!(guarded, [true, true], "{ir}");
}

#[test]
fn a_body_let_that_keeps_a_state_and_is_never_read_makes_no_site() {
    assert_eq!(SiteCounts::of(&SiteDesign::source("", "let held = limit(a, |x, y| x);", "i(o) +> v(o);")), [0; 6]);
}

#[test]
fn a_body_let_that_keeps_a_state_is_one_site_beside_a_loop_and_an_early_return() {
    let pick = "fn pick(x: f64, held: f64) -> f64 { if x > 0.0 { return held; } 2.0 * held }";
    for block in [
        "let s = 0.0; for k in 0..3 { if v(a) > k as f64 { s = s + held; } } i(o) +> s;",
        "let s = 0.0; let n = 0; while n < 2 { n = n + 1; if v(a) > 0.0 { s = s + held; } } i(o) +> s + held;",
        "let s = 0.0; if v(a) > 0.0 { s = pick(v(o), held); } else { s = pick(held, held); } i(o) +> s + held;",
    ] {
        assert_eq!(SiteCounts::of(&SiteDesign::source(pick, "let held = limit(a, |x, y| x);", block)), [1, 0, 0, 0, 0, 0], "{block}");
    }
}

#[test]
fn a_body_let_that_calls_a_function_with_a_match_in_it_is_still_one_site() {
    // a variant read inside a called function, or inside a `match` of the value itself, stands under its test wherever the value
    // is computed: neither makes the `let` one that faults, so the limits that read it are not copied into the arms
    let arms = "let s = 0.0; if v(a) > 0.0 { s = held; } else if v(a) < -1.0 { s = 2.0 * held; } else { s = -held; } i(o) +> s;";
    for scale in ["Some(v(o)).unwrap_or(1.0)", "match Some(v(o)) { Some(x) => x, None => 1.0 }"] {
        let lets = format!("let scale = {scale}; let held = scale * limit(a, |x, y| x);");
        assert_eq!(SiteCounts::of(&SiteDesign::source("", &lets, arms)), [1, 0, 0, 0, 0, 0], "{lets}");
    }
}

#[test]
fn a_delay_time_passed_as_a_let_in_an_arm_of_the_solution_is_refused_by_name() {
    let module = "module Late(x: f64, k: f64) -> f64 { signal y: Electrical; delay(y, k) } analog for Late { v(y) +> x; }";
    let block = |arm: &str| SiteDesign::source(module, "", &format!("let r = 0.0; let q = 1.0e-6; if {arm} {{ r = Late(v(a), q); }} i(o) +> r + v(o);"));
    let found = SourceElaboration::run(&block("v(a) > 0.8"), "Top").map(|_| ()).expect_err("V39");
    assert_eq!(SourceElaboration::codes(&found), ["P0001"]);
    assert!(found[0].diagnostic.message.contains("(GAPS V39)"), "{}", found[0].diagnostic.message);
    // an arm the analysis fixes gates nothing the time reads
    SourceElaboration::ir(&block("1.0 > 0.8"), "Top");
    // a module placed outside any arm may delay in an arm of its own by a `let` it was given
    let arm = "module Late(x: f64, k: f64) -> f64 { signal y: Electrical; if x > 0.3 { delay(y, k) } else { 0.0 } } analog for Late { v(y) +> x; }";
    SourceElaboration::ir(&SiteDesign::source(arm, "", "let q = 1.0e-6; i(o) +> Late(v(a), q) + v(o);"), "Top");
}

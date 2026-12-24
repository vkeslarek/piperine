//! A `limit` whose carrier has a value that reads another `limit` (Part V §18 rule 3, ABI §6.2): the derivative goes through both, so the operating
//! point and the small-signal response are those of the device with no limit. The device draws
//! `i(d) = 100u · v(g) + 1m · (v(g) - v(g, d))` against 1 kΩ, so `v(d)` moves with `v(g)` by exactly `-0.05`: a slope that
//! lost its way through the first limit would give 0.45. A small-signal source in the input of a `limit` (Part V §18 rule 7,
//! ABI §6.3) reaches the output through the limit, and through a chain of two, by hand values.

use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The runs of a common-source stage whose device reads the controls its text binds.
struct LimitChains;

impl LimitChains {
    /// The magnitude (or, at an operating point, the value) of `v(d)` where the device binds `vgs` and `vds` by `controls`.
    fn drain(controls: &str, analysis: &str) -> f64 {
        let signals = LimitChains::signals(controls);
        let source = format!(
            "fn half(new: f64, old: f64) -> f64 {{ if new > old + 0.5 {{ old + 0.5 }} else {{ new }} }}
module Src(p: Electrical, n: Electrical) {{ dc: f64 = 0.0; ac: f64 = 0.0; }}
analog for Src {{ v(p, n) +> dc + ac_stim(ac, 0.0); }}
module Load(p: Electrical, n: Electrical) {{}}
analog for Load {{ i(p, n) +> v(p, n) / 1000.0; }}
module T(d: Electrical, g: Electrical, s: Electrical) {{ {signals} }}
analog for T {{ {controls} i(d, s) +> 1e-4 * vgs + 1e-3 * vds; }}
module Top() {{ signal d: Electrical; signal g: Electrical; signal vdd: Electrical;
    let vd = Src {{ dc: 3.0 }}(vdd, gnd); let r = Load(vdd, d); let vg = Src {{ dc: 1.0, ac: 1.0 }}(g, gnd); let t = T(d, g, gnd); }}
"
        );
        let frequencies = if analysis == "ac" { Some(10.0) } else { None };
        let overrides =
            RequestOverrides { analysis: Some(analysis.into()), top: Some("Top".into()), print: vec!["d".into()], from: frequencies, to: frequencies, per_decade: frequencies.map(|_| 1), ..RequestOverrides::default() };
        LimitChains::first_value(&source, &overrides)
    }

    /// The declarations of the signals `text` drives: a limit reads a carrier, so what the next one limits is the value of a signal.
    fn signals(text: &str) -> String {
        ["first", "second"].into_iter().filter(|name| text.contains(&format!("potential({name})"))).map(|name| format!("signal {name}: Tracked; ")).collect()
    }

    /// The second column of the first row a run of `source` with `overrides` prints.
    fn first_value(source: &str, overrides: &RequestOverrides) -> f64 {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("limit_chains.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let spec = project.request(None, overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{source}: {f}"));
        match &table.rows[0][1] {
            TableCell::Real(value) => *value,
            other => panic!("{other:?} in {:?}", table.columns),
        }
    }
}

/// The runs of a stage whose limits hold small-signal sources in their inputs: `v(o)` is the value its text gives, at
/// `v(x)` = 1 V.
struct LimitedSources;

impl LimitedSources {
    /// The first value of `analysis` (`ac`: the magnitude of `v(o)`; `noise`: its spectral density in V/√Hz) at 10 Hz, where
    /// the stage binds `level` by `text`.
    fn output(text: &str, analysis: &str) -> f64 {
        let signals = LimitChains::signals(text);
        let source = format!(
            "fn half(new: f64, old: f64) -> f64 {{ if new > old + 0.5 {{ old + 0.5 }} else {{ new }} }}
module Src(p: Electrical, n: Electrical) {{}}
analog for Src {{ v(p, n) +> 1.0; }}
module Stage(o: Electrical, x: Electrical) {{ {signals} }}
analog for Stage {{ {text} i(o, gnd) +> v(o); i(gnd, o) +> level; }}
module Top() {{ signal x: Electrical; signal o: Electrical; let s = Src(x, gnd); let t = Stage(o, x); }}
"
        );
        let mut overrides =
            RequestOverrides { analysis: Some(analysis.into()), top: Some("Top".into()), from: Some(10.0), to: Some(10.0), per_decade: Some(1), ..RequestOverrides::default() };
        if analysis == "noise" {
            overrides.output = Some("o".into());
        } else {
            overrides.print = vec!["o".into()];
        }
        LimitChains::first_value(&source, &overrides)
    }

    /// Asserts that `v(o)` of the stage `text` is `expected` in `analysis`, to 12 digits.
    fn assert_output(text: &str, analysis: &str, expected: f64) {
        let value = LimitedSources::output(text, analysis);
        assert!((value - expected).abs() <= 1e-12 * expected, "{text}: {analysis} gives {value:e}, by hand {expected:e}");
    }
}

#[test]
fn a_limit_that_reads_another_keeps_the_slope_through_both() {
    let chains = [
        "let vgs = v(g, s); let vds = vgs - v(g, d);",
        "let vgs = limit(g, half, 1.0, b: s); potential(first) +> vgs - v(g, d); let vds = limit(first, half, 0.1);",
        "let vgs = limit(g, half, 1.0, b: s); let vgd = limit(g, half, 0.1, b: d); potential(first) +> vgs - vgd; let vds = limit(first, half, 0.1);",
        "potential(first) +> limit(g, half, 1.0, b: s); let vgs = limit(first, half, 0.2); potential(second) +> vgs - v(g, d); let vds = limit(second, half, 0.1);",
    ];
    for controls in chains {
        let (gain, point) = (LimitChains::drain(controls, "ac"), LimitChains::drain(controls, "op"));
        assert!((gain - 0.05).abs() < 1e-12, "{controls}: the gain is {gain}");
        assert!((point - 1.45).abs() < 1e-5, "{controls}: the operating point is {point}");
    }
}

#[test]
fn a_limiter_steps_by_what_a_body_let_with_a_site_holds() {
    // §14 rule 5: the limiter reads the `let` as the block does; whatever it moves by, the limit converges to v(x) = 3
    for step in ["delay(x, 1n)", "noise(4.0e-18)", "ac_stim(1.0)", "limit(x, half, 1.0)"] {
        let source = format!(
            "fn half(new: f64, old: f64) -> f64 {{ if new > old + 0.5 {{ old + 0.5 }} else {{ new }} }}
module Stage(o: Electrical, x: Electrical) {{ let step = {step}; }}
analog for Stage {{ i(o) +> v(o); i(gnd, o) +> limit(x, |new, old| if new > old + 0.25 + step {{ old + 0.25 + step }} else {{ new }}, 0.0); }}
module Top() {{ signal x: Electrical; signal o: Electrical; let t = Stage(o, x); }}
analog for Top {{ v(x) +> 3.0; }}
"
        );
        let value = LimitChains::first_value(&source, &RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec!["o".into()], ..RequestOverrides::default() });
        assert!((value - 3.0).abs() < 1e-9, "{step}: {value}");
    }
}

#[test]
fn each_pass_of_a_loop_reads_the_limit_a_body_let_holds() {
    // §14.7.2a: the limit converges to v(x) = 1, and each of the passes adds that value
    let passes = [("while n < 3.0 { n = n + 1.0; s = s + held; }", 3.0), ("while n < 3.0 && held > 0.5 { n = n + 1.0; s = s + 2.0 * held; }", 6.0), ("for k in [2.0, 5.0] { if k > n { s = s + k * held; } }", 7.0)];
    for (looped, wanted) in passes {
        let source = format!(
            "fn half(new: f64, old: f64) -> f64 {{ if new > old + 0.5 {{ old + 0.5 }} else {{ new }} }}
module Stage(o: Electrical, x: Electrical) {{ let held = limit(x, half, 0.0); }}
analog for Stage {{ let n = 0.0; let s = 0.0; {looped} i(o) +> v(o); i(gnd, o) +> s; }}
module Top() {{ signal x: Electrical; signal o: Electrical; let t = Stage(o, x); }}
analog for Top {{ v(x) +> 1.0; }}
"
        );
        let value = LimitChains::first_value(&source, &RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec!["o".into()], ..RequestOverrides::default() });
        assert!((value - wanted).abs() < 1e-9, "{looped}: {value}, by hand {wanted}");
    }
}

#[test]
fn a_stimulus_in_the_input_of_a_limit_reaches_the_output() {
    // §18 rule 7: the limit is its input in the sweep, so the phasor 1 is multiplied by what the output does with it
    LimitedSources::assert_output("potential(first) +> v(x) + ac_stim(1.0); let level = limit(first, half, 1.0);", "ac", 1.0);
    LimitedSources::assert_output("potential(first) +> v(x) + 2.0 * ac_stim(1.0); let b = limit(first, half, 1.0); let level = 3.0 * b;", "ac", 6.0);
}

#[test]
fn a_noise_source_in_the_input_of_a_limit_reaches_the_output() {
    // the density 4e-18 is 2 nV/√Hz
    LimitedSources::assert_output("potential(first) +> v(x) + noise(4.0e-18, \"white\"); let b = limit(first, half, 1.0); let level = 3.0 * b;", "noise", 6e-9);
    // read inside the limit and beside it, it is one source: the two paths add as amplitudes, 3·(1 + 1)·2 nV
    LimitedSources::assert_output("let n = noise(4.0e-18, \"white\"); potential(first) +> v(x) + n; let b = limit(first, half, 1.0); let level = 3.0 * (b + n);", "noise", 12e-9);
}

#[test]
fn a_source_in_the_first_limit_of_a_chain_reaches_the_output_through_both() {
    // at v(x) = 1 the second input a·a moves with a by 2: the phasor 1 gives 3·2, the 2 nV/√Hz give 3·2·2 nV
    let chain = "potential(first) +> v(x) + ac_stim(1.0) + noise(4.0e-18, \"white\"); let a = limit(first, half, 1.0); potential(second) +> a * a; let b = limit(second, half, 1.0); let level = 3.0 * b;";
    LimitedSources::assert_output(chain, "ac", 6.0);
    LimitedSources::assert_output(chain, "noise", 12e-9);
}

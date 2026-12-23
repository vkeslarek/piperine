//! A `limit` under a condition whose input reads the result of another `limit` (§14.7.2a, §14.7.4): the forms the
//! `vdmos`, `hisim_hv1`, `hisim_hv2` and `soi3` models write, run to their operating point. Limiting changes the path and
//! never the answer, so every limited voltage converges to the voltage it limits.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The bench: a device of each of three forms, `gs` and `ds` driven on `og` and `od`, with the gate at 2 V and the drain
/// at 3 V (the forward arm) or at -3 V (the reverse arm).
struct GuardedLimits;

impl GuardedLimits {
    /// The reverse arm that limits `raw_gs - gd` through a closure that negates the limiter (`vdmos`).
    const CLOSURE: &'static str = "let gd = limit(raw_gd, |new, old| damp(new, old), 0.0); let ds = limit(raw_gs - gd, |new, old| -damp(-new, -old), 0.0); (gd + ds, ds)";

    /// The reverse arm that negates the limited `gd - raw_gs` (`hisim_hv1`, `soi3`).
    const NEGATED: &'static str = "let gd = limit(raw_gd, |new, old| damp(new, old), 0.0); let ds = -limit(gd - raw_gs, |new, old| damp(new, old), 0.0); (gd + ds, ds)";

    /// The `analog` block of a form whose reverse arm is `reverse`, its voltages `let`s of the arm.
    fn bound(reverse: &str) -> String {
        format!(
            "let (gs, ds) = if raw_ds >= 0.0 {{ let gs = limit(raw_gs, |new, old| damp(new, old), 0.0); let ds = limit(gs - raw_gd, |new, old| damp(new, old), 0.0); (gs, ds) }} else {{ {reverse} }};"
        )
    }

    /// The `analog` block whose voltages are assigned in the arms (`hisim_hv2`).
    fn assigned() -> String {
        "let gs = 0.0; let ds = 0.0;\n\
         if raw_ds >= 0.0 { gs = limit(raw_gs, |new, old| damp(new, old), 0.0); ds = limit(gs - raw_gd, |new, old| damp(new, old), 0.0); } \
         else { let gd = limit(raw_gd, |new, old| damp(new, old), 0.0); ds = -limit(-(raw_gs - gd), |new, old| damp(new, old), 0.0); gs = ds + gd; }"
            .to_string()
    }

    /// The design whose device has the block `voltages`, its drain held at `drain`.
    fn source(voltages: &str, drain: f64) -> String {
        format!(
            "fn damp(new: f64, old: f64) -> f64 {{ if new > old + 0.5 {{ old + 0.5 }} else if new < old - 0.5 {{ old - 0.5 }} else {{ new }} }}
pub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}
analog for Vsource {{ v(p, n) +> dc; }}
pub module M(d: Electrical, g: Electrical, og: Electrical, od: Electrical) {{ }}
analog for M {{
    let raw_gs = v(g);
    let raw_ds = v(d);
    let raw_gd = raw_gs - raw_ds;
    {voltages}
    i(og) +> (v(og) - gs) * 1e-3;
    i(od) +> (v(od) - ds) * 1e-3;
}}
module Top() {{
    signal d: Electrical;
    signal g: Electrical;
    signal og: Electrical;
    signal od: Electrical;
    let drain = Vsource(d, gnd) {{ dc: {drain:?} }};
    let gate = Vsource(g, gnd) {{ dc: 2.0 }};
    let m = M(d, g, og, od);
}}
"
        )
    }

    /// `og` and `od` of the operating point of `source`.
    fn operating_point(source: &str) -> [f64; 2] {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, source).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["og".to_string(), "od".to_string()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let table: Table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
        [0, 1].map(|row| match &table.rows[row][1] {
            TableCell::Real(value) => *value,
            other => panic!("not a real: {other:?}"),
        })
    }

    /// Both arms of the form `voltages` converge to `gs` = 2 V and `ds` = the drain's voltage.
    fn assert_converges(voltages: &str) {
        for drain in [3.0, -3.0] {
            let [gs, ds] = Self::operating_point(&Self::source(voltages, drain));
            assert!((gs - 2.0).abs() <= 1e-6, "gs {gs} at a drain of {drain}: {voltages}");
            assert!((ds - drain).abs() <= 1e-6, "ds {ds} at a drain of {drain}: {voltages}");
        }
    }
}

#[test]
fn a_guarded_limit_reads_an_earlier_limit_through_a_closure_limiter() {
    GuardedLimits::assert_converges(&GuardedLimits::bound(GuardedLimits::CLOSURE));
}

#[test]
fn a_guarded_limit_reads_an_earlier_limit_and_is_negated() {
    GuardedLimits::assert_converges(&GuardedLimits::bound(GuardedLimits::NEGATED));
}

#[test]
fn a_guarded_limit_reads_an_earlier_limit_assigned_in_its_arm() {
    GuardedLimits::assert_converges(&GuardedLimits::assigned());
}

#[test]
fn a_named_function_limits_as_the_closure_that_calls_it() {
    // T763, §14.7.1: `f` is a function or a closure; here each `limit` of the guarded arms names `damp`
    GuardedLimits::assert_converges(&GuardedLimits::bound(GuardedLimits::NEGATED).replace("|new, old| damp(new, old)", "damp"));
}

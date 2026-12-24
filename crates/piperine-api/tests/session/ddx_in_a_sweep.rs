//! `ddx` in a small-signal sweep (Part V §16.2, the `ddx` row and rule 5; Part IV §11.1.4): it is part of the equations the sweep
//! linearizes, so its value responds. At 0.5 V on every terminal, `i = ddx(g v, v) v` with `g = 1 + w²` has the slope
//! `g + 2 w v` = 1.75 when `w` and `v` move together, and a charge written `ddx(energy, v)` has its capacitance.


use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The runs of a device between a 0.5 V source with a unit stimulus and ground.
struct SweptDerivative;

impl SweptDerivative {
    /// [`Self::current`] of a device whose current is the `ddt` of a carrier of `charge`.
    fn charged(charge: &str) -> f64 {
        SweptDerivative::current("signal q: Tracked;", &format!("potential(q) +> {charge}; i(p, gnd) +> ddt(q);"))
    }

    /// The magnitude of the source's current at 1 kHz where the device declares `items` and contributes `contribution`.
    fn current(items: &str, contribution: &str) -> f64 {
        let source = format!(
            "module Src(p: Electrical, n: Electrical) {{}}
analog for Src {{ v(p, n) +> 0.5 + ac_stim(1.0, 0.0); }}
module D(p: Electrical, w: Electrical) {{ {items} }}
analog for D {{ {contribution} i(w, gnd) +> 0.0; }}
module Top() {{ signal a: Electrical; let s = Src(a, gnd); let d = D(a, a); }}
"
        );
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("ddx_in_a_sweep.msl");
        std::fs::write(&file, &source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides {
            analysis: Some("ac".into()),
            top: Some("Top".into()),
            print: vec!["i(s)".into()],
            from: Some(1e3),
            to: Some(1e3),
            per_decade: Some(1),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{source}: {f}"));
        match &table.rows[0][1] {
            TableCell::Real(value) => *value,
            other => panic!("{other:?} in {:?}", table.columns),
        }
    }
}

#[test]
fn a_ddx_value_responds_in_a_sweep() {
    let slope = SweptDerivative::current("", "let g = 1.0 + v(w, gnd) * v(w, gnd); i(p, gnd) +> ddx(g * v(p, gnd), v(p, gnd)) * v(p, gnd);");
    assert!((slope - 1.75).abs() < 1e-12, "g + 2 w v is 1.75, found {slope}");
}

#[test]
fn a_charge_written_as_a_ddx_has_its_capacitance_in_a_sweep() {
    let omega = 2.0 * std::f64::consts::PI * 1e3;
    let charge = SweptDerivative::charged("2e-6 * v(p, gnd)");
    let energy = SweptDerivative::charged("ddx(1e-6 * v(p, gnd) * v(p, gnd), v(p, gnd))");
    assert!((charge - omega * 2e-6).abs() < 1e-12 * charge, "the plain capacitor: {charge}");
    assert!((energy - charge).abs() < 1e-12 * charge, "the energy form gives {energy}, the charge {charge}");
}

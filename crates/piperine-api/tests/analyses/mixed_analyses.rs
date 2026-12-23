//! Analyses of a design with a digital part (U8): `ac` linearizes with the discrete state its operating point found
//! (§11.1, §16.1 rule 4), and a `dc` sweep that passes a threshold changes state at the point past it (§16.1 rule 2).
//! Every expected value is computed from the circuit the source writes.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A low-pass whose resistor the discrete state chooses, 1 kOhm when the input's level is above 0.5 V and 10 kOhm
/// otherwise, and a comparator with hysteresis at 0.6 V and 0.4 V that drives 3.3 V.
const SOURCE: &str = "\
module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; mag: f64 = 0.0; }
analog for Vsource { v(p, n) +> dc + ac_stim(mag); }

module Selected(a: Electrical, y: Electrical) { signal fast: Bit = false; signal over: Tracked; c: f64 = 1.5915494309189535n; }
digital for Selected { on above(over) { fast <- true; } }
analog for Selected {
    potential(over) +> v(a) - 0.5;
    i(a, y) +> if fast { v(a, y) / 1000.0 } else { v(a, y) / 10000.0 };
    i(y) +> c * ddt(y);
}

module Schmitt(a: Electrical, y: Electrical) { signal high: Bit = false; signal over: Tracked; signal under: Tracked; }
digital for Schmitt {
    on above(over) { high <- true; }
    on above(under) { high <- false; }
}
analog for Schmitt {
    potential(over) +> v(a) - 0.6;
    potential(under) +> 0.4 - v(a);
    v(y) +> if high { 3.3 } else { 0.0 };
}

module Filter() {
    signal vin: Electrical;
    signal filtered: Electrical;
    let v1 = Vsource(vin, gnd) { dc: 1.0, mag: 1.0 };
    let low_pass = Selected(vin, filtered);
}

module Compare() {
    signal vin: Electrical;
    signal y: Electrical;
    let v1 = Vsource(vin, gnd) { dc: 0.0 };
    let schmitt = Schmitt(vin, y);
}
";

/// The runs of [`SOURCE`].
struct MixedAnalysis;

impl MixedAnalysis {
    /// The table of `top` under `overrides`.
    fn run(top: &str, overrides: RequestOverrides) -> Table {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("mixed.msl");
        std::fs::write(&file, SOURCE).expect("write the model");
        let overrides = RequestOverrides { top: Some(top.into()), ..overrides };
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The real of `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// Holds the low-pass, swept from 1 kHz to 10 MHz with its input at `dc` volts, to the response of one pole at
    /// `corner` hertz: `1 / sqrt(1 + (f / corner)^2)` and `-atan(f / corner)`.
    fn assert_one_pole(dc: f64, corner: f64) {
        let overrides = RequestOverrides {
            analysis: Some("ac".into()),
            from: Some(1e3),
            to: Some(1e7),
            per_decade: Some(10),
            params: vec![("v1.dc".into(), dc)],
            print: vec!["filtered".into()],
            ..RequestOverrides::default()
        };
        let table = MixedAnalysis::run("Filter", overrides);
        assert_eq!(table.columns, ["freq", "mag(Filter.filtered)", "phase(Filter.filtered)"]);
        assert_eq!(table.rows.len(), 41);
        for row in &table.rows {
            let ratio = MixedAnalysis::real(&row[0]) / corner;
            let (magnitude, phase) = (1.0 / (1.0 + ratio * ratio).sqrt(), -ratio.atan() * 180.0 / PI);
            assert!((MixedAnalysis::real(&row[1]) - magnitude).abs() <= 1e-6, "{row:?}: magnitude {magnitude}");
            assert!((MixedAnalysis::real(&row[2]) - phase).abs() <= 1e-2, "{row:?}: phase {phase}");
        }
    }
}

#[test]
fn proof02_ac4_ac_runs_design_digital_part_dc_sweep() {
    // With C = 1 / (2 pi 1 kOhm 100 kHz) the corner is 100 kHz when the reaction has chosen 1 kOhm (input at 1 V,
    // above 0.5 V) and 10 kHz when the state keeps its initial value and 10 kOhm (input at 0 V).
    MixedAnalysis::assert_one_pole(1.0, 100e3);
    MixedAnalysis::assert_one_pole(0.0, 10e3);
    // the sweep 0, 0.25, 0.5, 0.75, 1 V passes 0.6 V between 0.5 and 0.75, so the output is 3.3 V from 0.75 on
    let overrides = RequestOverrides {
        analysis: Some("dc".into()),
        sweep: Some("Compare.v1.dc".into()),
        from: Some(0.0),
        to: Some(1.0),
        step: Some(0.25),
        print: vec!["y".into()],
        ..RequestOverrides::default()
    };
    let table = MixedAnalysis::run("Compare", overrides);
    assert_eq!(table.columns, ["Compare.v1.dc", "Compare.y"]);
    let outputs: Vec<f64> = table.rows.iter().map(|row| MixedAnalysis::real(&row[1])).collect();
    assert_eq!(outputs.len(), 5, "{table:?}");
    for (output, expected) in outputs.iter().zip([0.0, 0.0, 0.0, 3.3, 3.3]) {
        assert!((output - expected).abs() <= 1e-9, "{outputs:?}");
    }
}

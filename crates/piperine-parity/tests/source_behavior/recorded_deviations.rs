//! The small-signal values of the library where a recorded deviation of ngspice-47 leaves its twin without a reference
//! (`.specs/features/spice-models/deviations.md`, HFET-1, MESA-3 and NOISE-1): held to a value derived without ngspice's small-signal
//! load, and shown to be apart from the number ngspice prints.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// A twin of the `mesfet` family whose matrix cell records a deviation.
struct RecordedTwin {
    /// Its file below `tests/spice/mesfet`.
    file: &'static str,
    /// Its module.
    top: &'static str,
}

impl RecordedTwin {
    /// The value of `node`, the first column after the axis, in the first row of a run of `analysis` with `param` set.
    fn first(&self, node: &str, analysis: &str, frequency: Option<f64>, param: Option<(&str, f64)>) -> f64 {
        let project = ApiProject::file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/mesfet").join(self.file)).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some(analysis.into()), top: Some(self.top.into()), print: vec![node.into()], from: frequency, to: frequency, per_decade: frequency.map(|_| 1), reltol: Some(1e-9), params: param.map(|(path, value)| (path.to_string(), value)).into_iter().collect(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
        match &table.rows[0][1] {
            TableCell::Real(value) => *value,
            other => panic!("{other:?} in {:?}", table.columns),
        }
    }

    /// Asserts that the magnitude of `node` at `frequency` is `wanted` under the contract of the twin's cell, and that
    /// `ngspice`, the number of the ledger, is not.
    fn assert_response(&self, node: &str, frequency: f64, wanted: f64, ngspice: f64) {
        let found = self.first(node, "ac", Some(frequency), None);
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new(self.file, node, Coordinate::Frequency(frequency)), wanted, found);
        assert!(!ToleranceContract::AC_MAGNITUDE.holds(ngspice, found), "{}: ngspice's {ngspice} holds: the deviation is gone", self.file);
    }
}

#[test]
fn the_gate_response_of_hfet1_is_the_slope_of_its_operating_points() {
    // HFET-1: the capacitances add nothing at 1 kHz; the drive moves by 0.1 mV about its 0.4 V
    let twin = RecordedTwin { file: "hfet1/ac_nhfet.msl", top: "AcNhfet" };
    let at = |drive: f64| twin.first("g", "op", None, Some(("AcNhfet.vg.dc", drive)));
    let slope = (at(0.4 + 1e-4) - at(0.4 - 1e-4)) / 2e-4;
    twin.assert_response("g", 1e3, slope, 0.922107);
}

#[test]
fn the_gain_of_mesa_takes_every_term_at_the_lambda_of_the_frequency() {
    // MESA-3: ngspice-47 with `lambda` set to lambda(1 kHz) = 0.0478373 and no `lambdahf`, its supply moved to the same drain voltage
    RecordedTwin { file: "mesa/ac_level2.msl", top: "AcLevel2" }.assert_response("d", 1e3, 1.662177, 1.655162);
    // the same at 3.16227766 MHz, in the move from `lambda` to `lambdahf`: lambda 0.0910147
    RecordedTwin { file: "mesa/ac_level3.msl", top: "AcLevel3" }.assert_response("d", 3.16227766e6, 0.27779486, 0.27733143);
}

#[test]
fn the_input_noise_total_refers_each_density_by_its_own_gain() {
    // NOISE-1: the power-law integral of ngspice-47's own 13 per-source densities of `deck_noise_scale`, each divided by the gain
    // of its frequency; ngspice prints 5.398254e-5, the previous density divided by the gain of the present frequency
    let project = ApiProject::file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bipolar/vbic/deck_noise_scale.msl")).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides {
        analysis: Some("noise".into()),
        top: Some("DeckNoiseScale".into()),
        output: Some("vout".into()),
        input: Some("v2".into()),
        from: Some(1e3),
        to: Some(1e8),
        per_decade: Some(25),
        ..RequestOverrides::default()
    };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
    let found = session.noise_report().and_then(|report| report.input_total).expect("a noise run with an input has its total");
    let point = Point::new("deck_noise_scale", "inoise_total", Coordinate::Band(1e3, 1e8));
    ToleranceContract::NOISE.assert(&point, 5.2472653e-5, found);
    assert!(!ToleranceContract::NOISE.holds(5.398254e-5, found), "ngspice's total holds: the deviation is gone");
}

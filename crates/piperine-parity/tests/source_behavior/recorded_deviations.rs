//! The small-signal values of the library where a recorded deviation of ngspice-47 leaves its twin without a reference
//! (`.specs/features/spice-models/deviations.md`): held to a value derived without ngspice's small-signal
//! load, and shown to be apart from the number ngspice prints.

use std::path::Path;

use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::deep_stack::DeepStack;
use piperine_parity::sinks::Ignore;

/// A twin whose matrix cell records a deviation.
struct RecordedTwin {
    /// Its file below `tests/spice`.
    file: &'static str,
    /// Its module.
    top: &'static str,
}

impl RecordedTwin {
    /// The value of `node`, the first column after the axis, in the first row of a run of `analysis` with `param` set.
    fn first(&self, node: &str, analysis: &str, frequency: Option<f64>, param: Option<(&str, f64)>) -> f64 {
        let project = Project::file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice").join(self.file)).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some(analysis.into()), top: Some(self.top.into()), print: vec![node.into()], from: frequency, to: frequency, per_decade: frequency.map(|_| 1), reltol: Some(1e-9), params: param.map(|(path, value)| (path.to_string(), piperine_api::HostValue::Real(value))).into_iter().collect(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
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
    let twin = RecordedTwin { file: "mesfet/hfet1/ac_nhfet.msl", top: "AcNhfet" };
    let at = |drive: f64| twin.first("g", "op", None, Some(("AcNhfet.vg.dc", drive)));
    let slope = (at(0.4 + 1e-4) - at(0.4 - 1e-4)) / 2e-4;
    twin.assert_response("g", 1e3, slope, 0.922107);
}

#[test]
fn the_gain_of_mesa_takes_every_term_at_the_lambda_of_the_frequency() {
    // MESA-3: ngspice-47 with `lambda` set to lambda(1 kHz) = 0.0478373 and no `lambdahf`, its supply moved to the same drain voltage
    RecordedTwin { file: "mesfet/mesa/ac_level2.msl", top: "AcLevel2" }.assert_response("d", 1e3, 1.662177, 1.655162);
    // the same at 3.16227766 MHz, in the move from `lambda` to `lambdahf`: lambda 0.0910147
    RecordedTwin { file: "mesfet/mesa/ac_level3.msl", top: "AcLevel3" }.assert_response("d", 3.16227766e6, 0.27779486, 0.27733143);
}

#[test]
fn the_input_noise_total_refers_each_density_by_its_own_gain() {
    // NOISE-1: the power-law integral of ngspice-47's own 13 per-source densities of `deck_noise_scale`, each divided by the gain
    // of its frequency; ngspice prints 5.398254e-5, the previous density divided by the gain of the present frequency
    let project = Project::file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bipolar/vbic/deck_noise_scale.msl")).unwrap_or_else(|f| panic!("{f}"));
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
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let found = session.outcome().noise.as_ref().and_then(|report| report.input_total).expect("a noise run with an input has its total");
    let point = Point::new("deck_noise_scale", "inoise_total", Coordinate::Band(1e3, 1e8));
    ToleranceContract::NOISE.assert(&point, 5.2472653e-5, found);
    assert!(!ToleranceContract::NOISE.holds(5.398254e-5, found), "ngspice's total holds: the deviation is gone");
}

/// A response whose value is the slope of ngspice-47's own dc solution, which its small-signal load does not give.
struct RecordedSlope {
    /// The twin.
    twin: RecordedTwin,
    /// The probe.
    probe: &'static str,
    /// The frequency, low enough that no capacitance adds.
    frequency: f64,
    /// The magnitude of the central difference of ngspice's dc sweep of the ac source, equal at two steps, at `reltol` 1e-10.
    slope: f64,
    /// The magnitude of ngspice's ac response there.
    ngspice: f64,
}

impl RecordedSlope {
    /// Holds the library's response to the slope, and apart from ngspice's.
    fn hold(&self) {
        self.twin.assert_response(self.probe, self.frequency, self.slope, self.ngspice);
    }
}

#[test]
fn the_crowding_of_the_base_resistance_responds() {
    // BJT-5
    RecordedSlope { twin: RecordedTwin { file: "bipolar/currents/base_crowding_ac.msl", top: "BaseCrowdingAc" }, probe: "b", frequency: 1.0, slope: 0.716794853, ngspice: 0.756540228 }.hold();
    RecordedSlope { twin: RecordedTwin { file: "bipolar/currents/base_minimum_ac.msl", top: "BaseMinimumAc" }, probe: "b", frequency: 1.0, slope: 0.647420, ngspice: 0.7022338 }.hold();
}

#[test]
fn the_quasi_saturation_responds_and_so_does_its_temperature() {
    // VDMOS-3
    RecordedSlope { twin: RecordedTwin { file: "mosfet/vdmos/quasi_saturation_ac.msl", top: "QuasiSaturationAc" }, probe: "d", frequency: 1.0, slope: 0.678044995, ngspice: 0.605876923 }.hold();
    RecordedSlope { twin: RecordedTwin { file: "mosfet/vdmos/quasi_saturation_ac_self_heating.msl", top: "QuasiSaturationAcSelfHeating" }, probe: "d", frequency: 1e-3, slope: 0.684551365, ngspice: 0.608312436 }.hold();
}

#[test]
fn the_thermionic_gate_current_responds_to_every_voltage() {
    // HFET-3
    let twin = || RecordedTwin { file: "mesfet/hfet1/ac_nhfet_thermionic.msl", top: "AcNhfetThermionic" };
    RecordedSlope { twin: twin(), probe: "g", frequency: 1.0, slope: 0.998831147, ngspice: 0.999961803 }.hold();
    RecordedSlope { twin: twin(), probe: "d", frequency: 1.0, slope: 1.95461395, ngspice: 1.9569288 }.hold();
}

#[test]
fn the_substrate_current_of_bsim3_v0_responds() {
    // BSIM3V0-5; |v(d)| moves by 8e-4 only, inside the contract
    RecordedSlope { twin: RecordedTwin { file: "bsim/bsim3_v0/ac_substrate_current.msl", top: "AcSubstrateCurrent" }, probe: "b", frequency: 1.0, slope: 0.498668716, ngspice: 0.00668750272 }.hold();
}

#[test]
fn the_gmin_of_the_silicon_on_insulator_models_responds() {
    // SOI-1, gmin on 10 kOhm; at 1 mHz ngspice's three responses are under 3e-13
    for file in ["soi/bsim3_soi_fd/ac_accumulation.msl", "soi/bsim3_soi_dd/ac_accumulation.msl", "soi/bsim3_soi_pd/ac_accumulation.msl"] {
        RecordedSlope { twin: RecordedTwin { file, top: "AcAccumulation" }, probe: "d", frequency: 1e-3, slope: 9.9999989e-9, ngspice: 2.9e-13 }.hold();
    }
    // BSIM3V1-2
    RecordedSlope { twin: RecordedTwin { file: "soi/soi3/noise_nlev0.msl", top: "NoiseNlev0" }, probe: "d", frequency: 1e-3, slope: 1.62378082, ngspice: 1.62844941 }.hold();
}

#[test]
fn a_small_signal_sweep_is_taken_at_the_operating_point_whatever_vbsusr_is() {
    // B4SOI-7: the elaboration of this model does not fit the 2 MiB of a test thread; the program has 8 MiB
    DeepStack::run(|| {
        RecordedSlope { twin: RecordedTwin { file: "soi/bsim4_soi/nmos_ac_vbsusr.msl", top: "NmosAcVbsusr" }, probe: "i(vd)", frequency: 1.0, slope: 1.69108966e-4, ngspice: 3.03275842e-4 }.hold();
    });
    // SOI-2
    RecordedSlope { twin: RecordedTwin { file: "soi/bsim3_soi_pd/ac_vbsusr.msl", top: "AcVbsusr" }, probe: "d", frequency: 1e-3, slope: 0.0235179542, ngspice: 0.0198882409 }.hold();
}

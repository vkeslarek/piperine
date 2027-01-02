//! The small-signal values of the library where a recorded deviation of ngspice-47 leaves its twin without a reference
//! (`.specs/features/spice-models/deviations.md`): held to a value derived without ngspice's small-signal
//! load, and shown to be apart from the number ngspice prints. Where the reference is a corrected build of ngspice, kept as a
//! proof under `ngspice-faults/`, the twin is run against ngspice itself and each point that differs is held to both numbers
//! (`tests/spice/recorded_deviations.tsv`).

use std::f64::consts::TAU;
use std::path::Path;

use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::deep_stack::DeepStack;
use piperine_parity::ngspice::Ngspice;
use piperine_parity::sinks::Ignore;
use piperine_parity::spice::recorded::RecordedPoints;
use piperine_parity::spice::walker::{MatrixWalker, TwinRun};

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

    /// Asserts that the operating-point charge `variable` is `wanted` under the contract of the twin's cell, and that `ngspice`,
    /// the number of the ledger, is not.
    fn assert_charge(&self, variable: &str, wanted: f64, ngspice: f64) {
        let found = self.first(variable, "op", None, None);
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new(self.file, variable, Coordinate::OperatingPoint), wanted, found);
        assert!(!ToleranceContract::AC_MAGNITUDE.holds(ngspice, found), "{}: ngspice's {ngspice} holds: the deviation is gone", self.file);
    }
}

#[test]
fn the_meyer_charges_of_an_operating_point_are_those_its_capacitances_give() {
    // MOS-OP-1: each value is ngspice-47's at t = 0 of a transient of the same card (`.tran 1n 2n`, `abstol`, `vntol` 1e-6),
    // beside the one its `.op` prints
    for (file, top, charge, wanted, ngspice) in [
        ("mosfet/mos2/reported_saturation.msl", "ReportedSaturation", "m1.qgs", 2.834788774e-08, 1.916182441e-08),
        ("mosfet/mos2/reported_linear.msl", "ReportedLinear", "m1.qgs", 2.578136742e-08, 1.788329004e-08),
        ("mosfet/mos2/reported_linear.msl", "ReportedLinear", "m1.qgd", 1.500644733e-08, 1.050692050e-08),
        ("mosfet/mos2/reported_reverse.msl", "ReportedReverse", "m1.qgs", 2.088891853e-08, 1.546863247e-08),
        ("mosfet/mos2/reported_reverse.msl", "ReportedReverse", "m1.qgd", 3.293224025e-08, 2.170403352e-08),
        ("mosfet/mos2/reported_source_junction.msl", "ReportedSourceJunction", "m1.qgs", 2.832066088e-08, 1.914342035e-08),
        ("mosfet/mos2/reported_drain_junction.msl", "ReportedDrainJunction", "m1.qgs", 2.105203222e-08, 1.555206223e-08),
        ("mosfet/mos2/reported_drain_junction.msl", "ReportedDrainJunction", "m1.qgd", 3.280513338e-08, 2.163954363e-08),
        ("mosfet/mos3/reported_saturation.msl", "ReportedSaturation", "m1.qgs", 3.532789518e-08, 2.258446208e-08),
        ("mosfet/mos3/reported_linear.msl", "ReportedLinear", "m1.qgs", 3.130542674e-08, 2.059061268e-08),
        ("mosfet/mos3/reported_linear.msl", "ReportedLinear", "m1.qgd", 1.917221887e-08, 1.256215978e-08),
        ("mosfet/mos3/reported_reverse.msl", "ReportedReverse", "m1.qgs", 2.452580756e-08, 1.724291963e-08),
        ("mosfet/mos3/reported_reverse.msl", "ReportedReverse", "m1.qgd", 4.201420025e-08, 2.618959220e-08),
        ("mosfet/mos3/reported_source_junction.msl", "ReportedSourceJunction", "m1.qgs", 3.534179462e-08, 2.259334774e-08),
        ("mosfet/mos3/reported_drain_junction.msl", "ReportedDrainJunction", "m1.qgs", 2.451888376e-08, 1.724086018e-08),
        ("mosfet/mos3/reported_drain_junction.msl", "ReportedDrainJunction", "m1.qgd", 4.201839756e-08, 2.619098963e-08),
        ("mosfet/mos9/reported_saturation.msl", "ReportedSaturation", "m1.qgs", 3.532789518e-08, 2.258446208e-08),
        ("mosfet/mos9/reported_linear.msl", "ReportedLinear", "m1.qgs", 3.130542674e-08, 2.059061268e-08),
        ("mosfet/mos9/reported_linear.msl", "ReportedLinear", "m1.qgd", 1.917221887e-08, 1.256215978e-08),
        ("mosfet/mos9/reported_reverse.msl", "ReportedReverse", "m1.qgs", 2.452580756e-08, 1.724291963e-08),
        ("mosfet/mos9/reported_reverse.msl", "ReportedReverse", "m1.qgd", 4.201420025e-08, 2.618959220e-08),
        ("mosfet/mos9/reported_source_junction.msl", "ReportedSourceJunction", "m1.qgs", 3.534179462e-08, 2.259334774e-08),
        ("mosfet/mos9/reported_drain_junction.msl", "ReportedDrainJunction", "m1.qgs", 2.451888376e-08, 1.724086018e-08),
        ("mosfet/mos9/reported_drain_junction.msl", "ReportedDrainJunction", "m1.qgd", 4.201839756e-08, 2.619098963e-08),
    ] {
        RecordedTwin { file, top }.assert_charge(charge, wanted, ngspice);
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
    RecordedSlope { twin: RecordedTwin { file: "soi/soi3/noise_nlev1.msl", top: "NoiseNlev1" }, probe: "d", frequency: 1e-3, slope: 1.62378082, ngspice: 1.62844941 }.hold();
    RecordedSlope { twin: RecordedTwin { file: "soi/soi3/noise_nlev2.msl", top: "NoiseNlev2" }, probe: "d", frequency: 1e-3, slope: 1.62378082, ngspice: 1.62844941 }.hold();
    RecordedSlope { twin: RecordedTwin { file: "soi/soi3/turned_noise_nlev2.msl", top: "TurnedNoiseNlev2" }, probe: "d", frequency: 1e-3, slope: 1.62378097, ngspice: 1.62844941 }.hold();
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

/// A case of a matrix whose cells record a deviation of ngspice at some points: run against ngspice as a cell is, those
/// points held to their numbers and every other to the contract.
struct RecordedCase {
    /// `family/model`, below `tests/spice`.
    matrix: &'static str,
    /// The case.
    case: &'static str,
    /// Its analysis.
    analysis: &'static str,
    /// The quantities of its cells.
    quantities: &'static [&'static str],
    /// The contract of its cells; an AC run holds magnitude and phase under either AC class.
    contract: ToleranceContract,
}

impl RecordedCase {
    /// An AC case.
    fn small_signal(matrix: &'static str, case: &'static str, quantities: &'static [&'static str]) -> RecordedCase {
        RecordedCase { matrix, case, analysis: "ac", quantities, contract: ToleranceContract::AC_MAGNITUDE }
    }

    /// A noise case.
    fn noise(matrix: &'static str, case: &'static str, quantities: &'static [&'static str]) -> RecordedCase {
        RecordedCase { matrix, case, analysis: "noise", quantities, contract: ToleranceContract::NOISE }
    }

    /// Runs the case on a stack that fits the elaboration of a model.
    fn hold(self) {
        DeepStack::run(move || {
            let spice = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice");
            let named = format!("{}/{}", self.matrix, self.case);
            let points = RecordedPoints::read(&spice.join("recorded_deviations.tsv"), &named).unwrap_or_else(|refusal| panic!("{refusal}"));
            let walker = MatrixWalker::new(&spice.join(self.matrix), Ngspice::from_environment()).unwrap_or_else(|refusal| panic!("{refusal}"));
            let quantities: Vec<String> = self.quantities.iter().map(|quantity| quantity.to_string()).collect();
            let twin = TwinRun { analysis: self.analysis, case: self.case, quantities: &quantities, contract: self.contract, input: None };
            walker.walk_recorded(&twin, points).unwrap_or_else(|refusal| panic!("{named}: {refusal}"));
        });
    }
}

#[test]
fn the_gain_of_a_mos_transistor_in_saturation_is_the_slope_of_its_current() {
    // MOS3-1 and MOS2-1: ngspice-47's gm and gds are not the slopes of its own current, so its AC is not the slope of its dc
    RecordedCase::small_signal("mosfet/mos9", "gate_ac_saturation", &["v(g)", "v(d)"]).hold();
    RecordedCase::small_signal("mosfet/mos3", "gate_ac_saturation", &["v(g)", "v(d)"]).hold();
    RecordedCase::small_signal("mosfet/mos2", "ac_bias_4", &["v(d)"]).hold();
}

#[test]
fn the_output_conductance_of_mesa_moves_with_every_term_at_the_frequency() {
    // MESA-3 with `lambda` 0, where the terms ngspice leaves at it are half of the response
    RecordedCase::small_signal("mesfet/mesa", "deck_mesgout", &["v(d)"]).hold();
}

#[test]
fn the_noise_of_a_self_heating_device_is_referred_by_the_slope_of_its_operating_points() {
    // VDMOS-6: `vdmosacld.c` 139-156 is not the matrix of `vdmosload.c` 684-693
    RecordedCase::noise("mosfet/vdmos", "noise_self_heating", &["onoise", "onoise_total"]).hold();
}

#[test]
fn the_field_charge_of_hisim2_responds_with_its_own_slope() {
    // HSM-9: the central difference of ngspice-47's own `@m1[qg]` over 2 mV is 6.545159e-14 F, its `@m1[cgg]` 5.508774e-14 F
    let slope = TAU * 1e3 * 6.545159e-14;
    RecordedSlope { twin: RecordedTwin { file: "hisim/hisim2/nmos_ac_lateral_field.msl", top: "NmosAcLateralField" }, probe: "i(vg)", frequency: 1e3, slope, ngspice: 3.46126478e-10 }.hold();
    RecordedCase::small_signal("hisim/hisim2", "nmos_ac_lateral_field", &["i(vg)", "i(vd)", "i(vs)", "i(vb)"]).hold();
    // the pmos twin: 6.812900e-14 F against 4.968390e-14 F, at the mirrored bias
    let slope = TAU * 1e3 * 6.812900e-14;
    RecordedSlope { twin: RecordedTwin { file: "hisim/hisim2/pmos_ac_lateral_field.msl", top: "PmosAcLateralField" }, probe: "i(vg)", frequency: 1e3, slope, ngspice: 3.1195164e-10 }.hold();
    RecordedCase::small_signal("hisim/hisim2", "pmos_ac_lateral_field", &["i(vg)", "i(vd)", "i(vs)", "i(vb)"]).hold();
}

#[test]
fn the_source_overlap_of_hisim_hv1_keeps_the_current_law() {
    // HSM-10: with the real parts of `i(vd)` and `i(vg)` 0, the current law gives `Re i(vs) = -Re i(vb) = -gmin`;
    // ngspice-47 prints -1.818989e-12 = -2^-39 beside `Re i(vb) = 1e-12`
    RecordedCase::small_signal("hisim/hisim_hv1", "nmos_ac_overlap_source_doping", &["i(vs)", "i(vg)"]).hold();
    RecordedCase::small_signal("hisim/hisim_hv1", "pmos_ac_overlap_source_doping", &["i(vs)", "i(vg)"]).hold();
}

#[test]
fn the_noise_of_hisim2_under_forward_body_bias_is_referred_by_the_whole_body_transconductance() {
    // HSM-2: `hsm2eval.c` 1861-1880 drops the body slope of `Vzadd`, in the reverse mode too
    RecordedCase::noise("hisim/hisim2", "pmos_noise_induced_gate_reverse", &["onoise", "onoise_total"]).hold();
    RecordedCase::noise("hisim/hisim2", "nmos_noise_induced_gate_reverse", &["onoise", "onoise_total"]).hold();
}

#[test]
fn the_collector_charge_of_hicum_takes_the_whole_slope_of_the_base_resistance() {
    // HIC-1, ngspice-faults/hicum2 (slopes-of-rbi.patch): `hicumL2.cpp` 894 passes `calc_rbi` no derivatives
    for case in ["ac_lateral_spreading", "ac_lateral_spreading_length", "ac_lateral_spreading_legacy", "ac_lateral_spreading_length_legacy"] {
        RecordedCase::small_signal("bipolar/hicum2", case, &["v(c)"]).hold();
    }
    let sources = &["onoise(q1.rcx)", "onoise(q1.rbx)", "onoise(q1.rbi)", "onoise(q1.re)", "onoise(q1.iavl)", "onoise(q1.ibci)", "onoise(q1.ibep)", "onoise(q1.ijbcx)", "onoise(q1.ijsc)", "onoise(q1.it)", "onoise(q1.ibei)"];
    RecordedCase::noise("bipolar/hicum2", "noise_full", sources).hold();
}

#[test]
fn the_non_quasi_static_charge_of_hicum2_responds_with_its_own_slope() {
    // HIC-2 (and HIC-1 in the lateral case), ngspice-faults/hicum2 (capacitance-qjci.patch): `hicumL2.cpp` 2549
    RecordedCase::small_signal("bipolar/hicum2", "ac_vertical_nqs", &["v(c)"]).hold();
    RecordedCase::small_signal("bipolar/hicum2", "ac_lateral_nqs", &["v(c)"]).hold();
}

#[test]
fn the_drain_conductance_of_bsim2_below_threshold_is_the_slope_of_its_current() {
    // BSIM2-1, ngspice-faults/bsim2 (gds-floor.patch): `b2eval.c` 386 reads a negative `gds` as 1e-20
    RecordedCase::small_signal("bsim/bsim2", "gate_ac_subthreshold", &["v(g)", "v(d)"]).hold();
}

#[test]
fn the_first_charge_model_capacitances_of_bsim3_are_the_slopes_of_its_charges() {
    // BSIM3V1-6, ngspice-faults/bsim3_capmod0: `b3v1ld.c` 1381-1382 adds `T11` to `cbdb` where `T10` belongs
    RecordedCase::small_signal("bsim/bsim3_v1", "charges_capmod_zero_linear", &["v(d)"]).hold();
    // BSIM3V1-7, the same folder: `b3v1ld.c` 1216, `b3v32ld.c` 1385 take the poly depletion's slope twice
    RecordedCase::small_signal("bsim/bsim3_v1", "binning_charges_capmod_zero", &["v(d)"]).hold();
    RecordedCase::small_signal("bsim/bsim3_v32", "transfer_threshold_only", &["v(vout)"]).hold();
}

#[test]
fn the_body_network_of_the_bsim_transistor_responds_with_the_slope_of_each_junction() {
    // BSIM4-9, ngspice-faults/bsim4_v5: `b4v5ld.c` 3106, 3365 have `(1.0 - T5)` where 4.6.2 has `(T4 - T5)`
    RecordedCase::small_signal("bsim/bsim4_v5", "rbodymod_1", &["v(d)"]).hold();
    RecordedCase::small_signal("bsim/bsim4_v5", "rbodymod_2", &["v(d)"]).hold();
}

#[test]
fn the_noise_of_a_diode_with_a_separate_side_wall_is_referred_by_its_own_gain() {
    // DIO-6, ngspice-faults/diode_noise_sidewall: `dioload.c` 387 reads the sidewall's voltage on one node and 828-832 stamp
    // its slope on another
    RecordedCase::noise("diode/diodes", "noise_sidewall", &["onoise", "inoise", "onoise_total"]).hold();
}

#[test]
fn the_capacitances_of_the_partially_depleted_soi_transistor_are_those_its_charges_give() {
    // B3SOIPD-8: the small-signal load of `b3soipdld.c` with capMod 3 is not the slope of its charges; ngspice's own
    // small-signal transient gives the library's numbers
    RecordedCase::small_signal("soi/bsim3_soi_pd", "binned_charge_inversion", &["v(g)", "v(d)"]).hold();
    RecordedCase::small_signal("soi/bsim3_soi_pd", "full_card_ac", &["v(g)", "v(d)"]).hold();
}

#[test]
fn the_known_limit_of_the_dynamically_depleted_soi_body_at_the_clamp_keeps_its_two_numbers() {
    // L120: not a fault of ngspice. A junction's slope through `vbs.max(0.0)` cannot be declared, so the body rests
    // elsewhere; both numbers are held until the library can
    RecordedCase::small_signal("soi/bsim3_soi_dd", "ac_accumulation", &["v(g)", "v(d)"]).hold();
}

#[test]
fn the_capacitances_of_the_soi3_transistor_are_those_its_charges_give() {
    // SOI3-2: Part 8 of `soi3cap.c` differentiates the body charge of the saturated region, `-gamma csf (..)`, without
    // `gamma`, in the small-signal load; ngspice's own small-signal transient gives the library's phase. The points near
    // the body's pole are BSIM3V1-2
    for case in ["ac_depletion", "ac_junction_given", "ac_junction_grading", "ac_linear", "ac_overlaps", "ac_overlaps_derived", "ac_pinched_off", "ac_reverse", "ac_saturation", "psoi_ac_saturation", "turned_ac_overlaps"] {
        RecordedCase::small_signal("soi/soi3", case, &["v(g)", "v(d)"]).hold();
    }
}

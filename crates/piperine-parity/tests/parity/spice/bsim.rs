//! Scope: the parity of the BSIM transistors of `std::spice::bsim` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract, and what ngspice-47 computes against its
//! own equations (the channel noise, a recorded deviation, the relaxation constants, the records of the safe-operating-area
//! checks), held to closed forms.

use std::path::{Path, PathBuf};

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::spice::twin_trace::{TwinNoiseProbe, TwinTrace};
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, NodeIdentifier, NoiseAnalysisOptions};

use super::family_matrix::FamilyMatrix;
use super::host_operating_point::{ExceededLimit, HostOperatingPoint};

/// The matrices of the BSIM transistors: `tests/spice/bsim/<matrix>`.
pub(super) struct BsimMatrix;

impl BsimMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bsim").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("bsim", name))
    }
}

#[test]
fn the_bsim1_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim1");
    assert!(cells >= 30 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim2_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim2");
    assert!(cells >= 30 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// The closed forms of `b1noi.c` and `b2noi.c` with the device's own `gm` and `cd`: the channel noise `8/3 k T |gm| m` and
/// the flicker noise `kf m |cd|^af / (f weff leff cox^2)`, both currents across the channel, read at the drain node of the
/// twin `analytic/bsim<level>_noise.msl` through its impedance `1 / (1 / R + gds)`.
struct NoiseClosedForm {
    /// The twin's file name in `tests/spice/bsim/analytic`.
    twin: &'static str,
    /// The card's `tox` [µm].
    oxide_thickness: f64,
    /// The card's `dl` [µm].
    length_reduction: f64,
    /// The card's `dw` [µm].
    width_reduction: f64,
}

impl NoiseClosedForm {
    /// `BOLTZMANN` of `std::spice::constants` [J/K].
    const BOLTZMANN: f64 = 1.38064852e-23;
    /// The run's temperature, 27 C [K].
    const KELVIN: f64 = 300.15;
    /// `OXIDE_PERMITTIVITY` of the BSIM modules [F/cm].
    const OXIDE_PERMITTIVITY: f64 = 3.453e-13;
    /// The twin's `kf` and `af`.
    const FLICKER: (f64, f64) = (1e-26, 1.2);
    /// The twin's drawn length and width [m].
    const SIZE: (f64, f64) = (1e-5, 5e-5);
    /// The drain load of the twin [ohm].
    const LOAD: f64 = 1.0;
    /// The step of the central differences [V].
    const STEP: f64 = 1e-3;

    /// The operating point of `m0`: the drain current, `gm` and `gds` from the supply currents of `m0` to `m4`. With the
    /// load `R`, a supply current `I` moves as `dI = gm dvg / (1 + gds R)` and `dI = gds dvs / (1 + gds R)`.
    fn operating_point(trace: &mut TwinTrace) -> (f64, f64, f64) {
        let currents = trace.source_currents(&["vs0", "vs1", "vs2", "vs3", "vs4"]);
        let measured_output = (currents[4] - currents[3]).abs() / (2.0 * Self::STEP);
        let output = measured_output / (1.0 - measured_output * Self::LOAD);
        let transconductance = (currents[2] - currents[1]).abs() / (2.0 * Self::STEP) * (1.0 + output * Self::LOAD);
        (currents[0].abs(), transconductance, output)
    }

    /// Holds the densities of the sources `id` and `1overf` of `m0` at `d0` to the closed forms, over 1 kHz to 1 MHz.
    fn check(&self) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bsim/analytic").join(self.twin);
        let mut trace = TwinTrace::load(self.twin, &path);
        let (current, transconductance, output) = Self::operating_point(&mut trace);
        let impedance = 1.0 / (1.0 / Self::LOAD + output);
        let oxide = Self::OXIDE_PERMITTIVITY / (self.oxide_thickness * 1.0e-4);
        let area = (Self::SIZE.0 - self.length_reduction * 1e-6) * (Self::SIZE.1 - self.width_reduction * 1e-6);
        let channel = 8.0 / 3.0 * Self::BOLTZMANN * Self::KELVIN * transconductance;
        for (frequency, density) in trace.noise_density(&TwinNoiseProbe { output: "d0", input: "vg0", instance: "m0", source: "id", sweep: (1e3, 1e6, 4) }) {
            ToleranceContract::NOISE.assert(&Point::new(self.twin, "onoise(m0.id)", Coordinate::Frequency(frequency)), (channel * impedance * impedance).sqrt(), density.sqrt());
        }
        let (coefficient, exponent) = Self::FLICKER;
        for (frequency, density) in trace.noise_density(&TwinNoiseProbe { output: "d0", input: "vg0", instance: "m0", source: "1overf", sweep: (1e3, 1e6, 4) }) {
            let flicker = coefficient * current.powf(exponent) / (frequency * area * oxide * oxide);
            ToleranceContract::NOISE.assert(&Point::new(self.twin, "onoise(m0.1overf)", Coordinate::Frequency(frequency)), (flicker * impedance * impedance).sqrt(), density.sqrt());
        }
    }
}

#[test]
fn the_bsim1_channel_and_flicker_noise_equal_their_closed_forms() {
    NoiseClosedForm { twin: "bsim1_noise.msl", oxide_thickness: 0.03, length_reduction: 0.797991, width_reduction: 0.477402 }.check();
}

#[test]
fn the_bsim2_channel_and_flicker_noise_equal_their_closed_forms() {
    NoiseClosedForm { twin: "bsim2_noise.msl", oxide_thickness: 0.015, length_reduction: 0.1553, width_reduction: 0.0 }.check();
}

/// The small-signal gain of a twin against the slope of its own operating point, where ngspice-47's hand derivatives are
/// not those of its current (two recorded deviations).
struct GainAgainstSlope;

impl GainAgainstSlope {
    /// The gate bias of the twins [V] and the half step of the central difference [V]: 10 mV, so that Newton's error
    /// is far below the difference, while the curvature moves the slope by under 6e-5 (measured on ngspice-47's
    /// curves of the three twins, steps of 1 mV and 10 mV).
    const BIAS: (f64, f64) = (2.0, 1e-2);

    /// Holds the gain `v(d) / v(vin)` at 10 Hz of the twin `twin` to `dv(d) / dv1.dc`, the real part, the
    /// imaginary part under the floor of the contract.
    fn check(twin: &str) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bsim/analytic").join(twin);
        let mut trace = TwinTrace::load(twin, &path);
        let (_, magnitude, phase) = trace.response("d", 10.0, 10.0, 1)[0];
        let (bias, step) = Self::BIAS;
        trace.set("v1", "dc", bias + step);
        let above = trace.node_voltage("d");
        trace.set("v1", "dc", bias - step);
        let below = trace.node_voltage("d");
        let slope = (above - below) / (2.0 * step);
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new(twin, "Re v(d) at 10 Hz", Coordinate::Frequency(10.0)), slope, magnitude * phase.cos());
    }
}

#[test]
fn the_reverse_bsim_ac_gain_is_the_slope_of_its_dc() {
    GainAgainstSlope::check("bsim1_reverse.msl");
    GainAgainstSlope::check("bsim2_reverse.msl");
}

#[test]
fn the_reverse_body_biased_bsim2_ac_gain_is_the_slope_of_its_dc() {
    GainAgainstSlope::check("bsim2_body_bias.msl");
}

#[test]
fn the_bsim3_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3");
    assert!(cells >= 151 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// A twin of a matrix whose four terminals one AC source drives together: a closed form, since a model that depends on
/// terminal differences only carries no current then.
struct CommonModeDrive;

impl CommonModeDrive {
    /// The magnitude of the AC current of the source `source` of the twin `case` of the matrix `matrix`, at each frequency
    /// of a sweep from 1 MHz to 10 GHz, ten points a decade.
    fn currents(matrix: &str, case: &str, source: &str) -> Vec<(f64, f64)> {
        let mut bench = Bench::load_file(case, BsimMatrix::directory(matrix).join(format!("{case}.msl")));
        let options = AcSweepAnalysisOptions { start_frequency: 1e6, stop_frequency: 1e10, steps: 41, logarithmic: true };
        let sweep = bench.circuit().ac(AnalysisContext::default()).expect("ac").solve_sweep(options).unwrap_or_else(|error| panic!("{case}: the sweep does not solve: {error}"));
        sweep
            .iter()
            .map(|step| (step.frequency, step.get_branch(bench.source(source)).unwrap_or_else(|| panic!("{case}: no current of `{source}`")).norm()))
            .collect()
    }
}

#[test]
fn the_acnqs_bsim3_carries_no_current_when_every_terminal_moves_together() {
    // deviation BSIM3-2: ngspice-47's acnqsmod body column (b3acld.c 383, 386) gives this drive a drain current up to
    // about 3e-5 A; the relaxed channel of the library depends on terminal differences only, so it gives none
    for (frequency, current) in CommonModeDrive::currents("bsim3", "acnqs_common_mode", "vd") {
        let point = Point::new("acnqs_common_mode", "|i(vd)|", Coordinate::Frequency(frequency));
        ToleranceContract::AC_MAGNITUDE.assert(&point, 0.0, current);
    }
}

#[test]
fn a_bsim4_v7_card_whose_drain_density_is_negative_is_refused() {
    // deviation BSIM4-10: the card of `coverage_noise_drain` with `rnoic` where BSIM4.7.0 gives `ctnoi` above 1, so the
    // density of the drain source is negative: the sweep refuses it, where ngspice prints the negative value
    let matrix = BsimMatrix::directory("bsim4_v7");
    let read = |name: &str| std::fs::read_to_string(matrix.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    let twin = read("coverage_noise_drain.msl");
    let card = twin.replace("rnoic: 0.08295,", "rnoic: 1.24425,");
    assert_ne!(card, twin, "the card of the cell");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(scratch.path().join("devices.msl"), read("devices.msl")).expect("the devices are written");
    let path = scratch.path().join("ctnoi_above_one.msl");
    std::fs::write(&path, card).expect("the twin is written");
    let mut bench = Bench::load_file("ctnoi_above_one", &path);
    let sweep_options = AcSweepAnalysisOptions { start_frequency: 1e8, stop_frequency: 1e11, steps: 16, logarithmic: true };
    let options = NoiseAnalysisOptions { sweep_options, output_node: bench.node("d"), reference_node: NodeIdentifier::Gnd, input_source_name: Some(bench.path("v2")), output_flow: None };
    let refused = bench.circuit().noise(options, AnalysisContext::default()).and_then(|mut noise| noise.solve().map(|_| ()));
    let message = refused.expect_err("a negative density ran").to_string();
    assert!(message.contains("E0454") && message.contains("`id`"), "{message}");
}

/// The safe-operating-area records of `Bsim3` (`b3soachk.c` 36-341) on the twins `safe_operating_area` (n-channel) and
/// `safe_operating_area_pmos` (the same bounds on p-channel cards at the mirrored bias) of the `bsim3` matrix: five cards,
/// one per way of giving the bounds, at drain 3 V, gate 2 V, bulk 0.5 V (m4 with its source on the gate node, m5 with its
/// drain on ground, gate on the drain node and source on the gate node). Each of the eleven limits is exceeded on some
/// card. The voltages are those of the internal nodes, behind the 10 Ohm source and drain resistances of the cards.
struct Bsim3SafeOperatingArea;

impl Bsim3SafeOperatingArea {
    /// The warnings ngspice-47 prints for `safe_operating_area.cir` under `.options warn=1`, as records. A message
    /// ngspice prints twice (m2's `Vgb`, from the block of `vgs_max` and from that of `vgb_max`) is one record.
    const NMOS: [ExceededLimit<'static>; 18] = [
        // card a, no reverse bound: Vgs > Vgs_max, Vgb > Vgs_max (vgb_max left out), Vgd > Vgd_max, Vds > Vds_max, Vbd > Vbd_max
        ExceededLimit { instance: "m1", quantity: "vbd", voltage: -2.49929, limit_name: "vbd_max", limit: 2.0 },
        ExceededLimit { instance: "m1", quantity: "vds", voltage: 2.99855, limit_name: "vds_max", limit: 2.0 },
        ExceededLimit { instance: "m1", quantity: "vgb", voltage: 1.5, limit_name: "vgs_max", limit: 1.0 },
        ExceededLimit { instance: "m1", quantity: "vgd", voltage: -0.999289, limit_name: "vgd_max", limit: 0.5 },
        ExceededLimit { instance: "m1", quantity: "vgs", voltage: 1.99926, limit_name: "vgs_max", limit: 1.0 },
        // card b, vgb_max and vbs_max given (and m2 off): Vgb > Vgb_max, Vbs > Vbs_max
        ExceededLimit { instance: "m2", quantity: "vbs", voltage: 0.499265, limit_name: "vbs_max", limit: 0.25 },
        ExceededLimit { instance: "m2", quantity: "vgb", voltage: 1.5, limit_name: "vgb_max", limit: 1.0 },
        // card c, every reverse bound, no vbs_max: Vgs > Vgs_max, Vgd < -Vgdr_max, Vgb > Vgb_max, Vbs > Vbd_max, Vbd < -Vbdr_max
        ExceededLimit { instance: "m3", quantity: "vbd", voltage: -2.49929, limit_name: "vbdr_max", limit: 2.0 },
        ExceededLimit { instance: "m3", quantity: "vbs", voltage: 0.499265, limit_name: "vbd_max", limit: 0.25 },
        ExceededLimit { instance: "m3", quantity: "vgb", voltage: 1.5, limit_name: "vgb_max", limit: 1.0 },
        ExceededLimit { instance: "m3", quantity: "vgd", voltage: -0.999289, limit_name: "vgdr_max", limit: 0.5 },
        ExceededLimit { instance: "m3", quantity: "vgs", voltage: 1.99926, limit_name: "vgs_max", limit: 1.0 },
        // card d, every bound both ways: Vgs < -Vgsr_max, Vds > Vds_max, Vgb < -Vgbr_max, Vbs < -Vbsr_max
        ExceededLimit { instance: "m4", quantity: "vbs", voltage: -1.5, limit_name: "vbsr_max", limit: 1.0 },
        ExceededLimit { instance: "m4", quantity: "vds", voltage: 1.0, limit_name: "vds_max", limit: 0.5 },
        ExceededLimit { instance: "m4", quantity: "vgb", voltage: -0.5, limit_name: "vgbr_max", limit: 0.25 },
        ExceededLimit { instance: "m4", quantity: "vgs", voltage: -2.0, limit_name: "vgsr_max", limit: 1.0 },
        // card e, vgd_max and vbd_max under their reverse bounds, on m5: Vbd > Vbd_max, Vgd > Vgd_max
        ExceededLimit { instance: "m5", quantity: "vbd", voltage: 0.498107, limit_name: "vbd_max", limit: 0.25 },
        ExceededLimit { instance: "m5", quantity: "vgd", voltage: 2.99811, limit_name: "vgd_max", limit: 1.0 },
    ];

    /// The warnings ngspice-47 prints for `safe_operating_area_pmos.cir` under `.options warn=1`: the same messages with
    /// the voltages of the p-channel cards (`u0` 250, so the internal nodes sit elsewhere), the reverse bounds read with the
    /// polarity as `b3soachk.c` reads them.
    const PMOS: [ExceededLimit<'static>; 18] = [
        ExceededLimit { instance: "m1", quantity: "vbd", voltage: 2.49973, limit_name: "vbd_max", limit: 2.0 },
        ExceededLimit { instance: "m1", quantity: "vds", voltage: -2.99944, limit_name: "vds_max", limit: 2.0 },
        ExceededLimit { instance: "m1", quantity: "vgb", voltage: -1.5, limit_name: "vgs_max", limit: 1.0 },
        ExceededLimit { instance: "m1", quantity: "vgd", voltage: 0.999732, limit_name: "vgd_max", limit: 0.5 },
        ExceededLimit { instance: "m1", quantity: "vgs", voltage: -1.99971, limit_name: "vgs_max", limit: 1.0 },
        ExceededLimit { instance: "m2", quantity: "vbs", voltage: -0.499707, limit_name: "vbs_max", limit: 0.25 },
        ExceededLimit { instance: "m2", quantity: "vgb", voltage: -1.5, limit_name: "vgb_max", limit: 1.0 },
        ExceededLimit { instance: "m3", quantity: "vbd", voltage: 2.49973, limit_name: "vbdr_max", limit: 2.0 },
        ExceededLimit { instance: "m3", quantity: "vbs", voltage: -0.499707, limit_name: "vbd_max", limit: 0.25 },
        ExceededLimit { instance: "m3", quantity: "vgb", voltage: -1.5, limit_name: "vgb_max", limit: 1.0 },
        ExceededLimit { instance: "m3", quantity: "vgd", voltage: 0.999732, limit_name: "vgdr_max", limit: 0.5 },
        ExceededLimit { instance: "m3", quantity: "vgs", voltage: -1.99971, limit_name: "vgs_max", limit: 1.0 },
        ExceededLimit { instance: "m4", quantity: "vbs", voltage: 1.5, limit_name: "vbsr_max", limit: 1.0 },
        ExceededLimit { instance: "m4", quantity: "vds", voltage: -1.0, limit_name: "vds_max", limit: 0.5 },
        ExceededLimit { instance: "m4", quantity: "vgb", voltage: 0.5, limit_name: "vgbr_max", limit: 0.25 },
        ExceededLimit { instance: "m4", quantity: "vgs", voltage: 2.0, limit_name: "vgsr_max", limit: 1.0 },
        ExceededLimit { instance: "m5", quantity: "vbd", voltage: -0.499259, limit_name: "vbd_max", limit: 0.25 },
        ExceededLimit { instance: "m5", quantity: "vgd", voltage: -2.99926, limit_name: "vgd_max", limit: 1.0 },
    ];
}

#[test]
fn the_bsim3_writes_a_record_for_each_bound_ngspice_warns_of() {
    let matrix = BsimMatrix::directory("bsim3");
    ExceededLimit::hold_all(&matrix, "safe_operating_area", "SafeOperatingArea", &Bsim3SafeOperatingArea::NMOS);
    ExceededLimit::hold_all(&matrix, "safe_operating_area_pmos", "SafeOperatingAreaPmos", &Bsim3SafeOperatingArea::PMOS);
}

/// The Elmore constant `tconst` of the non-quasi-static charge node of `Bsim3`, the reported `elmore_constant` of the
/// module, against the formula `b3temp.c` 620-621 writes: `u0temp elm / (cox weffCV leffCV^3)` (a recorded deviation; ngspice's
/// instance copy, 802-803, divides by a stale root where `leffCV^2` is meant, so no ngspice run can hold this value).
struct ElmoreConstant;

impl ElmoreConstant {
    /// `EPSOX` of `b3set.c` [F/m].
    const OXIDE_PERMITTIVITY: f64 = 3.453133e-11;
    /// The cards of the matrix's NQS twins at 27 °C, their `tnom`: `u0` 670 cm^2/(V s), read as 0.067 m^2/(V s) (`b3temp.c`
    /// 596, the temperature factor 1), `tox` 15 nm, `xl` -30 nm, no `lint`, `dlc`, `wint`, `dwc` or length and width terms,
    /// `w` 10 µm, `l` 5 µm, `binunit` 1.
    const MOBILITY: f64 = 670.0 / 1.0e4;
    /// The oxide thickness of the cards [m].
    const OXIDE_THICKNESS: f64 = 1.5e-8;
    /// The drawn width of the twins' device [m].
    const WIDTH: f64 = 10e-6;
    /// The drawn length of the twins' device plus the cards' `xl` [m]: `leff`, and `leffCV` (no `dlc`).
    const LENGTH: f64 = 5e-6 + -3e-8;

    /// The intended `tconst` of an `elm` sized to `elm` (`b3temp.c` 620-621).
    fn intended(elm: f64) -> f64 {
        let oxide_capacitance = Self::OXIDE_PERMITTIVITY / Self::OXIDE_THICKNESS;
        Self::MOBILITY * elm / (oxide_capacitance * Self::WIDTH * Self::LENGTH * Self::LENGTH * Self::LENGTH)
    }

    /// The sized `elm` of a card that gives `elm`, `lelm`, `welm`, `pelm` (`b3temp.c` 252-588, binunit 1: over µm).
    fn sized(elm: f64, lelm: f64, welm: f64, pelm: f64) -> f64 {
        elm + lelm * (1.0e-6 / Self::LENGTH) + welm * (1.0e-6 / Self::WIDTH) + pelm * (1.0e-12 / (Self::LENGTH * Self::WIDTH))
    }

    /// The `elmore_constant` of `m1` of the twin `case` (top `top`) of the `bsim3` matrix, read by the host at the
    /// operating point (an operating-point variable, spec §11 rule 6).
    fn read(case: &str, top: &str) -> f64 {
        HostOperatingPoint::run(&BsimMatrix::directory("bsim3"), case, top, &["m1.elmore_constant"]).value(&format!("{top}.m1.elmore_constant"))
    }

    /// Holds the `elmore_constant` of the twin `case` to the intended `tconst` of the sized `elm`.
    fn hold(case: &str, top: &str, sized_elm: f64) {
        let point = Point::new(case, "m1.elmore_constant", Coordinate::OperatingPoint);
        ToleranceContract::FUNCTION_GRID.assert(&point, Self::intended(sized_elm), Self::read(case, top));
    }
}

#[test]
fn the_bsim3_elmore_constant_is_the_intended_tconst_of_its_sized_elm() {
    // nqs_tran: elm 2; binned_nqs: elm 2 with lelm, welm, pelm of tools/bsim3_twins.py (a tenth of elm each, by size)
    ElmoreConstant::hold("nqs_tran", "NqsTran", 2.0);
    ElmoreConstant::hold("binned_nqs", "BinnedNqs", ElmoreConstant::sized(2.0, 0.9940000000000002, -2.0, 9.940000000000001));
}

#[test]
fn the_bsim3_v32_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3_v32");
    assert!(cells >= 113 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// The safe-operating-area records of `Bsim3V32` (`b3v32soachk.c` 36-341) on the twins `safe_operating_area` (n-channel)
/// and `safe_operating_area_pmos` (the same cards at the mirrored bias): five cards, one per way of giving the bounds,
/// at drain 3 V, gate 2 V, bulk 0.5 V (m4 with its source on the gate node, m5 with its drain on ground, gate on the
/// drain node and source on the gate node), every voltage negated for the p-channel. Each of the eleven limits is
/// exceeded on some card.
struct Bsim3V32SafeOperatingArea;

impl Bsim3V32SafeOperatingArea {
    /// The warnings ngspice-47 prints for `safe_operating_area.cir` under `.options warn=1`, as records, for the
    /// n-channel twin. A message ngspice prints twice (m2's `Vgb`, from the blocks of `vgsr_max` and of `vgbr_max`) is one
    /// record here.
    const NMOS: [ExceededLimit<'static>; 18] = [
        // card a, no reverse bound: Vgs=2 > Vgs_max=1, Vgb=1.5 > Vgs_max=1, Vgd=-1 > Vgd_max=0.5, Vds=3 > Vds_max=2, Vbd=-2.5 > Vbd_max=2
        ExceededLimit { instance: "m1", quantity: "vbd", voltage: -2.5, limit_name: "vbd_max", limit: 2.0 },
        ExceededLimit { instance: "m1", quantity: "vds", voltage: 3.0, limit_name: "vds_max", limit: 2.0 },
        ExceededLimit { instance: "m1", quantity: "vgb", voltage: 1.5, limit_name: "vgs_max", limit: 1.0 },
        ExceededLimit { instance: "m1", quantity: "vgd", voltage: -1.0, limit_name: "vgd_max", limit: 0.5 },
        ExceededLimit { instance: "m1", quantity: "vgs", voltage: 2.0, limit_name: "vgs_max", limit: 1.0 },
        // card b, vgb_max and vbs_max given: Vgb=1.5 > Vgb_max=1, Vbs=0.5 > Vbs_max=0.25
        ExceededLimit { instance: "m2", quantity: "vbs", voltage: 0.5, limit_name: "vbs_max", limit: 0.25 },
        ExceededLimit { instance: "m2", quantity: "vgb", voltage: 1.5, limit_name: "vgb_max", limit: 1.0 },
        // card c, every reverse bound, no vbs_max: Vgs=2 > Vgs_max=1, Vgd=-1 > Vgdr_max=0.5, Vgb=1.5 > Vgb_max=1,
        // Vbs=0.5 > Vbd_max=0.25, Vbd=-2.5 > Vbdr_max=2
        ExceededLimit { instance: "m3", quantity: "vbd", voltage: -2.5, limit_name: "vbdr_max", limit: 2.0 },
        ExceededLimit { instance: "m3", quantity: "vbs", voltage: 0.5, limit_name: "vbd_max", limit: 0.25 },
        ExceededLimit { instance: "m3", quantity: "vgb", voltage: 1.5, limit_name: "vgb_max", limit: 1.0 },
        ExceededLimit { instance: "m3", quantity: "vgd", voltage: -1.0, limit_name: "vgdr_max", limit: 0.5 },
        ExceededLimit { instance: "m3", quantity: "vgs", voltage: 2.0, limit_name: "vgs_max", limit: 1.0 },
        // card d, every bound both ways: Vgs=-2 > Vgsr_max=1, Vds=1 > Vds_max=0.5, Vgb=-0.5 > Vgbr_max=0.25, Vbs=-1.5 > Vbsr_max=1
        ExceededLimit { instance: "m4", quantity: "vbs", voltage: -1.5, limit_name: "vbsr_max", limit: 1.0 },
        ExceededLimit { instance: "m4", quantity: "vds", voltage: 1.0, limit_name: "vds_max", limit: 0.5 },
        ExceededLimit { instance: "m4", quantity: "vgb", voltage: -0.5, limit_name: "vgbr_max", limit: 0.25 },
        ExceededLimit { instance: "m4", quantity: "vgs", voltage: -2.0, limit_name: "vgsr_max", limit: 1.0 },
        // card e, vgd_max and vbd_max under their reverse bounds, on m5: Vbd=0.5 > Vbd_max=0.25, Vgd=3 > Vgd_max=1
        ExceededLimit { instance: "m5", quantity: "vbd", voltage: 0.5, limit_name: "vbd_max", limit: 0.25 },
        ExceededLimit { instance: "m5", quantity: "vgd", voltage: 3.0, limit_name: "vgd_max", limit: 1.0 },
    ];

    /// The warnings for the p-channel twin: ngspice prints the same messages with the voltages negated.
    fn pmos() -> Vec<ExceededLimit<'static>> {
        Self::NMOS.iter().map(ExceededLimit::negated).collect()
    }
}

#[test]
fn the_bsim3_v32_writes_a_record_for_each_bound_ngspice_warns_of() {
    let matrix = BsimMatrix::directory("bsim3_v32");
    ExceededLimit::hold_all(&matrix, "safe_operating_area", "SafeOperatingArea", &Bsim3V32SafeOperatingArea::NMOS);
    ExceededLimit::hold_all(&matrix, "safe_operating_area_pmos", "SafeOperatingAreaPmos", &Bsim3V32SafeOperatingArea::pmos());
}

/// The relaxation constant of the non-quasi-static charge node of `Bsim3V32`, `tconst` (the operating-point variable
/// `relaxation_constant`), against the formula of `b3v32temp.c` 689-690 as the model defines it:
/// `u0temp mulu0 elm / (cox weffCV leffCV^3)`. ngspice's instance copy (873) divides by a stale `sqrt(1 + nlx/leff)`
/// where `leffCV^2` is meant, so ngspice is no oracle of it; the cells compare it only through cards that compensate.
struct RelaxationConstant;

impl RelaxationConstant {
    /// `u0` of the cards, cm^2/(V s): above 1, so the model reads it divided by 1e4 (`b3v32set.c`).
    const U0: f64 = 670.0;
    /// `ute` of the cards.
    const UTE: f64 = -1.48;
    /// `tnom` of the cards, °C; the run is at its default 27 °C, so `(T / Tnom)^ute` is 1.
    const TNOM: f64 = 27.0;
    /// The run's temperature, K: the default of a run, 27 °C (`REFERENCE_TEMPERATURE` of `std::spice`).
    const RUN_KELVIN: f64 = 27.0 + 273.15;
    /// `tox` of the cards, m.
    const TOX: f64 = 1.5e-8;
    /// The drawn length of the instances, m. `xw`, `lint`, `dlc`, `wint`, `dwc` and every length and width term of the
    /// cards are 0 or left out, and `lmlt` is 1, so `leffCV = l + xl` and `weffCV = w`.
    const L: f64 = 3.5e-7;
    /// The drawn width of the instances, m.
    const W: f64 = 1.0e-5;
    /// `xl` of the cards, m.
    const XL: f64 = -3.0e-8;
    /// The permittivity of the oxide over the model's digits, F/m (`EPSOX`).
    const OXIDE_PERMITTIVITY: f64 = 3.453133e-11;

    /// The intended `tconst` of an instance of the cards with `elm` and `mulu0`.
    fn formula(elm: f64, mulu0: f64) -> f64 {
        let ratio = Self::RUN_KELVIN / (Self::TNOM + 273.15); // TRatio, 1 here
        let mobility = Self::U0 / 1.0e4 * ratio.powf(Self::UTE) * mulu0;
        let oxide_capacitance = Self::OXIDE_PERMITTIVITY / Self::TOX;
        let capacitance_length = Self::L + Self::XL;
        mobility * elm / (oxide_capacitance * Self::W * capacitance_length * capacitance_length * capacitance_length)
    }

    /// Holds `m1.relaxation_constant` of the twin `case` (top `top`) to the formula at `elm`.
    fn hold(case: &str, top: &str, elm: f64) {
        let ran = HostOperatingPoint::run(&BsimMatrix::directory("bsim3_v32"), case, top, &["m1.relaxation_constant"]);
        let read = ran.value(&format!("{top}.m1.relaxation_constant"));
        let point = Point::new(case, "m1.relaxation_constant", Coordinate::OperatingPoint);
        ToleranceContract::FUNCTION_GRID.assert(&point, Self::formula(elm, 1.0), read);
    }
}

#[test]
fn the_bsim3_v32_relaxation_constant_is_the_intended_tconst() {
    // deviation BSIM3V32-2: the twins write elm unscaled (5 by default for capmod 0, 2 for capmod 3); the library's tconst
    // is the formula of b3v32temp.c 689-690, the same operations in another order (FUNCTION_GRID)
    RelaxationConstant::hold("amplifier_non_quasi_static_capmod0", "AmplifierNonQuasiStaticCapmod0", 5.0);
    RelaxationConstant::hold("amplifier_non_quasi_static_capmod3", "AmplifierNonQuasiStaticCapmod3", 2.0);
}

#[test]
fn the_bsim3_version_3_1_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3_v1");
    assert!(cells >= 97 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim3_version_3_0_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3_v0");
    assert!(cells >= 60 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim4_smoke_twins_answer_as_ngspice_does() {
    let (cells, comparisons) = BsimMatrix::walk("smoke");
    assert!(cells == 11 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim4_matrix_answers_as_ngspice_does() {
    let (cells, comparisons) = BsimMatrix::walk("bsim4");
    assert!(cells == 283 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim4_version_4_7_matrix_answers_as_ngspice_does() {
    let (cells, comparisons) = BsimMatrix::walk("bsim4_v7");
    assert!(cells == 216 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim4_version_4_6_matrix_answers_as_ngspice_does() {
    let (cells, comparisons) = BsimMatrix::walk("bsim4_v6");
    assert!(cells == 200 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim4_version_4_5_matrix_answers_as_ngspice_does() {
    let (cells, comparisons) = BsimMatrix::walk("bsim4_v5");
    assert!(cells == 183 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

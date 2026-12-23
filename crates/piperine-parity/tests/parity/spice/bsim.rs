//! Scope: the parity of the BSIM transistors of `std::spice::bsim` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract, and what ngspice-47 computes against its
//! own equations (the channel noise of deviation BSIM-1, the relaxation constants, the records of the safe-operating-area
//! checks), held to closed forms.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use piperine_api::{ApiProject, ApiRecordField, Record, RequestOverrides, Session, Table, TableCell};
use piperine_parity::bench::Bench;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::Ngspice;
use piperine_parity::sinks::Kept;
use piperine_parity::spice::twin_trace::{NoiseProbe, TwinTrace};
use piperine_parity::spice::walker::MatrixWalker;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext};

/// The matrices of the BSIM transistors: `tests/spice/bsim/<matrix>`.
pub(super) struct BsimMatrix;

impl BsimMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bsim").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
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
        for (frequency, density) in trace.noise_density(&NoiseProbe { output: "d0", input: "vg0", instance: "m0", source: "id", sweep: (1e3, 1e6, 4) }) {
            ToleranceContract::NOISE.assert(&Point::new(self.twin, "onoise(m0.id)", Coordinate::Frequency(frequency)), (channel * impedance * impedance).sqrt(), density.sqrt());
        }
        let (coefficient, exponent) = Self::FLICKER;
        for (frequency, density) in trace.noise_density(&NoiseProbe { output: "d0", input: "vg0", instance: "m0", source: "1overf", sweep: (1e3, 1e6, 4) }) {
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
/// not those of its current (deviations BSIM-4, BSIM-5).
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

/// The safe-operating-area records of `Bsim3` (`b3soachk.c` 36-341) on the twins `safe_operating_area` (n-channel) and
/// `safe_operating_area_pmos` (the same bounds on p-channel cards at the mirrored bias) of the `bsim3` matrix: five cards,
/// one per way of giving the bounds, at drain 3 V, gate 2 V, bulk 0.5 V (m4 with its source on the gate node, m5 with its
/// drain on ground, gate on the drain node and source on the gate node). Each of the twenty-eight `emit` sites of the
/// module's reaction is reached on some card. The voltages are those of the internal nodes, behind the 10 Ohm source and
/// drain resistances of the cards.
struct Bsim3SafeOperatingArea;

impl Bsim3SafeOperatingArea {
    /// The warnings ngspice-47 prints for `safe_operating_area.cir` under `.options warn=1`, as records: the instance, the
    /// stream of the module, the voltage and the bound of the message `<V>=<voltage> has exceeded <bound>=<limit>`. A
    /// message ngspice prints twice (m2's `Vgb`, from the block of `vgs_max` and from that of `vgb_max`) is one record.
    const NMOS: [(&'static str, &'static str, f64, f64); 18] = [
        // card a, no reverse bound: Vgs > Vgs_max, Vgb > Vgs_max (vgb_max left out), Vgd > Vgd_max, Vds > Vds_max, Vbd > Vbd_max
        ("m1", "bsim3_bulk_drain_over_voltage", -2.49929, 2.0),
        ("m1", "bsim3_drain_source_over_voltage", 2.99855, 2.0),
        ("m1", "bsim3_gate_bulk_over_voltage", 1.5, 1.0),
        ("m1", "bsim3_gate_drain_over_voltage", -0.999289, 0.5),
        ("m1", "bsim3_gate_source_over_voltage", 1.99926, 1.0),
        // card b, vgb_max and vbs_max given (and m2 off): Vgb > Vgb_max, Vbs > Vbs_max
        ("m2", "bsim3_bulk_source_over_voltage", 0.499265, 0.25),
        ("m2", "bsim3_gate_bulk_over_voltage", 1.5, 1.0),
        // card c, every reverse bound, no vbs_max: Vgs > Vgs_max, Vgd < -Vgdr_max, Vgb > Vgb_max, Vbs > Vbd_max, Vbd < -Vbdr_max
        ("m3", "bsim3_bulk_drain_over_voltage", -2.49929, 2.0),
        ("m3", "bsim3_bulk_source_over_voltage", 0.499265, 0.25),
        ("m3", "bsim3_gate_bulk_over_voltage", 1.5, 1.0),
        ("m3", "bsim3_gate_drain_over_voltage", -0.999289, 0.5),
        ("m3", "bsim3_gate_source_over_voltage", 1.99926, 1.0),
        // card d, every bound both ways: Vgs < -Vgsr_max, Vds > Vds_max, Vgb < -Vgbr_max, Vbs < -Vbsr_max
        ("m4", "bsim3_bulk_source_over_voltage", -1.5, 1.0),
        ("m4", "bsim3_drain_source_over_voltage", 1.0, 0.5),
        ("m4", "bsim3_gate_bulk_over_voltage", -0.5, 0.25),
        ("m4", "bsim3_gate_source_over_voltage", -2.0, 1.0),
        // card e, vgd_max and vbd_max under their reverse bounds, on m5: Vbd > Vbd_max, Vgd > Vgd_max
        ("m5", "bsim3_bulk_drain_over_voltage", 0.498107, 0.25),
        ("m5", "bsim3_gate_drain_over_voltage", 2.99811, 1.0),
    ];

    /// The warnings ngspice-47 prints for `safe_operating_area_pmos.cir` under `.options warn=1`: the same messages with
    /// the voltages of the p-channel cards (`u0` 250, so the internal nodes sit elsewhere), the reverse bounds read with the
    /// polarity as `b3soachk.c` reads them.
    const PMOS: [(&'static str, &'static str, f64, f64); 18] = [
        ("m1", "bsim3_bulk_drain_over_voltage", 2.49973, 2.0),
        ("m1", "bsim3_drain_source_over_voltage", -2.99944, 2.0),
        ("m1", "bsim3_gate_bulk_over_voltage", -1.5, 1.0),
        ("m1", "bsim3_gate_drain_over_voltage", 0.999732, 0.5),
        ("m1", "bsim3_gate_source_over_voltage", -1.99971, 1.0),
        ("m2", "bsim3_bulk_source_over_voltage", -0.499707, 0.25),
        ("m2", "bsim3_gate_bulk_over_voltage", -1.5, 1.0),
        ("m3", "bsim3_bulk_drain_over_voltage", 2.49973, 2.0),
        ("m3", "bsim3_bulk_source_over_voltage", -0.499707, 0.25),
        ("m3", "bsim3_gate_bulk_over_voltage", -1.5, 1.0),
        ("m3", "bsim3_gate_drain_over_voltage", 0.999732, 0.5),
        ("m3", "bsim3_gate_source_over_voltage", -1.99971, 1.0),
        ("m4", "bsim3_bulk_source_over_voltage", 1.5, 1.0),
        ("m4", "bsim3_drain_source_over_voltage", -1.0, 0.5),
        ("m4", "bsim3_gate_bulk_over_voltage", 0.5, 0.25),
        ("m4", "bsim3_gate_source_over_voltage", 2.0, 1.0),
        ("m5", "bsim3_bulk_drain_over_voltage", -0.499259, 0.25),
        ("m5", "bsim3_gate_drain_over_voltage", -2.99926, 1.0),
    ];

    /// Holds the records of the twin `case` (top `top`) to `wanted`, ngspice's warnings for the same deck.
    fn hold(case: &str, top: &str, wanted: &[(&str, &str, f64, f64)]) {
        let written = HostOperatingPoint::run("bsim3", case, top, &[]).distinct_records(top);
        let streams: Vec<(&str, &str)> = wanted.iter().map(|(instance, stream, _, _)| (*instance, *stream)).collect();
        let found: Vec<(&str, &str)> = written.iter().map(|(instance, stream, _, _)| (instance.as_str(), stream.as_str())).collect();
        assert_eq!(found, streams, "{case}: the records are those of ngspice's warnings: {written:?}");
        for ((instance, stream, voltage, limit), written) in wanted.iter().zip(&written) {
            let quantity = format!("{instance} {stream}");
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(case, &quantity, Coordinate::OperatingPoint), *voltage, written.2);
            assert_eq!(written.3, *limit, "{case}: {quantity}: the limit is the card's bound");
        }
    }
}

#[test]
fn the_bsim3_writes_a_record_for_each_bound_ngspice_warns_of() {
    Bsim3SafeOperatingArea::hold("safe_operating_area", "SafeOperatingArea", &Bsim3SafeOperatingArea::NMOS);
    Bsim3SafeOperatingArea::hold("safe_operating_area_pmos", "SafeOperatingAreaPmos", &Bsim3SafeOperatingArea::PMOS);
}

/// The Elmore constant `tconst` of the non-quasi-static charge node of `Bsim3`, the reported `elmore_constant` of the
/// module, against the formula `b3temp.c` 620-621 writes: `u0temp elm / (cox weffCV leffCV^3)` (deviation BSIM3-3; ngspice's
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
        HostOperatingPoint::run("bsim3", case, top, &["m1.elmore_constant"]).value(&format!("{top}.m1.elmore_constant"))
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

/// The operating point of a twin of a matrix run as the host runs it: its table and the records its reactions wrote.
struct HostOperatingPoint {
    /// The table of the run: a row per printed value.
    table: Table,
    /// Every record the run delivered, in order.
    records: Vec<Record>,
}

impl HostOperatingPoint {
    /// The operating point of the top `top` of the twin `case` of the matrix `matrix`, printing `values` (paths below
    /// the top, an instance's operating-point variable as `m1.<let>`).
    fn run(matrix: &str, case: &str, top: &str, values: &[&str]) -> HostOperatingPoint {
        let path = BsimMatrix::directory(matrix).join(format!("{case}.msl"));
        let project = ApiProject::file(&path).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let overrides = RequestOverrides {
            analysis: Some("op".to_string()),
            top: Some(top.to_string()),
            print: values.iter().map(|value| value.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let kept = Rc::new(RefCell::new(Kept::default()));
        let table = session.run(kept.clone()).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let records = kept.borrow().0.clone();
        HostOperatingPoint { table, records }
    }

    /// The value of the row `name` (a path from the top, `Top.m1.vth`) of the table.
    fn value(&self, name: &str) -> f64 {
        let row = self.table.rows.iter().find(|row| row[0] == TableCell::Text(name.to_string())).unwrap_or_else(|| panic!("no row `{name}` in {:?}", self.table.rows));
        let column = self.table.columns.iter().position(|column| column == "value").expect("a column `value`");
        match &row[column] {
            TableCell::Real(value) => *value,
            other => panic!("`{name}` is no real: {other:?}"),
        }
    }

    /// The real field `field` of `record`.
    fn field(record: &Record, field: &str) -> f64 {
        match record.fields.iter().find(|(name, _)| name == field) {
            Some((_, ApiRecordField::Real(value))) => *value,
            other => panic!("no real `{field}` in {record:?}: {other:?}"),
        }
    }

    /// The distinct records of the run: the instance below `top`, the stream, the voltage and the limit; a record the
    /// reaction writes again at the same bias is counted once.
    fn distinct_records(&self, top: &str) -> Vec<(String, String, f64, f64)> {
        let mut found: Vec<(String, String, f64, f64)> = Vec::new();
        for record in &self.records {
            let instance = record.instance.strip_prefix(&format!("{top}.")).unwrap_or(&record.instance).to_string();
            let entry = (instance, record.stream.clone(), Self::field(record, "voltage"), Self::field(record, "limit"));
            if !found.iter().any(|seen| seen.0 == entry.0 && seen.1 == entry.1 && seen.3 == entry.3) {
                found.push(entry);
            }
        }
        found.sort_by(|a, b| (a.0.as_str(), a.1.as_str()).cmp(&(b.0.as_str(), b.1.as_str())));
        found
    }
}

/// The safe-operating-area records of `Bsim3V32` (`b3v32soachk.c` 36-341) on the twins `safe_operating_area` (n-channel)
/// and `safe_operating_area_pmos` (the same cards at the mirrored bias): five cards, one per way of giving the bounds,
/// at drain 3 V, gate 2 V, bulk 0.5 V (m4 with its source on the gate node, m5 with its drain on ground, gate on the
/// drain node and source on the gate node), every voltage negated for the p-channel. Each of the seventeen `emit` sites of
/// the module's reaction is reached on some card.
struct Bsim3V32SafeOperatingArea;

impl Bsim3V32SafeOperatingArea {
    /// The warnings ngspice-47 prints for `safe_operating_area.cir` under `.options warn=1`, as records: the instance,
    /// the stream of the module, the voltage and the bound of the message `<V>=<voltage> has exceeded <bound>=<limit>`,
    /// for the n-channel twin. A message ngspice prints twice (m2's `Vgb`, from the blocks of `vgsr_max` and of
    /// `vgbr_max`) is one record here.
    const NMOS: [(&'static str, &'static str, f64, f64); 18] = [
        // card a, no reverse bound: Vgs=2 > Vgs_max=1, Vgb=1.5 > Vgs_max=1, Vgd=-1 > Vgd_max=0.5, Vds=3 > Vds_max=2, Vbd=-2.5 > Vbd_max=2
        ("m1", "bsim3v32_bulk_drain_over_voltage", -2.5, 2.0),
        ("m1", "bsim3v32_drain_source_over_voltage", 3.0, 2.0),
        ("m1", "bsim3v32_gate_bulk_over_voltage", 1.5, 1.0),
        ("m1", "bsim3v32_gate_drain_over_voltage", -1.0, 0.5),
        ("m1", "bsim3v32_gate_source_over_voltage", 2.0, 1.0),
        // card b, vgb_max and vbs_max given: Vgb=1.5 > Vgb_max=1, Vbs=0.5 > Vbs_max=0.25
        ("m2", "bsim3v32_bulk_source_over_voltage", 0.5, 0.25),
        ("m2", "bsim3v32_gate_bulk_over_voltage", 1.5, 1.0),
        // card c, every reverse bound, no vbs_max: Vgs=2 > Vgs_max=1, Vgd=-1 > Vgdr_max=0.5, Vgb=1.5 > Vgb_max=1,
        // Vbs=0.5 > Vbd_max=0.25, Vbd=-2.5 > Vbdr_max=2
        ("m3", "bsim3v32_bulk_drain_reverse_over_voltage", -2.5, 2.0),
        ("m3", "bsim3v32_bulk_source_over_voltage", 0.5, 0.25),
        ("m3", "bsim3v32_gate_bulk_over_voltage", 1.5, 1.0),
        ("m3", "bsim3v32_gate_drain_reverse_over_voltage", -1.0, 0.5),
        ("m3", "bsim3v32_gate_source_over_voltage", 2.0, 1.0),
        // card d, every bound both ways: Vgs=-2 > Vgsr_max=1, Vds=1 > Vds_max=0.5, Vgb=-0.5 > Vgbr_max=0.25, Vbs=-1.5 > Vbsr_max=1
        ("m4", "bsim3v32_bulk_source_reverse_over_voltage", -1.5, 1.0),
        ("m4", "bsim3v32_drain_source_over_voltage", 1.0, 0.5),
        ("m4", "bsim3v32_gate_bulk_reverse_over_voltage", -0.5, 0.25),
        ("m4", "bsim3v32_gate_source_reverse_over_voltage", -2.0, 1.0),
        // card e, vgd_max and vbd_max under their reverse bounds, on m5: Vbd=0.5 > Vbd_max=0.25, Vgd=3 > Vgd_max=1
        ("m5", "bsim3v32_bulk_drain_over_voltage", 0.5, 0.25),
        ("m5", "bsim3v32_gate_drain_over_voltage", 3.0, 1.0),
    ];

    /// Holds the records of the twin `case` (top `top`) to ngspice's warnings, each voltage times `sign` (1 for the
    /// n-channel twin, -1 for the p-channel one: ngspice prints the same messages with the voltages negated).
    fn hold(case: &str, top: &str, sign: f64) {
        let written = HostOperatingPoint::run("bsim3_v32", case, top, &[]).distinct_records(top);
        let wanted: Vec<(&str, &str)> = Self::NMOS.iter().map(|(instance, stream, _, _)| (*instance, *stream)).collect();
        let found: Vec<(&str, &str)> = written.iter().map(|(instance, stream, _, _)| (instance.as_str(), stream.as_str())).collect();
        assert_eq!(found, wanted, "{case}: the records are those of ngspice's warnings: {written:?}");
        for ((instance, stream, voltage, limit), written) in Self::NMOS.iter().zip(&written) {
            let quantity = format!("{instance} {stream}");
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(case, &quantity, Coordinate::OperatingPoint), sign * voltage, written.2);
            assert_eq!(written.3, *limit, "{case}: {quantity}: the limit is the card's bound");
        }
    }
}

#[test]
fn the_bsim3_v32_writes_a_record_for_each_bound_ngspice_warns_of() {
    Bsim3V32SafeOperatingArea::hold("safe_operating_area", "SafeOperatingArea", 1.0);
    Bsim3V32SafeOperatingArea::hold("safe_operating_area_pmos", "SafeOperatingAreaPmos", -1.0);
}

/// The relaxation constant of the non-quasi-static charge node of `Bsim3V32`, `tconst` (the operating-point variable
/// `relaxation_constant`), against the formula of `b3v32temp.c` 689-690 as the model defines it (deviation BSIM3V32-2):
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
        let ran = HostOperatingPoint::run("bsim3_v32", case, top, &["m1.relaxation_constant"]);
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
    assert!(cells == 185 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

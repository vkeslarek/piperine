//! Scope: the ngspice fixtures of `tests/e2e/twins/` that carry no `.msl` beside them, and the MSL twin of each; the twin places the `std::spice` models, ngspice runs the fixture itself, and every quantity the fixture reads is
//! compared under the `ToleranceContract` of its analysis. The table below is the whole list: the guard in `corpus.rs`
//! fails on a fixture with no entry. A twin beside a fixture would owe a command and its printed output, so these live
//! with the parity targets: under `tests/spice/` where the matrix of the model already holds the circuit, under
//! `tests/fixture_twins/` where it does not.

use std::path::PathBuf;

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::golden::Golden;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::spice::harmonics::HarmonicTable;
use piperine_parity::waveform::Waveform;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalogVariable, AnalysisContext, NodeIdentifier, NoiseAnalysisOptions, PoleZeroOptions, TransferInput, TransientAnalysisOptions};

/// The operating points of a fixture that runs at several temperatures: each temperature in degrees Celsius with its
/// exports, `(export, node)`.
type TemperatureRuns = &'static [(f64, &'static [(&'static str, &'static str)])];

/// What a fixture reads, and how its twin is run to give the same.
pub(super) enum Reading {
    /// The node voltages of the operating point, printed as `v(<node>)`.
    OperatingPoint(&'static [&'static str]),
    /// Operating points at temperatures, each node exported to a `wrdata` file of its own.
    Temperatures(TemperatureRuns),
    /// A DC sweep of the `dc` of the source `swept`, the current of the source `measured` exported as
    /// `<fixture>_sweep`.
    Sweep { swept: &'static str, measured: &'static str, rows: usize },
    /// The output density of a noise run at `node`, exported as `<fixture>_psd`.
    Noise { node: &'static str, rows: usize },
    /// The voltage of `node` over a transient to `stop` with steps of at most `step`, exported as `<fixture>_tran`.
    Transient { node: &'static str, stop: f64, step: f64, rows: usize },
    /// The complex voltage of `node` over a logarithmic AC sweep, exported as `<fixture>_ac`.
    SweptAc { node: &'static str, rows: usize },
    /// The complex voltage of `node` at the one frequency of an AC run, printed as `v(<node>)`.
    PrintedAc { node: &'static str, frequency: f64 },
    /// The one pole of the network a current source from `input` to ground drives, read at `output`, printed by
    /// `.print pz all`.
    Pole { input: &'static str, output: &'static str },
    /// The harmonics 1 to `count` of `node` over a transient, ngspice's `fourier` table of `v(<node>)`.
    Harmonics { node: &'static str, fundamental: f64, stop: f64, step: f64, count: usize },
}

/// One fixture and its twin.
pub(super) struct FixtureTwin {
    /// The stem of `tests/e2e/twins/<fixture>.cir`.
    pub(super) fixture: &'static str,
    /// The family of fixtures it is checked with.
    pub(super) family: &'static str,
    /// The twin, from the crate root.
    pub(super) model: &'static str,
    /// What is read and compared.
    reading: Reading,
}

impl FixtureTwin {
    /// Every fixture with no `.msl` beside it.
    pub(super) const ALL: &'static [FixtureTwin] = &[
        FixtureTwin { fixture: "bjt_ce", family: "bjt", model: "tests/spice/bipolar/characteristics/bjt_ce.msl", reading: Reading::OperatingPoint(&["col", "base"]) },
        FixtureTwin { fixture: "bjt_mirror", family: "bjt", model: "tests/spice/bipolar/characteristics/bjt_mirror.msl", reading: Reading::OperatingPoint(&["ref", "out"]) },
        FixtureTwin {
            fixture: "temp_bjt",
            family: "bjt",
            model: "tests/spice/bipolar/characteristics/temp_bjt_cold.msl",
            reading: Reading::Temperatures(&[(-25.0, &[("temp_bjt_tm25", "c"), ("temp_bjt_sat_tm25", "c2")]), (100.0, &[("temp_bjt_t100", "c"), ("temp_bjt_sat_t100", "c2")])]),
        },
        FixtureTwin { fixture: "four_diode", family: "diode", model: "tests/spice/diode/diodes/four_diode.msl", reading: Reading::Harmonics { node: "out", fundamental: 1e6, stop: 3e-6, step: 2e-10, count: 3 } },
        FixtureTwin { fixture: "rdiode", family: "diode", model: "tests/spice/diode/diodes/rdiode.msl", reading: Reading::OperatingPoint(&["out", "vin"]) },
        FixtureTwin { fixture: "temp_diode", family: "diode", model: "tests/spice/diode/diodes/temperature_zero.msl", reading: Reading::Temperatures(&[(0.0, &[("temp_diode_t0", "out")]), (75.0, &[("temp_diode_t75", "out")])]) },
        FixtureTwin { fixture: "tran_clipper", family: "diode", model: "tests/spice/diode/diodes/tran_clipper.msl", reading: Reading::Transient { node: "vout", stop: 2e-3, step: 2e-6, rows: 101 } },
        FixtureTwin { fixture: "disto_diode", family: "diode", model: "tests/fixture_twins/disto_diode.msl", reading: Reading::PrintedAc { node: "out", frequency: 1e6 } },
        FixtureTwin { fixture: "homotopy_bias", family: "homotopy", model: "tests/fixture_twins/homotopy_bias.msl", reading: Reading::OperatingPoint(&["a", "e", "h"]) },
        FixtureTwin { fixture: "homotopy_sink", family: "homotopy", model: "tests/fixture_twins/homotopy_sink.msl", reading: Reading::OperatingPoint(&["a", "e", "h"]) },
        FixtureTwin { fixture: "jfet_bias", family: "jfet", model: "tests/spice/jfet/jfet/jfet_bias.msl", reading: Reading::OperatingPoint(&["d"]) },
        FixtureTwin { fixture: "jfet_id_vds", family: "jfet", model: "tests/spice/jfet/jfet/jfet_id_vds.msl", reading: Reading::Sweep { swept: "vd", measured: "vd", rows: 26 } },
        FixtureTwin { fixture: "noise_jfet", family: "jfet", model: "tests/fixture_twins/noise_jfet.msl", reading: Reading::Noise { node: "d", rows: 21 } },
        FixtureTwin { fixture: "noise_jfet_nlev3", family: "jfet", model: "tests/fixture_twins/noise_jfet_nlev3.msl", reading: Reading::Noise { node: "d", rows: 21 } },
        FixtureTwin { fixture: "nmos_fixed", family: "mos1", model: "tests/spice/mosfet/mos1/nmos_fixed.msl", reading: Reading::OperatingPoint(&["d", "g"]) },
        FixtureTwin { fixture: "nmos_id_vds", family: "mos1", model: "tests/spice/mosfet/mos1/nmos_id_vds.msl", reading: Reading::Sweep { swept: "vd", measured: "vd", rows: 26 } },
        FixtureTwin { fixture: "nmos_id_vgs", family: "mos1", model: "tests/spice/mosfet/mos1/nmos_id_vgs.msl", reading: Reading::Sweep { swept: "vg", measured: "vd", rows: 21 } },
        FixtureTwin { fixture: "nmos_load", family: "mos1", model: "tests/spice/mosfet/mos1/nmos_load.msl", reading: Reading::OperatingPoint(&["d"]) },
        FixtureTwin { fixture: "uic_mos", family: "mos1", model: "tests/fixture_twins/uic_mos.msl", reading: Reading::Transient { node: "out", stop: 5e-6, step: 5e-9, rows: 100 } },
        FixtureTwin { fixture: "noise_mos_linear", family: "mos1", model: "tests/spice/mosfet/mos1/noise_mos_linear.msl", reading: Reading::Noise { node: "d", rows: 21 } },
        FixtureTwin { fixture: "noise_mos_cox0", family: "mos1", model: "tests/spice/mosfet/mos1/noise_mos_cox0.msl", reading: Reading::Noise { node: "d", rows: 11 } },
        FixtureTwin { fixture: "noise_mos_tox1e7", family: "mos1", model: "tests/spice/mosfet/mos1/noise_mos_tox1e7.msl", reading: Reading::Noise { node: "d", rows: 11 } },
        FixtureTwin { fixture: "nmos2_fixed", family: "mos2", model: "tests/spice/mosfet/mos2/nmos2_fixed.msl", reading: Reading::OperatingPoint(&["d", "g"]) },
        FixtureTwin { fixture: "nmos2_id_vds", family: "mos2", model: "tests/spice/mosfet/mos2/nmos2_id_vds.msl", reading: Reading::Sweep { swept: "vd", measured: "vd", rows: 26 } },
        FixtureTwin { fixture: "nmos2_id_vgs", family: "mos2", model: "tests/spice/mosfet/mos2/nmos2_id_vgs.msl", reading: Reading::Sweep { swept: "vg", measured: "vd", rows: 26 } },
        FixtureTwin { fixture: "nmos2_load", family: "mos2", model: "tests/spice/mosfet/mos2/nmos2_load.msl", reading: Reading::OperatingPoint(&["d"]) },
        FixtureTwin { fixture: "noise_mos2_linear", family: "mos2", model: "tests/spice/mosfet/mos2/noise_mos2_linear.msl", reading: Reading::Noise { node: "d", rows: 21 } },
        FixtureTwin { fixture: "nmos3_fixed", family: "mos3", model: "tests/spice/mosfet/mos3/nmos3_fixed.msl", reading: Reading::OperatingPoint(&["d", "g"]) },
        FixtureTwin { fixture: "nmos3_id_vds", family: "mos3", model: "tests/spice/mosfet/mos3/nmos3_id_vds.msl", reading: Reading::Sweep { swept: "vd", measured: "vd", rows: 26 } },
        FixtureTwin { fixture: "nmos3_id_vgs", family: "mos3", model: "tests/spice/mosfet/mos3/nmos3_id_vgs.msl", reading: Reading::Sweep { swept: "vg", measured: "vd", rows: 26 } },
        FixtureTwin { fixture: "nmos3_load", family: "mos3", model: "tests/spice/mosfet/mos3/nmos3_load.msl", reading: Reading::OperatingPoint(&["d"]) },
        FixtureTwin { fixture: "noise_mos3_linear", family: "mos3", model: "tests/spice/mosfet/mos3/noise_mos3_linear.msl", reading: Reading::Noise { node: "d", rows: 21 } },
        FixtureTwin { fixture: "noise_csw", family: "switch", model: "tests/fixture_twins/noise_csw.msl", reading: Reading::Noise { node: "a", rows: 11 } },
        FixtureTwin { fixture: "noise_switch_off", family: "switch", model: "tests/fixture_twins/noise_switch_off.msl", reading: Reading::Noise { node: "a", rows: 11 } },
        FixtureTwin { fixture: "pz_rc", family: "passive", model: "tests/fixture_twins/pz_rc.msl", reading: Reading::Pole { input: "input", output: "out" } },
        FixtureTwin { fixture: "tran_pwl_rc", family: "passive", model: "tests/fixture_twins/tran_pwl_rc.msl", reading: Reading::Transient { node: "out", stop: 10e-6, step: 10e-9, rows: 100 } },
        FixtureTwin { fixture: "tran_square_rc", family: "passive", model: "tests/fixture_twins/tran_square_rc.msl", reading: Reading::Transient { node: "out", stop: 42e-6, step: 10e-9, rows: 420 } },
        FixtureTwin { fixture: "urc_fmax", family: "urc", model: "tests/fixture_twins/urc_fmax.msl", reading: Reading::OperatingPoint(&["vin", "vout"]) },
        FixtureTwin { fixture: "urc_lump2", family: "urc", model: "tests/fixture_twins/urc_lump2.msl", reading: Reading::OperatingPoint(&["vin", "vout"]) },
        FixtureTwin { fixture: "urc_lump5", family: "urc", model: "tests/fixture_twins/urc_lump5.msl", reading: Reading::OperatingPoint(&["vin", "vout"]) },
        FixtureTwin { fixture: "urc_lump10", family: "urc", model: "tests/fixture_twins/urc_lump10.msl", reading: Reading::OperatingPoint(&["vin", "vout"]) },
        FixtureTwin { fixture: "urc_isperl", family: "urc", model: "tests/fixture_twins/urc_isperl.msl", reading: Reading::OperatingPoint(&["in", "out"]) },
        FixtureTwin { fixture: "urc_taper", family: "urc", model: "tests/fixture_twins/urc_taper.msl", reading: Reading::SweptAc { node: "out", rows: 41 } },
    ];

    /// The twin's file.
    pub(super) fn path(&self) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(self.model)
    }

    /// Compares every fixture of `family` with its twin; a family with no fixture fails.
    pub(super) fn compare_family(family: &str) {
        let members: Vec<&FixtureTwin> = Self::ALL.iter().filter(|twin| twin.family == family).collect();
        assert!(!members.is_empty(), "no fixture of the family `{family}`");
        for twin in members {
            twin.compare();
        }
    }

    /// Runs ngspice on the fixture and the twin on the solver, and holds each quantity the fixture reads; with the
    /// comparison disabled the twin is built and nothing is compared.
    fn compare(&self) {
        let reference = Ngspice::from_environment().run(self.fixture);
        let mut bench = Bench::load_file(self.fixture, self.path());
        let NgspiceReference::Golden(golden) = &reference else { return };
        match &self.reading {
            Reading::OperatingPoint(nodes) => self.operating_point(&mut bench, golden, nodes),
            Reading::Temperatures(runs) => self.temperatures(&mut bench, golden, *runs),
            Reading::Sweep { swept, measured, rows } => self.sweep(&mut bench, golden, swept, measured, *rows),
            Reading::Noise { node, rows } => self.noise(&mut bench, golden, node, *rows),
            Reading::Transient { node, stop, step, rows } => self.transient(&mut bench, golden, node, (*stop, *step), *rows),
            Reading::SweptAc { node, rows } => self.swept_ac(&mut bench, golden, node, *rows),
            Reading::PrintedAc { node, frequency } => self.printed_ac(&mut bench, golden, node, *frequency),
            Reading::Pole { input, output } => self.pole(&mut bench, golden, input, output),
            Reading::Harmonics { node, fundamental, stop, step, count } => self.harmonics(&mut bench, golden, node, *fundamental, (*stop, *step), *count),
        }
    }

    /// The point of a comparison of this fixture.
    fn point<'p>(&'p self, golden: &'p Golden, quantity: &'p str, at: Coordinate) -> Point<'p> {
        Point::new(self.fixture, quantity, at).with_ngspice(golden.version())
    }

    /// The name the twin gives the fixture's `node`: `in` is a keyword with no raw identifier (Appendix A.1 rule 5), so the
    /// twins write `input` for it, and a keyword names no net of a twin, so they write `reference` for `ref`.
    fn twin_node(node: &str) -> &str {
        match node {
            "in" => "input",
            "ref" => "reference",
            _ => node,
        }
    }

    /// The operating point's node voltages, under `DC_VOLTAGE`.
    fn operating_point(&self, bench: &mut Bench, golden: &Golden, nodes: &[&str]) {
        let solved = bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().unwrap_or_else(|error| panic!("{}: the operating point does not solve: {error}", self.fixture));
        for node in nodes {
            let quantity = format!("v({node})");
            let actual = solved.get_node(&bench.node(Self::twin_node(node))).unwrap_or_else(|| panic!("{}: no {quantity}", self.fixture));
            ToleranceContract::DC_VOLTAGE.assert(&self.point(golden, &quantity, Coordinate::OperatingPoint), golden.printed(&quantity), actual);
        }
    }

    /// The operating points at each temperature, under `DC_VOLTAGE`.
    fn temperatures(&self, bench: &mut Bench, golden: &Golden, runs: TemperatureRuns) {
        for (celsius, exports) in runs {
            let mut context = AnalysisContext::default();
            context.tolerances.set_temperature(celsius + 273.15);
            let solved = bench.circuit().dc(context).expect("dc").solve().unwrap_or_else(|error| panic!("{}: the operating point at {celsius} C does not solve: {error}", self.fixture));
            for (export, node) in *exports {
                let actual = solved.get_node(&bench.node(node)).unwrap_or_else(|| panic!("{}: no v({node})", self.fixture));
                let rows = golden.real(export);
                golden.expect_rows(export, &rows, 1);
                ToleranceContract::DC_VOLTAGE.assert(&self.point(golden, export, Coordinate::OperatingPoint), rows[0].1, actual);
            }
        }
    }

    /// The current of `measured` at each value of the sweep of `swept`, under `DC_CURRENT`.
    fn sweep(&self, bench: &mut Bench, golden: &Golden, swept: &str, measured: &str, expected_rows: usize) {
        let export = format!("{}_sweep", self.fixture);
        let rows = golden.real(&export);
        golden.expect_rows(&export, &rows, expected_rows);
        let source = bench.source(measured);
        let quantity = format!("i({measured})");
        for (value, wanted) in rows {
            bench.set(swept, "dc", value);
            let solved = bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().unwrap_or_else(|error| panic!("{}: the solve at {value} fails: {error}", self.fixture));
            let actual = solved.get_branch(source.clone()).unwrap_or_else(|| panic!("{}: no {quantity} at {value}", self.fixture));
            ToleranceContract::DC_CURRENT.assert(&self.point(golden, &quantity, Coordinate::Sweep(value)), wanted, actual);
        }
    }

    /// The output noise density at each frequency of ngspice's export, under `NOISE`.
    fn noise(&self, bench: &mut Bench, golden: &Golden, node: &str, expected_rows: usize) {
        let export = format!("{}_psd", self.fixture);
        let rows = golden.real(&export);
        golden.expect_rows(&export, &rows, expected_rows);
        let sweep_options = AcSweepAnalysisOptions { start_frequency: rows[0].0, stop_frequency: rows[rows.len() - 1].0, steps: rows.len(), logarithmic: true };
        let options = NoiseAnalysisOptions { sweep_options, output_node: bench.node(node), reference_node: NodeIdentifier::Gnd, input_source_name: None, output_flow: None };
        let mut noise = bench.circuit().noise(options, AnalysisContext::default()).unwrap_or_else(|error| panic!("{}: the noise analysis does not start: {error}", self.fixture));
        let result = noise.solve().unwrap_or_else(|error| panic!("{}: the noise sweep does not solve: {error}", self.fixture));
        golden.same_grid(&export, &result.frequencies);
        for ((frequency, wanted), squared) in rows.iter().zip(&result.out_noise_squared) {
            ToleranceContract::NOISE.assert(&self.point(golden, "onoise", Coordinate::Frequency(*frequency)), *wanted, squared.sqrt());
        }
    }

    /// The waveform of `node` over a transient to one step past `stop`, so the last printed time lies inside it.
    fn waveform(&self, bench: &mut Bench, node: &str, (stop, step): (f64, f64)) -> Waveform {
        let mut options = TransientAnalysisOptions::new(stop + step, step);
        options.max_time_step = step;
        let identifier = bench.node(node);
        let result = bench.circuit().transient(options, AnalysisContext::default()).expect("transient").solve().unwrap_or_else(|error| panic!("{}: the transient does not solve: {error}", self.fixture));
        let (times, values) = result.iter().map(|moment| (moment.time(), moment.get_node(&identifier).unwrap_or_else(|| panic!("{}: no v({node})", self.fixture)))).unzip();
        Waveform::new(times, values)
    }

    /// `node` at each printed time, under `TRAN_VOLTAGE`.
    fn transient(&self, bench: &mut Bench, golden: &Golden, node: &str, span: (f64, f64), expected_rows: usize) {
        let export = format!("{}_tran", self.fixture);
        let rows = golden.real(&export);
        golden.expect_rows(&export, &rows, expected_rows);
        let waveform = self.waveform(bench, node, span);
        let quantity = format!("v({node})");
        for (time, wanted) in rows {
            let actual = waveform.at_second_order(time).unwrap_or_else(|| panic!("{}: the time {time:e} s lies outside the result", self.fixture));
            ToleranceContract::TRAN_VOLTAGE.assert(&self.point(golden, &quantity, Coordinate::Time(time)), wanted, actual);
        }
    }

    /// Magnitude and phase of one complex value, under `AC_MAGNITUDE` and `AC_PHASE`.
    fn complex(&self, golden: &Golden, node: &str, frequency: f64, wanted: (f64, f64), actual: (f64, f64)) {
        let magnitude = format!("|v({node})|");
        ToleranceContract::AC_MAGNITUDE.assert(&self.point(golden, &magnitude, Coordinate::Frequency(frequency)), wanted.0, actual.0);
        if ToleranceContract::phase_applies(wanted.0) {
            let phase = format!("arg v({node})");
            ToleranceContract::AC_PHASE.assert(&self.point(golden, &phase, Coordinate::Frequency(frequency)), wanted.1, actual.1);
        }
    }

    /// `node` at each frequency of ngspice's export.
    fn swept_ac(&self, bench: &mut Bench, golden: &Golden, node: &str, expected_rows: usize) {
        let export = format!("{}_ac", self.fixture);
        let rows = golden.complex(&export);
        golden.expect_rows(&export, &rows, expected_rows);
        let options = AcSweepAnalysisOptions { start_frequency: rows[0].0, stop_frequency: rows[rows.len() - 1].0, steps: rows.len(), logarithmic: true };
        let identifier = bench.node(node);
        let sweep = bench.circuit().ac(AnalysisContext::default()).expect("ac").solve_sweep(options).unwrap_or_else(|error| panic!("{}: the sweep does not solve: {error}", self.fixture));
        let grid: Vec<f64> = sweep.iter().map(|step| step.frequency).collect();
        golden.same_grid(&export, &grid);
        for ((frequency, wanted), step) in rows.iter().zip(sweep.iter()) {
            let actual = step.get_node(&identifier).unwrap_or_else(|| panic!("{}: no v({node}) at {frequency}", self.fixture));
            self.complex(golden, node, *frequency, (wanted.magnitude(), wanted.phase()), (actual.norm(), actual.arg()));
        }
    }

    /// `node` at the one `frequency` of the run.
    fn printed_ac(&self, bench: &mut Bench, golden: &Golden, node: &str, frequency: f64) {
        let options = AcSweepAnalysisOptions { start_frequency: frequency, stop_frequency: frequency, steps: 1, logarithmic: true };
        let identifier = bench.node(node);
        let sweep = bench.circuit().ac(AnalysisContext::default()).expect("ac").solve_sweep(options).unwrap_or_else(|error| panic!("{}: the sweep does not solve: {error}", self.fixture));
        let step = sweep.iter().next().unwrap_or_else(|| panic!("{}: the sweep holds no step", self.fixture));
        let actual = step.get_node(&identifier).unwrap_or_else(|| panic!("{}: no v({node})", self.fixture));
        let wanted = golden.printed_complex(&format!("v({node})"));
        self.complex(golden, node, frequency, (wanted.magnitude(), wanted.phase()), (actual.norm(), actual.arg()));
    }

    /// The network's one pole, both parts under `PZ_ROOT`. `.print pz all` prints a table whose rows are
    /// `<index> <real>, <imaginary>`.
    fn pole(&self, bench: &mut Bench, golden: &Golden, input: &str, output: &str) {
        let rows: Vec<&str> = golden.stdout().lines().skip_while(|line| !line.starts_with("Index")).filter(|line| line.starts_with(|first: char| first.is_ascii_digit())).collect();
        let [row] = rows.as_slice() else { panic!("{}: ngspice lists one pole: {rows:?}\n{}", self.fixture, golden.captured()) };
        let parts: Vec<f64> = row.split_whitespace().skip(1).map(|part| part.trim_end_matches(',').parse().unwrap_or_else(|_| panic!("{}: {row:?} holds no number", self.fixture))).collect();
        let [real, imaginary] = parts.as_slice() else { panic!("{}: a pole has two parts: {row:?}", self.fixture) };
        let options = PoleZeroOptions { input: TransferInput::Current { plus: bench.node(input), minus: NodeIdentifier::Gnd }, output: AnalogVariable::Node(bench.node(output)), output_ref: None };
        let poles = bench.circuit().pz(options, AnalysisContext::default()).unwrap_or_else(|error| panic!("{}: the pencil does not extract: {error}", self.fixture)).poles().unwrap_or_else(|error| panic!("{}: no poles: {error}", self.fixture));
        let [pole] = poles.as_slice() else { panic!("{}: the twin has one pole: {poles:?}", self.fixture) };
        ToleranceContract::PZ_ROOT.assert(&self.point(golden, "pole(1) re", Coordinate::OperatingPoint), *real, pole.re);
        ToleranceContract::PZ_ROOT.assert(&self.point(golden, "pole(1) im", Coordinate::OperatingPoint), *imaginary, pole.im);
    }

    /// Harmonics 1 to `count` of `node`, both sides summed as ngspice's `fourier` sums them, under `AC_MAGNITUDE`
    /// (the contract of the diode matrix's distortion cell).
    fn harmonics(&self, bench: &mut Bench, golden: &Golden, node: &str, fundamental: f64, span: (f64, f64), count: usize) {
        let wanted = HarmonicTable::printed(golden.stdout(), &format!("v({node})")).unwrap_or_else(|error| panic!("{}: {error}", self.fixture));
        let waveform = self.waveform(bench, node, span);
        let actual = HarmonicTable::measure(&waveform, fundamental, count + 1).unwrap_or_else(|error| panic!("{}: {error}", self.fixture));
        wanted.assert_against(&actual, count, ToleranceContract::AC_MAGNITUDE, self.fixture, golden.version());
    }
}

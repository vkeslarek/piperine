//! Scope: the parity of the independent sources of `std::spice::source` with ngspice-47 (design §6.2): the matrix of each device
//! walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use piperine_abi::shape::specification::LinkageKind;
use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_solver::prelude::{AnalysisContext, DcSolver, HomotopyDriver};
use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::harmonics::RandomStatistics;
use piperine_parity::spice::walker::MatrixWalker;
use piperine_parity::spice::twin_trace::TwinTrace;

/// The matrices of the independent sources: `tests/spice/source/<device>`.
pub(super) struct SourceMatrix;

/// The one run of 32768 samples alive at a time: each holds 1.5 to 2.3 GB, so the tests that make one take this lock and
/// the `spice::` group stays inside its memory at any thread count.
static LONG_RUN: Mutex<()> = Mutex::new(());

/// The lock of [`LONG_RUN`].
struct LongRun;

impl LongRun {
    /// Waits until no other long run is alive; a test that failed while holding it leaves it usable.
    fn hold() -> MutexGuard<'static, ()> {
        LONG_RUN.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl SourceMatrix {
    /// Walks the one cell of the matrix `statistics` whose case is `case`: a run of 32768 samples, in a test of its own and
    /// one at a time ([`LongRun`]), so the memory of the group is that of one run.
    fn statistics(case: &str) -> usize {
        let _alone = LongRun::hold();
        let walker = MatrixWalker::new(&Self::directory("statistics"), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk_case(case).unwrap_or_else(|failure| panic!("{failure}"));
        walked.iter().map(|cell| cell.comparisons).sum()
    }
}

impl SourceMatrix {
    /// The directory of the matrix of `device`.
    fn directory(device: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/source").join(device)
    }

    /// Walks the matrix of `device` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(device: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(device), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_independent_sources_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = SourceMatrix::walk("independent");
    assert!(cells >= 2 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_waveforms_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = SourceMatrix::walk("waveform");
    assert!(cells >= 4 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// A random waveform of `tests/spice/source/random`, run once and read at a grid of times.
struct RandomRun;

impl RandomRun {
    /// The samples read at `offset` of each of `count` steps of `step` seconds.
    fn samples(case: &str, step: f64, count: usize, offset: f64) -> Vec<f64> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/source/random").join(format!("{case}.msl"));
        let waveform = TwinTrace::load(case, path).waveform("out", step * count as f64, step);
        TwinTrace::samples(&waveform, step, count, offset)
    }

    /// The mean and the variance of `samples`.
    fn moments(samples: &[f64]) -> (f64, f64) {
        let count = samples.len() as f64;
        let mean = samples.iter().sum::<f64>() / count;
        (mean, samples.iter().map(|value| (value - mean) * (value - mean)).sum::<f64>() / count)
    }

    /// Holds the mean and the variance of `case` to the analytic ones: the mean within six standard errors of the mean, the
    /// variance within six standard errors of a variance whose fourth moment is at most nine times the square (an exponential's).
    fn assert_moments(case: &str, offset: f64, mean: f64, variance: f64) {
        let count = 4000;
        let (found_mean, found_variance) = Self::moments(&Self::samples(case, 1e-6, count, offset));
        let mean_error = 6.0 * (variance / count as f64).sqrt();
        let variance_error = 6.0 * variance * (8.0 / count as f64).sqrt();
        assert!((found_mean - mean).abs() <= mean_error, "{case}: mean {found_mean} against {mean} +- {mean_error}");
        assert!((found_variance - variance).abs() <= variance_error, "{case}: variance {found_variance} against {variance} +- {variance_error}");
    }
}

#[test]
fn a_random_waveform_has_the_moments_of_its_distribution_and_the_same_seed_gives_the_same_run() {
    RandomRun::assert_moments("gaussian", 0.5, 1.0, 4.0);
    RandomRun::assert_moments("uniform", 0.5, 0.5, 3.0);
    RandomRun::assert_moments("exponential", 0.5, 3.0, 4.0);
    RandomRun::assert_moments("poisson", 0.5, 4.0, 4.0);
    RandomRun::assert_moments("white_noise", 0.0, 0.0, 2.25);
    let (telegraph_mean, _) = RandomRun::moments(&RandomRun::samples("telegraph", 1e-6, 4000, 0.5));
    assert!((telegraph_mean - 2.0 / 3.0).abs() <= 0.25, "telegraph: mean {telegraph_mean} against 2/3 (high a third of the time, 2 V)");
    let first = RandomRun::samples("gaussian", 1e-6, 64, 0.5);
    assert_eq!(first, RandomRun::samples("gaussian_again", 1e-6, 64, 0.5), "the same seed gives the same run");
    assert_ne!(first, RandomRun::samples("gaussian_other_seed", 1e-6, 64, 0.5), "another seed gives another run");
}

#[test]
fn the_behavioral_sources_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = SourceMatrix::walk("behavioral");
    assert!(cells >= 1 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_gaussian_samples_have_the_statistics_of_ngspice() {
    assert!(SourceMatrix::statistics("stat_gaussian") > 0);
}

#[test]
fn the_uniform_samples_have_the_statistics_of_ngspice() {
    assert!(SourceMatrix::statistics("stat_uniform") > 0);
}

#[test]
fn the_exponential_samples_have_the_statistics_of_ngspice() {
    assert!(SourceMatrix::statistics("stat_exponential") > 0);
}

#[test]
fn the_poisson_samples_have_the_statistics_of_ngspice() {
    assert!(SourceMatrix::statistics("stat_poisson") > 0);
}

#[test]
fn the_white_noise_samples_have_the_statistics_of_ngspice() {
    assert!(SourceMatrix::statistics("stat_white_noise") > 0);
}

#[test]
fn the_telegraph_samples_have_the_statistics_of_ngspice() {
    assert!(SourceMatrix::statistics("stat_telegraph") > 0);
}

/// The bank of 24 sections of the 1/f noise against Kasdin's closed form: its density read from the library's own deviations
/// and poles over the whole band it claims, and the spectrum of a run of 2^15 samples.
struct FlickerRun;

/// One reading of the bank's density: at `angle` per sample, the density held from the angle `floor` up, at `exponent`.
struct DensityReading {
    angle: f64,
    floor: f64,
    exponent: f64,
}

impl FlickerRun {
    /// The samples of a run of the statistics matrix.
    const LENGTH: usize = 1 << 15;

    /// The angles of `nfmin` the bank is read from: that of the runs (30 Hz at a step of 1 microsecond) and the lowest the `where`
    /// of `nfmin` allows (`nfmin nt = 1e-7`), where the widths are spread widest.
    const FLOORS: [f64; 2] = [2.0 * std::f64::consts::PI * 30e-6, 2.0 * std::f64::consts::PI * 1e-7];

    /// The exponents read: those of the runs and two near the ends of (0, 2).
    const EXPONENTS: [f64; 5] = [0.1, 0.6, 1.0, 1.5, 1.9];

    /// The angles from `floor` to pi the density is read at: two per octave, both ends, and the lowest eight bins of a run.
    fn angles(floor: f64) -> Vec<f64> {
        let octaves = (std::f64::consts::PI / floor).log2();
        let steps = (2.0 * octaves).ceil() as usize;
        let mut angles: Vec<f64> = (0..=steps).map(|step| floor * 2f64.powf(octaves * step as f64 / steps as f64)).collect();
        angles.extend((1..=8).map(|bin| 2.0 * std::f64::consts::PI * bin as f64 / Self::LENGTH as f64).filter(|angle| *angle >= floor));
        angles
    }

    /// Every reading: each floor, exponent and angle.
    fn readings() -> Vec<DensityReading> {
        let mut readings = Vec::new();
        for floor in Self::FLOORS {
            for exponent in Self::EXPONENTS {
                readings.extend(Self::angles(floor).into_iter().map(|angle| DensityReading { angle, floor, exponent }));
            }
        }
        readings
    }

    /// The twin that holds one node at the bank's density of each reading.
    fn density_source(readings: &[DensityReading]) -> String {
        let mut source = String::from("//! The density of the 1/f bank at each reading, one node each.\nuse std::spice::source::waveform::flicker_density;\n\n/// A node held at the density of the bank at one angle.\npub module Reading(r#out: Electrical) {\n    angle: f64;\n    floor: f64;\n    exponent: f64;\n}\n\nanalog for Reading {\n    v(r#out, gnd) +> flicker_density(angle, floor, exponent, 1.0);\n}\n\nmodule Density() {\n");
        for (index, reading) in readings.iter().enumerate() {
            source.push_str(&format!("    signal n{index}: Electrical;\n    let r{index} = Reading {{ angle: {:e}, floor: {:e}, exponent: {:e} }}(n{index});\n", reading.angle, reading.floor, reading.exponent));
        }
        source.push_str("}\n");
        source
    }

    /// Holds the bank's density to Kasdin's `1 / |2 sin(w/2)|^exponent` at every reading under `FLICKER_BANK`.
    fn assert_density() -> usize {
        let readings = Self::readings();
        let directory = tempfile::tempdir().expect("a scratch directory");
        let path = directory.path().join("density.msl");
        std::fs::write(&path, Self::density_source(&readings)).expect("write the twin of the density");
        let nodes: Vec<String> = (0..readings.len()).map(|index| format!("n{index}")).collect();
        let waveforms = TwinTrace::load("flicker_density", path).waveforms(&nodes, 2e-9, 1e-9);
        for (reading, waveform) in readings.iter().zip(waveforms) {
            let found = waveform.at(1e-9).expect("inside the run");
            let wanted = (2.0 * (reading.angle / 2.0).sin()).powf(-reading.exponent);
            let fixture = format!("flicker_density at exponent {} from the angle {:e}", reading.exponent, reading.floor);
            ToleranceContract::FLICKER_BANK.assert(&Point::new(&fixture, "density", Coordinate::Frequency(reading.angle)), wanted, found);
        }
        readings.len()
    }

    /// Holds the six bands of the run of a twin of the statistics matrix to the closed form.
    fn assert_spectrum(case: &str, exponent: f64) {
        let _alone = LongRun::hold();
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/source/statistics").join(format!("{case}.msl"));
        let step = 1e-6;
        let count = Self::LENGTH;
        let waveform = TwinTrace::load(case, path).waveform("out", step * count as f64, step);
        let statistics = RandomStatistics::of(&TwinTrace::samples(&waveform, step, count, 0.0)).expect("statistics");
        assert!(statistics.assert_closed_form(1e-3, exponent, case) > 0);
    }
}

#[test]
fn the_flicker_bank_has_the_closed_form_density_from_the_angle_of_nfmin_to_pi() {
    assert!(FlickerRun::assert_density() > 0);
}

#[test]
fn the_flicker_noise_has_the_closed_form_spectrum() {
    FlickerRun::assert_spectrum("stat_flicker_shallow", 0.6);
    FlickerRun::assert_spectrum("stat_flicker", 1.0);
    FlickerRun::assert_spectrum("stat_flicker_steep", 1.5);
}

/// The operating points of `tests/spice/source/stepping/scaled.msl` at a source scale the solver forces (its source-stepping
/// setter): what each source gives in the operating point of a DC analysis and in that of a transient.
struct SteppedSources;

impl SteppedSources {
    /// The nodes of the twin, one per source.
    const NODES: [&'static str; 6] = ["dc_voltage", "wave_voltage", "dc_current", "wave_current", "expression_voltage", "expression_current"];

    /// The node values of the operating point `analysis` takes at the source scale `scale`.
    fn solve(analysis: LinkageKind, scale: f64) -> Vec<f64> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/source/stepping/scaled.msl");
        let mut bench = Bench::load_file("stepping-scaled", path);
        let nodes: Vec<_> = Self::NODES.iter().map(|node| bench.node(node)).collect();
        let mut solver = DcSolver::under(bench.circuit(), AnalysisContext::default(), analysis).expect("an operating point");
        solver.set_source_scale(scale);
        let result = solver.solve().expect("the operating point solves");
        nodes.iter().map(|node| result.get_node(node).expect("the node has a value")).collect()
    }
}

#[test]
fn the_sources_step_in_a_transient_operating_point_and_their_dc_elsewhere() {
    let full = [2.0, 3.0, 1.0, 5.0, 4.0, 6.0];
    // ngspice-47: a given DC steps in the operating point (`vsrcload.c` line 82, `isrcload.c`), a waveform's value at 0 and an
    // expression only in a transient's (`MODETRANOP`: `vsrcload.c` line 469, `asrcload.c` line 58)
    let cases = [
        (LinkageKind::AnalysisDc, 1.0, full),
        (LinkageKind::AnalysisTransient, 1.0, full),
        (LinkageKind::AnalysisDc, 0.5, [1.0, 3.0, 0.5, 5.0, 4.0, 6.0]),
        (LinkageKind::AnalysisTransient, 0.5, [1.0, 1.5, 0.5, 2.5, 2.0, 3.0]),
    ];
    for (analysis, scale, wanted) in cases {
        for ((node, expected), found) in SteppedSources::NODES.iter().zip(wanted).zip(SteppedSources::solve(analysis, scale)) {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(&format!("stepping at {scale} in {analysis:?}"), node, Coordinate::OperatingPoint), expected, found);
        }
    }
}

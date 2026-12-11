//! Scope: the parity of the independent sources of `std::spice::source` with ngspice-47 (design §6.2): the matrix of each device
//! walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;
use piperine_parity::spice::twin_trace::TwinTrace;

/// The matrices of the independent sources: `tests/spice/source/<device>`.
struct SourceMatrix;

impl SourceMatrix {
    /// The directory of the matrix of `device`.
    fn directory(device: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/source").join(device)
    }

    /// Walks the matrix of `device` against ngspice-47 and returns the number of cells and of comparisons.
    fn walk(device: &str) -> (usize, usize) {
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

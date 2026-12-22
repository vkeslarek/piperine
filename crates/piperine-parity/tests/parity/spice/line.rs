//! Scope: the parity of the lines of `std::spice::line` with ngspice-47 (design §6.2): the matrix of each device
//! walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::twin_trace::TwinTrace;
use piperine_parity::spice::walker::MatrixWalker;

use super::function_grid::FunctionGrid;

/// The matrices of the lines: `tests/spice/line/<device>`.
struct LineMatrix;

impl LineMatrix {
    /// The directory of the matrix of `device`.
    fn directory(device: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line").join(device)
    }

    /// Walks the matrix of `device` against ngspice-47 and returns the number of cells and of comparisons.
    fn walk(device: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(device), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_lossless_line_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = LineMatrix::walk("lossless");
    assert!(cells >= 3 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// The exact answers the twin is held to where ngspice-47 is inaccurate: a ramp of the source and the Thevenin swing of a shorted end.
struct ExactLine;

impl ExactLine {
    /// The delay of the twins, seconds.
    const DELAY: f64 = 10.07e-9;

    /// The twin `case` of `tests/spice/line/analytic`.
    fn twin(case: &str) -> TwinTrace {
        TwinTrace::load(case, Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic").join(format!("{case}.msl")))
    }

    /// The ramp of the source of `step_matched`: 0 until 5 ns, 1 from 15 ns, linear between.
    fn ramp(time: f64) -> f64 {
        ((time - 5e-9) / 10e-9).clamp(0.0, 1.0)
    }

    /// Holds `actual` to `wanted` at `time` under the contract of transients.
    fn hold(case: &str, quantity: &str, time: f64, wanted: f64, actual: f64) {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(case, quantity, Coordinate::Time(time)), wanted, actual);
    }
}

#[test]
fn the_line_step_and_short_equal_their_exact_answers() {
    let step = ExactLine::twin("step_matched").waveform("b", 40e-9, 0.2e-9);
    let near = ExactLine::twin("step_matched").waveform("a", 40e-9, 0.2e-9);
    for index in 1..200 {
        let time = index as f64 * 0.2e-9;
        ExactLine::hold("step_matched", "v(a)", time, 0.5 * ExactLine::ramp(time), near.at(time).expect("inside"));
        ExactLine::hold("step_matched", "v(b)", time, 0.5 * ExactLine::ramp(time - ExactLine::DELAY), step.at(time).expect("inside"));
    }
    let short = ExactLine::twin("short_cosine").waveform("a", 38e-9, 0.02e-9);
    let (load, source_resistance, impedance) = (0.001, 50.0, 50.0);
    let rest = load / (source_resistance + load);
    let reflection = (load - impedance) / (load + impedance);
    let cosine = |time: f64| (2.0 * std::f64::consts::PI * 20e6 * time).cos();
    // the wave in the line at time 0 returns from the short as `rest - 1/2`, until the first reflection of the source comes back
    let initial_backward = (rest - impedance * (1.0 / (source_resistance + load))) / 2.0;
    for index in 1..190 {
        let time = index as f64 * 0.2e-9;
        let returned = if time < 2.0 * ExactLine::DELAY { initial_backward } else { reflection * cosine(time - 2.0 * ExactLine::DELAY) / 2.0 };
        ExactLine::hold("short_cosine", "v(a)", time, cosine(time) / 2.0 + returned, short.at(time).expect("inside"));
    }
}

#[test]
fn the_single_lossy_line_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = LineMatrix::walk("single_lossy");
    assert!(cells >= 1 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_poles_and_residues_of_the_single_lossy_line_equal_the_setup_of_ngspice() {
    let grid = FunctionGrid::read("line", "std::spice::line::single_lossy");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let values = grid.evaluate(scratch.path());
    let differences = grid.differences(&values);
    assert!(differences.is_empty(), "{} of {} rows differ:\n{}", differences.len(), grid.rows.len(), differences.join("\n"));
    let lines: Vec<&[f64]> = grid.rows.iter().filter(|row| row.function == "single_lossy_delay").map(|row| row.arguments.as_slice()).collect();
    assert_eq!(lines.len(), 3, "the grid holds three lines");
}

#[test]
fn the_coupled_lines_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = LineMatrix::walk("coupled");
    assert!(cells >= 3 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn one_coupled_line_equals_the_single_lossy_line() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line");
    let coupled = TwinTrace::load("one_line", directory.join("coupled/one_line.msl")).waveform("b", 40e-9, 0.05e-9);
    let single = TwinTrace::load("step_matched", directory.join("single_lossy/step_matched.msl")).waveform("b", 40e-9, 0.05e-9);
    for index in 1..800 {
        let time = index as f64 * 0.05e-9;
        let point = Point::new("one_line", "v(b)", Coordinate::Time(time));
        ToleranceContract::TRAN_VOLTAGE.assert(&point, single.at(time).expect("inside"), coupled.at(time).expect("inside"));
    }
}

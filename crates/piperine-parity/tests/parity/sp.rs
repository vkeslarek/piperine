//! Scope: S-parameter parity: the four entries of the scattering matrix of the twin `sp_lpf` agree with ngspice's `.sp`
//! under `AC_MAGNITUDE` and `AC_PHASE`, on the grid of the export.

use std::process::Command;

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::golden::{Complex, Golden};
use piperine_parity::ngspice::{Ngspice, NgspiceLookup, NgspiceReference};
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, SpOptions, SpPort, SpResult};

/// The twin `sp_lpf` compared with the reference.
struct SpComparison;

impl SpComparison {
    /// The entries of the export, in its order: the name and the position in the matrix.
    const ENTRIES: [(&str, [usize; 2]); 4] = [("S11", [0, 0]), ("S12", [0, 1]), ("S21", [1, 0]), ("S22", [1, 1])];
    /// One frequency per decade from 1 kHz to 1 GHz.
    const ROWS: usize = 7;

    /// The rows of the export `sp_lpf_sp`: for each of the four vectors of `ENTRIES` the frequency, the real and the
    /// imaginary part; here the frequency once and the four values.
    fn rows(golden: &Golden) -> Vec<(f64, Vec<Complex>)> {
        let path = golden.export_file("sp_lpf_sp");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("sp_lpf: cannot read {}: {error}", path.display()));
        text.lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let cells: Vec<f64> = line.split_whitespace().map(|cell| cell.parse().unwrap_or_else(|_| panic!("sp_lpf: `{cell}` is no number in {line:?}"))).collect();
                assert_eq!(cells.len(), 3 * Self::ENTRIES.len(), "sp_lpf: the columns of {line:?}");
                (cells[0], cells.chunks(3).map(|vector| Complex { real: vector[1], imaginary: vector[2] }).collect())
            })
            .collect()
    }

    /// The sweep of the twin between `in` and `out`, both at 50 ohm.
    fn sweep() -> SpResult {
        let mut bench = Bench::load("sp_lpf");
        let ports = ["in", "out"].into_iter().zip(1..).map(|(name, number)| SpPort { number, node: bench.node(name), reference_impedance: 50.0 }).collect();
        let sweep = AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e9, steps: Self::ROWS, logarithmic: true };
        let mut solver = bench.circuit().sp(SpOptions { ports, sweep }, AnalysisContext::default()).unwrap_or_else(|error| panic!("sp_lpf: {error}"));
        solver.solve_sweep().unwrap_or_else(|error| panic!("sp_lpf: the sweep does not solve: {error}"))
    }

    /// The sweep against the reference run already made; without one, the sweep alone.
    fn compare_against(reference: &NgspiceReference) {
        let result = Self::sweep();
        assert_eq!(result.scattering.len(), Self::ROWS);
        let NgspiceReference::Golden(golden) = reference else { return };
        let rows = Self::rows(golden);
        golden.expect_rows("sp_lpf_sp", &rows, Self::ROWS);
        golden.same_grid("sp_lpf_sp", &result.frequencies);
        for ((frequency, wanted), matrix) in rows.iter().zip(&result.scattering) {
            for ((name, at), wanted) in Self::ENTRIES.iter().zip(wanted) {
                let actual = matrix[*at];
                let magnitude = format!("|{name}|");
                let point = Point::new("sp_lpf", &magnitude, Coordinate::Frequency(*frequency)).with_ngspice(golden.version());
                ToleranceContract::AC_MAGNITUDE.assert(&point, wanted.magnitude(), actual.norm());
                if ToleranceContract::phase_applies(wanted.magnitude()) {
                    let phase = format!("arg {name}");
                    let point = Point::new("sp_lpf", &phase, Coordinate::Frequency(*frequency)).with_ngspice(golden.version());
                    ToleranceContract::AC_PHASE.assert(&point, wanted.phase(), actual.arg());
                }
            }
        }
    }
}

#[test]
fn sp_lpf() {
    let reference = Ngspice::from_environment().run("sp_lpf");
    SpComparison::compare_against(&reference);
}

#[test]
fn sp_lpf_runs_and_prints_the_skip_line_without_ngspice() {
    // the test binary again, `sp_lpf` alone, told to skip ngspice: what it prints is what is held
    let run = Command::new(std::env::current_exe().expect("the test binary"))
        .args(["--exact", "sp::sp_lpf", "--nocapture", "--test-threads=1"])
        .env("PIPERINE_NGSPICE", "skip")
        .output()
        .expect("start the run of sp_lpf");
    let printed = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{printed}\n{}", String::from_utf8_lossy(&run.stderr));
    assert!(printed.contains("SKIP sp_lpf: ngspice comparison disabled by PIPERINE_NGSPICE=skip"), "{printed}");
    assert!(printed.contains("1 passed"), "the twin ran: {printed}");
}

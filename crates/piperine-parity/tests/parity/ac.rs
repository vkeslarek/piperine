//! Scope: AC parity (requirement PAR-06 AC 4 and 5): the magnitude and phase of `v(out)` of the RC
//! low-pass twin over the frequencies of ngspice's export agree with ngspice under `AC_MAGNITUDE`
//! and `AC_PHASE`, on a frequency grid that matches the export's.

use piperine_parity::backend::{Backend, BackendSelection};
use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext};

#[test]
fn ac_rc() {
    let reference = Ngspice::from_environment().run("ac_rc");
    for backend in BackendSelection::selected() {
        AcComparison::compare_on(&reference, backend);
    }
}

/// An AC twin compared with the reference on one backend.
struct AcComparison;

impl AcComparison {
    /// The sweep of the RC low-pass on `backend` against the reference run already made.
    fn compare_on(reference: &NgspiceReference, backend: Backend) {
        let mut bench = Bench::load_on("ac_rc", backend);
        let out = bench.node("out");
        let rows = match reference {
            NgspiceReference::Golden(golden) => {
                let rows = golden.complex("ac_rc_ac");
                golden.expect_rows("ac_rc_ac", &rows, 41);
                rows
            }
            NgspiceReference::Skipped => Vec::new(),
        };
        let options = match (rows.first(), rows.last()) {
            (Some((start, _)), Some((stop, _))) => AcSweepAnalysisOptions { start_frequency: *start, stop_frequency: *stop, steps: rows.len(), logarithmic: true },
            _ => AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 10e6, steps: 41, logarithmic: true },
        };
        let mut ac = bench.circuit().ac(AnalysisContext::default()).expect("ac");
        let sweep = ac.solve_sweep(options).unwrap_or_else(|error| panic!("ac_rc: the sweep does not solve on {}: {error}", backend.name()));
        let NgspiceReference::Golden(golden) = reference else { return };
        let actual_grid: Vec<f64> = sweep.iter().map(|step| step.frequency).collect();
        golden.same_grid("ac_rc_ac", &actual_grid);
        for ((frequency, wanted), step) in rows.iter().zip(sweep.iter()) {
            let actual = step.get_node(&out).unwrap_or_else(|| panic!("ac_rc: no v(out) at {frequency} on {}", backend.name()));
            let at = Point::new("ac_rc", "|v(out)|", Coordinate::Frequency(*frequency)).with_ngspice(golden.version()).with_backend(backend.name());
            ToleranceContract::AC_MAGNITUDE.assert(&at, wanted.magnitude(), actual.norm());
            if ToleranceContract::phase_applies(wanted.magnitude()) {
                let at = Point::new("ac_rc", "arg v(out)", Coordinate::Frequency(*frequency)).with_ngspice(golden.version()).with_backend(backend.name());
                ToleranceContract::AC_PHASE.assert(&at, wanted.phase(), actual.arg());
            }
        }
    }
}

/// The capacitor of the `ac_rc` twin written `2.0 * ddt(0.5 * c * v)` (`tests/structure/`), swept on
/// the Rust backend against ngspice's reference of the unchanged circuit.
#[test]
fn ac_rc_with_a_scaled_derivative() {
    let reference = Ngspice::from_environment().run("ac_rc");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure/ac_rc_scaled.msl");
    let mut bench = Bench::load_file_on("ac_rc", path, Backend::Rust);
    let out = bench.node("out");
    let rows = match &reference {
        NgspiceReference::Golden(golden) => {
            let rows = golden.complex("ac_rc_ac");
            golden.expect_rows("ac_rc_ac", &rows, 41);
            rows
        }
        NgspiceReference::Skipped => Vec::new(),
    };
    let options = match (rows.first(), rows.last()) {
        (Some((start, _)), Some((stop, _))) => AcSweepAnalysisOptions { start_frequency: *start, stop_frequency: *stop, steps: rows.len(), logarithmic: true },
        _ => AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 10e6, steps: 41, logarithmic: true },
    };
    let mut ac = bench.circuit().ac(AnalysisContext::default()).expect("ac");
    let sweep = ac.solve_sweep(options).unwrap_or_else(|error| panic!("ac_rc_scaled: the sweep does not solve: {error}"));
    let NgspiceReference::Golden(golden) = &reference else { return };
    for ((frequency, wanted), step) in rows.iter().zip(sweep.iter()) {
        let actual = step.get_node(&out).unwrap_or_else(|| panic!("ac_rc_scaled: no v(out) at {frequency}"));
        let at = Point::new("ac_rc_scaled", "|v(out)|", Coordinate::Frequency(*frequency)).with_ngspice(golden.version()).with_backend(Backend::Rust.name());
        ToleranceContract::AC_MAGNITUDE.assert(&at, wanted.magnitude(), actual.norm());
        if ToleranceContract::phase_applies(wanted.magnitude()) {
            let at = Point::new("ac_rc_scaled", "arg v(out)", Coordinate::Frequency(*frequency)).with_ngspice(golden.version()).with_backend(Backend::Rust.name());
            ToleranceContract::AC_PHASE.assert(&at, wanted.phase(), actual.arg());
        }
    }
}

/// The small-signal run of the `delay_tline` twin: `0.5 * delay(v(src), 1.05 us)` is a gain of one half
/// and a phase of `-w * 1.05 us` (analog-operators AO-02), what ngspice's lossless line matched at both
/// ends gives, over the 41 points of `ac dec 10 1k 10Meg`.
struct LineSweep;

impl LineSweep {
    /// The 41 points of the export `delay_transmission_line_ac`.
    const ROWS: usize = 41;

    /// The sweep of the twin on `backend` against the reference run already made.
    fn compare_on(reference: &NgspiceReference, backend: Backend) {
        let mut bench = Bench::load_on("delay_tline", backend);
        let out = bench.node("out");
        let rows = match reference {
            NgspiceReference::Golden(golden) => {
                let rows = golden.complex("delay_tline_ac");
                golden.expect_rows("delay_tline_ac", &rows, Self::ROWS);
                rows
            }
            NgspiceReference::Skipped => Vec::new(),
        };
        let options = match (rows.first(), rows.last()) {
            (Some((start, _)), Some((stop, _))) => AcSweepAnalysisOptions { start_frequency: *start, stop_frequency: *stop, steps: rows.len(), logarithmic: true },
            _ => AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 10e6, steps: Self::ROWS, logarithmic: true },
        };
        let mut ac = bench.circuit().ac(AnalysisContext::default()).expect("ac");
        let sweep = ac.solve_sweep(options).unwrap_or_else(|error| panic!("delay_tline: the sweep does not solve on {}: {error}", backend.name()));
        let NgspiceReference::Golden(golden) = reference else { return };
        for ((frequency, wanted), step) in rows.iter().zip(sweep.iter()) {
            let actual = step.get_node(&out).unwrap_or_else(|| panic!("delay_tline: no v(out) at {frequency} on {}", backend.name()));
            let at = Point::new("delay_tline", "|v(out)|", Coordinate::Frequency(*frequency)).with_ngspice(golden.version()).with_backend(backend.name());
            ToleranceContract::AC_MAGNITUDE.assert(&at, wanted.magnitude(), actual.norm());
            if ToleranceContract::phase_applies(wanted.magnitude()) {
                let at = Point::new("delay_tline", "arg v(out)", Coordinate::Frequency(*frequency)).with_ngspice(golden.version()).with_backend(backend.name());
                ToleranceContract::AC_PHASE.assert(&at, wanted.phase(), actual.arg());
            }
        }
    }
}

#[test]
fn delay_transmission_line_ac() {
    let reference = Ngspice::from_environment().run("delay_tline");
    for backend in BackendSelection::selected().into_iter().filter(|backend| *backend == Backend::Rust) {
        LineSweep::compare_on(&reference, backend);
    }
}

//! Scope: transient parity (edge case 3): `v(out)` of the RC
//! twin and `v(a)` of `tran_dq`, the RC charge through a diode whose transit-time charge `tt * id`
//! is nonlinear in the limited junction voltage, each run to 10 us with a step cap of a tenth of
//! ngspice's print step and read at the exported times by linear interpolation, agree with ngspice
//! under `TRAN_VOLTAGE`. Three twins whose source is computed from the time (nothing announces its
//! corner) pin the step floor (the floor rule of ngspice's `dctran.c`): `tran_jump` (a hard
//! step) and `tran_corner` (a 5 ns tanh corner with a 1 ns floor) complete in ngspice and agree with
//! it; `tran_floor` is a node no step can settle, where ngspice stops with "Timestep too small" and
//! piperine fails `E0508`. They read the clock with `now()`.
//!
//! Cause of the thin margin of `tran_rc`: the steps ngspice chooses, read between them. Its worst point, 0.2 us, uses 0.51 of the bound, and against
//! `1 - exp(-t / RC)` ngspice's export uses 0.57 and Piperine 0.12 at its worst. One input changed at a time, with the share of the bound:
//! - step control: ngspice's largest step at 10 ns, 0.12 between the twins and 0.04 for ngspice against the closed form; at 1 ns, 0.0004 for ngspice.
//!   Piperine's step cap at 1 ns instead of 10 ns takes its own share from 0.12 to 0.001, and between the twins leaves 0.57, ngspice's alone;
//! - print interpolation: without `.options interp` the export holds ngspice's own steps, and those use 0.19 at most; the rest up to 0.57 is the line
//!   ngspice draws between two of them onto the print grid. A tighter `reltol` or `trtol` on its side does not help (1.09 and 1.45 between the twins);
//! - `gmin`: the circuit has no junction for it to shunt.
//!
//! (ngspice 47, the twin run by the command line, 2026-12-24.)

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::{NgspiceLookup, Ngspice, NgspiceReference};
use piperine_parity::waveform::Waveform;
use piperine_solver::prelude::{AnalysisContext, TransientAnalysisOptions};

/// How the transient of a twin is configured from ngspice's export.
struct TranRun;

impl TranRun {
    const STOP: f64 = 10e-6;

    /// The options: the stop time, and a step cap of a tenth of the export's print step (the
    /// difference of its first two times), which keeps the interpolation error a decade under
    /// the contract.
    fn options(times: &[f64]) -> TransientAnalysisOptions {
        Self::options_to(times, Self::STOP)
    }
    /// [`options`](Self::options) for a run to `stop`.
    fn options_to(times: &[f64], stop: f64) -> TransientAnalysisOptions {
        let print_step = times[1] - times[0];
        let mut options = TransientAnalysisOptions::new(stop, print_step / 10.0);
        options.max_time_step = print_step / 10.0;
        options
    }

    /// Runs the transient of `bench` (a twin loaded as the compiled design) with the options `options_of`
    /// makes from the export's times, and holds `v(node)` to the reference at each exported time
    /// under `TRAN_VOLTAGE`.
    fn compare(bench: &mut Bench, node: &str, reference: &NgspiceReference, expected_rows: usize, options_of: impl Fn(&[f64]) -> TransientAnalysisOptions) {
        let fixture = bench.fixture().to_string();
        let export = format!("{fixture}_tran");
        let quantity = format!("v({node})");
        let out = bench.node(node);
        let rows = match reference {
            NgspiceReference::Golden(golden) => {
                let rows = golden.real(&export);
                golden.expect_rows(&export, &rows, expected_rows);
                rows
            }
            NgspiceReference::Skipped => vec![(0.0, 0.0), (0.1e-6, 0.0)],
        };
        let times: Vec<f64> = rows.iter().map(|(t, _)| *t).collect();
        let options = options_of(&times);
        let result = bench.circuit().transient(options, AnalysisContext::default()).expect("transient").solve().unwrap_or_else(|error| panic!("{fixture}: the transient does not solve: {error}"));
        let steps: Vec<_> = result.iter().collect();
        let waveform = Waveform::new(steps.iter().map(|s| s.time()).collect(), steps.iter().map(|s| s.get_node(&out).unwrap_or_else(|| panic!("{fixture}: no {quantity}"))).collect());
        let NgspiceReference::Golden(golden) = reference else { return };
        for (time, wanted) in rows {
            let actual = waveform.at(time).unwrap_or_else(|| panic!("{fixture}: the time {time:e} s lies outside the solver's result"));
            let at = Point::new(&fixture, &quantity, Coordinate::Time(time)).with_ngspice(golden.version());
            ToleranceContract::TRAN_VOLTAGE.assert(&at, wanted, actual);
        }
    }
}

/// A transient twin compared with the reference run.
struct TranComparison;

impl TranComparison {
    /// The transient of the twin `fixture`, reading `v(node)`, against the reference run
    /// already made.
    fn compare_against(fixture: &str, node: &str, reference: &NgspiceReference) {
        TranComparison::compare_with(fixture, node, reference, 100, TranRun::options);
    }

    /// [`compare_against`] with the export's `expected_rows` and the options `options_of` makes from its times.
    fn compare_with(fixture: &str, node: &str, reference: &NgspiceReference, expected_rows: usize, options_of: impl Fn(&[f64]) -> TransientAnalysisOptions) {
        let mut bench = Bench::load(fixture);
        TranRun::compare(&mut bench, node, reference, expected_rows, options_of);
    }
}

/// The stop of the three floor twins and the print rows ngspice exports for it (a print step of
/// 0.1 us).
const FLOOR_STOP: f64 = 2e-6;
const FLOOR_ROWS: usize = 20;

#[test]
fn the_transient_step_cap_is_a_tenth_of_the_print_step() {
    let times = [0.0, 0.1e-6, 0.2e-6];
    let options = TranRun::options(&times);
    assert_eq!(options.max_time_step, (times[1] - times[0]) / 10.0);
    assert_eq!(options.stop_time, 10e-6);
    let shifted = TranRun::options(&[1e-7, 3e-7]);
    assert_eq!(shifted.max_time_step, 2e-8);
}

#[test]
fn tran_rc() {
    let reference = Ngspice::from_environment().run("tran_rc");
    TranComparison::compare_against("tran_rc", "out", &reference);
}

#[test]
fn tran_dq() {
    let reference = Ngspice::from_environment().run("tran_dq");
    TranComparison::compare_against("tran_dq", "a", &reference);
}

#[test]
fn tran_jump() {
    // A hard 0 to 1 V step at 1.03 us across 1 nF, with the default floor: ngspice completes the
    // run (61 points), and so does piperine, accepting the step at the floor.
    let reference = Ngspice::from_environment().run("tran_jump");
    let options = |times: &[f64]| TranRun::options_to(times, FLOOR_STOP);
    TranComparison::compare_with("tran_jump", "top", &reference, FLOOR_ROWS, options);
}

#[test]
fn tran_corner() {
    // A 5 ns tanh corner at 1.03 us with a 1 ns floor (ngspice's `delmin=1n`): both complete.
    let reference = Ngspice::from_environment().run("tran_corner");
    let options = |times: &[f64]| {
        let mut options = TranRun::options_to(times, FLOOR_STOP);
        options.min_time_step = 1e-9;
        options
    };
    TranComparison::compare_with("tran_corner", "top", &reference, FLOOR_ROWS, options);
}

#[test]
fn tran_floor() {
    // A node no step can settle after 1 us: ngspice stops with "Timestep too small" at 1 us,
    // piperine fails E0508 at the same time, on a Newton failure at the floor.
    let reference = Ngspice::from_environment().run("tran_floor");
    if let NgspiceReference::Golden(golden) = &reference {
        assert!(golden.said("Timestep too small"), "ngspice stops at the floor:\n{}", golden.captured());
    }
    let mut bench = Bench::load("tran_floor");
    let options = TranRun::options_to(&[0.0, 0.1e-6], FLOOR_STOP);
    let error = bench.circuit().transient(options, AnalysisContext::default()).and_then(|mut tran| tran.solve()).map(|_| ()).expect_err("the step no Newton iteration settles must fail");
    let text = error.to_string();
    assert!(text.contains("E0508"), "{text}");
    let time = text.split("at t = ").nth(1).and_then(|rest| {
        let mut words = rest.split([' ', ':', ',', '\n']);
        let number = words.next()?.parse::<f64>().ok()?;
        let unit = words.next()?;
        let scale = [("s", 1.0), ("ms", 1e-3), ("us", 1e-6), ("ns", 1e-9), ("ps", 1e-12), ("fs", 1e-15)].into_iter().find(|(name, _)| *name == unit)?.1;
        Some(number * scale)
    }).expect("the time of the failing step");
    assert!((1e-6..1e-6 + 1e-8).contains(&time), "the failing step follows ngspice's 1 us: {text}");
}

/// The print rows ngspice exports for the clipper: its 20 us grid over 2 ms, both ends included.
const CLIPPER_ROWS: usize = 101;

/// The Book's diode clipper (`tests/limexp/tran_clipper.msl`, its diodes written with `limexp`)
/// against ngspice's `tests/e2e/twins/tran_clipper.cir`: `v(vout)` over two periods of the 1 kHz
/// sine, under `TRAN_VOLTAGE`. It reads the clock with
/// `now()`. The step configuration is the one of every twin here, on both sides (a step cap of a
/// tenth of the print step, `tmax` of the netlist). The model is not in `tests/e2e/twins/`: a
/// `.msl` beside a `.cir` is a corpus twin that owes a `.command` (the command-line twins stay
/// sixteen).
#[test]
fn tran_clipper() {
    let reference = Ngspice::from_environment().run("tran_clipper");
    let model = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/limexp/tran_clipper.msl");
    let mut bench = Bench::load_file("tran_clipper", &model);
    TranRun::compare(&mut bench, "vout", &reference, CLIPPER_ROWS, |times| TranRun::options_to(times, 2e-3));
}

/// The capacitor of the `tran_rc` twin written `2.0 * ddt(q)`, `q` the charge `0.5 * c * v`, (`tests/structure/`), run on
/// the compiled design against ngspice's reference of the unchanged circuit.
#[test]
fn tran_rc_with_a_scaled_derivative() {
    let reference = Ngspice::from_environment().run("tran_rc");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure/tran_rc_scaled.msl");
    let mut bench = Bench::load_file("tran_rc", path);
    let out = bench.node("out");
    let rows = match &reference {
        NgspiceReference::Golden(golden) => {
            let rows = golden.real("tran_rc_tran");
            golden.expect_rows("tran_rc_tran", &rows, 100);
            rows
        }
        NgspiceReference::Skipped => vec![(0.0, 0.0), (0.1e-6, 0.0)],
    };
    let times: Vec<f64> = rows.iter().map(|(t, _)| *t).collect();
    let result = bench.circuit().transient(TranRun::options(&times), AnalysisContext::default()).expect("transient").solve().unwrap_or_else(|error| panic!("tran_rc_scaled: the transient does not solve: {error}"));
    let steps: Vec<_> = result.iter().collect();
    let waveform = Waveform::new(steps.iter().map(|s| s.time()).collect(), steps.iter().map(|s| s.get_node(&out).expect("v(out)")).collect());
    let NgspiceReference::Golden(golden) = &reference else { return };
    for (time, wanted) in rows {
        let actual = waveform.at(time).unwrap_or_else(|| panic!("tran_rc_scaled: the time {time:e} s lies outside the result"));
        let at = Point::new("tran_rc_scaled", "v(out)", Coordinate::Time(time)).with_ngspice(golden.version());
        ToleranceContract::TRAN_VOLTAGE.assert(&at, wanted, actual);
    }
}

/// The RC charge of a capacitor that starts at 2 V: `CapIc` (§16 H7, `tests/e2e/twins/uic_rc.msl`)
/// against ngspice's `uic` run with `IC=2.0`.
#[test]
fn uic_rc() {
    let reference = Ngspice::from_environment().run("uic_rc");
    TranComparison::compare_against("uic_rc", "out", &reference);
}

#[test]
fn uic_rc_runs_and_prints_the_skip_line_without_ngspice() {
    // AS-18 AC 3: with the comparison disabled `Ngspice::run` prints its skip line and returns
    // `Skipped`, and the twin still solves its transient (`compare_against` runs it
    // and compares nothing).
    let reference = Ngspice::new(NgspiceLookup::Skip).run("uic_rc");
    assert!(matches!(reference, NgspiceReference::Skipped));
    assert_eq!(Ngspice::skip_line("uic_rc"), "SKIP uic_rc: ngspice comparison disabled by PIPERINE_NGSPICE=skip");
    TranComparison::compare_against("uic_rc", "out", &reference);
}

/// The print rows ngspice exports for the transmission line: its 0.1 us grid over 10 us, both ends included.
const TLINE_ROWS: usize = 101;

/// A lossless line matched at both ends (`tests/e2e/twins/delay_tline.cir`) against its twin
/// `0.5 * delay(src, 1.05 us)`: `v(out)` of a 100 kHz sine over ten
/// periods under `TRAN_VOLTAGE`. The source reads `now()`.
#[test]
fn delay_tline() {
    let reference = Ngspice::from_environment().run("delay_tline");
    let mut bench = Bench::load("delay_tline");
    TranRun::compare(&mut bench, "out", &reference, TLINE_ROWS, TranRun::options);
}

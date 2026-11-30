//! Scope: the host's sources on a top's node port against ngspice (PI-07, design D11; ngspice
//! first). The RC of `ac_rc.cir` and `tran_rc.cir` is written as the top `RcTop` with the node
//! port `vin` (`tests/source_host/rc_top.msl`) and driven by `Session::source`: its AC stimulus
//! is compared with `ac_rc.cir` under `AC_MAGNITUDE` and `AC_PHASE`, its DC step with
//! `tran_rc.cir` under `TRAN_VOLTAGE`. No contract is written or changed here. The host source
//! reads the clock, so the runs are on the compiled backend only (the interpreter refuses it by
//! name).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use piperine_api::{NodeSource, RequestOverrides, ApiProject, Record, RecordSink, Session, Table};
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::host::HostRun;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::waveform::Waveform;

/// A sink that keeps nothing: these runs read the table.
struct Ignore;

impl RecordSink for Ignore {
    fn record(&mut self, _: &Record) {}
}

/// A run of `RcTop` on the Rust backend, its input driven by `source`.
struct HostDrivenRc;

impl HostDrivenRc {
    /// A session of `RcTop` on the Rust backend with `overrides` on top of the top and the print.
    fn session(overrides: RequestOverrides) -> Session {
        let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "tests", "source_host", "rc_top.msl"].iter().collect();
        let project = ApiProject::file(&path).unwrap_or_else(|f| panic!("project: {f}"));
        let overrides = RequestOverrides { backend: Some("rust".to_string()), top: Some("RcTop".to_string()), print: vec!["out".to_string()], ..overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("request: {f}"));
        Session::open(&project, &spec, &HostRun::settings()).unwrap_or_else(|f| panic!("open: {f}"))
    }

    /// The table of one run of `session`; a failure panics with its message.
    fn table(session: &mut Session) -> Table {
        session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("run: {f}"))
    }
}

#[test]
fn a_host_driven_rc_matches_ac_rc_in_ac() {
    // the ngspice source `Potential1 vin 0 DC 0 AC 1`: dc 0, magnitude 1, phase 0
    let reference = Ngspice::from_environment().run("ac_rc");
    let rows = match &reference {
        NgspiceReference::Golden(golden) => {
            let rows = golden.complex("ac_rc_ac");
            golden.expect_rows("ac_rc_ac", &rows, 41);
            rows
        }
        NgspiceReference::Skipped => Vec::new(),
    };
    let overrides = RequestOverrides { analysis: Some("ac".to_string()), from: Some(1e3), to: Some(10e6), per_decade: Some(10), ..RequestOverrides::default() };
    let mut session = HostDrivenRc::session(overrides);
    session.source("vin", NodeSource::dc(0.0).with_ac(1.0, 0.0)).expect("a source on vin");
    let table = HostDrivenRc::table(&mut session);
    let NgspiceReference::Golden(golden) = &reference else { return };
    assert_eq!(table.rows.len(), rows.len(), "the sweep has ngspice's grid");
    for ((frequency, wanted), row) in rows.iter().zip(&table.rows) {
        // the table's columns are `freq`, `mag(RcTop.out)` and `phase(RcTop.out)` in degrees
        let (grid, magnitude, degrees) = (HostRun::real(&row[0]), HostRun::real(&row[1]), HostRun::real(&row[2]));
        assert!((grid - frequency).abs() <= 1e-6 * frequency, "the grid point {grid} is ngspice's {frequency}");
        let at = Point::new("rc_top", "|v(out)|", Coordinate::Frequency(*frequency)).with_ngspice(golden.version()).with_backend("rust");
        ToleranceContract::AC_MAGNITUDE.assert(&at, wanted.magnitude(), magnitude);
        if ToleranceContract::phase_applies(wanted.magnitude()) {
            let at = Point::new("rc_top", "arg v(out)", Coordinate::Frequency(*frequency)).with_ngspice(golden.version()).with_backend("rust");
            ToleranceContract::AC_PHASE.assert(&at, wanted.phase(), degrees.to_radians());
        }
    }
}

#[test]
fn a_host_driven_rc_step_matches_tran_rc() {
    // the ngspice source `Potential1 vin 0 DC 1` with the capacitor discharged (`uic`): dc 1 from t = 0
    let reference = Ngspice::from_environment().run("tran_rc");
    let rows = match &reference {
        NgspiceReference::Golden(golden) => {
            let rows = golden.real("tran_rc_tran");
            golden.expect_rows("tran_rc_tran", &rows, 100);
            rows
        }
        NgspiceReference::Skipped => Vec::new(),
    };
    // the run goes one print step past ngspice's last time (10 us): the table's grid is the sum of
    // print steps, whose last row falls one ulp short of 10 us, and a waveform is not extrapolated
    let overrides = RequestOverrides { analysis: Some("transient".to_string()), stop: Some(10e-6 + 1e-7), max_step: Some(1e-8), print_step: Some(1e-7), ..RequestOverrides::default() };
    let mut session = HostDrivenRc::session(overrides);
    session.source("vin", NodeSource::dc(1.0)).expect("a source on vin");
    let table = HostDrivenRc::table(&mut session);
    let NgspiceReference::Golden(golden) = &reference else { return };
    let waveform = Waveform::new(table.rows.iter().map(|row| HostRun::real(&row[0])).collect(), table.rows.iter().map(|row| HostRun::real(&row[1])).collect());
    for (time, wanted) in rows {
        let actual = waveform.at(time).unwrap_or_else(|| panic!("the time {time:e} s lies outside the result"));
        let at = Point::new("rc_top", "v(out)", Coordinate::Time(time)).with_ngspice(golden.version()).with_backend("rust");
        ToleranceContract::TRAN_VOLTAGE.assert(&at, wanted, actual);
    }
}

#[test]
fn a_host_pwl_into_the_rc_matches_tran_pwl_rc() {
    // the ngspice source `Potential1 vin 0 PWL(0 0 2u 1 5u 1 6u 0.25)`: the same corners as the host's,
    // held at 0.25 V after the last
    let reference = Ngspice::from_environment().run("tran_pwl_rc");
    let rows = match &reference {
        NgspiceReference::Golden(golden) => {
            let rows = golden.real("tran_pwl_rc_tran");
            golden.expect_rows("tran_pwl_rc_tran", &rows, 100);
            rows
        }
        NgspiceReference::Skipped => Vec::new(),
    };
    let corners = vec![(0.0, 0.0), (2e-6, 1.0), (5e-6, 1.0), (6e-6, 0.25)];
    // one print step past ngspice's last time, as in the DC step above
    let overrides = RequestOverrides { analysis: Some("transient".to_string()), stop: Some(10e-6 + 1e-7), max_step: Some(1e-8), print_step: Some(1e-7), ..RequestOverrides::default() };
    let mut session = HostDrivenRc::session(overrides);
    session.source("vin", NodeSource::dc(0.0).with_corners(corners)).expect("a piecewise-linear source on vin");
    let table = HostDrivenRc::table(&mut session);
    let NgspiceReference::Golden(golden) = &reference else { return };
    let waveform = Waveform::new(table.rows.iter().map(|row| HostRun::real(&row[0])).collect(), table.rows.iter().map(|row| HostRun::real(&row[1])).collect());
    for (time, wanted) in rows {
        let actual = waveform.at(time).unwrap_or_else(|| panic!("the time {time:e} s lies outside the result"));
        let at = Point::new("rc_top", "v(out)", Coordinate::Time(time)).with_ngspice(golden.version()).with_backend("rust");
        ToleranceContract::TRAN_VOLTAGE.assert(&at, wanted, actual);
    }
}

/// The square of the integrated suite's `threshold` run as piecewise-linear corners: 0 to 1 V at 5 us,
/// back at 10 us, and so on to 40 us, each edge 20 ps long.
struct SquareCorners;

impl SquareCorners {
    /// Four periods of 10 us.
    const PERIODS: usize = 4;
    /// The length of each edge, in seconds.
    const EDGE: f64 = 20e-12;

    /// The corners in time order: the start at 0 V, then each rise and each fall with the instant its edge ends.
    fn corners() -> Vec<(f64, f64)> {
        let mut corners = vec![(0.0, 0.0)];
        for period in 0..SquareCorners::PERIODS {
            let rise = (2 * period + 1) as f64 * 5e-6;
            let fall = (2 * period + 2) as f64 * 5e-6;
            corners.extend([(rise, 0.0), (rise + SquareCorners::EDGE, 1.0), (fall, 1.0), (fall + SquareCorners::EDGE, 0.0)]);
        }
        corners
    }
}

#[test]
fn a_host_square_into_the_rc_matches_tran_square_rc() {
    // the ngspice source `Potential1 vin 0 PWL(...)` of `tran_square_rc.cir`: the same corners as the host's, a
    // square of four periods; both sides cap their step at 10 ns (`tran 0.1u 42u 0 10n uic`, `max_step 1e-8`)
    let reference = Ngspice::from_environment().run("tran_square_rc");
    let rows = match &reference {
        NgspiceReference::Golden(golden) => {
            let rows = golden.real("tran_square_rc_tran");
            golden.expect_rows("tran_square_rc_tran", &rows, 420);
            rows
        }
        NgspiceReference::Skipped => Vec::new(),
    };
    // one print step past ngspice's last time, as in the PWL comparison above
    let overrides = RequestOverrides { analysis: Some("transient".to_string()), stop: Some(42e-6 + 1e-7), max_step: Some(1e-8), print_step: Some(1e-7), ..RequestOverrides::default() };
    let mut session = HostDrivenRc::session(overrides);
    session.source("vin", NodeSource::dc(0.0).with_corners(SquareCorners::corners())).expect("a piecewise-linear source on vin");
    let table = HostDrivenRc::table(&mut session);
    let NgspiceReference::Golden(golden) = &reference else { return };
    let waveform = Waveform::new(table.rows.iter().map(|row| HostRun::real(&row[0])).collect(), table.rows.iter().map(|row| HostRun::real(&row[1])).collect());
    for (time, wanted) in rows {
        let actual = waveform.at(time).unwrap_or_else(|| panic!("the time {time:e} s lies outside the result"));
        let at = Point::new("rc_top", "v(out)", Coordinate::Time(time)).with_ngspice(golden.version()).with_backend("rust");
        ToleranceContract::TRAN_VOLTAGE.assert(&at, wanted, actual);
    }
}

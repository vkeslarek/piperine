//! Scope: Fourier parity: `Fourier::of` on the samples ngspice solved agrees with the table ngspice's `fourier` prints of
//! the same run under `AC_MAGNITUDE` and `AC_PHASE`, and the Fourier tables of the twin `four_diode`, run through a
//! `Session`, agree with the `.four` table of its netlist under `AC_MAGNITUDE`.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, Fourier, FourierRequest, FourierTable, RequestOverrides, Session, Table, TableCell};
use piperine_parity::bench::Bench;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::golden::Golden;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::sinks::Ignore;
use piperine_parity::spice::harmonics::HarmonicTable;

/// The rows ngspice prints: the DC component and nine harmonics.
const ROWS: usize = 10;

/// A Fourier table of this library held to one ngspice printed.
struct FourierComparison<'a> {
    fixture: &'a str,
    version: &'a str,
}

impl FourierComparison<'_> {
    /// Holds `actual` to `wanted` under `contract`, the quantity named `quantity`.
    fn holds(&self, contract: ToleranceContract, quantity: &str, wanted: f64, actual: f64) {
        contract.assert(&Point::new(self.fixture, quantity, Coordinate::OperatingPoint).with_ngspice(self.version), wanted, actual);
    }

    /// Holds every magnitude of `actual`, the phases where the magnitude clears the floor of phases (both in radians and
    /// compared by their difference around the circle), and the total distortion.
    fn every_row(&self, printed: &HarmonicTable, actual: &FourierTable) {
        assert_eq!((printed.len(), actual.harmonics.len()), (ROWS, ROWS), "{}: the rows of the two tables", self.fixture);
        for (index, harmonic) in actual.harmonics.iter().enumerate() {
            let magnitude = printed.magnitude(index).expect("ngspice's table holds the harmonic");
            self.holds(ToleranceContract::AC_MAGNITUDE, &format!("harmonic {index}"), magnitude, harmonic.magnitude);
            if ToleranceContract::phase_applies(magnitude) {
                let wanted = printed.phase(index).expect("ngspice's table holds the phase").to_radians();
                let difference = harmonic.phase.to_radians() - wanted;
                let turn = 2.0 * std::f64::consts::PI;
                let shortest = difference - turn * (difference / turn).round();
                self.holds(ToleranceContract::AC_PHASE, &format!("phase of harmonic {index}"), wanted, wanted + shortest);
            }
        }
        let distortion = printed.distortion().expect("ngspice printed the distortion");
        self.holds(ToleranceContract::AC_MAGNITUDE, "thd", distortion, actual.thd);
    }
}

/// The samples ngspice exported for `four_grid` as the table of a run: `time` and `out`.
struct SampledRun;

impl SampledRun {
    /// The export `export` of `golden`.
    fn table(golden: &Golden, export: &str) -> Table {
        Table {
            columns: vec!["time".into(), "out".into()],
            rows: golden.real(export).into_iter().map(|(time, value)| vec![TableCell::Real(time), TableCell::Real(value)]).collect(),
        }
    }
}

/// The transient of the twin `four_diode` with the Fourier tables of `out`, as a host runs it.
struct FourDiodeRun;

impl FourDiodeRun {
    /// The table of `out` over the last period of the run `four_diode.cir` names.
    fn table() -> FourierTable {
        let project = ApiProject::file(&Bench::twin_path("four_diode")).unwrap_or_else(|failure| panic!("four_diode: {failure}"));
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            stop: Some(3e-6),
            max_step: Some(2e-9),
            fourier: Some(1e6),
            print: vec!["out".into()],
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("four_diode: {failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("four_diode: {failure}"));
        session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|failure| panic!("four_diode: {failure}"));
        let [table] = session.outcome().fourier.as_slice() else {
            panic!("four_diode: one Fourier table for the one printed signal, found {:?}", session.outcome().fourier);
        };
        table.clone()
    }
}

#[test]
fn four_diode_agrees_with_ngspice_on_five_harmonics_and_thd() {
    let NgspiceReference::Golden(golden) = Ngspice::from_environment().run("four_diode") else { return };
    let printed = HarmonicTable::printed(golden.stdout(), "v(out)").unwrap_or_else(|error| panic!("four_diode: {error}"));
    let actual = FourDiodeRun::table();
    let comparison = FourierComparison { fixture: "four_diode", version: golden.version() };
    for index in 1..=5 {
        let magnitude = printed.magnitude(index).expect("ngspice's table holds the harmonic");
        let harmonic = actual.harmonics.get(index).expect("the run's table holds the harmonic");
        comparison.holds(ToleranceContract::AC_MAGNITUDE, &format!("harmonic {index}"), magnitude, harmonic.magnitude);
    }
    let distortion = printed.distortion().expect("ngspice printed the distortion");
    comparison.holds(ToleranceContract::AC_MAGNITUDE, "thd", distortion, actual.thd);
}

/// The mean of the rectified output, the row the harmonics do not hold.
#[test]
fn four_diode() {
    let NgspiceReference::Golden(golden) = Ngspice::from_environment().run("four_diode") else { return };
    let printed = HarmonicTable::printed(golden.stdout(), "v(out)").unwrap_or_else(|error| panic!("four_diode: {error}"));
    let mean = FourDiodeRun::table().harmonics.first().expect("row 0").magnitude;
    let comparison = FourierComparison { fixture: "four_diode", version: golden.version() };
    comparison.holds(ToleranceContract::AC_MAGNITUDE, "mean", printed.magnitude(0).expect("ngspice's table holds the mean"), mean);
}

#[test]
fn four_grid_agrees_with_ngspice_on_ngspice_samples() {
    let NgspiceReference::Golden(golden) = Ngspice::from_environment().run("four_grid") else { return };
    let table = SampledRun::table(&golden, "four_grid_tran");
    let actual = Fourier::of(&table, "out", &FourierRequest::new(1e3)).unwrap_or_else(|failure| panic!("four_grid: {failure}"));
    let printed = HarmonicTable::printed(golden.stdout(), "v(out)").unwrap_or_else(|error| panic!("four_grid: {error}"));
    FourierComparison { fixture: "four_grid", version: golden.version() }.every_row(&printed, &actual);
}

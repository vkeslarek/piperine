//! Scope: temperature parity (host-ii HII-03): the operating point of the twin `temp_res`, a
//! divider whose lower resistor has a first-order temperature coefficient, solved at a run's
//! `temp` (the context's temperature in kelvin) agrees with ngspice's `.options temp` operating
//! point under `DC_VOLTAGE`, on each selected backend. The same twin at the default temperature
//! agrees with ngspice at 27 C.

use piperine_parity::backend::{Backend, BackendSelection};
use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::host::HostRun;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_solver::prelude::AnalysisContext;

/// The nominal temperature of the twin and of ngspice's `tnom`, kelvin.
const NOMINAL: f64 = 300.15;

/// A temperature twin compared with the reference, built or through a session.
struct TempComparison;

impl TempComparison {
    /// Solves `temp_res` on `backend` in a context at `kelvin` (the default context when `None`), and
    /// compares `v(mid)` with what ngspice printed as `printed`, when ngspice ran.
    fn compare(reference: &NgspiceReference, printed: &str, kelvin: Option<f64>, backend: Backend) {
        let mut bench = Bench::load_on("temp_res", backend);
        let mid = bench.node("mid");
        let mut context = AnalysisContext::default();
        if let Some(kelvin) = kelvin {
            context.tolerances.set_temperature(kelvin);
        }
        let result = bench.circuit().dc(context).expect("dc").solve().unwrap_or_else(|error| panic!("temp_res: the operating point does not solve on {}: {error}", backend.name()));
        let actual = result.get_node(&mid).unwrap_or_else(|| panic!("temp_res: the solve holds no v(mid) on {}", backend.name()));
        let NgspiceReference::Golden(golden) = reference else { return };
        let at = Point::new("temp_res", "v(mid)", Coordinate::OperatingPoint).with_ngspice(golden.version()).with_backend(backend.name());
        ToleranceContract::DC_VOLTAGE.assert(&at, golden.printed(printed), actual);
    }

    /// Runs `temp_res` through a session (`op` printing `mid`, the run key `temp` in Celsius when
    /// given) and compares `v(mid)` with what ngspice printed as `printed`, when ngspice ran.
    fn compare_session(reference: &NgspiceReference, printed: &str, celsius: Option<f64>, backend: Backend) {
        let table = HostRun::new("temp_res", "op", backend)
            .keys(|keys| {
                keys.print = vec!["mid".into()];
                keys.temp = celsius;
            })
            .table();
        let actual = HostRun::real(&HostRun::row(&table, "TempRes.mid")[1]);
        let NgspiceReference::Golden(golden) = reference else { return };
        let at = Point::new("temp_res", "v(mid) through a session", Coordinate::OperatingPoint).with_ngspice(golden.version()).with_backend(backend.name());
        ToleranceContract::DC_VOLTAGE.assert(&at, golden.printed(printed), actual);
    }
}

#[test]
fn temp_res() {
    // 75 C: ngspice's `.options temp=75`, the context's 348.15 K
    let reference = Ngspice::from_environment().run("temp_res");
    for backend in BackendSelection::selected() {
        TempComparison::compare(&reference, "v(mid)", Some(75.0 + 273.15), backend);
    }
}

#[test]
fn temp_resistor_at_the_default_temperature() {
    // 27 C: ngspice's `option temp=27` (the `cold` it prints), the solver's default context
    assert_eq!(AnalysisContext::default().tolerances.temperature, NOMINAL, "the default temperature is ngspice's 27 C");
    let reference = Ngspice::from_environment().run("temp_res");
    for backend in BackendSelection::selected() {
        TempComparison::compare(&reference, "cold", None, backend);
    }
}

#[test]
fn temp_resistor_through_a_session() {
    // HII-03 AC 1 and 2: the run key `temp = 75` and no key at all, each against ngspice
    let reference = Ngspice::from_environment().run("temp_res");
    for backend in BackendSelection::selected() {
        TempComparison::compare_session(&reference, "v(mid)", Some(75.0), backend);
        TempComparison::compare_session(&reference, "cold", None, backend);
    }
}

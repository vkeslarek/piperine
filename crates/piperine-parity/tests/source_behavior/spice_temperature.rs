//! `std::spice::temperature::device_kelvin` on the compiled backend : the four cases of the rule,
//! each against the temperature the rule gives in kelvin, written from the rule and not read back from the model. The
//! benches are the modules of `tests/spice/temperature/device_kelvin.msl`.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier};

/// The model file `tests/spice/temperature/device_kelvin.msl`, loaded as a project.
struct DeviceTemperatures;

impl DeviceTemperatures {
    /// The project of the model file.
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/temperature/device_kelvin.msl");
        ParityProject::new(&path)
    }

    /// The voltage of the node `Top.o` at the operating point of `top`, in a run whose temperature is `kelvin` (the
    /// default of a run that sets none when `None`).
    fn held(top: &str, kelvin: Option<f64>) -> f64 {
        let mut running = DeviceTemperatures::project().compile(top).unwrap_or_else(|refused| panic!("{refused}"));
        let mut context = AnalysisContext::default();
        if let Some(kelvin) = kelvin {
            context.tolerances.set_temperature(kelvin);
        }
        let solved = running.circuit.dc(context).expect("dc").solve().expect("the operating point solves");
        let node = running.ir.node_at(&format!("{top}.o")).unwrap_or_else(|| panic!("node o of {top}"));
        solved.get_node(&NodeIdentifier::Anonymous(node.id().index())).expect("v(o)")
    }

    /// Accepts `actual` when it is `wanted` kelvin under the operating-point contract.
    fn assert_kelvin(top: &str, case: &str, wanted: f64, actual: f64) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, case, Coordinate::OperatingPoint), wanted, actual);
    }
}

#[test]
fn a_given_temp_is_the_temperature_and_dtemp_is_not_used() {
    // 40 degrees Celsius: 313.15 K, whatever the run's temperature.
    DeviceTemperatures::assert_kelvin("Given", "temp given, run default", 313.15, DeviceTemperatures::held("Given", None));
    DeviceTemperatures::assert_kelvin("Given", "temp given, run at 350 K", 313.15, DeviceTemperatures::held("Given", Some(350.0)));
}

#[test]
fn without_temp_the_device_takes_the_runs_default_of_27_degrees_celsius() {
    DeviceTemperatures::assert_kelvin("Neither", "neither given", 300.15, DeviceTemperatures::held("Neither", None));
}

#[test]
fn dtemp_is_added_to_the_runs_temperature() {
    DeviceTemperatures::assert_kelvin("Offset", "dtemp over the default", 305.15, DeviceTemperatures::held("Offset", None));
    DeviceTemperatures::assert_kelvin("OffsetOverRun", "dtemp over a run at 350 K", 355.0, DeviceTemperatures::held("OffsetOverRun", Some(350.0)));
}

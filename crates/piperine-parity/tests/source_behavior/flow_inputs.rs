//! A flow probe read as a value in the argument of a value input, run from MSL source: the device whose value input
//! reads `2000.0 * i(vin, mid)` and the user operator `scaled(2000.0 * i(vin, mid))`, in `op` and a transient. Each module
//! is written in `tests/structure/flow_inputs.msl`; every expected value is written from the criterion it cites.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::probe::OutputProbe;
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier};

/// The model file `tests/structure/flow_inputs.msl`, loaded as a project.
struct FlowModels;

impl FlowModels {
    /// The project of the model file.
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure/flow_inputs.msl");
        ParityProject::new(&path)
    }
}

#[test]
fn sm10_ac1_value_input_placement_reads_flow_probe_behavior_voltage_source() {
    // SM-10 AC 1: 1 V over 1 kohm through the sensing branch is 1 mA, so a source of `2000.0 * i(vin, mid)` holds `y` at 2 V in the
    // operating point and at every step of a transient, for the device and for the user operator alike
    for top in ["DeviceFlowBench", "OperatorFlowBench"] {
        let mut running = FlowModels::project().compile(top).unwrap_or_else(|r| panic!("{top}: {r}"));
        let id = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.y")).expect("node y").id().index());
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(y)", Coordinate::OperatingPoint), 2.0, solved.get_node(&id).expect("v(y)"));
        let built = BuiltDesign::of(&FlowModels::project(), top);
        let y = OutputProbe::node(&built.ir, top, "y");
        let (_, result) = built.run_with(1e-3, 0.1e-3);
        assert!(result.iter().count() > 2, "the transient takes steps");
        for point in result.iter() {
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(top, "v(y)", Coordinate::Time(point.time())), 2.0, point.get_node(&y).expect("v(y)"));
        }
    }
}

//! A flow probe read as a value in the argument of a value input, run from MSL source: the device whose value input
//! reads `2000.0 * i(vin, mid)` and the user operator `scaled(2000.0 * i(vin, mid))`, in `op`, a transient and `ac`. Each module
//! is written in `tests/structure/flow_inputs.msl`; every expected value is written from the criterion it cites.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::probe::OutputProbe;
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, NodeIdentifier, ParamValue};

/// The model file `tests/structure/flow_inputs.msl`, loaded as a project.
struct FlowModels;

impl FlowModels {
    /// `dc`: the source `held` of `volts` over 1 kohm gives `volts` mA through the sensing branch, so `2000.0 * i(vin, mid)` holds
    /// `y` at `2 * volts` at every point of a sweep of `held.volts`.
    fn assert_dc_sweep(top: &str) {
        let mut running = Self::project().compile(top).unwrap_or_else(|r| panic!("{top}: {r}"));
        let id = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.y")).expect("node y").id().index());
        for volts in [0.5, 1.0, 1.5, 2.0] {
            running.circuit.set(&format!("{top}.held"), "volts", ParamValue::Real(volts)).expect("`volts` is a param of the level source");
            let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(y)", Coordinate::Sweep(volts)), 2.0 * volts, solved.get_node(&id).expect("v(y)"));
        }
    }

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
        FlowModels::assert_dc_sweep(top);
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

#[test]
fn sm10_ac2_ac_runs_the_design_source_linearized_in_the_flow() {
    // SM-10 AC 2: a unit stimulus at `vin` drives 1 mA through the sensing branch, so `|v(y)|` is 2000 * 1 mA = 2 at every frequency
    for top in ["DeviceFlowAcBench", "OperatorFlowAcBench"] {
        let mut running = FlowModels::project().compile(top).unwrap_or_else(|r| panic!("{top}: {r}"));
        let y = OutputProbe::node(&running.ir, top, "y");
        let mut ac = running.circuit.ac(AnalysisContext::default()).expect("ac");
        let sweep = ac.solve_sweep(AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e5, steps: 3, logarithmic: true }).unwrap_or_else(|e| panic!("{top}: the sweep does not solve: {e}"));
        for step in sweep.iter() {
            ToleranceContract::AC_MAGNITUDE.assert(&Point::new(top, "|v(y)|", Coordinate::Frequency(step.frequency)), 2.0, step.get_node(&y).expect("v(y)").norm());
        }
    }
}

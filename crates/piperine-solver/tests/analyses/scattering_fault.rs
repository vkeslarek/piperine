//! A device that cannot be evaluated at a frequency of a scattering sweep fails the analysis with an error naming the
//! frequency, the driven port and the instance.

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::pz_device_fault::AcFault;

use piperine_solver::device_authoring::BindPort;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, CircuitBuilder, SpOptions, SpPort};

#[test]
fn a_failed_solve_names_the_frequency_and_the_port() {
    let mut builder = CircuitBuilder::new("fault");
    let node = builder.node("n");
    // The device conducts at the operating point and faults at any frequency that is not 0.
    builder.device(AcFault::module(), "bad1", &[], &[BindPort::Node(node.clone())]);
    let mut circuit = builder.build().expect("build");
    let options = SpOptions {
        ports: vec![SpPort { number: 1, node: CircuitBuilding::node_id(&node), reference_impedance: 50.0 }],
        sweep: AcSweepAnalysisOptions { start_frequency: 1.0e6, stop_frequency: 1.0e6, steps: 1, logarithmic: false },
    };
    let mut solver = circuit.sp(options, AnalysisContext::default()).expect("the operating point solves");
    let text = solver.solve_sweep().expect_err("the fault surfaces").to_string();
    for part in ["sp at 1e6 Hz", "port 1", "bad1"] {
        assert!(text.contains(part), "`{part}` is not in: {text}");
    }
}

//! Scope: the values of an `analog` body that read params alone (`.specs/features/spec-closure/params-once.md`), run from
//! source: a derivative by a param goes through every value the parameter cone computes from it.

use std::path::PathBuf;

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::{ParityProject, Running};
use piperine_solver::prelude::{AdjointOptions, AnalogVariable, AnalysisContext, NodeIdentifier, SensitivityAnalysisOptions};

/// A bench of one device `d` from `o` to ground, fed by 1 V through 1 kOhm.
struct DeviceBench {
    /// The directory that holds the source.
    directory: tempfile::TempDir,
}

impl DeviceBench {
    /// The bench whose device is the module `Device(a: Electrical)` of `device`.
    fn new(device: &str) -> DeviceBench {
        let directory = tempfile::tempdir().expect("a directory for the design");
        let text = format!(
            "module Feed(s: Electrical) {{ volts: f64 = 1.0; }}
            analog for Feed {{ v(s, gnd) +> volts; }}
            module Series(p: Electrical, n: Electrical) {{ r: f64 = 1000.0; }}
            analog for Series {{ i(p, n) +> v(p, n) / r; }}
            {device}
            module Bench() {{
                signal s: Electrical;
                signal o: Electrical;
                let feed = Feed(s);
                let series = Series(s, o);
                let d = Device(o);
            }}"
        );
        std::fs::write(directory.path().join("bench.msl"), text).expect("the design is written");
        DeviceBench { directory }
    }

    /// The bench, compiled and bound.
    fn running(&self) -> Running {
        let path: PathBuf = self.directory.path().join("bench.msl");
        ParityProject::new(&path).compile("Bench").unwrap_or_else(|rejection| panic!("{rejection}"))
    }

    /// The node `o` of `running`.
    fn output(running: &Running) -> NodeIdentifier {
        NodeIdentifier::Anonymous(running.ir.node_at("Bench.o").expect("the node o").id().index())
    }

    /// The derivative of `v(o)` by the param `param` of the device: of the difference of two solves (`sens`), then of the
    /// adjoint.
    fn derivatives(&self, param: &str) -> [f64; 2] {
        let mut running = self.running();
        let node = AnalogVariable::Node(Self::output(&running));
        let output = running.circuit.nets().into_iter().find(|net| net.analog_variable().is_some_and(|variable| **variable == node)).expect("a net for v(o)");
        let label = output.label().to_string();
        let params = vec![("Bench.d".to_string(), param.to_string())];
        let solved = running.circuit.sensitivity(SensitivityAnalysisOptions::new(vec![output.clone()], params.clone()), AnalysisContext::default()).expect("sens").solve().expect("the sensitivity solves");
        let adjoint = running.circuit.adjoint(AdjointOptions::new(output, params), AnalysisContext::default()).expect("adjoint").solve().expect("the adjoint solves");
        [solved.get(&label, "Bench.d", param).expect("the sensitivity by the param"), adjoint.get(&label, "Bench.d", param).expect("the adjoint by the param")]
    }
}

#[test]
fn a_sensitivity_sees_what_the_cone_computes_from_the_param() {
    // the device conducts `g = 1 / r`, which a drive computes from the param: `v(o) = r / (r + 1000)`, so by `r` it is
    // `1000 / (r + 1000)^2 = 2.5e-4` at 1000. The block reads `g` alone, so an adjoint that moved only the param's own
    // slot of the analog side gave 0
    let bench = DeviceBench::new("module Device(a: Electrical) { r: f64 = 1000.0; signal g: Bit<f64>; g = 1.0 / r; } analog for Device { i(a, gnd) +> v(a) * g; }");
    let at = Point::new("a drive over a param", "d v(o) / d r", Coordinate::OperatingPoint);
    for derivative in bench.derivatives("r") {
        ToleranceContract::SENSITIVITY.assert(&at, 2.5e-4, derivative);
    }
}

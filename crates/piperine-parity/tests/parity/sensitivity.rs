//! Scope: DC sensitivity parity: the derivatives of `v(mid)` of the twin
//! `sens_divider` with respect to both resistances and the source's value agree with ngspice's
//! `.sens v(mid)` under `SENSITIVITY`.

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::host::HostRun;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_solver::prelude::{AnalogVariable, AnalysisContext, SensitivityAnalysisOptions};

/// The params ngspice differentiates by, as `(its name, the instance, the param)`.
const WRT: [(&str, &str, &str); 3] = [("r1", "r1", "r"), ("r2", "r2", "r"), ("v1", "v1", "dc")];

/// A sensitivity twin compared with the reference.
struct SensitivityComparison;

impl SensitivityComparison {
    fn compare(reference: &NgspiceReference) {
        let mut bench = Bench::load("sens_divider");
        let node = AnalogVariable::Node(bench.node("mid"));
        let params: Vec<(String, String)> = WRT.iter().map(|(_, instance, param)| (bench.path(instance), param.to_string())).collect();
        let output = bench.circuit().nets().into_iter().find(|net| net.analog_variable().is_some_and(|variable| **variable == node)).unwrap_or_else(|| panic!("sens_divider: no net for v(mid)"));
        let label = output.label().to_string();
        let result = bench
            .circuit()
            .sensitivity(SensitivityAnalysisOptions::new(vec![output], params), AnalysisContext::default())
            .and_then(|solver| solver.solve())
            .unwrap_or_else(|error| panic!("sens_divider: the sensitivity does not solve: {error}"));
        let NgspiceReference::Golden(golden) = reference else { return };
        for (printed, instance, param) in WRT {
            let actual = result.get(&label, &bench.path(instance), param).unwrap_or_else(|| panic!("sens_divider: no d(v(mid))/d({instance}.{param})"));
            let quantity = format!("d v(mid) / d {instance}.{param}");
            let at = Point::new("sens_divider", &quantity, Coordinate::OperatingPoint).with_ngspice(golden.version());
            let wanted = golden.printed(printed);
            eprintln!("sens_divider {quantity}: ngspice {wanted:e}, piperine {actual:e}, deviation {:e}", (wanted - actual).abs());
            ToleranceContract::SENSITIVITY.assert(&at, golden.printed(printed), actual);
        }
    }
}

#[test]
fn sens_divider() {
    let reference = Ngspice::from_environment().run("sens_divider");
    SensitivityComparison::compare(&reference);
}

#[test]
fn sensitivity_divider_through_a_session() {
    // HII-06 AC 2: the run key `wrt` with the three params, `mid` printed, each derivative of the
    // table against ngspice's `.sens`
    let reference = Ngspice::from_environment().run("sens_divider");
    let NgspiceReference::Golden(golden) = &reference else { return };
    let table = HostRun::new("sens_divider", "sens")
        .keys(|keys| {
            keys.with_respect_to = WRT.iter().map(|(_, instance, param)| format!("{instance}.{param}")).collect();
            keys.print = vec!["mid".into()];
        })
        .table();
    for (printed, instance, param) in WRT {
        let actual = HostRun::real(&HostRun::row(&table, &format!("SensDivider.{instance}.{param}"))[1]);
        let quantity = format!("d v(mid) / d {instance}.{param} through a session");
        let at = Point::new("sens_divider", &quantity, Coordinate::OperatingPoint).with_ngspice(golden.version());
        ToleranceContract::SENSITIVITY.assert(&at, golden.printed(printed), actual);
    }
}

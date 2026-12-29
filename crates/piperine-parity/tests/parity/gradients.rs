//! The gradients of an operating point against the `.sens` of ngspice on the same circuit.

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::host::HostRun;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};

/// The params ngspice differentiates by, as its name, the full path of the param, and the closed form at 10 V over 1k and 3k:
/// `-V r2/(r1+r2)^2`, `V r1/(r1+r2)^2` and `r2/(r1+r2)`.
const WITH_RESPECT_TO: [(&str, &str, f64); 3] = [("r1", "SensDivider.r1.r", -1.875e-3), ("r2", "SensDivider.r2.r", 6.25e-4), ("v1", "SensDivider.v1.dc", 0.75)];

#[test]
fn sens_divider_agrees_with_ngspice() {
    // C10: `op` with `gradients` of the three params, `mid` printed
    let reference = Ngspice::from_environment().run("sens_divider");
    let table = HostRun::new("sens_divider", "op")
        .keys(|keys| {
            keys.print = vec!["mid".into()];
            keys.gradients = WITH_RESPECT_TO.iter().map(|(_, param, _)| param.to_string()).collect();
        })
        .table();
    let row = HostRun::row(&table, "SensDivider.mid");
    for (printed, param, closed_form) in WITH_RESPECT_TO {
        let name = format!("d(value)/d({param})");
        let at = table.columns.iter().position(|column| *column == name).unwrap_or_else(|| panic!("no column `{name}` in {:?}", table.columns));
        let actual = HostRun::real(&row[at]);
        ToleranceContract::GRADIENT.assert(&Point::new("sens_divider", &name, Coordinate::OperatingPoint), closed_form, actual);
        let NgspiceReference::Golden(golden) = &reference else { continue };
        ToleranceContract::SENSITIVITY.assert(&Point::new("sens_divider", &name, Coordinate::OperatingPoint).with_ngspice(golden.version()), golden.printed(printed), actual);
    }
}

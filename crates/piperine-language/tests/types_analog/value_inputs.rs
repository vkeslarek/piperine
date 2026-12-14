//! A flow probe read as a value in the argument of a value input (part III §8.3.1): the checker accepts it, the
//! operand of a user operator and the value of a device alike.

use piperine_language_fixtures::checked::CheckedSource;

/// The natures and modules every source places.
const HEAD: &str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n\
module scaled(x: f64) -> f64 { x }\n\
module Drive(p: E, n: E, value: f64) { }\n\
analog for Drive { v(p, n) +> value; }\n";

#[test]
fn a_flow_probe_in_a_value_input_checks() {
    // SM-10 AC 1: the argument of a user operator and the value input of a device both read `2000.0 * i(vin, mid)`
    for body in [
        "{ let g = scaled(2000.0 * i(vin, mid)); }\nanalog for Top { v(y, gnd) +> g; }",
        "{ let d = Drive(y, gnd, 2000.0 * i(vin, mid)); }",
    ] {
        let src = format!("{HEAD}module Top(vin: E, mid: E, y: E) {body}\n");
        CheckedSource::assert_clean_module(&src, body);
    }
}

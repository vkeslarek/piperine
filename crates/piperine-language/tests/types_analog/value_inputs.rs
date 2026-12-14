//! A flow probe read as a value in the operand of a module with a result (part III §8.3.1): the checker accepts it. The device
//! form, a value read in the port list of a module with no result, is `E0324`.

use piperine_language_fixtures::checked::CheckedSource;

/// The natures and modules every source places.
const HEAD: &str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n\
module scaled(x: f64) -> f64 { x }\n";

#[test]
fn a_flow_probe_in_a_value_input_checks() {
    // SM-10 AC 1: the operand of a user operator reads `2000.0 * i(vin, mid)`; the device form that lists its value is `E0324`
    // (CALL-06 AC 1), and its sensing form returns with the sensing closure of T481 (C392)
    let body = "{ let g = scaled(2000.0 * i(vin, mid)); }\nanalog for Top { v(y, gnd) +> g; }";
    let src = format!("{HEAD}module Top(vin: E, mid: E, y: E) {body}\n");
    CheckedSource::assert_clean_module(&src, body);
    let device = format!("{HEAD}module Drive(p: E, n: E, value: f64) {{ }}\nanalog for Drive {{ v(p, n) +> value; }}\nmodule Top(vin: E, mid: E, y: E) {{ let d = Drive(y, gnd, 2000.0 * i(vin, mid)); }}\n");
    let found = CheckedSource::standard_expected_diagnostics(&device);
    assert_eq!(CheckedSource::codes(&found), ["E0324"], "{:?}", CheckedSource::messages(&found));
    assert_eq!(CheckedSource::snippet(&device, &found[0]), "f64");
}

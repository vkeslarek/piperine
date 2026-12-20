//! The stage of the value a placement binds to a param (part III §8.1.19): an expression over the parent's params, constants and
//! const generics; anything later than `param` is `E0321`, and an `analysis`-stage function is `E0323`.

use piperine_language_fixtures::checked::CheckedSource;

/// The module every source places: one param, `gain`.
const SCALER: &str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\nmodule Scaler(p: E, n: E) { gain: f64 = 1.0; }\nanalog for Scaler { i(p, n) +> v(p, n) * gain; }\n";

#[test]
fn sm04_ac2_bound_param_value_reads_anything_later_than() {
    // SM-04 AC 2: a bound value that reads a probe or a carrier is later than `param`: `E0321`; one that reads an environment
    // function (`temperature()`, `now()`, §8.1.19) is `E0323`
    let cases = [
        ("v(a)", "E0321"),
        ("c", "E0321"),
        // re-pinned: the value of a param is an `f64`, so the read of `temperature()` is `unwrap_or`ed (an `Option<f64>` there is
        // the type error `E0180` at the same span, which sorts before the stage); `now()` reads the solve, `E0321`, and only an
        // `analysis`-stage read is `E0323`
        ("temperature().unwrap_or(1.0)", "E0323"),
        ("now()", "E0321"),
    ];
    for (value, code) in cases {
        let src = format!("{SCALER}module Top(a: E, in c: Bit<f64>) {{ let s = Scaler(a, gnd) {{ gain: {value} }}; }}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        let codes: Vec<&str> = found.iter().map(|d| &*d.diagnostic.code).collect();
        assert_eq!(codes, [code], "{value}: {:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    }
    // the same value over a param of the parent is clean
    CheckedSource::assert_clean(&format!("{SCALER}module Top(a: E) {{ k: f64 = 2.0; let s = Scaler(a, gnd) {{ gain: k * 3.0 }}; }}"));
}

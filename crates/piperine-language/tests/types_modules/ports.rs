//! The port list of a module (part III §8.1.4): a module with no result lists carriers, and a value type in its list is
//! `E0324`; a module with a result lists operands after its carrier ports, of any value type.

use piperine_language_fixtures::checked::CheckedSource;

#[test]
fn call06_ac1_module_without_result_value_type_port_e0324() {
    // CALL-06 AC 1: a parameter of a value type in the port list of a module with no result is `E0324`, at its type, and the
    // message names the parameter and the two forms that replace it (a param; a result).
    for (ports, ty) in [("x: f64, p: Electrical", "f64"), ("p: Electrical, k: Option<f64>", "Option<f64>"), ("a: str", "str"), ("x: (f64, f64)", "(f64, f64)"), ("n: u32, p: Electrical", "u32"), ("flag: bool", "bool")] {
        let src = format!("module Top({ports}) {{ }}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&found), ["E0324"], "{ports}: {:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &found[0]), ty, "{ports}: the error is at the type");
        let message = &found[0].diagnostic.message;
        assert!(message.contains("param") && message.contains("result"), "{ports}: the message names the two forms: {message}");
    }
}

#[test]
fn call06_ac2_module_result_lists_value_types_operands() {
    // CALL-06 AC 2: a module with a result takes operands after its carrier ports, of a scalar or a composite value type; the
    // same type in the list of a module with no result is `E0324` (AC 1).
    let src = "module blend(p: Electrical, x: f64, pair: (f64, f64), opt: Option<f64>) -> f64 { x + pair.0 }\nmodule Top() { signal a: Electrical; let r = blend(a, 1.0, (2.0, 3.0), None); }";
    CheckedSource::checked(&CheckedSource::standard_design_of(src), src);
}

#[test]
fn an_array_port_of_a_nature_parameter_is_not_e0324() {
    // §8.1.4: a nature or an array of natures makes a carrier port, so an array of a nature parameter, nested or not, placed
    // from `Top`, is no value type; any other type parameter is one (`E0324`), bounded or not
    let top = "module Top() { signal a: Electrical; signal b: Electrical; let d = D([a, b]); }";
    for (generics, ports) in [("N: Nature", "ps: [N; 2]"), ("N: Nature", "p: N, ps: [N; 2]")] {
        let src = format!("module D<{generics}>({ports}) {{ }}\n{top}");
        let found = CheckedSource::standard_findings(&src);
        assert!(found.iter().all(|(code, _)| code != "E0324"), "{ports}: {found:?}");
    }
    let nested = format!("module D<N: Nature>(ps: [[N; 2]; 2]) {{ }}\nmodule Top() {{ signal a: Electrical; signal b: Electrical; let d = D([[a, b], [a, b]]); }}");
    assert!(CheckedSource::standard_findings(&nested).iter().all(|(code, _)| code != "E0324"), "nested");
    let values = "module Top() { let d = D([1.0, 2.0]); }";
    for (generics, ports, placed) in [("T", "xs: [T; 2]", top), ("T: Repr", "xs: [T; 2]", values), ("T", "xs: [[T; 2]; 2]", "module Top() { let d = D([[1.0, 2.0], [3.0, 4.0]]); }")] {
        let src = format!("module D<{generics}>({ports}) {{ }}\n{placed}");
        let codes: Vec<String> = CheckedSource::standard_findings(&src).into_iter().map(|(code, _)| code).collect();
        assert!(codes.iter().any(|code| code == "E0324"), "{generics} {ports}: {codes:?}");
    }
}

//! The port list of a module (part III §8.1.4): a module with no result lists carriers, and a value type in its list is
//! `E0324`; a module with a result lists operands after its carrier ports, of any value type.

use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::generic_sources::GenericSources;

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
    // from `Top`, is no value type; any other type parameter is one (`E0324`), bounded or not. Exact code sets, none left out
    let top = "module Top() { signal a: Electrical; signal b: Electrical; let d = D([a, b]); }";
    let with_node = "module Top() { signal a: Electrical; signal b: Electrical; let d = D(a, [a, b]); }";
    let nested_top = "module Top() { signal a: Electrical; signal b: Electrical; let d = D([[a, b], [a, b]]); }";
    let values = "module Top() { let d = D([1.0, 2.0]); }";
    let nested_values = "module Top() { let d = D([[1.0, 2.0], [3.0, 4.0]]); }";
    for (generics, ports, placed, expected) in [
        ("N: Nature", "ps: [N; 2]", top, Vec::<&str>::new()),
        ("N: Nature", "p: N, ps: [N; 2]", with_node, vec![]),
        ("N: Nature", "ps: [[N; 2]; 2]", nested_top, vec![]),
        ("T", "xs: [T; 2]", top, vec!["E0324"]),
        ("T: Repr", "xs: [T; 2]", values, vec!["E0324"]),
        ("T", "xs: [[T; 2]; 2]", nested_values, vec!["E0324"]),
        ("T", "x: T", "module Top() { signal a: Electrical; let d = D(a); }", vec!["E0324"]),
        ("T", "x: T", "module Top() { let d = D(1.0); }", vec!["E0324"]),
    ] {
        let src = format!("module D<{generics}>({ports}) {{ }}\n{placed}");
        let found = CheckedSource::standard_findings(&src);
        let codes: Vec<&str> = found.iter().map(|(code, _)| code.as_str()).collect();
        assert_eq!(codes, expected, "{generics} {ports}: {found:?}");
    }
}

#[test]
fn a_device_port_list_is_checked_in_its_definition_whatever_its_placement() {
    // §8.1.4, T475 (a) and (d): the port list of a module with no result is judged where it is written, a placed one and one no
    // module places alike, with the same code and the same count of diagnostics
    for (generics, ports, argument) in [("", "x: f64", "1.0"), ("", "k: Option<f64>", "None"), ("T", "x: T", "1.0"), ("T", "xs: [T; 2]", "[1.0, 2.0]"), ("T", "xs: [[T; 2]; 2]", "[[1.0, 2.0], [3.0, 4.0]]"), ("", "cell: Cell", "a")] {
        let args = if generics.is_empty() { String::new() } else { format!("<{generics}>") };
        let device = format!("module Cell(p: Electrical) {{ }}\nmodule D{args}({ports}) {{ }}\n");
        let unplaced = format!("{device}module Top() {{ }}");
        let model = GenericSources::codes_of(&GenericSources::standard_found(&unplaced));
        assert_eq!(model, ["E0324"], "{ports}: unplaced: {:?}", GenericSources::standard_found(&unplaced).iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
        let placed = format!("{device}module Top() {{ signal a: Electrical; let d = D({argument}); }}");
        let reached: Vec<String> = CheckedSource::standard_findings(&placed).into_iter().map(|(code, _)| code).collect();
        assert_eq!(reached.iter().filter(|code| *code == "E0324").count(), 1, "{ports}: placed: {reached:?}");
    }
    // a module with a result takes operands of any value type, a type parameter among them
    let operand = "module Id<T>(x: T) -> T { x }\nmodule Top() { let d = Id(1.0); }";
    assert_eq!(CheckedSource::standard_findings(operand), []);
}

#[test]
fn an_element_of_an_array_port_of_a_nature_parameter_is_a_node_when_placed() {
    // §8.1.4, T475 (b) and (c): `ps: [N; 2]` types as an array of nodes of the nature the placement gives `N`, so `ps[1]`
    // elaborates to the placement's own node (a nested array of nodes checks as flat ones do; its elaboration is the IR's own
    // naming of nested node arrays, which no generic changes)
    let flat = "module D<N: Continuous>(ps: [N; 2]) { }\nanalog<N> for D<N> { potential(ps[1]) +> 1.0; }\nmodule Top() { signal a: Electrical; signal b: Electrical; let d = D([a, b]); }";
    let ir = SourceElaboration::ir(flat, "Top");
    assert_eq!(SourceElaboration::node_paths(&ir, "Top.d"), ["Top.a", "Top.b"]);
}

#[test]
fn a_nested_array_port_of_a_nature_parameter_checks_and_its_literal_is_refused_by_name_at_elaboration() {
    // §8.1.4, T475 (c): `[[N; 2]; 2]` is a carrier port as `[N; 2]` is, and `[[a, b], [b, a]]` an array of arrays of nodes, so the
    // check is clean; elaborating the written nested literal is refused by name (`P0001`), never an inference error
    let nested = "module D<N: Continuous>(ps: [[N; 2]; 2]) { }\nmodule Top() { signal a: Electrical; signal b: Electrical; let d = D([[a, b], [b, a]]); }";
    assert_eq!(CheckedSource::standard_findings(nested), []);
    let refused = SourceElaboration::run(nested, "Top").expect_err("a nested literal of nodes is not elaborated yet");
    assert_eq!(SourceElaboration::codes(&refused), ["P0001", "P0001"]);
}

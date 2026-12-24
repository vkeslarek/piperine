//! Scope: a const argument has the type of its parameter (§3.8.3): one of another type and one the type does not hold are refused where the
//! argument is written, and one only elaboration knows is refused at the instantiation (§8.4.8), never as a defect of the evaluator.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// Designs that give a const parameter an argument.
struct ConstArguments;

impl ConstArguments {
    /// The functions the designs call, one per type of a const parameter.
    const FUNCTIONS: &'static str = "fn ones<const N: usize>() -> f64 { N as f64 }\n\
        fn small<const N: u8>() -> f64 { N as f64 }\n\
        fn signed<const N: i8>() -> f64 { N as f64 }\n\
        fn flag<const N: bool>() -> f64 { if N { 1.0 } else { 0.0 } }\n";

    /// The codes the `Top` of `source` is refused with, none for one that is elaborated.
    fn codes(source: &str) -> Vec<String> {
        let source = format!("{}{source}", Self::FUNCTIONS);
        let resolved = SourceElaboration::codes(SourceElaboration::design(&source).diagnostics());
        if !resolved.is_empty() {
            return resolved;
        }
        SourceElaboration::run(&source, "Top").map_or_else(|found| SourceElaboration::codes(&found), |_| Vec::new())
    }

    /// Asserts that `Top` with the items `items` and a carrier that starts at `call` is refused with `codes` alone.
    fn assert_in_place(items: &str, call: &str, codes: &[&str]) {
        let source = format!("module Top() {{ {items} signal start: Bit<f64> = {call}; }}\n");
        assert_eq!(Self::codes(&source), codes, "{source}");
    }

    /// Asserts that a module that reads the item `n` of a template's module in `body` is refused with `codes` alone when the item is
    /// `item`, a type and its value.
    fn assert_through_a_template(item: &str, body: &str, codes: &[&str]) {
        let source = format!(
            "nature E; impl Potential<Voltage> for E {{ const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; }} impl Flow<Current> for E {{ const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }}\n\
             module Cell(a: E) {{ pub n: {item}; }}\n\
             module Mid<C: Fn(E)>(x: E) {{ cell: C; let c = cell(x); {body} }}\n\
             module Top() {{ signal x: E; let m = Mid(x) {{ cell: Cell }}; }}\n"
        );
        assert_eq!(Self::codes(&source), codes, "{source}");
    }
}

/// §3.8.3 + §1.5: an argument written in place has the type of its parameter, whether a literal, a param or a const expression.
#[test]
fn a_const_argument_of_another_type_is_refused_where_it_is_written() {
    for (items, call) in [
        ("", "ones::<true>()"),
        ("", "flag::<3>()"),
        ("", "flag::<{ 1 + 2 }>()"),
        ("f: f64 = 3.0;", "ones::<{ f }>()"),
        ("b: bool = true;", "ones::<{ b }>()"),
        ("n: usize = 1;", "flag::<{ n }>()"),
        ("", "ones::<{ 1 == 1 }>()"),
        ("", "ones::<{ 0 - 1 }>()"),
        ("n: i32 = 0 - 1;", "ones::<{ n }>()"),
    ] {
        ConstArguments::assert_in_place(items, call, &["E0180"]);
    }
    for (items, call) in [
        ("", "ones::<3>()"),
        ("", "flag::<true>()"),
        ("", "flag::<{ 1 == 1 }>()"),
        ("", "signed::<{ 0 - 1 }>()"),
        ("n: usize = 1;", "ones::<{ n + 1 }>()"),
        ("n: i8 = 0 - 1;", "signed::<{ n }>()"),
        ("b: bool = true;", "flag::<{ b }>()"),
    ] {
        ConstArguments::assert_in_place(items, call, &[]);
    }
}

/// §3.8.3 + A.8 rule 8: the value of a const argument is one the type of its parameter holds: a literal beyond it is `E0909`, and the
/// value of a param, known at elaboration, `E0180`.
#[test]
fn a_const_argument_beyond_the_type_of_its_parameter_is_refused() {
    for (items, call, codes) in [
        ("", "small::<255>()", &[][..]),
        ("", "small::<256>()", &["E0909"]),
        ("", "signed::<127>()", &[]),
        ("", "signed::<128>()", &["E0909"]),
        ("", "signed::<{ -128 }>()", &[]),
        ("", "signed::<{ -129 }>()", &["E0909"]),
        ("n: usize = 255;", "small::<{ n }>()", &[]),
        ("n: usize = 256;", "small::<{ n }>()", &["E0180"]),
    ] {
        ConstArguments::assert_in_place(items, call, codes);
    }
}

/// §8.4.8: an item read through a template as a const argument is refused at elaboration when the module bound gives it another type.
#[test]
fn an_item_read_through_a_template_has_the_type_of_the_const_parameter() {
    for body in ["signal b: Bit<f64> = ones::<{ c.n }>();", "let k = c.n; signal b: Bit<f64> = ones::<{ k }>();", "signal b: Bit<f64>; b = ones::<{ c.n }>();"] {
        ConstArguments::assert_through_a_template("usize = 3", body, &[]);
        ConstArguments::assert_through_a_template("f64 = 3.0", body, &["E0180"]);
        ConstArguments::assert_through_a_template("bool = true", body, &["E0180"]);
    }
}

/// §3.8.3: the const argument of a module and of a carried `struct` is held to the type of its parameter as that of a function is.
#[test]
fn a_const_argument_of_a_module_and_of_a_struct_has_the_type_of_the_parameter() {
    let items = "module G<const N: u8>(in x: Bit) { }\n#[derive(Repr)] struct W<const N: u8> { a: bool }";
    for (param, codes) in [("usize = 255", &[][..]), ("usize = 256", &["E0180"]), ("f64 = 3.0", &["E0180"]), ("bool = true", &["E0180"])] {
        for body in ["signal p: Bit = false; let m = G::<{ n }>(p);", "signal p: Bit<W<{ n }>> = W { a: true };"] {
            let source = format!("{items}\nmodule Top() {{ n: {param}; {body} }}\n");
            assert_eq!(ConstArguments::codes(&source), codes, "{source}");
        }
    }
}

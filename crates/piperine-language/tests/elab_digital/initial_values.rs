//! Scope: the initial value of a carrier elaborated (part II §5.1.5): an expression of stage at most `param`, so a `match`
//! over an enum param starts the carrier at the arm the param selects. Each test states the rule it proves.

use piperine_ir::{IrReal, TypeConstant};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The values the carrier `name` of the bodies of `Top` starts at.
struct InitialReading;

impl InitialReading {
    /// The initial value of the carrier `name` in each body variant of `Top`, in body order.
    fn starts(src: &str, name: &str) -> Vec<Option<TypeConstant>> {
        let ir = SourceElaboration::ir(src, "Top");
        ir.bodies().filter(|b| b.name() == "Top" || b.name().starts_with("Top~")).flat_map(|b| b.carriers().iter().filter(|c| c.name == name).map(|c| c.initial_value).collect::<Vec<_>>()).collect()
    }
}

#[test]
fn sm09_ac1_initial_value_carrier_match_over_enum_param() {
    // SM-09 AC 1: the carrier starts at the value of the arm the enum param selects
    let arms = [("Pick::Low", 1.5), ("Pick::Mid", 2.5), ("Pick::High", 3.5)];
    for (variant, wanted) in arms {
        let src = format!("#[derive(Repr, PartialEq)]\nenum Pick {{ Low, Mid, High }}\nmodule Top() {{ which: Pick = {variant}; signal x: Bit<f64> = match which {{ Pick::Low => 1.5, Pick::Mid => 2.5, Pick::High => 3.5 }}; }}");
        assert_eq!(InitialReading::starts(&src, "x"), [Some(TypeConstant::Real(IrReal::new(wanted)))], "{variant}");
    }
}

/// Which carriers of a design hold an initial value.
struct HeldInitialValue;

impl HeldInitialValue {
    /// Whether the carrier `carrier` of the body `body` of `src` holds an initial value.
    fn of(src: &str, body: &str, carrier: &str) -> bool {
        let ir = SourceElaboration::ir(src, "Top");
        let held = ir.bodies().find(|b| b.name() == body).unwrap_or_else(|| panic!("no body `{body}`"));
        held.carriers().iter().find(|c| c.name == carrier).unwrap_or_else(|| panic!("no carrier `{carrier}`")).initial_value.is_some()
    }
}

#[test]
fn the_default_of_a_type_stands_only_where_the_module_holds_the_drive() {
    // §5.2.3, §5.2.6: `s` and the `d` of `Relay` are handed to the `out` port of an instance, which gives the first commit;
    // the `in` port reads what its connection gives. `own` is driven by no one, so its `None` stands (§5.2.8)
    let src = "module Source(out d: Bit<Option<u8>> = Some(1)) { }
module Relay(out d: Bit<Option<u8>>) { let s = Source(d); }
module Read(in d: Bit<Option<u8>>) { }
module Top() { signal s: Bit<Option<u8>>; signal own: Bit<Option<u8>>; let a = Relay(s); let b = Read(s); }";
    for (body, carrier, held) in [("Source", "d", true), ("Relay", "d", false), ("Read", "d", false), ("Top", "s", false), ("Top", "own", true)] {
        assert_eq!(HeldInitialValue::of(src, body, carrier), held, "`{carrier}` of `{body}`");
    }
}

#[test]
fn the_default_of_an_array_stands_while_an_element_is_the_modules() {
    // §5.2.6: an array is judged per element: `part` keeps the default for its second element, `whole` has none left
    let src = "module Source(out d: Bit<Option<u8>> = Some(1)) { }
module Top() {
    signal part: [Bit<Option<u8>>; 2];
    signal whole: [Bit<Option<u8>>; 2];
    let a = Source(part[0]);
    let b = Source(whole[0]);
    let c = Source(whole[1]);
}";
    assert!(HeldInitialValue::of(src, "Top", "part"));
    assert!(!HeldInitialValue::of(src, "Top", "whole"));
}

#[test]
fn the_out_port_of_a_placement_with_a_result_gives_its_written_value() {
    // §5.2.6: `level` is placed in the body of `Top`, and its `out` port is `s` itself: `Some(1)` comes before the `None` of the
    // type, and a port that writes no value leaves the `None`
    let starts = |port: &str| {
        let src = format!("module level(out d: Bit<Option<u8>>{port}, x: f64) -> f64 {{ x }}\nmodule Top() {{ signal s: Bit<Option<u8>>; let y = level(s, 1.0); }}");
        let ir = SourceElaboration::ir(&src, "Top");
        let top = ir.bodies().find(|body| body.name() == "Top").expect("the body of `Top`");
        let start = top.carriers().iter().find(|carrier| carrier.name == "s").expect("the carrier `s`").initial_value;
        let Some(TypeConstant::Aggregate(id)) = start else { panic!("`s` starts at an `Option`: {start:?}") };
        ir.aggregate(id).parts.to_vec()
    };
    assert_eq!(starts(" = Some(1)"), [TypeConstant::Integer(1)]);
    assert_eq!(starts(""), []);
}

//! Scope: the initial value of a carrier elaborated (part II §5.1.5, SM-09): an expression of stage at most `param`, so a `match`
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

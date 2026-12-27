//! The shape of a device whose model reads the value of its `ddt`s (ABI §6.1.3): no private pin holds a site and no `DIRECT`
//! term equates one; each site read in the terms (a `ddt`, a `last_accepted`) is the output of its own term, with a partial against it.

use piperine_abi::raw::{GROUND, aspect, linkage_kind, term_operator};
use piperine_abi::validate::Validator;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::BodyPlan;

#[test]
fn a_mos2_holds_no_pin_and_no_equation_for_a_site() {
    let ir = SourceElaboration::ir(
        "use std::spice::mosfet::Mos2;
         module Top() { signal d: Electrical; signal g: Electrical; let m = Mos2 { vto: Some(0.8) }(d, g, gnd, gnd); }",
        "Top",
    );
    let body = ir.bodies().find(|body| body.name().contains("Mos2")).expect("the body of Mos2");
    let plan = BodyPlan::build(body).expect("Mos2 plans");
    let shape = plan.shape();
    assert_eq!(Validator::check(shape), Ok(()));
    let outputs: Vec<u32> = shape
        .functions
        .iter()
        .flat_map(|function| function.reads.iter().filter(|read| read.aspect == aspect::TERM_OUTPUT))
        .map(|read| read.index)
        .collect();
    assert!(!outputs.is_empty(), "the model reads the rates of its charges");
    for &index in &outputs {
        let term = shape.terms.get(index as usize).expect("the term read");
        assert_eq!((term.positive, term.negative), (GROUND, GROUND), "`{}` names no pin", term.name.as_str());
        let operator = term.operator;
        assert!([term_operator::TIME_DERIVATIVE, term_operator::LAST_ACCEPTED].contains(&operator), "`{}` is the operator itself, not an equation of it: {operator}", term.name.as_str());
    }
    for function in shape.functions.iter() {
        for (at, read) in function.reads.iter().enumerate().filter(|(_, read)| read.aspect == aspect::TERM_OUTPUT) {
            let partial = function.partials.iter().any(|partial| partial.read == at as u32);
            assert!(partial || !function.name.as_str().starts_with("terms"), "`{}` reads output {} with no partial", function.name.as_str(), read.index);
        }
    }
    let sites: Vec<&str> = outputs.iter().filter_map(|&index| shape.terms.get(index as usize)).map(|term| term.name.as_str()).collect();
    for pin in shape.continuous_pins.iter().filter(|pin| pin.linkage.linkage_kind == linkage_kind::PRIVATE) {
        assert!(!sites.contains(&pin.name.as_str()), "a private pin holds the site `{}`", pin.name.as_str());
        assert!(pin.name.as_str().ends_with(".flow"), "the private pins are the flows of potential branches: `{}`", pin.name.as_str());
    }
}

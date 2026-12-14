//! The constants that left `std::spice::constants` for the prelude: each is read from `std` and equals, to the bit,
//! the literal ngspice-47 gives it in `src/include/ngspice/const.h`, so no model of the SPICE library moved a number by
//! reading the prelude's.
#![cfg(unix)]

use piperine_ir::TypeConstant;
use piperine_language::elaboration::{Bindings, ConstEval};
use piperine_language::pom::{Design, Reflect};
use piperine_language::types::Types;

/// The value of a constant of the prelude, evaluated as the elaborator does.
struct PreludeConstant;

impl PreludeConstant {
    /// The `f64` that `name` is in a bench that reads it as a param default.
    fn value(name: &str) -> f64 {
        let design = Design::builder().source("bench.msl", format!("module Bench() {{ value: f64 = {name}; }}\n")).build();
        assert!(design.diagnostics().is_empty(), "{name}: {:?}", design.diagnostics());
        let types = Types::check(&design, "Bench").expect("the bench is in the subset");
        let mut evaluator = ConstEval::new(&design, &types);
        let default = design.module("Bench").expect("Bench").param("value").expect("value").default().expect("a default").id();
        match evaluator.value(default, &Bindings::new()).unwrap_or_else(|fault| panic!("{name}: {fault:?}")) {
            TypeConstant::Real(real) => real.get(),
            other => panic!("{name} is not a real: {other:?}"),
        }
    }
}

#[test]
fn sm21_ac2_constant_left_std_spice_equals_ngspice_literal() {
    // The literals are the C text of ngspice-47's `const.h`, each read as the nearest `f64`.
    let table = [
        ("PI", "CONSTpi", 3.1415926535897932384626433832795_f64),
        ("EULER_NUMBER", "CONSTnap", 2.7182818284590452353602874713527_f64),
        ("SPEED_OF_LIGHT", "CONSTc", 299792458.0_f64),
        ("CELSIUS_TO_KELVIN", "CONSTCtoK", 273.15_f64),
    ];
    for (name, c_name, literal) in table {
        assert_eq!(PreludeConstant::value(name).to_bits(), literal.to_bits(), "`{name}` is `{c_name}` to the bit");
    }
    // The three that models read as an expression of the format: `2.0.sqrt()`, `f64::LOG10_E` and `f64::LOG2_E`.
    assert_eq!(2.0_f64.sqrt().to_bits(), 1.4142135623730950488016887242097_f64.to_bits(), "CONSTsqrt2");
    assert_eq!(std::f64::consts::LOG10_E.to_bits(), 0.43429448190325182765112891891661_f64.to_bits(), "CONSTlog10e");
    assert_eq!(std::f64::consts::LOG2_E.to_bits(), 1.4426950408889634073599246810019_f64.to_bits(), "CONSTlog2e");
}

//! The read of a carrier that holds a composite of reals (`signal history: Bit<[f64; 4]>`) in an `analog` block.
//!
//! A pin decodes at `f64` (ABI §7.3), so the composite arrives as `[f64; 4]`; the block computes over `R`, so every
//! real in it is lifted the way a composite param's is (`RealLift`), and `history[k]` is then an element of an
//! array of `R`.

use piperine_ir::ValueType;

use crate::print::{PrintFacts, RealLift};

/// Lifts the decoded value of a carrier whose type holds a real inside a composite to the block's real `R`.
pub struct CarrierLift<'f, 'ir> {
    /// The design the carrier's type is read from.
    facts: &'f PrintFacts<'ir>,
}

impl<'f, 'ir> CarrierLift<'f, 'ir> {
    /// The lift of carriers of the design `facts` is of.
    pub fn new(facts: &'f PrintFacts<'ir>) -> CarrierLift<'f, 'ir> {
        CarrierLift { facts }
    }

    /// The expression that is `variable`, a carrier's decoded value of type `ty`, at the real `R`, or `None` when `ty`
    /// is no composite that holds a real (a lone `f64` is lifted by the caller).
    pub fn expression(&self, ty: &ValueType, variable: &str) -> Option<String> {
        let ir = self.facts.ir();
        (ir.is_composite_value(ty) && self.facts.types().holds_real(ty)).then(|| RealLift::new(ir, self.facts.types()).expression(ty, variable, "R", 0))
    }
}

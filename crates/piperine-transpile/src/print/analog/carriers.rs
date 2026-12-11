//! The read of a carrier that holds a composite of reals (`signal history: Bit<[f64; 4]>`) in an `analog` block.
//!
//! A pin decodes at `f64` (ABI §7.3), so the composite arrives as `[f64; 4]`; the block computes over `R`, so every
//! real in it is lifted the way a composite param's is (`RealLift`), and `history[k]` is then an element of an
//! array of `R`.

use piperine_ir::{Ir, ValueType};

use crate::print::{RealLift, TypeItems};

/// Lifts the decoded value of a carrier whose type holds a real inside a composite to the block's real `R`.
pub struct CarrierLift<'ir> {
    /// The design the carrier's type is read from.
    ir: &'ir Ir,
}

impl<'ir> CarrierLift<'ir> {
    /// The lift of carriers of `ir`.
    pub fn new(ir: &'ir Ir) -> CarrierLift<'ir> {
        CarrierLift { ir }
    }

    /// The expression that is `variable`, a carrier's decoded value of type `ty`, at the real `R`, or `None` when `ty`
    /// is no composite that holds a real (a lone `f64` is lifted by the caller).
    pub fn expression(&self, ty: &ValueType, variable: &str) -> Option<String> {
        let items = TypeItems::new(self.ir);
        (self.ir.is_composite_value(ty) && items.holds_real(ty)).then(|| RealLift::new(self.ir, &items).expression(ty, variable, "R", 0))
    }
}

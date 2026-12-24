//! The value of every `const` item, read or not (part I §3.9): a const expression is evaluated at elaboration, so one that panics or
//! depends on itself is a fault of its declaration.

use std::collections::BTreeSet;

use crate::elaboration::{ConstEval, ConstFault};
use crate::pom::{BodyExpressionId, ConstData, DeclarationId, DeclarationKind};

use super::ExpressionTyping;
use crate::types::generics::constant_reads::ConstantReads;

impl ExpressionTyping<'_, '_> {
    /// Evaluates every `const` written outside `std` once the design is typed, and reports the evaluations that fail: a panic
    /// (`E0104`, §3.9.7) and a value that depends on itself (`E0188`, §3.9.5), once for the constants of one chain. A design with another
    /// error has no value to ask for.
    pub(in crate::types) fn judge_constant_values(&mut self) {
        if self.state.diagnostics.count() > 0 {
            return;
        }
        let settled = self.state.literals.settled();
        self.state.result.settle_float_widths(&settled);
        self.state.result.settled_literals = settled;
        let mut chained: BTreeSet<DeclarationId> = BTreeSet::new();
        for (constant, value, fault) in self.failed_constants() {
            if let ConstFault::Cyclic { chain, .. } = &fault {
                if chained.contains(&constant) {
                    continue;
                }
                chained.extend(chain.links());
            }
            self.report_failed_evaluation(value, &fault);
        }
    }

    /// The constants whose evaluation fails, each with its initializer and the fault, in the order of their declarations.
    fn failed_constants(&self) -> Vec<(DeclarationId, BodyExpressionId, ConstFault)> {
        let design = self.state.design;
        let mut engine = ConstEval::new(design, &self.state.result);
        engine.set_substitution(self.state.result.settled_literals().clone());
        let mut failed = Vec::new();
        for constant in (0..design.declaration_count()).map(|index| DeclarationId(index as u32)) {
            let DeclarationKind::Const(ConstData { value: Some(value), .. }) = &design.declaration_data(constant).kind else { continue };
            // a constant of a generic item has a value for each instance of it alone (§3.7.1)
            if design.is_declared_in_std(constant) || engine.reads_instance(constant) || ConstantReads::of(design, *value).reads_a_generic_parameter() {
                continue;
            }
            match engine.fold_constant(constant) {
                Err(fault) if Self::is_a_failed_evaluation(&fault) => failed.push((constant, *value, fault)),
                // a value the evaluator holds no constant for (a function, a template, the text of a file) is read as it is written
                _ => {}
            }
        }
        failed
    }

    /// Whether `fault` is a panic, a value that depends on itself, or an evaluation past a bound of Appendix C.2.
    fn is_a_failed_evaluation(fault: &ConstFault) -> bool {
        matches!(fault, ConstFault::Panic { .. } | ConstFault::Cyclic { .. } | ConstFault::Coded { code: "E0104" | "E0106", .. })
    }
}

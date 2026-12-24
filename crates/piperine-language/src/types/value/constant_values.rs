//! The value of every `const` item, read or not (part I §3.9): a const expression is evaluated at elaboration, so one that panics or
//! depends on itself is a fault of its declaration.

use std::collections::BTreeSet;

use crate::elaboration::{ConstEval, ConstFault};
use crate::pom::{BodyExpressionId, ConstData, DeclarationId, DeclarationKind};

use super::ExpressionTyping;
use crate::types::check::Checker;

impl ExpressionTyping<'_, '_> {
    /// Every `const` written outside `std` that has one value: one of a trait or of a generic `impl` has a value for each instance alone
    /// (§3.7.1). In the order of their declarations.
    pub(in crate::types) fn constants_with_one_value(&self) -> Vec<DeclarationId> {
        let design = self.state.design;
        let engine = ConstEval::new(design, &self.state.result);
        let constants = (0..design.declaration_count()).map(|index| DeclarationId(index as u32)).filter(|decl| matches!(design.declaration_data(*decl).kind, DeclarationKind::Const(_)));
        constants.filter(|constant| !design.is_declared_in_std(*constant) && !engine.reads_instance(*constant)).collect()
    }

    /// Evaluates every `const` of [`Self::constants_with_one_value`], each typed already, and reports the evaluations that fail: a panic
    /// (`E0104`, §3.9.7), a value that depends on itself (`E0188`, §3.9.5), once for the constants of one chain, and an evaluation
    /// past a bound of Appendix C.2 (`E0106`). A design with another error has no value to ask for.
    pub(in crate::types) fn judge_constant_values(&mut self) {
        let constants = self.constants_with_one_value();
        if constants.is_empty() || self.state.diagnostics.count() > 0 {
            return;
        }
        let settled = self.state.literals.settled();
        self.state.result.settle_float_widths(&settled);
        self.state.result.settled_literals = settled;
        // the evaluator chooses among all the `impl`s that apply to a type, reached here or not
        let headers = Checker::new(self.state.design).every_impl_header();
        self.state.result.adopt_impl_headers(headers);
        let mut chained: BTreeSet<DeclarationId> = BTreeSet::new();
        for (constant, value, fault) in self.failed_constants(&constants) {
            if let ConstFault::Cyclic { chain, .. } = &fault {
                if chained.contains(&constant) {
                    continue;
                }
                chained.extend(chain.links());
            }
            self.report_constant_fault(value, &fault);
        }
    }

    /// The `constants` whose evaluation fails, each with its initializer and the fault. A value the evaluator holds no constant for (a
    /// function, a template, the text of a file) is no failure: it is judged where it is read.
    fn failed_constants(&self, constants: &[DeclarationId]) -> Vec<(DeclarationId, BodyExpressionId, ConstFault)> {
        let design = self.state.design;
        let mut engine = ConstEval::new(design, &self.state.result);
        engine.set_substitution(self.state.result.settled_literals().clone());
        let mut failed = Vec::new();
        for constant in constants {
            let DeclarationKind::Const(ConstData { value: Some(value), .. }) = &design.declaration_data(*constant).kind else { continue };
            match engine.fold_constant(*constant) {
                Err(fault @ (ConstFault::Panic { .. } | ConstFault::Cyclic { .. } | ConstFault::Coded { code: ConstFault::NO_VALUE | ConstFault::PAST_A_LIMIT, .. })) => failed.push((*constant, *value, fault)),
                _ => {}
            }
        }
        failed
    }

    /// Reports the `fault` of the evaluation of the `const` whose initializer is `value`, in the words the elaborator has for one that is
    /// read.
    fn report_constant_fault(&mut self, value: BodyExpressionId, fault: &ConstFault) {
        let design = self.state.design;
        let place = |expression: BodyExpressionId| {
            let node = design.expression_node(expression);
            (design.declaration_data(node.owner).file, node.span)
        };
        match fault {
            ConstFault::Cyclic { expression, constant, chain } => {
                let (file, span) = place(*expression);
                let name = design.declaration_data(*constant).name.as_ref().map_or_else(String::new, |name| name.text.clone());
                let message = format!("the `const` `{name}` is not a const expression: it depends on itself, {} (§3.9.5)", chain.spelled(design));
                self.coded(file, "E0188", span, message, "not a const expression");
            }
            ConstFault::Panic { expression, what } => {
                let (file, span) = place(*expression);
                self.coded(file, "E0104", span, format!("a constant expression panics while it is evaluated at elaboration: {what}"), "panics");
            }
            other => {
                self.report_failed_evaluation(value, other);
            }
        }
    }
}

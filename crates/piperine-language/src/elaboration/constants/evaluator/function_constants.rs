//! A `const` whose value holds a function value, read in a body (§3.9.2, §1.5.14). Such a value has no constant form, so the
//! body reads the `const` as the expression it is written as: a const expression gives the value it folds to wherever it is
//! evaluated, and the body builds and calls a function value as it builds any other value.

use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind};

use super::ConstEval;

impl ConstEval<'_, '_> {
    /// The expression the `const` item `decl` is written as, when its value holds a function value; `None` for any other
    /// `const`, which a body reads as its folded value.
    pub fn function_constant_expression(&mut self, decl: DeclarationId) -> Option<BodyExpressionId> {
        let DeclarationKind::Const(data) = &self.design.declaration_data(decl).kind else { return None };
        let written = data.value?;
        self.fold_constant(decl).is_ok_and(|value| self.holds_function(value)).then_some(written)
    }
}

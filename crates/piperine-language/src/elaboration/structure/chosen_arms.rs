//! Which arm of a selector the params bound so far choose (Part IV §11 rule 3): of an `if` or a `match` they decide, only the chosen
//! arm counts for what a name depends on.

use std::cell::RefCell;

use piperine_ir::TypeConstant;

use crate::elaboration::constants::{Bindings, ConstEval};
use crate::pom::{BodyArm, BodyExpressionId};

/// The evaluator of one elaboration, asked for what the bound params decide.
pub(super) trait Chooser {
    /// The value of `expression` over `bindings`; `None` when they do not decide it.
    fn value(&self, expression: BodyExpressionId, bindings: &Bindings) -> Option<TypeConstant>;

    /// The position among `arms` of the arm a `match` on `scrutinee` takes over `bindings`; `None` when they do not decide it.
    fn taken(&self, scrutinee: BodyExpressionId, arms: &[BodyArm], bindings: &Bindings) -> Option<usize>;

    /// Whether the condition `condition` holds over `bindings`; `None` when they do not decide it.
    fn holds(&self, condition: BodyExpressionId, bindings: &Bindings) -> Option<bool> {
        match self.value(condition, bindings) {
            Some(TypeConstant::Bool(holds)) => Some(holds),
            _ => None,
        }
    }
}

/// The evaluator, borrowed while names are read.
pub(super) struct Evaluating<'a, 'd, 't> {
    constants: RefCell<&'a mut ConstEval<'d, 't>>,
}

impl<'a, 'd, 't> Evaluating<'a, 'd, 't> {
    /// The choices `constants` evaluates.
    pub(super) fn new(constants: &'a mut ConstEval<'d, 't>) -> Self {
        Evaluating { constants: RefCell::new(constants) }
    }
}

impl Chooser for Evaluating<'_, '_, '_> {
    fn value(&self, expression: BodyExpressionId, bindings: &Bindings) -> Option<TypeConstant> {
        self.constants.borrow_mut().past_unbound(|constants| constants.value(expression, bindings)).ok()
    }

    fn taken(&self, scrutinee: BodyExpressionId, arms: &[BodyArm], bindings: &Bindings) -> Option<usize> {
        self.constants.borrow_mut().past_unbound(|constants| constants.taken_arm(scrutinee, arms, bindings)).map(|taken| taken.position)
    }
}

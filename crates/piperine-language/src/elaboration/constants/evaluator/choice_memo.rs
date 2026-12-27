//! The values of the conditions that choose an arm, already computed. What reads which params a module reads (`structural.rs`)
//! asks the same condition over the same bindings once for each thing that reads through it, and evaluating one that reads a
//! local of a body runs the flow of the body down to the read (`flow_reads.rs`). A value is served again only where everything
//! the condition may read is what it was: the generic arguments, every binding, and the params of the frame.

use std::collections::BTreeMap;

use piperine_ir::TypeConstant;

use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::Substitution;

use super::{Bindings, ConstEval};

/// What a condition may read besides the design.
struct ChoiceContext {
    /// The generic arguments of the instance.
    substitution: Substitution,
    /// The level counts of the type parameters known by them alone.
    given_levels: BTreeMap<DeclarationId, u32>,
    /// The bindings the condition is evaluated over.
    bindings: Bindings,
    /// The params of the frame, which the lengths of types fold over.
    frame_params: Bindings,
}

impl PartialEq for ChoiceContext {
    fn eq(&self, other: &ChoiceContext) -> bool {
        self.substitution == other.substitution && self.given_levels == other.given_levels && self.bindings.reads_as(&other.bindings) && self.frame_params.reads_as(&other.frame_params)
    }
}

/// The values of the choosing conditions computed so far.
#[derive(Default)]
pub(super) struct ChoiceMemo {
    /// Each value of an expression, with what it was computed over.
    values: BTreeMap<BodyExpressionId, Vec<(ChoiceContext, Option<TypeConstant>)>>,
    /// How many values were computed.
    evaluated: usize,
}

impl ConstEval<'_, '_> {
    /// The value of the choosing expression `expression` over `bindings`, `None` when it has none. It is evaluated past the
    /// params nothing binds ([`ConstEval::past_unbound`]), once for what it reads.
    pub(in crate::elaboration) fn choosing_value(&mut self, expression: BodyExpressionId, bindings: &Bindings) -> Option<TypeConstant> {
        // inside an evaluation the value also reads the locals, the `let`s open and the probe around it
        if !self.locals.is_empty() || !self.open_lets.is_empty() || self.probe.is_some() {
            return self.evaluated_choice(expression, bindings);
        }
        let context = ChoiceContext { substitution: self.substitution.clone(), given_levels: self.given_levels.clone(), bindings: bindings.clone(), frame_params: self.frame_params.clone() };
        let known = self.choice_memo.values.get(&expression).and_then(|values| values.iter().find(|(held, _)| *held == context).map(|(_, value)| *value));
        if let Some(value) = known {
            return value;
        }
        let value = self.evaluated_choice(expression, bindings);
        self.choice_memo.values.entry(expression).or_default().push((context, value));
        value
    }

    /// [`Self::choosing_value`], evaluated now.
    fn evaluated_choice(&mut self, expression: BodyExpressionId, bindings: &Bindings) -> Option<TypeConstant> {
        self.choice_memo.evaluated += 1;
        self.past_unbound(|constants| constants.value(expression, bindings)).ok()
    }

    /// How many values of choosing expressions were computed.
    pub(in crate::elaboration) fn choices_evaluated(&self) -> usize {
        self.choice_memo.evaluated
    }
}

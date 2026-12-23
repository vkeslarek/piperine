//! The reduction of a condition that chooses structure (`evaluation/conditional.rs`): the arm a `const` condition takes,
//! and the placements of the arms it does not take, which place no instance (§8.3.14). A condition that reads anything but
//! constants and the params `bindings` holds reduces nothing.
//!
//! The arms of a `match` are tried as the evaluator tries them, a guard and a pattern that tests a part included
//! (`ConstEval::taken_arm`). An arm whose pattern binds a name reduces nothing: its code reads the name, which the arms that
//! are lowered bind.

use std::collections::BTreeSet;

use piperine_ir::TypeConstant;

use super::structural::StructuralParamReads;
use super::StructureLowering;
use crate::elaboration::constants::Bindings;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::evaluation::ConditionalPosition;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId};

impl StructureLowering<'_, '_, '_> {
    /// The position of the arm (`ConditionalPosition::arms`) that the condition of `choice` takes over `bindings`, where an
    /// arm of it makes structure. An `if` with no `else` whose condition is false takes position 1, which holds no arm.
    pub(in crate::elaboration) fn reduced_arm(&mut self, bindings: &Bindings, choice: BodyExpressionId) -> Option<usize> {
        if !ConditionalPosition::new(self.state.design, self.state.types).makes_structure(choice) {
            return None;
        }
        match self.state.design.expression_node(choice).kind.clone() {
            BodyExpressionKind::If { condition, .. } => match self.constant_of(bindings, condition)? {
                TypeConstant::Bool(holds) => Some(usize::from(!holds)),
                _ => None,
            },
            BodyExpressionKind::Match { scrutinee, arms } => {
                if !self.reads_known(bindings, scrutinee) {
                    return None;
                }
                self.state.constants.taken_arm(scrutinee, &arms, bindings)
            }
            _ => None,
        }
    }

    /// [`Self::reduced_arm`] over what the frame of `scope` holds, its params and the loop variables an unrolling bound.
    pub(in crate::elaboration) fn reduced_arm_of(&mut self, scope: &ElaboratorScope, choice: BodyExpressionId) -> Option<usize> {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        self.reduced_arm(&bindings, choice)
    }

    /// Whether the placement `call`, written in `module`, sits in an arm that a condition reduced over `bindings` does not take.
    pub(in crate::elaboration) fn is_pruned(&mut self, module: DeclarationId, call: BodyExpressionId, bindings: &Bindings) -> bool {
        self.pruned_placements(module, bindings).contains(&call)
    }

    /// The placements of `module` that sit in an arm a condition reduced over `bindings` does not take.
    pub(in crate::elaboration) fn pruned_placements(&mut self, module: DeclarationId, bindings: &Bindings) -> BTreeSet<BodyExpressionId> {
        let mut pruned = BTreeSet::new();
        for choice in self.structural_choices(module) {
            let Some(taken) = self.reduced_arm(bindings, choice) else { continue };
            let position = ConditionalPosition::new(self.state.design, self.state.types);
            for (at, arm) in position.arms(choice).iter().enumerate() {
                if at != taken {
                    pruned.extend(position.placements(arm));
                }
            }
        }
        pruned
    }

    /// The `if`s and `match`es of `module` that have an arm that makes structure, found once.
    fn structural_choices(&mut self, module: DeclarationId) -> Vec<BodyExpressionId> {
        if let Some(known) = self.state.structure.structural_choices.get(&module) {
            return known.clone();
        }
        let expressions = self.module_expressions(module);
        let position = ConditionalPosition::new(self.state.design, self.state.types);
        let found: Vec<BodyExpressionId> = expressions.into_iter().filter(|expression| position.makes_structure(*expression)).collect();
        self.state.structure.structural_choices.insert(module, found.clone());
        found
    }

    /// The value of `expression` over `bindings`, when it reads only constants and params `bindings` holds.
    fn constant_of(&mut self, bindings: &Bindings, expression: BodyExpressionId) -> Option<TypeConstant> {
        if !self.reads_known(bindings, expression) {
            return None;
        }
        self.state.constants.value(expression, bindings).ok()
    }

    /// Whether `expression` reads only constants and params `bindings` holds.
    fn reads_known(&self, bindings: &Bindings, expression: BodyExpressionId) -> bool {
        let read = StructuralParamReads::new(self.state.design, self.state.types).of(expression);
        read.is_some_and(|read| read.iter().all(|param| bindings.get(*param).is_some()))
    }
}

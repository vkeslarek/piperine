//! The params of an operator, as placement folds them for a child the operator places (§8.3).
//!
//! An operator (a module with a result) is lowered in the body that places it, so a child it places is a child of that body, and a
//! param value it gives the child reads the params of the operator, not those of the body. Those that fold are constants of the
//! operator's frame; one the placement gives a value over a param of its placer (`Placer { g: k * 2.0 }(a)`) has a value for each
//! instance of the body, found when the instance is placed: the chain of [`FrameParams`] from the body to the operator is folded
//! over the params of that instance, each over the one before it.

use std::collections::BTreeMap;

use piperine_ir::TypeConstant;

use super::reach::placement_params::DeferredParam;
use super::StructureLowering;
use crate::elaboration::constants::{Bindings, ConstFault};
use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::Substitution;

/// The params one operator holds, and where each is folded.
#[derive(Clone)]
pub(in crate::elaboration) struct FrameParams {
    /// The params that fold at elaboration, each to its constant.
    constants: BTreeMap<DeclarationId, TypeConstant>,
    /// The params that do not, in declaration order, each with the expression it is read as.
    deferred: Vec<(DeclarationId, DeferredParam)>,
    /// The loop variables the values the placement gives are written under.
    unrolled: Bindings,
    /// The generic arguments the values the placement gives are read under: the placer's.
    caller: Substitution,
    /// The generic arguments the defaults are read under: the operator's own.
    own: Substitution,
}

impl FrameParams {
    /// The generic arguments what is written in the operator is read under.
    pub(super) fn substitution(&self) -> &Substitution {
        &self.own
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The params of the operators the frame `frame` sits in, outermost first, itself last; empty for the body's own module.
    pub(super) fn operator_params(&self, frame: usize) -> Vec<FrameParams> {
        let mut chain = Vec::new();
        let mut at = frame;
        while let Some(parent) = self.state.structure.frames[at].parent {
            let held = &self.state.structure.frames[at];
            let deferred = self.params_of(held.module).into_iter().filter_map(|param| held.deferred_params.get(&param).map(|value| (param, *value))).collect();
            chain.push(FrameParams {
                constants: held.params.clone(),
                deferred,
                unrolled: held.unrolled.clone().reading_the_instances_of(&self.frame_bindings(parent)),
                caller: self.state.structure.frames[parent].substitution.clone(),
                own: held.substitution.clone(),
            });
            at = parent;
        }
        chain.reverse();
        chain
    }

    /// The value of `expression`, written in the innermost operator of `frames` under the loop variables `unrolled`, for an instance
    /// of the body whose params hold `parent`: over the params of that operator, or over `parent` when `frames` is empty.
    /// `None` after a diagnostic.
    pub(super) fn value_in_frames(&mut self, expression: BodyExpressionId, parent: &Bindings, frames: &[FrameParams], unrolled: &Bindings) -> Option<TypeConstant> {
        let read = self.values_in_frames(parent, frames)?;
        let outer = frames.last().map(|frame| self.elaboration.state.constants.set_substitution(frame.own.clone()));
        let folded = self.fold_param_value(expression, &read.overlaid(unrolled));
        if let Some(outer) = outer {
            self.state.constants.set_substitution(outer);
        }
        folded.map_err(|fault| self.const_fault(&fault, "a param value")).ok()
    }

    /// The value of every param of the innermost operator of `frames` for an instance of the body whose params hold `parent`; `parent`
    /// when `frames` is empty. `None` after a diagnostic.
    pub(super) fn values_in_frames(&mut self, parent: &Bindings, frames: &[FrameParams]) -> Option<Bindings> {
        let mut read = parent.clone();
        for frame in frames {
            read = self.frame_values(frame, &read)?;
        }
        Some(read)
    }

    /// The value of every param of `frame`, those the placement gives read over `caller`, the params of its placer. `None` after a
    /// diagnostic.
    fn frame_values(&mut self, frame: &FrameParams, caller: &Bindings) -> Option<Bindings> {
        let mut bound = Bindings::new();
        for (param, value) in &frame.constants {
            self.bind_param(&mut bound, *param, *value);
        }
        for (param, deferred) in &frame.deferred {
            let value = self.deferred_value(frame, deferred, caller, &bound).map_err(|fault| self.const_fault(&fault, "a param value")).ok()?;
            self.bind_param(&mut bound, *param, value);
        }
        Some(bound)
    }

    /// [`StructureLowering::values_in_frames`] with each value that does not fold left unbound, and no diagnostic.
    pub(super) fn known_values_in_frames(&mut self, parent: &Bindings, frames: &[FrameParams]) -> Bindings {
        let mut read = parent.clone();
        for frame in frames {
            let mut bound = Bindings::new();
            for (param, value) in &frame.constants {
                self.bind_param(&mut bound, *param, *value);
            }
            for (param, deferred) in &frame.deferred {
                if let Ok(value) = self.deferred_value(frame, deferred, &read, &bound) {
                    self.bind_param(&mut bound, *param, value);
                }
            }
            read = bound;
        }
        read
    }

    /// The value of the param of `frame` read as `deferred`: over `caller`, the params of its placer, or over `bound`, the params of
    /// `frame` before it.
    fn deferred_value(&mut self, frame: &FrameParams, deferred: &DeferredParam, caller: &Bindings, bound: &Bindings) -> Result<TypeConstant, ConstFault> {
        let (expression, read, substitution) = match deferred {
            DeferredParam::Given(expression) => (*expression, caller.overlaid(&frame.unrolled), &frame.caller),
            DeferredParam::Default(expression) => (*expression, bound.clone(), &frame.own),
        };
        let outer = self.state.constants.set_substitution(substitution.clone());
        let folded = self.fold_param_value(expression, &read);
        self.state.constants.set_substitution(outer);
        folded
    }
}

//! The `where` of a param a hoisted placement defers (§8.1.1): its value reads a param of the placer that does not fold, so the
//! condition cannot be judged where the placement is written. It is judged at elaboration over the default values of the placer's
//! params, as the `where` of a placement that keeps its body is (`E0317` naming the param whose `where` failed); and it is
//! joined into the check of the placer param that makes it true or false, which the run judges again when it starts, over the
//! values it starts with (a `--param` or a host `set` changed one).

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Expression, ExpressionId as LoweredExpr, TypeConstant, ValueType};

use super::StructureLowering;
use super::reach::placement_params::DeferredParam;
use crate::elaboration::constants::Bindings;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, DeclarationId};

/// The `where` of one param of a hoisted placement's module that does not fold.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) struct DeferredCondition {
    /// The param of the placed module the `where` is written on.
    pub(in crate::elaboration) param: DeclarationId,
    /// The condition as written.
    pub(in crate::elaboration) condition: BodyExpressionId,
}

impl StructureLowering<'_, '_, '_> {
    /// The values the params of the frame `frame` take when every param of the body is at its default: the body's own params
    /// in frame 0, and in a hoisted frame the params its placement folds plus the deferred ones, read over the caller's values.
    /// A value that does not fold is left unbound.
    pub(in crate::elaboration) fn default_bindings(&mut self, frame: usize) -> Bindings {
        let mut bindings = self.frame_bindings(frame);
        let Some(parent) = self.state.structure.frames[frame].parent else {
            let module = self.state.structure.frames[frame].module;
            let instance = self.state.structure.lowering.as_ref().and_then(|key| key.instance.clone());
            let plans = self.plans_of(module, instance.as_ref()).map_or_else(Vec::new, |plans| plans.ordered().to_vec());
            for plan in plans {
                if let Ok(Some(value)) = self.default_at(&plan, &bindings) {
                    self.bind_param(&mut bindings, plan.declaration, value);
                }
            }
            return bindings;
        };
        let caller = self.default_bindings(parent).overlaid(&self.state.structure.frames[frame].unrolled);
        let caller_substitution = self.state.structure.frames[parent].substitution.clone();
        let deferred: Vec<(DeclarationId, DeferredParam)> = self.state.structure.frames[frame].deferred_params.iter().map(|(param, how)| (*param, *how)).collect();
        for (param, how) in deferred {
            let folded = match how {
                DeferredParam::Given(expr) => self.param_constant(expr, &caller, Some(&caller_substitution)),
                DeferredParam::Default(expr) => self.param_constant(expr, &bindings.clone(), None),
            };
            if let Ok(value) = folded {
                self.bind_param(&mut bindings, param, value);
            }
        }
        bindings
    }

    /// Judges the deferred `where` `deferred` of the frame `frame` over the defaults: `E0317` naming the param and its value when
    /// it is false. A condition the defaults do not decide is left to the run's start.
    pub(super) fn judge_deferred_condition(&mut self, frame: usize, deferred: &DeferredCondition) {
        let bindings = self.default_bindings(frame);
        let substitution = self.state.structure.frames[frame].substitution.clone();
        let outer = self.state.constants.set_substitution(substitution);
        let judged = self.state.constants.value(deferred.condition, &bindings);
        self.state.constants.set_substitution(outer);
        if !matches!(judged, Ok(TypeConstant::Bool(false))) {
            return;
        }
        let Some(call) = self.state.structure.frames[frame].call else { return };
        let node = self.state.design.expression_node(call);
        let (span, file) = (node.span, self.state.design.declaration_data(node.owner).file);
        let placer = self.state.design.declaration_data(self.state.structure.frames[0].module).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let param = self.state.design.declaration_data(deferred.param).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let path = format!("{placer}.{}{param}", self.state.structure.frames[frame].prefix);
        let message = match bindings.get(deferred.param).filter(|value| !matches!(value, TypeConstant::Aggregate(_))) {
            Some(value) => format!("the `where` of the param `{path}` is false for the value {value}"),
            None => format!("the `where` of the param `{path}` is false for the defaults of the params it reads"),
        };
        self.report(file, Diagnostic::new("E0317", message, span, "`where` is false"));
    }

    /// The name a check goes by for the deferred `where` `deferred` of the frame `frame`: the param it judges, by its path in the
    /// body (`laplace_nd#[0].den`).
    pub(super) fn deferred_label(&self, frame: usize, deferred: &DeferredCondition) -> String {
        let param = self.state.design.declaration_data(deferred.param).name.as_ref().map_or("", |name| name.text.as_str());
        format!("{}{param}", self.state.structure.frames[frame].prefix)
    }

    /// The indices of the params of the body that the lowered expression `expr` reads.
    pub(super) fn body_params_read(&self, expr: LoweredExpr) -> BTreeSet<u32> {
        self.body_param_types(expr).into_keys().collect()
    }

    /// The indices of the params of the body that the lowered expression `expr` reads, each with the type it is read at.
    pub(super) fn body_param_types(&self, expr: LoweredExpr) -> BTreeMap<u32, ValueType> {
        let mut found = BTreeMap::new();
        let mut pending = vec![expr];
        while let Some(next) = pending.pop() {
            let Some(kind) = self.state.builder.expression_kind(next) else { continue };
            if let Expression::Param(index) = kind {
                found.entry(*index).or_insert_with(|| self.type_of(next));
            }
            pending.extend(kind.operands());
            pending.extend(kind.statements().iter().filter_map(|id| self.state.builder.statement_kind(*id)).flat_map(|statement| statement.operands()));
        }
        found
    }
}

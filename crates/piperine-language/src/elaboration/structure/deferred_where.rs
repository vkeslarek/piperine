//! The `where` of a param a hoisted placement defers (§8.1.1): its value reads a param of the placer that does not fold, so the
//! condition cannot be judged where the placement is written. It is judged at elaboration for each instance of the placer, over
//! the values the params of that instance have: what its placement or the host gives, the default for the rest, as the `where` of a
//! placement that keeps its body is (`E0317` naming the param whose `where` failed). It is also joined into the check of the
//! placer param that makes it true or false, which the run judges again when it starts, over the values it starts with (a
//! `--param` or a host `set` changed one).

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Expression, ExpressionId as LoweredExpr, TypeConstant, ValueType};

use super::StructureLowering;
use super::frame_params::FrameParams;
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

/// A deferred `where` of a body, as each instance of the body judges it.
#[derive(Clone)]
pub(in crate::elaboration) struct PlacedCondition {
    /// The `where`, and the param it is written on.
    deferred: DeferredCondition,
    /// The placement as written.
    call: BodyExpressionId,
    /// The name of the param: the placer's module, then its path in the body.
    path: String,
    /// The params of the hoisted placements from the body down to this one, itself last.
    placements: Vec<FrameParams>,
}

impl StructureLowering<'_, '_, '_> {
    /// The deferred `where` `deferred` of the frame `frame` of the body being lowered, kept for the instances of the body; `None` for the
    /// body's own module, which no placement in it opens.
    pub(super) fn placed_condition(&self, frame: usize, deferred: &DeferredCondition) -> Option<PlacedCondition> {
        let call = self.state.structure.frames[frame].call?;
        let placer = self.state.design.declaration_data(self.state.structure.frames[0].module).name.as_ref().map_or("", |name| name.text.as_str());
        Some(PlacedCondition { deferred: *deferred, call, path: format!("{placer}.{}", self.deferred_label(frame, deferred)), placements: self.operator_params(frame) })
    }

    /// Judges the deferred `where`s `conditions` of a body for an instance of it whose params hold `params`: `E0317` for each that is
    /// false, naming the param and its value. A condition those values do not decide is left to the run's start.
    pub(super) fn judge_placed_conditions(&mut self, conditions: &[PlacedCondition], params: &Bindings) {
        for condition in conditions {
            let bindings = self.known_values_in_frames(params, &condition.placements);
            let outer = condition.placements.last().map(|placement| self.elaboration.state.constants.set_substitution(placement.substitution().clone()));
            let judged = self.state.constants.value(condition.deferred.condition, &bindings);
            if let Some(outer) = outer {
                self.state.constants.set_substitution(outer);
            }
            if matches!(judged, Ok(TypeConstant::Bool(false))) {
                self.deferred_where_fails(condition, bindings.get(condition.deferred.param));
            }
        }
    }

    /// `E0317` at the placement of `condition`, whose param holds `value`.
    fn deferred_where_fails(&mut self, condition: &PlacedCondition, value: Option<TypeConstant>) {
        let node = self.state.design.expression_node(condition.call);
        let (span, file) = (node.span, self.state.design.declaration_data(node.owner).file);
        let path = &condition.path;
        let message = match value.filter(|value| !matches!(value, TypeConstant::Aggregate(_))) {
            Some(value) => format!("the `where` of the param `{path}` is false for the value {value}"),
            None => format!("the `where` of the param `{path}` is false for the values of the params it reads"),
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

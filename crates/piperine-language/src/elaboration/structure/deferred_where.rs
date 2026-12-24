//! The `where` of a param a hoisted placement defers (§8.1.1): its value reads a param of the placer that does not fold, so the
//! condition cannot be judged where the placement is written. It is judged at elaboration for each instance of the placer, over
//! the values the params of that instance have: what its placement or the host gives, the default for the rest, as the `where` of a
//! placement that keeps its body is (`E0317` naming the param whose `where` failed). It is also joined into the check of the
//! placer param that makes it true or false, which the run judges again when it starts, over the values it starts with (a
//! `--param` or a host `set` changed one).

use std::collections::BTreeSet;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, TypeConstant};

use super::StructureLowering;
use super::reach::placement_params::DeferredParam;
use crate::elaboration::constants::Bindings;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::Substitution;

/// The `where` of one param of a hoisted placement's module that does not fold.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) struct DeferredCondition {
    /// The param of the placed module the `where` is written on.
    pub(in crate::elaboration) param: DeclarationId,
    /// The condition as written.
    pub(in crate::elaboration) condition: BodyExpressionId,
}

/// The params of one hoisted placement, as they are folded for an instance of the body it sits in.
#[derive(Clone)]
struct HoistedParams {
    /// The params that fold where the placement is written.
    folded: Bindings,
    /// The params that do not, in declaration order, each with the expression it is read as.
    deferred: Vec<(DeclarationId, DeferredParam)>,
    /// The loop variables the values the placement gives are written under.
    unrolled: Bindings,
    /// The generic arguments the values the placement gives are read under: the placer's.
    caller: Substitution,
    /// The generic arguments the defaults and the `where` are read under: the placed module's own.
    own: Substitution,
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
    /// The hoisted placements from the body down to this one, itself last.
    placements: Vec<HoistedParams>,
}

impl StructureLowering<'_, '_, '_> {
    /// The deferred `where` `deferred` of the frame `frame` of the body being lowered, kept for the instances of the body; `None` for the
    /// body's own module, which no placement in it opens.
    pub(super) fn placed_condition(&self, frame: usize, deferred: &DeferredCondition) -> Option<PlacedCondition> {
        let frames = &self.state.structure.frames;
        let call = frames[frame].call?;
        let mut placements = Vec::new();
        let mut at = frame;
        while let Some(parent) = frames[at].parent {
            let held = &frames[at];
            placements.push(HoistedParams {
                folded: self.frame_bindings(at),
                deferred: self.params_of(held.module).into_iter().filter_map(|param| held.deferred_params.get(&param).map(|how| (param, *how))).collect(),
                unrolled: held.unrolled.clone(),
                caller: frames[parent].substitution.clone(),
                own: held.substitution.clone(),
            });
            at = parent;
        }
        placements.reverse();
        let placer = self.state.design.declaration_data(frames[0].module).name.as_ref().map_or("", |name| name.text.as_str());
        Some(PlacedCondition { deferred: *deferred, call, path: format!("{placer}.{}", self.deferred_label(frame, deferred)), placements })
    }

    /// The values of the params of `placement` where its placer's hold `placer`. A value that does not fold is left unbound.
    fn hoisted_values(&mut self, placement: &HoistedParams, placer: &Bindings) -> Bindings {
        let read = placer.overlaid(&placement.unrolled);
        let mut bindings = placement.folded.clone();
        for (param, how) in &placement.deferred {
            let folded = match how {
                DeferredParam::Given(expression) => self.param_constant(*expression, &read, Some(&placement.caller)),
                DeferredParam::Default(expression) => self.param_constant(*expression, &bindings, Some(&placement.own)),
            };
            if let Ok(value) = folded {
                self.bind_param(&mut bindings, *param, value);
            }
        }
        bindings
    }

    /// Judges the deferred `where`s `conditions` of a body for an instance of it whose params hold `params`: `E0317` for each that is
    /// false, naming the param and its value. A condition those values do not decide is left to the run's start.
    pub(super) fn judge_placed_conditions(&mut self, conditions: &[PlacedCondition], params: &Bindings) {
        for condition in conditions {
            let bindings = condition.placements.iter().fold(params.clone(), |placer, placement| self.hoisted_values(placement, &placer));
            let own = condition.placements.last().map(|placement| placement.own.clone()).unwrap_or_default();
            let outer = self.state.constants.set_substitution(own);
            let judged = self.state.constants.value(condition.deferred.condition, &bindings);
            self.state.constants.set_substitution(outer);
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
    /// body (`laplace_nd$0.den`).
    pub(super) fn deferred_label(&self, frame: usize, deferred: &DeferredCondition) -> String {
        let param = self.state.design.declaration_data(deferred.param).name.as_ref().map_or("", |name| name.text.as_str());
        format!("{}{param}", self.state.structure.frames[frame].prefix)
    }

    /// The indices of the params of the body that the lowered expression `expr` reads.
    pub(super) fn body_params_read(&self, expr: LoweredExpr) -> BTreeSet<u32> {
        let mut found = BTreeSet::new();
        let mut pending = vec![expr];
        while let Some(next) = pending.pop() {
            let Some(kind) = self.state.builder.expression_kind(next) else { continue };
            if let Expression::Param(index) = kind {
                found.insert(*index);
            }
            pending.extend(kind.operands());
        }
        found
    }
}

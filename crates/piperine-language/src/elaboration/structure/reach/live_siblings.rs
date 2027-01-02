//! A value the host recomputes that reads a public param of a placed sibling (§8.2.8): the value a placement gives a child's param
//! and the default of a param keep the read, so that a write of what the sibling holds reaches them. Every other read of a
//! child's param is the constant of elaboration, which freezes that param (`frozen_params.rs`); which reads did not is known only
//! once the body is lowered, so the freezes of the constants found before it are held until then.

use std::collections::BTreeSet;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, FrozenParam, InstanceRead, ValueType};

use crate::elaboration::constants::Bindings;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::StructureLowering;
use crate::msl::Span;
use crate::pom::{BodyExpressionId, BodyWalk, DeclarationId, DeclarationKind};

/// What a body knows of the params of its instances it reads live.
#[derive(Default)]
pub(in crate::elaboration) struct LiveSiblings {
    /// The reads of the value being lowered that may stay live: `Some` while one is.
    open: Option<BTreeSet<BodyExpressionId>>,
    /// The instance reads of the body, which `Expression::Param(InstanceRead::FIRST + k)` names.
    reads: Vec<InstanceRead>,
    /// The reads lowered live in a value that is kept: the read and the param it reads.
    served: Vec<(BodyExpressionId, FrozenParam)>,
    /// Those lowered live in the value being lowered, not yet kept.
    taken: Vec<(BodyExpressionId, FrozenParam)>,
    /// The params the constant of each read found before the body was lowered was computed from: frozen unless it is live.
    deferred: Vec<(BodyExpressionId, Vec<FrozenParam>)>,
    /// The child params given by a value that reads siblings, each with what it reads: a freeze of one freezes those.
    sources: Vec<(FrozenParam, FrozenParam)>,
}

impl LiveSiblings {
    /// Holds `frozen`, what the constant of `read` was computed from, until the body is lowered.
    pub(in crate::elaboration) fn defer(&mut self, read: BodyExpressionId, frozen: Vec<FrozenParam>) {
        self.deferred.push((read, frozen));
    }

    /// The instance reads of the body.
    pub(in crate::elaboration) fn take_reads(&mut self) -> Vec<InstanceRead> {
        std::mem::take(&mut self.reads)
    }

    /// Records that the param `target` of a child is given by a value that holds the reads `within`.
    pub(in crate::elaboration) fn given(&mut self, target: &FrozenParam, within: &BTreeSet<BodyExpressionId>) {
        let read = self.served.iter().filter(|(read, _)| within.contains(read));
        self.sources.extend(read.map(|(_, source)| (target.clone(), source.clone())));
    }

    /// `frozen` with the params of every read that did not stay live, and with what gives each param of it that siblings give.
    pub(in crate::elaboration) fn settle(&mut self, frozen: &mut Vec<FrozenParam>) {
        let served: BTreeSet<BodyExpressionId> = self.served.iter().map(|(read, _)| *read).collect();
        let deferred = std::mem::take(&mut self.deferred);
        for param in deferred.into_iter().filter(|(read, _)| !served.contains(read)).flat_map(|(_, params)| params) {
            if !frozen.contains(&param) {
                frozen.push(param);
            }
        }
        let mut next = 0;
        while let Some(param) = frozen.get(next).cloned() {
            next += 1;
            for (_, source) in self.sources.iter().filter(|(target, _)| *target == param) {
                if !frozen.contains(source) {
                    frozen.push(source.clone());
                }
            }
        }
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The defaults of `module`, the body just lowered, that follow a param of an instance it places.
    pub(in crate::elaboration) fn sibling_defaults(&self, module: DeclarationId) -> Vec<(u32, BodyExpressionId, Bindings)> {
        let followed = &self.state.digital.structure.live_defaults;
        let params = self.params_of(module).into_iter().enumerate().filter_map(|(index, param)| {
            let DeclarationKind::Param(declared) = &self.state.design.declaration_data(param).kind else { return None };
            let expression = declared.default.filter(|expression| self.reads_an_instance(module, *expression))?;
            let index = index as u32;
            followed.iter().any(|default| default.param == index).then(|| (index, expression, self.state.structure.body_keys.clone()))
        });
        params.collect()
    }

    /// Whether `expr`, written in `module`, reads an item of an instance it places.
    pub(in crate::elaboration) fn reads_an_instance(&self, module: DeclarationId, expr: BodyExpressionId) -> bool {
        let sites = self.state.types.instance_reads(module);
        !sites.is_empty() && {
            let within = self.expressions_within(expr);
            sites.iter().any(|read| within.contains(read))
        }
    }

    /// `expr` and every expression within it.
    pub(in crate::elaboration) fn expressions_within(&self, expr: BodyExpressionId) -> BTreeSet<BodyExpressionId> {
        let mut inside = Vec::new();
        BodyWalk::new(self.state.design).descendants_depth_first(expr, &mut inside);
        inside.into_iter().chain([expr]).collect()
    }

    /// `expr`, a value the host recomputes, lowered with its reads of sibling params kept live. `None` when it keeps none, or
    /// needs code of its own, which takes only the params of the body: it is then lowered as any value, over constants.
    /// `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn lower_over_siblings(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Option<LoweredExpr>> {
        if scope.values.frame != 0 {
            return None;
        }
        let within = self.expressions_within(expr);
        let module = self.state.structure.frames[0].module;
        let sites: BTreeSet<BodyExpressionId> = self.state.types.instance_reads(module).iter().copied().filter(|read| within.contains(read)).collect();
        if sites.is_empty() {
            return None;
        }
        self.state.digital.structure.live_siblings.open = Some(sites);
        let mut sub = ElaboratorScope::sub_scope(scope);
        let value = self.values().lower_expression(&mut sub, expr);
        self.state.digital.structure.live_siblings.open = None;
        let taken = std::mem::take(&mut self.state.digital.structure.live_siblings.taken);
        let Some(value) = value else { return Some(None) };
        if taken.is_empty() || !sub.values.locals.is_empty() || self.runs_code(value) {
            return None;
        }
        self.state.digital.structure.live_siblings.served.extend(taken);
        Some(Some(value))
    }

    /// The read `expr` of the param `item` of the reach frame `frame` as a live read, when the value being lowered may keep it: a
    /// param of an instance the body places itself, not an element of an array of them. `None` for a read that is a constant.
    pub(in crate::elaboration) fn live_sibling_read(&mut self, (expr, frame, item): (BodyExpressionId, usize, DeclarationId), value_type: &ValueType, span: Span) -> Option<LoweredExpr> {
        if !self.state.digital.structure.live_siblings.open.as_ref().is_some_and(|sites| sites.contains(&expr)) {
            return None;
        }
        let held = &self.state.structure.frames[frame];
        let instance = held.prefix.trim_end_matches('.').to_string();
        let DeclarationKind::Param(_) = self.state.design.declaration_data(item).kind else { return None };
        if instance.contains(['.', '[']) || !held.params.contains_key(&item) {
            return None;
        }
        let param = self.params_of(held.module).iter().position(|own| *own == item)? as u32;
        let name = self.state.design.declaration_data(item).name.as_ref()?.text.clone();
        let read = InstanceRead { instance: instance.clone(), param, name: name.clone(), value_type: value_type.clone() };
        let siblings = &mut self.state.digital.structure.live_siblings;
        let place = siblings.reads.iter().position(|held| *held == read).unwrap_or_else(|| {
            siblings.reads.push(read);
            siblings.reads.len() - 1
        });
        siblings.taken.push((expr, FrozenParam { instance, param: name }));
        let file = self.state.design.declaration_data(item).file;
        let origin = self.state.locator.origin(file, span);
        Some(self.emit(Expression::Param(InstanceRead::FIRST + place as u32), value_type.clone(), origin))
    }
}

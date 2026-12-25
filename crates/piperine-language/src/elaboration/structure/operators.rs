//! The operators of a body: the instances of a module with a result, each with a path of its own whose items joined the body that
//! places it (§8.3, Appendix C.1.1). The body keeps, for each frame a placement opened (`hoist.rs`), the record a host reads the
//! instance by (`Hoisted`): its path below the body, its params and the branches its `analog` blocks opened.

use piperine_ir::{ExpressionId as LoweredExpr, Hoisted, HoistedParam, ValueType};

use super::StructureLowering;
use crate::elaboration::analog::branches::BranchTable;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, PomResolution};
use crate::types::CheckedType;

impl StructureLowering<'_, '_, '_> {
    /// Whether the frame `frame` is an operator of the body being lowered: neither the body's own module nor what a child of the body
    /// holds, which a frame reads through the child (`reach/fields.rs`).
    pub(in crate::elaboration) fn is_operator(&self, frame: usize) -> bool {
        let frames = &self.state.structure.frames;
        let mut at = Some(frame);
        while let Some(index) = at {
            if frames[index].is_reached() {
                return false;
            }
            at = frames[index].parent;
        }
        frame != 0
    }

    /// The path of the operator `frame` below the body: its prefix without the dot that ends it.
    pub(in crate::elaboration) fn operator_name(&self, frame: usize) -> String {
        let prefix = &self.state.structure.frames[frame].prefix;
        prefix.strip_suffix('.').unwrap_or(prefix).to_string()
    }

    /// The record of every operator of the body, in the order the body placed them, `branches` the branches its code opened.
    pub(super) fn operator_records(&mut self, branches: &BranchTable) -> Vec<Hoisted> {
        let operators: Vec<usize> = (1..self.state.structure.frames.len()).filter(|frame| self.is_operator(*frame)).collect();
        operators.into_iter().filter_map(|frame| self.operator_record(frame, branches)).collect()
    }

    /// The record of the operator `frame`, `branches` the branches of the body.
    fn operator_record(&mut self, frame: usize, branches: &BranchTable) -> Option<Hoisted> {
        let (call, module) = (self.state.structure.frames[frame].call?, self.state.structure.frames[frame].module);
        let node = self.state.design.expression_node(call);
        let origin = self.state.locator.origin(self.state.design.declaration_data(node.owner).file, node.span);
        let substitution = self.state.structure.frames[frame].substitution.clone();
        let outer = self.state.constants.set_substitution(substitution);
        let params = self.declared_params(module).into_iter().filter_map(|param| self.operator_param(frame, param, call)).collect();
        self.state.constants.set_substitution(outer);
        let (inflows, branches) = branches.owned_by(frame).into_iter().partition(|branch| self.state.analog.ammeters.iter().any(|ammeter| ammeter.measures_by(*branch)));
        Some(Hoisted { name: self.operator_name(frame), module: self.written_name(module), origin, params, branches, inflows })
    }

    /// The params `module` declares, in source order.
    fn declared_params(&self, module: DeclarationId) -> Vec<DeclarationId> {
        self.state.design.declaration_data(module).children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::Param(_))).collect()
    }

    /// The type of the param `param` under the substitution in force; `None` for one that holds a template.
    fn param_type(&self, param: DeclarationId) -> Option<CheckedType> {
        match &self.state.design.declaration_data(param).kind {
            DeclarationKind::Param(declared) if !self.is_template_param(param) => self.typed_written(declared.value_type),
            _ => None,
        }
    }

    /// The param `param` of the operator `frame`, which `call` places, as its record holds it. `None` for one no host reads the value of: a template, a
    /// closure.
    fn operator_param(&self, frame: usize, param: DeclarationId, call: BodyExpressionId) -> Option<HoistedParam> {
        let value_type = match self.param_type(param)? {
            CheckedType::Str => ValueType::Text,
            CheckedType::Fn(..) => return None,
            checked => self.value_type(&checked)?,
        };
        let held = &self.state.structure.frames[frame];
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(call).kind else { return None };
        let given = self.placement_fields(call, held.module).into_iter().find(|field| field.resolution == PomResolution::Declaration(param)).map(|field| field.value);
        let origin = self.value_origin(self.state.design.alias_named_by(self.state.design.inside_parentheses(*callee)), given);
        Some(HoistedParam { name: self.written_name(param), value_type, value: held.params.get(&param).copied(), origin })
    }

    /// The params of the operator `scope.frame` a host asked for (`StructuralOverrides::with_observed`), each by its path below the
    /// body and with its type.
    pub(in crate::elaboration) fn observed_params(&self, scope: &ElaboratorScope) -> Vec<(DeclarationId, String, CheckedType)> {
        let frame = &self.state.structure.frames[scope.values.frame];
        let named = self.declared_params(frame.module).into_iter().map(|param| (param, format!("{}{}", frame.prefix, self.written_name(param))));
        named.filter(|(_, name)| self.state.overrides.observes(name)).filter_map(|(param, name)| self.param_type(param).map(|checked| (param, name, checked))).collect()
    }

    /// The value of the param `param`, checked as `checked`, of the operator `scope.frame`: the constant its placement bound, or the
    /// value it derives from the params of its placer. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_operator_param(&mut self, scope: &mut ElaboratorScope, param: DeclarationId, checked: &CheckedType) -> Option<LoweredExpr> {
        let Some(value) = self.state.structure.frames[scope.values.frame].params.get(&param).copied() else { return self.lower_deferred_param(scope, param) };
        let value_type = self.value_type(checked)?;
        let origin = self.state.locator.declaration(param);
        Some(self.values().constant_expression(value, value_type, origin))
    }
}

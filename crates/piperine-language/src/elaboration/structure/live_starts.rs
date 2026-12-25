//! The initial values a host's write of a param moves (§5.1.5, §6 rule 6; the position table of Appendix B.2.1 has them as values of
//! a param, not structure): one that reads a param the body does not fix is no constant of the body. The body says which of its
//! params the carrier or the node starts at (`LiveStart`): the param itself for `signal count: Bit<u8> = seed`, else a param of the
//! elaborator's whose default is the expression, which the host recomputes as it does any default (§8.1.16). Each placed instance
//! folds its own value over its own params.

use piperine_ir::{BodyParam, IrOrigin, IrReal, Expression, LiveDefault, LiveStart, StartItem, TypeConstant, ValueType};

use super::StructureLowering;
use super::body::ModulePlan;
use crate::elaboration::constants::{Bindings, ConstFault};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind};
use crate::types::CheckedType;

/// An initial value over params of the body being lowered, before the body has a param for it.
#[derive(Clone)]
pub(in crate::elaboration) struct WrittenStart {
    /// The carrier or the node that starts there.
    pub(in crate::elaboration) item: StartItem,
    /// The name of the item in the body.
    pub(in crate::elaboration) name: String,
    /// The type of the value.
    pub(in crate::elaboration) value_type: ValueType,
    /// The initial value as written.
    pub(in crate::elaboration) expression: BodyExpressionId,
    /// Where the item is declared.
    pub(in crate::elaboration) origin: IrOrigin,
}

/// An initial value over params, as each placement of the body folds it.
#[derive(Clone)]
pub(in crate::elaboration) struct PlannedStart {
    /// The initial value as written.
    written: WrittenStart,
    /// The param of the body the item starts at.
    param: u32,
    /// Whether the elaborator added the param to hold the value.
    is_added: bool,
}

/// What the carriers and the nodes of one instance start at, where a param says it.
#[derive(Clone, Default)]
pub(super) struct InstanceStarts {
    /// The value of each item, in the order of the body's starts.
    values: Vec<(StartItem, TypeConstant)>,
    /// The values of the params the elaborator added to hold one, by param and ascending.
    added: Vec<(u32, TypeConstant)>,
}

impl InstanceStarts {
    /// What `item` starts at; `None` when no param says it.
    pub(super) fn of(&self, item: StartItem) -> Option<TypeConstant> {
        self.values.iter().find(|(started, _)| *started == item).map(|(_, value)| *value)
    }

    /// The real the node number `node` of the body starts at; `None` when no param says it.
    pub(super) fn of_node(&self, node: u32) -> Option<IrReal> {
        match self.of(StartItem::Node(node))? {
            TypeConstant::Real(value) => Some(value),
            _ => None,
        }
    }

    /// The values of the params the elaborator added, in the order of the params.
    pub(super) fn added_values(&self) -> impl Iterator<Item = TypeConstant> + '_ {
        self.added.iter().map(|(_, value)| *value)
    }

    /// The params the elaborator added: each holds its default, whatever the placement gives.
    pub(super) fn added_params(&self) -> impl Iterator<Item = u32> + '_ {
        self.added.iter().map(|(param, _)| *param)
    }
}

impl StructureLowering<'_, '_, '_> {
    /// Whether the initial value of `item`, a port or a signal of `module`, may read a param the body does not fix: that of one node, or
    /// of one carrier with one driver that holds a scalar, declared by a module with a body of its own. An operator is lowered into
    /// the body that places it, an array and a carrier declared in generation have one value per element, a carrier that combines
    /// its drives starts at a drive, a value with parts may be defined part by part over what it starts at, and an external body is
    /// told of its params by its device: the initial value of each is folded into the body, and the params it reads fix it.
    pub(super) fn may_start_at_a_param(&self, module: DeclarationId, item: DeclarationId) -> bool {
        let design = self.state.design;
        let declared = design.declaration_data(module);
        let has_own_body = matches!(&declared.kind, DeclarationKind::Module(data) if data.abi.is_none()) && !design.declares_result(module);
        if !has_own_body || !declared.children.contains(&item) || design.is_bundle_owner(item) {
            return false;
        }
        match self.state.types.carrier(item) {
            None => matches!(design.declaration_data(item).kind, DeclarationKind::Signal(_)) && self.state.types.node_array(item).is_none(),
            Some(carrier) => {
                let scalar = matches!(carrier, CheckedType::Carrier { value, .. } if **value == CheckedType::Bool || value.is_number_width_type());
                scalar && self.state.types.resolved_nature(carrier).is_none()
            }
        }
    }

    /// Whether the initial value `expression` of `item`, declared by the module of the frame `frame`, reads a param the body being
    /// lowered does not fix.
    pub(in crate::elaboration) fn starts_at_a_param(&mut self, frame: usize, item: DeclarationId, expression: BodyExpressionId) -> bool {
        if frame != 0 || !self.may_start_at_a_param(self.state.structure.frames[0].module, item) {
            return false;
        }
        let bindings = self.frame_bindings(frame).for_initial_values();
        matches!(self.state.constants.value(expression, &bindings), Err(ConstFault::UnboundParam { .. }))
    }

    /// Gives each initial value over params the body being lowered holds a param, after the params `params` it has: the param it
    /// names, or one the elaborator adds.
    pub(super) fn lower_live_starts(&mut self, scope: &ElaboratorScope, params: &mut Vec<BodyParam>) {
        // an initial value may read what the body has learned of its instances since its params were lowered
        self.state.structure.body_defaults = None;
        for written in std::mem::take(&mut self.state.digital.structure.written_starts) {
            let Some(value) = self.lower_over_params(scope, written.expression) else { continue };
            if self.type_of(value) != written.value_type {
                self.internal_error(&format!("the initial value of `{}` is of another type than what it starts", written.name));
                continue;
            }
            let named = match self.state.builder.expression_kind(value) {
                Some(Expression::Param(param)) => Some(*param),
                _ => None,
            };
            let param = named.unwrap_or_else(|| self.add_start_param(&written, value, params));
            self.state.digital.structure.planned_starts.push(PlannedStart { written, param, is_added: named.is_none() });
        }
    }

    /// Adds to `params` the param that holds the initial value `written`, lowered to `value`: its index. Its default is the value when
    /// every param is at its own.
    fn add_start_param(&mut self, written: &WrittenStart, value: piperine_ir::ExpressionId, params: &mut Vec<BodyParam>) -> u32 {
        let default = self.defaults_of_the_body().and_then(|bindings| self.start_constant(written, &bindings).ok());
        let param = params.len() as u32;
        params.push(BodyParam { name: BodyParam::start_name(&written.name), value_type: written.value_type.clone(), default, check: None, check_label: None, structural: false, origin: written.origin.clone() });
        self.state.digital.structure.live_defaults.push(LiveDefault { param, expression: value });
        param
    }

    /// The initial value `written` over the params `bindings`, held as the type of its item.
    fn start_constant(&mut self, written: &WrittenStart, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let value = self.elaboration.state.constants.value(written.expression, bindings)?;
        Ok(self.values().ir_constant(value, &written.value_type))
    }

    /// What the carriers and nodes of an instance of `plan` start at where a param says it, its params holding `bindings`. `None` after a
    /// diagnostic.
    pub(super) fn instance_starts(&mut self, plan: &ModulePlan, bindings: &Bindings) -> Option<InstanceStarts> {
        let mut starts = InstanceStarts::default();
        for start in &plan.starts {
            let value = match self.start_constant(&start.written, bindings) {
                Ok(value) => value,
                Err(fault) => {
                    self.const_fault(&fault, "an initial value");
                    return None;
                }
            };
            starts.values.push((start.written.item, value));
            if start.is_added {
                starts.added.push((start.param, value));
            }
        }
        Some(starts)
    }
}

impl PlannedStart {
    /// The start as the body of the IR lists it.
    pub(in crate::elaboration) fn live_start(&self) -> LiveStart {
        LiveStart { item: self.written.item, param: self.param }
    }
}

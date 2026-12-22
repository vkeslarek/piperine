//! A closure group lowered as an enum over its leaves (P2.2, P2.3, [`LeafGroups`]): each closure literal of the group is the
//! variant of its leaf, its captured locals the variant's fields. A call of a local of the group is a call of the group's
//! dispatch function, which takes the value and the arguments, so the arguments are evaluated once, before the dispatch; its
//! body is the dispatch on the value, each arm the body of a leaf with its captures bound to the fields and its parameters to
//! the arguments. A `return` in a leaf leaves its arm, as it leaves a closure (§1.5.15).

use std::cell::OnceCell;

use super::ValueLowering;
use piperine_ir::{BuildFunctionSpec, DispatchArm, Expression, ExpressionId as LoweredExpr, FunctionId, IrOrigin, IrTypeId, LeafEnum, Local, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::evaluation::LeafGroups;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, DeclarationId, Design};
use crate::types::{CheckedType, Types};

/// The closure groups of a design lowered as enums over their leaves, and the enum and dispatch function of each lowered so far.
#[derive(Default)]
pub(in crate::elaboration) struct LeafEnumTables {
    /// The groups, found when first asked.
    groups: OnceCell<LeafGroups>,
    /// The enum of each group and environment met so far.
    enums: Vec<LeafEnumEntry>,
    /// The dispatch function of each enum and signature met so far.
    dispatches: Vec<LeafDispatch>,
}

/// The arena entry of one group's enum, for the environment types it was lowered with.
struct LeafEnumEntry {
    /// The group, by index.
    group: usize,
    /// The types of each leaf's environment, `None` for a value of the group itself.
    environments: Vec<Vec<Option<ValueType>>>,
    /// The arena entry.
    id: IrTypeId,
}

/// The dispatch function of one enum for one signature.
struct LeafDispatch {
    /// The enum it dispatches on.
    value: IrTypeId,
    /// The types of the arguments it takes after the value.
    parameters: Vec<ValueType>,
    /// The function.
    function: FunctionId,
}

/// The signature of the closures of a group under the substitution being lowered: what its dispatch function takes after the value,
/// and gives.
struct LeafSignature {
    /// The parameter types.
    parameters: Vec<ValueType>,
    /// The result type.
    result: ValueType,
}

/// The types of the environment of a leaf, made concrete.
struct LeafValueTypes;

impl LeafValueTypes {
    /// `environment` with each value of the group itself (`None`) of the enum `own`.
    fn concrete(environment: &[Option<ValueType>], own: IrTypeId) -> Vec<ValueType> {
        environment.iter().map(|held| held.clone().unwrap_or(ValueType::Enum(own))).collect()
    }
}

impl LeafEnumTables {
    /// The groups of `design`, found on the first call.
    pub(in crate::elaboration) fn groups(&self, design: &Design, types: &Types<'_>) -> &LeafGroups {
        self.groups.get_or_init(|| LeafGroups::of(design, types))
    }

    /// The group whose enum is `id`.
    pub(in crate::elaboration) fn group_of_enum(&self, id: IrTypeId) -> Option<usize> {
        self.enums.iter().find(|entry| entry.id == id).map(|entry| entry.group)
    }

    /// The enum lowered for `group` with `environments`, if one was.
    fn known(&self, group: usize, environments: &[Vec<Option<ValueType>>]) -> Option<IrTypeId> {
        self.enums.iter().find(|entry| entry.group == group && entry.environments == environments).map(|entry| entry.id)
    }

    /// The dispatch function of the enum `value` taking `parameters`, if one was made.
    fn dispatch(&self, value: IrTypeId, parameters: &[ValueType]) -> Option<FunctionId> {
        self.dispatches.iter().find(|entry| entry.value == value && entry.parameters == parameters).map(|entry| entry.function)
    }
}

impl ValueLowering<'_, '_, '_> {
    /// The groups of the design.
    fn leaf_groups(&self) -> &LeafGroups {
        self.state.values.leaf_values.groups(self.state.design, self.state.types)
    }

    /// The enum type of the expression `expr` when it holds a value of a group lowered as one, in `scope`.
    pub(super) fn leaf_type_of_expression(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<ValueType> {
        let group = self.leaf_groups().of_expression(expr).filter(|_| Self::holds_leaf_enums(scope))?;
        self.leaf_enum(group).map(ValueType::Enum)
    }

    /// The enum type of the local `binding` when it holds a value of a group lowered as one, in `scope`.
    pub(super) fn leaf_type_of_binding(&mut self, scope: &ElaboratorScope, binding: DeclarationId) -> Option<ValueType> {
        let group = self.leaf_groups().of_binding(binding).filter(|_| Self::holds_leaf_enums(scope))?;
        self.leaf_enum(group).map(ValueType::Enum)
    }

    /// Whether code lowered in `scope` holds the enum of a group: an arm of its dispatch binds the environment of its leaf to
    /// locals, so code that holds no local (a value lowered standalone, where a `ddx` runs the functions it calls
    /// symbolically, `analog/expansion.rs`) keeps each closure a function value, whose tangent the differentiator carries.
    fn holds_leaf_enums(scope: &ElaboratorScope) -> bool {
        !scope.digital.no_locals
    }

    /// The arena entry of the enum of `group` under the substitution being lowered, added on its first use.
    fn leaf_enum(&mut self, group: usize) -> Option<IrTypeId> {
        let sites = self.leaf_groups().leaves(group).sites();
        let mut environments = Vec::with_capacity(sites.len());
        for site in &sites {
            environments.push(self.leaf_environment_types(group, *site)?);
        }
        if let Some(id) = self.state.values.leaf_values.known(group, &environments) {
            return Some(id);
        }
        // a leaf that captures a value of its own group holds the enum being added: its id is the next one (R-4)
        let next = IrTypeId(self.state.builder.type_count() as u32);
        let concrete = environments.iter().map(|environment| LeafValueTypes::concrete(environment, next)).collect();
        let origin = self.expression_origin(sites[0]);
        let path = format!("leaves at {}:{}:{}", origin.file, origin.line, origin.column);
        let id = self.add_type_entry(LeafEnum { name: "Leaves".to_string(), path, origin, environments: concrete }.type_data());
        if id != next {
            self.internal_error("the enum over the leaves of a group took another id than the next one");
            return None;
        }
        self.state.values.leaf_values.enums.push(LeafEnumEntry { group, environments, id });
        Some(id)
    }

    /// The names the closure `site` captures, in declaration order: the environment of its leaf.
    fn leaf_captures(&self, site: BodyExpressionId) -> Vec<DeclarationId> {
        self.state.types.closure_captures(site).map(|captured| captured.iter().copied().collect()).unwrap_or_default()
    }

    /// The IR types of the environment of the closure `site` of `group`: `None` for a captured local of the group itself, whose
    /// type is the group's enum.
    fn leaf_environment_types(&self, group: usize, site: BodyExpressionId) -> Option<Vec<Option<ValueType>>> {
        let mut types = Vec::new();
        for captured in self.leaf_captures(site) {
            if self.leaf_groups().of_binding(captured) == Some(group) {
                types.push(None);
                continue;
            }
            types.push(Some(self.typed_local(captured).and_then(|ty| self.value_type(&ty))?));
        }
        Some(types)
    }

    /// The closure literal `closure` as the variant of its leaf, its fields the locals it captures, read where it is written: a
    /// closure captures by value (§1.5.14).
    pub(super) fn lower_leaf(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let group = self.leaf_groups().of_expression(closure)?;
        let variant = self.leaf_groups().leaves(group).position(closure)?;
        let id = self.leaf_enum(group)?;
        let mut fields = Vec::new();
        for captured in self.leaf_captures(closure) {
            let Some(local) = scope.values.local_index.get(&captured).copied() else {
                self.internal_error("a name a leaf captures holds no local where the leaf is written");
                return None;
            };
            let ty = scope.values.locals[local as usize].value_type.clone();
            fields.push(self.emit(Expression::Local(local), ty, origin.clone()));
        }
        Some(self.emit(Expression::VariantOf { value_type: id, variant: variant as u32, fields }, ValueType::Enum(id), origin))
    }

    /// The group whose enum the local `decl` holds, when it holds one.
    pub(super) fn leaf_group_of_local(&self, scope: &ElaboratorScope, decl: DeclarationId) -> Option<usize> {
        let index = scope.values.local_index.get(&decl)?;
        match scope.values.locals[*index as usize].value_type {
            ValueType::Enum(id) => self.state.values.leaf_values.group_of_enum(id),
            _ => None,
        }
    }

    /// `f(args)` where the local `decl` holds a value of `group`: the call of the group's dispatch function with the value and
    /// the arguments.
    pub(super) fn lower_leaf_call(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId, group: usize, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        let index = scope.values.local_index[&decl];
        let ValueType::Enum(id) = scope.values.locals[index as usize].value_type.clone() else { return None };
        let signature = self.leaf_signature(group)?;
        let function = self.leaf_dispatch(group, id, &signature)?;
        let mut arguments = vec![self.emit(Expression::Local(index), ValueType::Enum(id), origin.clone())];
        for arg in args {
            arguments.push(self.lower_expression(scope, *arg)?);
        }
        Some(self.emit(Expression::Call { function, arguments }, signature.result, origin))
    }

    /// The signature the closures of `group` share, as the checker typed the first.
    fn leaf_signature(&self, group: usize) -> Option<LeafSignature> {
        let site = *self.leaf_groups().leaves(group).sites().first()?;
        let Some(CheckedType::Fn(parameters, result, _)) = self.typed(site) else { return None };
        let parameters = parameters.iter().map(|parameter| self.value_type(parameter)).collect::<Option<Vec<_>>>()?;
        Some(LeafSignature { parameters, result: self.value_type(&result)? })
    }

    /// The dispatch function of the enum `id` of `group` for `signature`, made on its first call: its id is taken before its body is
    /// lowered, so a leaf that calls a value of its own group calls it.
    fn leaf_dispatch(&mut self, group: usize, id: IrTypeId, signature: &LeafSignature) -> Option<FunctionId> {
        if let Some(function) = self.state.values.leaf_values.dispatch(id, &signature.parameters) {
            return Some(function);
        }
        let function = self.state.functions.variants.reserve_synthetic(signature.result.clone());
        self.state.values.leaf_values.dispatches.push(LeafDispatch { value: id, parameters: signature.parameters.clone(), function });
        let spec = self.leaf_dispatch_body(group, id, signature, function)?;
        self.state.functions.variants.fill_synthetic(function, spec);
        Some(function)
    }

    /// The function `function` that dispatches on a value of the enum `id` of `group`: its params the value and the arguments, its
    /// body the dispatch, one arm per leaf.
    fn leaf_dispatch_body(&mut self, group: usize, id: IrTypeId, signature: &LeafSignature, function: FunctionId) -> Option<BuildFunctionSpec> {
        let sites = self.leaf_groups().leaves(group).sites();
        let owner = self.state.design.expression_node(sites[0]).owner;
        let mut scope = ElaboratorScope::new(self.state.design.declaration_data(owner).file);
        scope.values.position = crate::types::PositionRow::numbered(24);
        scope.analog.in_analog_code = true;
        scope.values.locals.push(Local { name: "value".to_string(), value_type: ValueType::Enum(id), mutable: false });
        let arguments: Vec<u32> = (1..=signature.parameters.len() as u32).collect();
        for (index, parameter) in signature.parameters.iter().enumerate() {
            scope.values.locals.push(Local { name: format!("argument{index}"), value_type: parameter.clone(), mutable: false });
        }
        let origin = self.expression_origin(sites[0]);
        let mut arms = Vec::with_capacity(sites.len());
        for site in sites {
            arms.push(self.leaf_arm(&mut scope, (group, id), site, &arguments)?);
        }
        let value = self.emit(Expression::Local(0), ValueType::Enum(id), origin.clone());
        let body = self.emit(Expression::Dispatch { value, arms }, signature.result.clone(), origin.clone());
        let params = scope.values.locals[..=arguments.len()].to_vec();
        let written = self.state.design.declaration_data(owner).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let name = format!("{written}$leaves{}", function.index());
        Some(BuildFunctionSpec { name, origin, params, return_type: signature.result.clone(), locals: scope.values.locals, body })
    }

    /// The arm of the leaf `site`: its captures bound to fresh locals, the fields of its variant, its parameters standing for the
    /// argument locals `arguments`, its body lowered as a closure's (a `return` leaves the arm).
    fn leaf_arm(&mut self, scope: &mut ElaboratorScope, (group, id): (usize, IrTypeId), site: BodyExpressionId, arguments: &[u32]) -> Option<DispatchArm> {
        let BodyExpressionKind::Closure { params, body, .. } = self.state.design.expression_node(site).kind.clone() else { return None };
        let types = LeafValueTypes::concrete(&self.leaf_environment_types(group, site)?, id);
        let mut environment = Vec::new();
        for (captured, value_type) in self.leaf_captures(site).into_iter().zip(types) {
            let name = self.state.design.declaration_data(captured).name.as_ref().map_or_else(String::new, |name| name.text.clone());
            let local = scope.values.locals.len() as u32;
            scope.values.locals.push(Local { name, value_type, mutable: false });
            environment.push(local);
            scope.values.local_index.insert(captured, local);
        }
        for (param, argument) in params.iter().zip(arguments) {
            if let BodyPatternKind::Identifier { binding, .. } = self.state.design.pattern_node(param.pattern).kind {
                scope.values.local_index.insert(binding, *argument);
            }
        }
        let body = self.lower_closure_body(scope, site, body)?;
        Some(DispatchArm { environment, body })
    }
}

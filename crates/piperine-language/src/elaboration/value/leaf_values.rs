//! A closure group lowered as an enum over its leaves (P2.2, P2.3, [`LeafGroups`]): each closure literal and function item of
//! the group is the variant of its leaf, a closure's captured locals the variant's fields. A call of a local of the group is a call of the group's
//! dispatch function, which takes the value and the arguments, so the arguments are evaluated once, before the dispatch; its
//! body is the dispatch on the value, each arm the body of a leaf with its captures bound to the fields and its parameters to
//! the arguments. A `return` in a leaf leaves its arm, as it leaves a closure (§1.5.15). A value of a group given to a carried
//! parameter specialises its function for the group (`specialisations.rs`): while that body is lowered, the parameter holds the
//! group's enum.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use super::ValueLowering;
use piperine_ir::{BuildFunctionSpec, DispatchArm, Expression, ExpressionId as LoweredExpr, FunctionId, IrOrigin, IrTypeId, LeafEnum, Local, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::evaluation::{LeafArguments, LeafGroups};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, DeclarationId, DeclarationKind, Design, PomResolution};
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
    /// The group each carried parameter of the specialisation being lowered holds.
    substitution: BTreeMap<DeclarationId, usize>,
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

    /// Gives each carried parameter the group `arguments` gives it, for the body about to be lowered; returns what they held
    /// before, which [`LeafEnumTables::restore`] puts back.
    pub(in crate::elaboration) fn substitute(&mut self, arguments: &LeafArguments) -> BTreeMap<DeclarationId, usize> {
        std::mem::replace(&mut self.substitution, arguments.substitution())
    }

    /// Puts back the groups of the body around.
    pub(in crate::elaboration) fn restore(&mut self, substitution: BTreeMap<DeclarationId, usize>) {
        self.substitution = substitution;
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
        let group = self.leaf_group_of_expression(expr).filter(|_| Self::holds_leaf_enums(scope))?;
        self.leaf_enum(group).map(ValueType::Enum)
    }

    /// The type `expr` has when it holds a value of a group lowered as an enum: that enum, or, for a tuple, the tuple of the
    /// types of its parts. `None` where the checker's type stands.
    pub(super) fn grouped_type(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<ValueType> {
        if let Some(leaves) = self.leaf_type_of_expression(scope, expr) {
            return Some(leaves);
        }
        let checked = self.typed(expr).filter(|ty| matches!(ty, CheckedType::Tuple(_)) && Self::holds_leaf_enums(scope))?;
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.grouped_type(scope, inner),
            BodyExpressionKind::Tuple(items) => {
                let declared = self.value_type(&checked)?;
                let mut parts = self.part_types(&declared);
                let mut grouped = false;
                for (part, item) in parts.iter_mut().zip(items) {
                    if let Some(held) = self.grouped_type(scope, item) {
                        *part = held;
                        grouped = true;
                    }
                }
                grouped.then_some(ValueType::Tuple(parts))
            }
            BodyExpressionKind::Path(path) => {
                let PomResolution::Declaration(declaration) = self.state.design.path_node(path).segments.last()?.resolution else { return None };
                let index = *scope.values.local_index.get(&declaration)?;
                let held = scope.values.locals[index as usize].value_type.clone();
                let declared = self.value_type(&checked)?;
                (held != declared).then_some(held)
            }
            BodyExpressionKind::Field { expression: whole, name, .. } => {
                let ValueType::Tuple(parts) = self.grouped_type(scope, whole)? else { return None };
                parts.get(name.text.parse::<usize>().ok()?).cloned()
            }
            _ => None,
        }
    }

    /// The enum type of the local `binding` when it holds a value of a group lowered as one, in `scope`.
    pub(super) fn leaf_type_of_binding(&mut self, scope: &ElaboratorScope, binding: DeclarationId) -> Option<ValueType> {
        if !Self::holds_leaf_enums(scope) {
            return None;
        }
        if let Some((part, group)) = self.leaf_groups().of_tuple_binding(binding) {
            let checked = self.typed_local(binding)?;
            let declared = self.value_type(&checked)?;
            let mut parts = self.part_types(&declared);
            *parts.get_mut(part)? = ValueType::Enum(self.leaf_enum(group)?);
            return Some(ValueType::Tuple(parts));
        }
        let group = match self.state.values.leaf_values.substitution.get(&binding) {
            Some(group) => *group,
            None => self.leaf_groups().of_binding(binding)?,
        };
        self.leaf_enum(group).map(ValueType::Enum)
    }

    /// The group the expression `expr` holds: that of the carried parameter it reads under the specialisation being lowered,
    /// else the one its own leaves make.
    fn leaf_group_of_expression(&self, expr: BodyExpressionId) -> Option<usize> {
        let read = match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(declaration)) => self.state.values.leaf_values.substitution.get(&declaration).copied(),
                _ => None,
            },
            BodyExpressionKind::Parenthesized(inner) => return self.leaf_group_of_expression(*inner),
            _ => None,
        };
        read.or_else(|| self.leaf_groups().of_expression(expr))
    }

    /// The leaf sets the call `call` of `function` gives its parameters: for each argument that holds a value of a group, the
    /// parameter and the group. A group is formed only where every call takes it to a carried parameter.
    pub(super) fn leaf_arguments(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, function: DeclarationId) -> LeafArguments {
        if !Self::holds_leaf_enums(scope) {
            return LeafArguments::default();
        }
        let parameters: Vec<DeclarationId> = self.state.design.declaration_data(function).children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).collect();
        let slots = self.call_slots(call);
        let groups = parameters.into_iter().zip(slots).filter_map(|(parameter, slot)| slot.and_then(|argument| self.leaf_group_of_expression(argument)).map(|group| (parameter, group))).collect();
        LeafArguments::new(groups)
    }

    /// Whether code lowered in `scope` holds the enum of a group. An arm of its dispatch binds the environment of its leaf to
    /// locals, so code that holds no local (a value lowered standalone, where a `ddx` runs the functions it calls
    /// symbolically, `analog/expansion.rs`) keeps each closure a function value, whose tangent the differentiator carries; so
    /// does the body of a `fn` expanded inside a differentiated value, where a closure chosen at run time is the value its
    /// expansion differentiates (§14.2.3).
    fn holds_leaf_enums(scope: &ElaboratorScope) -> bool {
        !scope.digital.no_locals && (!scope.analog.differentiated || scope.analog.expanding.is_empty())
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
            // the parameter of an expanded `fn` stands for its argument, as a read of its name does (`expressions.rs`)
            if let Some(value) = scope.analog.values.get(&captured).copied() {
                fields.push(value);
                continue;
            }
            let Some(local) = scope.values.local_index.get(&captured).copied() else {
                // code standing alone (a replay, §11 rule 12) holds a `let` it does not assign as the value it was bound to
                let Some(value) = self.value_before(scope, captured) else {
                    self.internal_error("a name a leaf captures holds no local where the leaf is written");
                    return None;
                };
                fields.push(value);
                continue;
            };
            let ty = scope.values.locals[local as usize].value_type.clone();
            fields.push(self.emit(Expression::Local(local), ty, origin.clone()));
        }
        Some(self.emit(Expression::VariantOf { value_type: id, variant: variant as u32, fields }, ValueType::Enum(id), origin))
    }

    /// Whether the expression `expr` is itself a leaf of the group it holds: a function item named where its group stands.
    pub(super) fn is_leaf_site(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        Self::holds_leaf_enums(scope) && self.leaf_group_of_expression(expr).is_some_and(|group| self.leaf_groups().leaves(group).position(expr).is_some())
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

    /// The arm of the function item `site`: the call of its function with the argument locals.
    fn function_arm(&mut self, scope: &ElaboratorScope, site: BodyExpressionId, arguments: &[u32]) -> Option<DispatchArm> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(site).kind else { return None };
        let PomResolution::Declaration(function) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
        if self.refuse_emitting_leaf(scope, site) {
            return None;
        }
        let (function, result) = self.functions().request(function)?;
        let origin = self.expression_origin(site);
        let mut read = Vec::with_capacity(arguments.len());
        for argument in arguments {
            let value_type = scope.values.locals[*argument as usize].value_type.clone();
            read.push(self.emit(Expression::Local(*argument), value_type, origin.clone()));
        }
        let body = self.emit(Expression::Call { function, arguments: read }, result, origin);
        Some(DispatchArm { environment: Vec::new(), body })
    }

    /// Refuses the leaf `site` when it writes a record: a function value chosen at run time is called by a function, which writes none.
    /// Whether it did.
    fn refuse_emitting_leaf(&mut self, scope: &ElaboratorScope, site: BodyExpressionId) -> bool {
        let emits = self.functions().expression_emits(scope, site);
        if emits {
            let span = self.state.design.expression_node(site).span;
            self.refuse_site_value(scope, span);
        }
        emits
    }

    /// The arm of the leaf `site`: its captures bound to fresh locals, the fields of its variant, its parameters standing for the
    /// argument locals `arguments`, its body lowered as a closure's (a `return` leaves the arm).
    fn leaf_arm(&mut self, scope: &mut ElaboratorScope, (group, id): (usize, IrTypeId), site: BodyExpressionId, arguments: &[u32]) -> Option<DispatchArm> {
        let BodyExpressionKind::Closure { params, body, .. } = self.state.design.expression_node(site).kind.clone() else { return self.function_arm(scope, site, arguments) };
        if self.refuse_emitting_leaf(scope, site) {
            return None;
        }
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

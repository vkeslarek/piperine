//! A placement of a generic module (part III §8, part I §3.8.5 and §3.8.7): the generic arguments
//! written with `::<..>`, else inferred from what the placement connects, then the defaults. A nature parameter is
//! given by the nature of the nodes and carriers connected to the ports typed by it (`Short(a, b)`), a type parameter
//! by the value a `Bit<T>` carrier holds, a const parameter by the length of an array connected. A value the use gives (at a
//! value input, at a carrier port that takes an expression, in the param block) teaches as an argument of a call does, by the
//! one staged pass `GenericsSolver::learn_in_stages` (§1.4.4).
//! Two natures for one nature parameter are `E0180` naming both (DC4); a parameter nothing gives is `E0181`.

use crate::pom::{BodyArgument, DeclarationId, DeclarationKind, Direction, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, PomResolution, BodyTypeId};

use super::GenericsSolver;
use super::inference::{BoundedCall, Inference};
use crate::msl::Span;
use crate::types::carrier::nature_identity::NatureIdentity;
use crate::types::value::call::CallParameters;
use crate::types::{GenericBound, GenericSignature, GenericValue, Instantiation, Length, Nominal, Substitution, CheckedType};

/// The values a placement or a template gives its module: at its value inputs, at the carrier ports that take an expression
/// and in the param block. Each is held as an argument of a call beside the type declared for it, so the one inference of
/// a call learns from them (§1.4.4).
#[derive(Default)]
struct PlacementValues {
    /// The type declared for each value.
    types: Vec<CheckedType>,
    /// The values, aligned with `types`.
    arguments: Vec<BodyArgument>,
}

impl PlacementValues {
    /// Adds `value`, written at `span`, given where `declared` is declared.
    fn push(&mut self, declared: CheckedType, value: BodyExpressionId, span: Span) {
        self.types.push(declared);
        self.arguments.push(BodyArgument { name: None, forward: false, value, resolution: PomResolution::Unresolved, span });
    }
}

/// A connection that names a carrier, a node, a bundle or an array of them, and the port it meets.
struct ReferenceConnection {
    /// The type of the port, as declared.
    port: CheckedType,
    /// The direction of the port.
    direction: Option<Direction>,
    /// The type of what the connection names.
    given: CheckedType,
    /// The connection.
    value: BodyExpressionId,
}

impl GenericsSolver<'_, '_> {
    /// The substitution the placement `expr` of the generic module `module` makes, recorded as its instantiation
    /// (`Types::instantiation`); `None` after a diagnostic.
    pub(in crate::types) fn generic_placement(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, module: DeclarationId, args: &[BodyArgument], fields: &[BodyFieldInitializer]) -> Option<Substitution> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let signature = self.generic_signature(module);
        let declared = self.module_port_types(module)?;
        let mut inference = Inference::new(&signature);
        self.explicit_arguments(&mut inference, &signature, callee, module, file, span)?;
        // a module with a result takes the type its placement is expected to have, as a call does (§1.4.4)
        let outer = std::mem::replace(&mut self.state.generics.generic_item, Some(module));
        let result = self.modules().placement_type(module);
        self.state.generics.generic_item = outer;
        if let Some(result) = result {
            self.learn_from_expected(&mut inference, expr, &result);
        }
        let mut values = PlacementValues::default();
        let references = self.learn_from_connections(&mut inference, &mut values, module, &declared, args)?;
        self.given_param_values(&mut values, module, fields);
        self.learn_from_values(&mut inference, &signature, &values)?;
        self.learn_from_templates(&mut inference, module, fields)?;
        self.refuse_misfit_connection(&inference, &references)?;
        self.refuse_misfit_argument(&inference, &values.types, &values.arguments)?;
        self.record_module_instantiation(expr, module, &signature, inference, &values)
    }

    /// The instantiation a template `expr` of the generic module `module` makes (§8.4.3): the arguments written on its head,
    /// `Name::<G> { .. }`, else the ones its param values give, then the defaults; recorded as the template's instantiation. `None`
    /// after a diagnostic, `E0181` for an argument nothing gives.
    pub(in crate::types) fn template_instantiation(&mut self, expr: BodyExpressionId, module: DeclarationId, fields: &[BodyFieldInitializer], expected: Option<&Nominal>) -> Option<Substitution> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let signature = self.generic_signature(module);
        let mut inference = Inference::new(&signature);
        self.explicit_arguments(&mut inference, &signature, expr, module, file, span)?;
        // `const T: G<2> = G { .. }`: an argument the head leaves out is the one the expected type names
        if let Some(expected) = expected {
            for (index, parameter) in signature.parameters().iter().enumerate() {
                if inference.found().get(parameter.declaration).is_none()
                    && let Some(argument) = expected.arguments.get(index)
                {
                    inference.give(index, argument.clone());
                }
            }
        }
        let mut values = PlacementValues::default();
        self.given_param_values(&mut values, module, fields);
        self.learn_from_values(&mut inference, &signature, &values)?;
        self.learn_from_templates(&mut inference, module, fields)?;
        self.refuse_misfit_argument(&inference, &values.types, &values.arguments)?;
        self.record_module_instantiation(expr, module, &signature, inference, &values)
    }

    /// Completes `inference` into the substitution of the generic module `module`, its bounds held by the one call check once
    /// the `values` the use gives have met their types, and records the arguments as the instantiation of `expr` (a placement
    /// or a template).
    fn record_module_instantiation(&mut self, expr: BodyExpressionId, module: DeclarationId, signature: &GenericSignature, mut inference: Inference<'_>, values: &PlacementValues) -> Option<Substitution> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let substitution = self.complete_arguments(&mut inference, signature, module, module, file, span)?;
        let arguments: Vec<GenericValue> = signature.parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect();
        let no_impl = Substitution::new();
        self.call_bounds_hold(&BoundedCall { signature, item: module, outer: &no_impl, receiver: None, params: &values.types, arguments: &values.arguments, substitution: &substitution, at: (file, span) }, &arguments)?;
        self.state.result.instantiations.insert(expr, Instantiation { item: module, arguments });
        Some(substitution)
    }

    /// The arguments of the generic module `module` that the type of the template value `callee` names (`G<2>`, §8.4.3), as the
    /// substitution its ports and result are read under.
    pub(in crate::types) fn template_substitution(&mut self, callee: BodyExpressionId, module: DeclarationId) -> Substitution {
        let mut substitution = Substitution::new();
        let Some(CheckedType::Module(template)) = self.state.result.expressions[callee.index()].clone() else { return substitution };
        for (parameter, argument) in self.generic_signature(module).parameters().iter().zip(template.arguments) {
            substitution.bind(parameter.declaration, argument);
        }
        substitution
    }

    /// The type of each port of `module` as it is declared, its generic parameters opaque; `None` when one is refused.
    pub(super) fn module_port_types(&mut self, module: DeclarationId) -> Option<Vec<CheckedType>> {
        let ports: Vec<(DeclarationId, BodyTypeId)> = self.state.design.declaration_data(module).children.iter().filter_map(|child| match &self.state.design.declaration_data(*child).kind {
            DeclarationKind::Port(port) => Some((*child, port.value_type)),
            _ => None,
        }).collect();
        let outer = std::mem::replace(&mut self.state.generics.generic_item, Some(module));
        // a bundle port is typed as its `struct` with the arguments it is written with (`Stream<T>`), an array of bundles as the
        // array of it (`[Lane; N]`), so a connection can teach `T` and `N`
        let types: Option<Vec<CheckedType>> = ports.iter().map(|(port, ty)| if self.state.design.is_bundle_owner(*port) { self.modules().bundle_type(*ty) } else { self.carriers().port_type(*ty) }).collect();
        self.state.generics.generic_item = outer;
        types
    }

    /// Learns the open parameters of `module` from each connection that names what its port, of the type in `declared`, takes:
    /// the nodes' and carriers' natures, the values carriers hold, the lengths of arrays. The connections bind to the ports by
    /// the one binder (§3.2), so a named one teaches the port it names. A connection that is a value (at a value input, or an
    /// expression at a carrier port, §8.2.9) is added to `values`, which teach together. The connections that name something
    /// are handed back; `None` after the `E0180` of a nature parameter met by two natures that do not agree.
    fn learn_from_connections(&mut self, inference: &mut Inference<'_>, values: &mut PlacementValues, module: DeclarationId, declared: &[CheckedType], args: &[BodyArgument]) -> Option<Vec<ReferenceConnection>> {
        let mut natures: Vec<(DeclarationId, DeclarationId)> = Vec::new();
        let mut references: Vec<ReferenceConnection> = Vec::new();
        let known = inference.found().clone();
        let directions: Vec<Option<Direction>> = self.state.design.declaration_data(module).children.iter().filter_map(|child| match &self.state.design.declaration_data(*child).kind {
            DeclarationKind::Port(port) => Some(port.direction),
            _ => None,
        }).collect();
        // the slots alone: `connections` binds again and reports what does not
        let slots = CallParameters::ports(&mut self.expressions(), module, &vec![None; declared.len()], true).slots(args);
        for ((value, port), direction) in slots.into_iter().zip(declared).zip(directions) {
            let Some(value) = value else { continue };
            // a port the expected type closed teaches nothing more: its connection is checked against it (§1.4.4)
            if Self::closed(port, &known) {
                continue;
            }
            if self.learn_from_bundle_literal(inference, &mut natures, port, value)? {
                continue;
            }
            let Some(given) = self.reference_connected(values, port, value) else { continue };
            self.learn_from_reference(inference, &mut natures, port, &given, value)?;
            if self.names_a_reference(&given) {
                references.push(ReferenceConnection { port: port.clone(), direction, given, value });
            }
        }
        Some(references)
    }

    /// Whether a connection of type `given` names a carrier, a node, a bundle or an array of them, and is no value.
    fn names_a_reference(&mut self, given: &CheckedType) -> bool {
        *given == CheckedType::AnyNode || given.is_carrier_element() || self.modules().takes_reference(given.innermost()) || self.modules().is_bundle_type(given.innermost())
    }

    /// The type of what the connection `value` names at a port of type `port`: a carrier, a node, a bundle or an array of
    /// them. `None` for a connection that is a value, added to `values` with the type its port reads.
    fn reference_connected(&mut self, values: &mut PlacementValues, port: &CheckedType, value: BodyExpressionId) -> Option<CheckedType> {
        let innermost = port.innermost();
        let is_value_input = !port.is_carrier_element() && !self.modules().takes_reference(innermost) && !self.modules().is_bundle_type(innermost);
        let span = self.state.design.expression_node(value).span;
        if is_value_input {
            // `gnd` is a node of any nature: it names no type, so it teaches nothing
            if !matches!(self.expressions().callee_resolution(value), Some(PomResolution::Ground)) {
                values.push(port.clone(), value, span);
            }
            return None;
        }
        if let Some(named) = self.carriers().declared_port(value).map(|(_, ty)| ty).or_else(|| self.modules().bundle_named_type(value)) {
            return Some(named);
        }
        let takes_an_expression = matches!(innermost, CheckedType::Carrier { .. });
        if takes_an_expression && self.expressions().waits_for_its_type(value) {
            values.push(port.read_value(), value, span);
            return None;
        }
        // an empty array written in place, `[]`, at a port of nodes gives the length 0 and no element type (§1.4.4)
        if let (BodyExpressionKind::Array(items), CheckedType::Array(element, _)) = (&self.state.design.expression_node(value).kind, port)
            && items.is_empty()
        {
            return Some(CheckedType::Array(element.clone(), Length::Fixed(0)));
        }
        let found = self.expressions().found_at_port(value, port)?;
        if takes_an_expression && !self.names_a_reference(&found) {
            values.push(port.read_value(), value, span);
            return None;
        }
        Some(found)
    }

    /// Learns the open parameters from the connection `value`, which names a carrier, a node, a bundle or an array of them of
    /// type `given`, meeting its `port`. `natures` holds the nature each nature parameter met first; one met by another that
    /// does not agree is `E0180`, `None` after it.
    pub(super) fn learn_from_reference(&mut self, inference: &mut Inference<'_>, natures: &mut Vec<(DeclarationId, DeclarationId)>, port: &CheckedType, given: &CheckedType, value: BodyExpressionId) -> Option<()> {
        // `gnd` is a node of any nature: it names none, so it teaches nothing
        if *given == CheckedType::AnyNode {
            return Some(());
        }
        let declared_parameter = match port.innermost() {
            CheckedType::Param(parameter) => Some(*parameter),
            CheckedType::Carrier { nature, .. } if matches!(self.state.design.declaration_data(*nature).kind, DeclarationKind::GenericParam(_)) => Some(*nature),
            _ => None,
        };
        if let (Some(parameter), CheckedType::Node(nature) | CheckedType::Carrier { nature, .. }) = (declared_parameter, given.innermost()) {
            match natures.iter().find(|(known, _)| *known == parameter) {
                Some((_, first)) if !NatureIdentity::compatible(self.state.design, *first, *nature) => {
                    let (file, span) = (self.file_of_expression(value), self.state.design.expression_node(value).span);
                    self.mismatch(file, span, &CheckedType::Node(*first), &CheckedType::Node(*nature));
                    return None;
                }
                Some(_) => return Some(()),
                None => natures.push((parameter, *nature)),
            }
        }
        inference.unify(port, given);
        Some(())
    }

    /// Adds each value the block `fields` gives a param of `module` whose type names a generic parameter to `values`
    /// (`zi_nd(x, T) { num: [0.5, 0.5], den: [] }` gives `N` and `D`, §1.4.4). A template or a function value is not one: it
    /// teaches the parameter its bound limits (`learn_from_templates`).
    fn given_param_values(&mut self, values: &mut PlacementValues, module: DeclarationId, fields: &[BodyFieldInitializer]) {
        for field in fields {
            let Some(declared) = self.declared_param_type(module, field) else { continue };
            let is_value = match &declared {
                CheckedType::Param(parameter) => !self.bounds_of(*parameter).iter().any(|bound| matches!(bound, GenericBound::Callable { .. })),
                other => !matches!(other.innermost(), CheckedType::Module(_) | CheckedType::Fn(..)),
            };
            if declared.has_param() && is_value {
                values.push(declared, field.value, field.span);
            }
        }
    }

    /// The type of the param of `module` the block's `field` binds, as declared, the generic parameters of `module` opaque.
    fn declared_param_type(&mut self, module: DeclarationId, field: &BodyFieldInitializer) -> Option<CheckedType> {
        let PomResolution::Declaration(param) = field.resolution else { return None };
        let DeclarationKind::Param(data) = &self.state.design.declaration_data(param).kind else { return None };
        let value_type = data.value_type;
        let outer = std::mem::replace(&mut self.state.generics.generic_item, Some(module));
        let declared = self.expressions().lower_type(value_type);
        self.state.generics.generic_item = outer;
        declared
    }

    /// Learns from the `values` a placement or a template gives, as a call learns from its arguments (§1.4.4): the ones with a
    /// type of their own before those that wait for theirs, then what the bounds of the parameters found say of the others. `None` after
    /// the refusal of a value.
    fn learn_from_values(&mut self, inference: &mut Inference<'_>, signature: &GenericSignature, values: &PlacementValues) -> Option<()> {
        self.argument_types(inference, &values.types, &values.arguments);
        self.callable_arguments(inference, &values.types, &values.arguments, &Substitution::new())?;
        self.learn_through_bounds(inference, signature);
        Some(())
    }

    /// A connection that names what its port cannot take, while a parameter of the module is still open, is the refusal of
    /// that connection (a node at a `Bit<T>` port is `E0250`, §6.1), not a parameter nothing gives. `None` after it, also where an earlier typing of the placement said it.
    fn refuse_misfit_connection(&mut self, inference: &Inference<'_>, references: &[ReferenceConnection]) -> Option<()> {
        if inference.open().is_empty() {
            return Some(());
        }
        let mut refused = false;
        for connection in references.iter().filter(|connection| connection.port.has_param()) {
            if !inference.agrees(&connection.port, &connection.given) {
                self.modules().connect_reference(connection.value, connection.direction, &connection.port);
                let (file, span) = (self.file_of_expression(connection.value), self.state.design.expression_node(connection.value).span);
                refused |= self.state.diagnostics.refuses_inside(file, span);
            }
        }
        (!refused).then_some(())
    }

    /// Learns a parameter bound by `Fn(P)` from the template or the function value a param block binds to a param of its type
    /// (`MemoryBank(wl, bl) { cell: Dram1T1C { cs: 30f } }` gives `C = Dram1T1C`, §8.4.1).
    fn learn_from_templates(&mut self, inference: &mut Inference<'_>, module: DeclarationId, fields: &[BodyFieldInitializer]) -> Option<()> {
        for field in fields {
            let PomResolution::Declaration(param) = field.resolution else { continue };
            let DeclarationKind::Param(data) = &self.state.design.declaration_data(param).kind else { continue };
            let outer = std::mem::replace(&mut self.state.generics.generic_item, Some(module));
            let declared = self.expressions().lower_type(data.value_type);
            let callable = match &declared {
                Some(CheckedType::Param(parameter)) => self.callable_of(*parameter),
                _ => None,
            };
            self.state.generics.generic_item = outer;
            let Some(declared @ CheckedType::Param(parameter)) = declared else { continue };
            if !self.bounds_of(parameter).iter().any(|bound| matches!(bound, GenericBound::Callable { .. })) {
                continue;
            }
            // a value that did not type was refused where it is written: nothing is left to infer from it
            let given = self.callable_param_value(inference, callable.as_ref(), field.value)?;
            inference.unify(&declared, &given);
        }
        Some(())
    }

    /// The type of `value`, bound to a param whose type parameter the bound `callable` limits: a closure is typed against the
    /// bound, as one passed to a function is (§1.4.4, §3.8.6), so a parameter of no written type and a literal result take the
    /// types it writes, once the connections and the written arguments close them; any other value gives its own type.
    fn callable_param_value(&mut self, inference: &Inference<'_>, callable: Option<&CheckedType>, value: BodyExpressionId) -> Option<CheckedType> {
        let closure = self.expressions().closure_expression(value);
        let (Some(closure), Some(callable)) = (closure, callable) else { return self.expressions().infer(value) };
        let CheckedType::Fn(parameters, result, _) = inference.found().apply(callable) else { return self.expressions().infer(value) };
        if parameters.iter().any(|parameter| self.mentions_open_parameter(parameter, inference)) {
            return self.expressions().infer(value);
        }
        let result = (!self.mentions_open_parameter(&result, inference)).then_some(&*result);
        self.expressions().closure_typed_in_place(value, &parameters, result);
        self.state.result.expressions[closure.index()].clone()
    }

    /// The type of a port as a placement sees it: its declared type under the arguments the placement gives.
    pub(in crate::types) fn port_type_under_placement(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        self.port_type_given(ty, None)
    }

    /// The bundle type `ty` of a port as a placement sees it, under the arguments the placement gives: a term over the params of the
    /// placed module is read through the value being given.
    pub(in crate::types) fn bundle_type_under_placement(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        let (design, given) = (self.state.design, self.state.generics.given());
        let read = |declared: CheckedType| given.map_or(declared.clone(), |value| declared.wanted_of(design, value));
        let Some(substitution) = self.state.generics.placement_substitution.clone() else { return self.modules().bundle_type(ty).map(read) };
        let placed = self.state.modules.innermost_placement();
        let outer = std::mem::replace(&mut self.state.generics.generic_item, placed);
        let declared = self.modules().bundle_type(ty);
        self.state.generics.generic_item = outer;
        declared.map(|declared| substitution.apply(&read(declared)))
    }

    /// The type `value` is to have where the placement gives it to a port of type `ty`: a length over the params of the placed
    /// module is read through the placement.
    pub(in crate::types) fn port_type_given(&mut self, ty: BodyTypeId, value: Option<BodyExpressionId>) -> Option<CheckedType> {
        let declared = match &self.state.generics.placement_substitution {
            Some(_) => {
                let outer = std::mem::replace(&mut self.checker.state.generics.generic_item, self.checker.state.modules.innermost_placement());
                let declared = self.carriers().port_type(ty);
                self.state.generics.generic_item = outer;
                declared
            }
            None => self.carriers().port_type(ty),
        };
        let declared = declared.map(|declared| value.map_or(declared.clone(), |value| declared.wanted_of(self.state.design, value)));
        match (&self.state.generics.placement_substitution, declared) {
            (Some(substitution), Some(declared)) => Some(substitution.apply(&declared)),
            (_, declared) => declared,
        }
    }
}

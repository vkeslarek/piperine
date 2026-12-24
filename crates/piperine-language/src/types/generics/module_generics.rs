//! A placement of a generic module (part III §8, part I §3.8.5 and §3.8.7): the generic arguments
//! written with `::<..>`, else inferred from what the placement connects, then the defaults. A nature parameter is
//! given by the nature of the nodes and carriers connected to the ports typed by it (`Short(a, b)`), a type parameter
//! by the value a `Bit<T>` carrier holds or a value input has, a const parameter by the length of an array connected.
//! Two natures for one nature parameter are `E0180` naming both (DC4); a parameter nothing gives is `E0181`.

use crate::pom::{BodyArgument, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, FileId, PomResolution, BodyTypeId};

use super::GenericsSolver;
use super::inference::Inference;
use crate::types::carrier::nature_identity::NatureIdentity;
use crate::types::{GenericSignature, GenericValue, Instantiation, Nominal, Substitution, CheckedType};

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
        self.learn_from_connections(&mut inference, &declared, args, file)?;
        self.learn_from_templates(&mut inference, module, fields)?;
        self.record_module_instantiation(expr, module, &signature, inference)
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
        self.learn_from_templates(&mut inference, module, fields)?;
        self.record_module_instantiation(expr, module, &signature, inference)
    }

    /// Completes `inference` into the substitution of the generic module `module`, its bounds checked, and records the arguments as the
    /// instantiation of `expr` (a placement or a template).
    fn record_module_instantiation(&mut self, expr: BodyExpressionId, module: DeclarationId, signature: &GenericSignature, mut inference: Inference<'_>) -> Option<Substitution> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let substitution = self.complete_arguments(&mut inference, signature, module, module, file, span)?;
        let arguments: Vec<GenericValue> = signature.parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect();
        self.arguments_satisfy_bounds(signature, &arguments, (module, &Substitution::new()), file, span)?;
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

    /// Learns the open parameters from each connection that meets a port: the nodes' and carriers' natures, the values
    /// carriers hold, the lengths of arrays. A nature parameter met by two natures that do not agree is `E0180`.
    fn learn_from_connections(&mut self, inference: &mut Inference<'_>, declared: &[CheckedType], args: &[BodyArgument], file: FileId) -> Option<()> {
        let mut natures: Vec<(DeclarationId, DeclarationId)> = Vec::new();
        let known = inference.found().clone();
        for (arg, port) in args.iter().zip(declared) {
            // a port the expected type closed teaches nothing more: its connection is checked against it (§1.4.4)
            if Self::closed(port, &known) {
                continue;
            }
            // an empty array written in place, `[]`, at an array port gives the length 0 and no element type (§1.4.4)
            if let (BodyExpressionKind::Array(items), CheckedType::Array(element, _)) = (&self.state.design.expression_node(arg.value).kind, port)
                && items.is_empty()
            {
                inference.unify(port, &CheckedType::Array(element.clone(), crate::types::Length::Fixed(0)));
                continue;
            }
            let given = self.carriers().declared_port(arg.value).map(|(_, ty)| ty).or_else(|| self.modules().bundle_named_type(arg.value)).or_else(|| self.expressions().infer(arg.value));
            // `gnd` is a node of any nature: it names none, so it teaches nothing
            let Some(given) = given.filter(|ty| *ty != CheckedType::AnyNode) else { continue };
            let declared_parameter = match port.innermost() {
                CheckedType::Param(parameter) => Some(parameter),
                CheckedType::Carrier { nature, .. } if matches!(self.state.design.declaration_data(*nature).kind, DeclarationKind::GenericParam(_)) => Some(nature),
                _ => None,
            };
            if let (Some(parameter), CheckedType::Node(nature) | CheckedType::Carrier { nature, .. }) = (declared_parameter, given.innermost()) {
                match natures.iter().find(|(known, _)| known == parameter) {
                    Some((_, first)) if !NatureIdentity::compatible(self.state.design, *first, *nature) => {
                        let span = self.state.design.expression_node(arg.value).span;
                        self.mismatch(file, span, &CheckedType::Node(*first), &CheckedType::Node(*nature));
                        return None;
                    }
                    Some(_) => continue,
                    None => natures.push((*parameter, *nature)),
                }
            }
            inference.unify(port, &given);
        }
        Some(())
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
            if !self.bounds_of(parameter).iter().any(|bound| matches!(bound, crate::types::GenericBound::Callable { .. })) {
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
        self.expressions().closure_typed(closure, &parameters, result)?;
        self.state.result.expressions[closure.index()].clone()
    }

    /// The type of a port as a placement sees it: its declared type under the arguments the placement gives.
    pub(in crate::types) fn port_type_under_placement(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        self.port_type_given(ty, None)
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

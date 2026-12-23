//! Natures: each nature a reached module's ports and signals are made of becomes one IR nature,
//! in first-use order, so the ids do not depend on anything but the source.

use super::AnalogLowering;
use piperine_ir::{TypeConstant, NatureId, IrQuantity, IrReal};

use crate::elaboration::constants::Bindings;
use crate::refusal::forms::AnalogForm;
use crate::msl::Diagnostic;
use crate::msl::Span;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyTypeKind, DeclarationId, DeclarationKind, FileId, GenericArgumentNode, GenericArgumentsNode, LanguageItem, PomResolution, ProbeRole};

impl AnalogLowering<'_, '_, '_> {
    /// The natures of `modules`' ports and signals, added to the IR before any body.
    pub(in crate::elaboration) fn lower_natures(&mut self, modules: &[DeclarationId]) {
        for module in modules {
            for child in self.state.design.declaration_data(*module).children.clone() {
                let ty = match &self.state.design.declaration_data(child).kind {
                    // A discrete carrier's nature (`Bit`) has no quantity: it is no IR nature.
                    _ if self.state.types.carrier(child).is_some() => continue,
                    DeclarationKind::Port(p) => p.value_type,
                    DeclarationKind::Signal(s) => s.value_type,
                    _ => continue,
                };
                if let Some(nature) = self.state.design.nature_of(ty) {
                    self.nature(nature);
                }
            }
        }
    }

    /// The IR nature of a `nature` declaration, added the first time it is asked for.
    pub(in crate::elaboration) fn nature(&mut self, nature: DeclarationId) -> Option<NatureId> {
        if let Some(id) = self.state.analog.natures.get(&nature) {
            return Some(*id);
        }
        let data = self.state.design.declaration_data(nature);
        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let (file, span) = (data.file, data.span);
        let potential = self.quantity(nature, ProbeRole::Potential);
        let flow = self.quantity(nature, ProbeRole::Flow);
        let Some(potential) = potential else {
            self.refuse_with(file, span, AnalogForm::NatureWithoutPotential, [name.to_string()]);
            return None;
        };
        let id = self.state.builder.nature(&name, potential, flow);
        self.state.analog.natures.insert(nature, id);
        Some(id)
    }

    /// `E0204` (Part II §4 rule 5): a `UNITS` or an `ABSTOL` of a capability impl that is not allowed, with the reason.
    fn quantity_attribute_fault(&mut self, file: FileId, span: Span, attribute: &str, reason: &str) {
        let message = format!("the quantity attribute `{attribute}` {reason}");
        self.report(file, Diagnostic::new("E0204", message, span, "invalid quantity attribute"));
    }

    /// The quantity of `role` a nature has: the impl of `Potential<Q>` or `Flow<Q>` it writes gives the name
    /// of `Q`, and its `UNITS` and `ABSTOL` (the trait's defaults where the impl leaves one out). A `UNITS` that is not a string
    /// literal, and an `ABSTOL` that is not a positive const `f64`, are `E0204` (Part II §4 rule 5). A
    /// probe is an ordinary function, and the access the IR carries is the name of the one that reads this quantity.
    fn quantity(&mut self, nature: DeclarationId, role: ProbeRole) -> Option<IrQuantity> {
        let capability = if role == ProbeRole::Potential { LanguageItem::PotentialCapability } else { LanguageItem::FlowCapability };
        let design = self.state.design;
        let (implementation, trait_path, trait_declaration) = design.impls_of(nature).into_iter().find_map(|candidate| {
            let DeclarationKind::Impl(data) = &design.declaration_data(candidate).kind else { return None };
            let path = data.trait_?;
            let resolution = design.path_node(path).segments.last()?.resolution;
            let PomResolution::Declaration(declaration) = resolution else { return None };
            design.language_items().names(resolution, capability).then_some((candidate, path, declaration))
        })?;
        let name = self.quantity_name(trait_path);
        let file = design.declaration_data(implementation).file;
        self.repeated_quantity_keys(implementation, trait_declaration);
        let mut units = String::new();
        if let Some(expression) = self.capability_constant(implementation, trait_declaration, "UNITS") {
            let value_span = design.expression_node(expression).span;
            match &design.expression_node(expression).kind {
                BodyExpressionKind::Literal(literal) if literal.str_value().is_some() => units = literal.str_value().unwrap_or_default(),
                _ => self.quantity_attribute_fault(file, value_span, "UNITS", "must be a string literal"),
            }
        }
        let mut abstol = IrReal::new(0.0);
        if let Some(expression) = self.capability_constant(implementation, trait_declaration, "ABSTOL") {
            let value_span = design.expression_node(expression).span;
            match self.state.constants.value(expression, &Bindings::new()) {
                Ok(TypeConstant::Real(value)) if value.get() > 0.0 => abstol = value,
                Ok(TypeConstant::Real(_)) => self.quantity_attribute_fault(file, value_span, "ABSTOL", "must be greater than zero"),
                Ok(_) => self.quantity_attribute_fault(file, value_span, "ABSTOL", "must be a const `f64`"),
                Err(fault) => self.const_fault(&fault, "an `ABSTOL`"),
            }
        }
        // the access is the name of the probe function that reads the quantity through this capability (`v` for `Potential<Voltage>`)
        let access = self.quantity_type(trait_path).and_then(|quantity| design.probe_function_of(capability, quantity)).and_then(|function| design.declaration_data(function).name.as_ref().map(|name| name.text.clone())).unwrap_or_default();
        Some(IrQuantity { name, access, units, abstol })
    }

    /// `E0204` for each quantity key `implementation` writes more than once (Part II §4 rule 5): a key is a constant the
    /// capability `capability` declares (`UNITS`, `ABSTOL`).
    fn repeated_quantity_keys(&mut self, implementation: DeclarationId, capability: DeclarationId) {
        let design = self.state.design;
        let constants = |of: DeclarationId| {
            design.declaration_data(of).children.iter().filter_map(|child| {
                let data = design.declaration_data(*child);
                match (&data.kind, &data.name) {
                    (DeclarationKind::Const(_), Some(name)) => Some((data.file, name)),
                    _ => None,
                }
            })
        };
        let keys: std::collections::BTreeSet<&str> = constants(capability).map(|(_, name)| name.text.as_str()).collect();
        let mut written = std::collections::BTreeSet::new();
        for (file, name) in constants(implementation) {
            if keys.contains(name.text.as_str()) && !written.insert(name.text.as_str()) {
                self.quantity_attribute_fault(file, name.span, &name.text, "is written twice");
            }
        }
    }

    /// The declaration of the quantity type `Q` in the `Potential<Q>` or `Flow<Q>` path `trait_path` of an impl.
    fn quantity_type(&self, trait_path: crate::pom::PathId) -> Option<DeclarationId> {
        let design = self.state.design;
        let Some(GenericArgumentsNode::Angle { arguments, .. }) = design.path_node(trait_path).segments.last().and_then(|segment| segment.arguments.clone()) else { return None };
        let Some(GenericArgumentNode::Type(ty)) = arguments.first() else { return None };
        match design.type_resolution(*ty) {
            PomResolution::Declaration(quantity) => Some(quantity),
            _ => None,
        }
    }

    /// The name of the quantity type `Q` in the `Potential<Q>` or `Flow<Q>` path `trait_path` of an impl; empty when it names none.
    fn quantity_name(&self, trait_path: crate::pom::PathId) -> String {
        let design = self.state.design;
        let Some(GenericArgumentsNode::Angle { arguments, .. }) = design.path_node(trait_path).segments.last().and_then(|segment| segment.arguments.clone()) else { return String::new() };
        let Some(GenericArgumentNode::Type(ty)) = arguments.first() else { return String::new() };
        match &design.type_node(*ty).kind {
            BodyTypeKind::Path(path) => design.path_node(*path).segments.last().map_or_else(String::new, |segment| segment.name.text.clone()),
            _ => String::new(),
        }
    }

    /// The value of the associated constant `name` for `implementation`: the one the impl writes, else the trait's default.
    fn capability_constant(&self, implementation: DeclarationId, trait_declaration: DeclarationId, name: &str) -> Option<BodyExpressionId> {
        let design = self.state.design;
        [implementation, trait_declaration].into_iter().find_map(|owner| {
            design.declaration_data(owner).children.iter().find_map(|child| {
                let data = design.declaration_data(*child);
                match &data.kind {
                    DeclarationKind::Const(constant) if data.name.as_ref().is_some_and(|written| written.text == name) => constant.value,
                    _ => None,
                }
            })
        })
    }
}

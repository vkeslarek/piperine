//! What a call places, and what a template applies to, once the head is typed (§8.4.1, §8.4.4, P5.5). The POM classifies the calls its declarations decide; a
//! template goes wherever a value of its type goes, so a head of any other form places the module its type names. The check
//! keeps those calls here, beside the POM, and every reader of the class of a call or of the placements of a module asks
//! [`Types`]. So is a block applied to a value of module type (`one { r: 1k }`).

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, CallClass, DeclarationId, DeclarationKind, PomResolution, StructClass};

use super::{Callee, Types};

/// A template applied to a value whose module the type alone names.
#[derive(Debug, Clone)]
pub(super) struct TypedTemplate {
    /// The module of the type of the value.
    pub(super) module: DeclarationId,
    /// The params the block binds, linked to those of the module.
    pub(super) fields: Vec<BodyFieldInitializer>,
}

impl Types<'_> {
    /// The module of the template expression `expr` and the params its block binds, whether the POM classifies it as a
    /// template or the type of its head decides. `None` for any other expression.
    pub(crate) fn template_expression(&self, expr: BodyExpressionId) -> Option<(DeclarationId, &[BodyFieldInitializer])> {
        let BodyExpressionKind::Struct { fields, class, .. } = &self.design.expression_node(expr).kind else { return None };
        match class {
            StructClass::Template(module) => Some((*module, fields)),
            _ => self.typed_templates.get(&expr).map(|typed| (typed.module, typed.fields.as_slice())),
        }
    }

    /// The value the template expression `expr` applies again (`t { p: v }`; P5.5): [`Design::template_base`], or the head of
    /// a template the type decides.
    ///
    /// [`Design::template_base`]: crate::pom::Design::template_base
    pub(crate) fn template_base(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        if !self.typed_templates.contains_key(&expr) {
            return self.design.template_base(expr);
        }
        let BodyExpressionKind::Struct { path, .. } = &self.design.expression_node(expr).kind else { return None };
        match self.design.path_node(*path).segments.last()?.resolution {
            PomResolution::Declaration(head) => Some(head),
            _ => None,
        }
    }

    /// Records that the call `call`, which the POM classifies as no placement, places a module.
    pub(super) fn note_typed_placement(&mut self, call: BodyExpressionId) {
        let node = self.design.expression_node(call);
        if matches!(node.kind, BodyExpressionKind::Call { class: CallClass::Instance { .. }, .. }) {
            return;
        }
        if let Some(module) = self.design.enclosing_module(node.owner) {
            self.typed_placements.insert(call, module);
        }
    }

    /// Whether the call `call` places a module by the type of its head alone.
    pub(crate) fn is_typed_placement(&self, call: BodyExpressionId) -> bool {
        self.typed_placements.contains_key(&call)
    }

    /// The class of the call `call`: the POM's, or for a placement the type of its head decides, a placement of that module
    /// through the declaration the head names, when it names one. `Unclassified` for any other expression.
    pub(crate) fn call_class(&self, call: BodyExpressionId) -> CallClass {
        let BodyExpressionKind::Call { callee, class, .. } = &self.design.expression_node(call).kind else { return CallClass::Unclassified };
        if !self.is_typed_placement(call) {
            return *class;
        }
        let module = match self.callee(call) {
            Some(Callee::Module(module)) => Some(module),
            _ => None,
        };
        let via = self
            .design
            .path_declaration(self.design.inside_parentheses(*callee))
            .filter(|named| !matches!(self.design.declaration_data(*named).kind, DeclarationKind::Module(_) | DeclarationKind::Alias(_)));
        CallClass::Instance { module, via }
    }

    /// The placements of the module `module`, in source order: those the POM lists and those the types of their heads decide.
    pub(crate) fn instances_of(&self, module: DeclarationId) -> Vec<BodyExpressionId> {
        let DeclarationKind::Module(data) = &self.design.declaration_data(module).kind else { return Vec::new() };
        let typed = self.typed_placements.iter().filter(|(_, within)| **within == module).map(|(call, _)| *call);
        let mut found: Vec<BodyExpressionId> = data.instances.iter().copied().chain(typed).collect();
        found.sort();
        found
    }
}

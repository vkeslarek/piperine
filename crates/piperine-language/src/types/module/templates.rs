//! Template values (§8.4): `Name { params }` is a value of the type of its module wherever a value goes. Its
//! params are checked like a placement's block, a required param it leaves out is `E0319` (§8.4.2), and it is a const
//! expression; its block is a position of row 8 of T1, so a param value later than `param` is `E0321` (§8.4.6, §8.1.19).

use crate::msl::Diagnostic;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, PomResolution};

use super::ModuleTyping;
use crate::types::placements::TypedTemplate;
use crate::types::{Nominal, ParamRequirement, CheckedType};

impl ModuleTyping<'_, '_> {
    /// A template `Name { params }` (§8.4.1): the type is the module it names with the generic arguments it names or lets be
    /// inferred, `Name<G>` (§8.4.3), so a template of another module, or of the same module with other arguments, where a module
    /// type is expected is a mismatch (`E0180`) naming both. An argument left out is taken from the `expected` type first.
    pub(in crate::types) fn template_value(&mut self, expr: BodyExpressionId, module: DeclarationId, fields: &[BodyFieldInitializer], expected: Option<&CheckedType>) -> Option<CheckedType> {
        if let Some(base) = self.state.result.template_base(expr) {
            return self.applied_template(expr, base, fields);
        }
        self.require_head_arguments(expr, module);
        // a template of a generic module names its arguments or lets them be inferred (§8.4.3); they travel with the template
        let substitution = if self.state.design.declaration_data(module).generics_span.is_some() {
            let expected = match expected {
                Some(CheckedType::Module(wanted)) if wanted.declaration == module => Some(wanted),
                _ => None,
            };
            match self.generics().template_instantiation(expr, module, fields, expected) {
                Some(substitution) => Some(substitution),
                None => {
                    self.param_block(fields, None);
                    self.require_bound_params(expr, module, fields);
                    return None;
                }
            }
        } else {
            None
        };
        // each value of the block has the type its param has under those arguments, as at a placement
        self.param_block(fields, substitution.as_ref());
        self.require_bound_params(expr, module, fields);
        let arguments = match &substitution {
            Some(substitution) => self.generics().generic_signature(module).parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect(),
            None => Vec::new(),
        };
        if let Some(substitution) = &substitution {
            self.note_instance(module, substitution.clone());
        }
        // the template's module is placed at elaboration, through a callable param whose module the checker never names
        self.reach(module);
        let ty = CheckedType::Module(Nominal { declaration: module, arguments });
        self.state.result.expressions[expr.index()] = Some(ty.clone());
        Some(ty)
    }

    /// `t { p: v }` where the text does not name the module of `t`, `module` its type's: the params are linked to the module's
    /// here, kept beside the POM, and the template is the one `t` holds bound further.
    pub(in crate::types) fn typed_template(&mut self, expr: BodyExpressionId, module: DeclarationId, fields: &[BodyFieldInitializer]) -> Option<CheckedType> {
        let owner = self.state.design.expression_node(expr).owner;
        let (linked, diagnostics) = self.state.design.linked_params(module, fields, owner);
        for (file, diagnostic) in diagnostics {
            self.report(file, diagnostic);
        }
        self.state.result.typed_templates.insert(expr, TypedTemplate { module, fields: linked.clone() });
        let design = self.state.design;
        self.state.analog.note_template(design, module, expr, &linked);
        self.template_value(expr, module, &linked, None)
    }

    /// `t { p: v }` with `t` holding a template (P5.5): the template bound further. Its type is the one of `t`; the params `t`
    /// bound stay bound, so none is required here.
    fn applied_template(&mut self, expr: BodyExpressionId, base: DeclarationId, fields: &[BodyFieldInitializer]) -> Option<CheckedType> {
        self.require_head_arguments(expr, base);
        let held = self.expressions().template_base_type(expr, base);
        let substitution = match &held {
            Some(CheckedType::Module(nominal)) => Some(self.generics().nominal_substitution(nominal)),
            _ => None,
        };
        self.param_block(fields, substitution.as_ref());
        let ty = held?;
        self.state.result.expressions[expr.index()] = Some(ty.clone());
        Some(ty)
    }

    /// The block of the alias `decl` checked where it is declared (§8.6.4): each value it binds against the
    /// declared type of its param, under the alias's own generic parameters, which stay opaque, and the arguments the targets
    /// of its chain write. A param whose type names a module parameter no target writes is judged at each placement, which
    /// gives it. An alias with no module (`E0380`, `E0381`) has no block to hold.
    pub(in crate::types) fn alias_declaration(&mut self, decl: DeclarationId) {
        let Some(module) = self.state.design.alias_module(decl) else { return };
        let data = self.state.design.declaration_data(decl).clone();
        let DeclarationKind::Alias(alias) = &data.kind else { return };
        let generic_item = data.generics_span.map(|_| decl);
        let outer = self.state.generics.replace_generic_item(generic_item);
        if generic_item.is_some() {
            self.generics().generic_signature(decl);
        }
        let (substitution, fields) = self.generics().alias_block_arguments(decl, module, alias.bindings.as_deref().unwrap_or_default());
        self.param_block(&fields, Some(&substitution));
        self.state.generics.replace_generic_item(outer);
    }

    /// Generic arguments written on a head that has no generic list are `E0187`. `item` is what the head names:
    /// the module, or the value applied again; an alias is judged as the alias. A generic module's arguments are judged
    /// where they are inferred.
    pub(in crate::types) fn require_head_arguments(&mut self, expr: BodyExpressionId, item: DeclarationId) {
        let item = self.state.design.alias_named_by(expr).unwrap_or(item);
        if self.state.design.declaration_data(item).generics_span.is_some() {
            return;
        }
        let (BodyExpressionKind::Path(path) | BodyExpressionKind::Struct { path, .. }) = &self.state.design.expression_node(expr).kind else { return };
        // an alias of a generic module passes its arguments on, which `alias_arguments` counts against the alias's own list
        if self.state.design.alias_module(item).is_some_and(|module| self.state.design.declaration_data(module).generics_span.is_some()) {
            return;
        }
        let written = self.state.design.path_node(*path).segments.last().map_or(0, |segment| crate::types::generics::GenericsSolver::angle_arguments(segment.arguments.clone()).len());
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        self.generics().written_arguments_fit(item, written, file, span);
    }

    /// The module a bare name `expr` names (`Cell`, read as the template `Cell {}`, §8.4.1 amendment; an alias `Big`, the template of its
    /// module bound by its chain, §8.6.9), `None` for any other expression.
    pub(in crate::types) fn bare_module(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return None };
        match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
            Some(PomResolution::Declaration(decl)) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Module(_)) => Some(decl),
            // an alias's bare name is a template of its module (§8.6.9)
            Some(PomResolution::Declaration(decl)) => self.state.design.alias_module(decl),
            _ => None,
        }
    }

    /// Every required param of `module` (§8.1.17, `ParamRequirement`) is bound in the template (§8.4.2), else `E0319` naming
    /// the first one; an `Option<T>` param left out is `None`, as at a placement.
    fn require_bound_params(&mut self, expr: BodyExpressionId, module: DeclarationId, fields: &[BodyFieldInitializer]) {
        let data = self.state.design.declaration_data(module).clone();
        let module_name = data.name.as_ref().map_or("", |name| name.text.as_str()).to_string();
        let mut missing = None;
        for child in &data.children {
            let child_data = self.state.design.declaration_data(*child).clone();
            let DeclarationKind::Param(param) = &child_data.kind else { continue };
            if fields.iter().any(|field| field.resolution == PomResolution::Declaration(*child)) {
                continue;
            }
            let ty = self.expressions().lower_type_quietly(param.value_type);
            if ParamRequirement::new(param, ty.as_ref().is_some_and(|ty| self.expressions().omission(ty).is_some())).is_required() {
                missing = child_data.name.as_ref().map(|name| name.text.clone());
                break;
            }
        }
        let Some(name) = missing else { return };
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let message = match self.state.design.alias_named_by(expr).and_then(|alias| self.state.design.declaration_data(alias).name.clone()) {
            Some(alias) => format!("the template of `{module_name}` through the alias `{}` leaves the required param `{name}` unbound (§8.6.7)", alias.text),
            None => format!("the template of `{module_name}` leaves the required param `{name}` unbound (§8.4.2)"),
        };
        self.report(file, Diagnostic::new("E0319", message, span, "required param not bound"));
    }
}

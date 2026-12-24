//! Template values (§8.4): `Name { params }` is a value of the type of its module wherever a value goes. Its
//! params are checked like a placement's block, a required param it leaves out is `E0319` (§8.4.2), and it is a const
//! expression, so a param value that reads a port, a signal or a probe is `E0362` (§8.4.6).

use crate::msl::Diagnostic;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, PomResolution};

use super::ModuleTyping;
use crate::types::{Nominal, ParamRequirement, CheckedType};

impl ModuleTyping<'_, '_> {
    /// A template `Name { params }` (§8.4.1): the type is the module it names with the generic arguments it names or lets be
    /// inferred, `Name<G>` (§8.4.3), so a template of another module, or of the same module with other arguments, where a module
    /// type is expected is a mismatch (`E0180`) naming both. An argument left out is taken from the `expected` type first.
    pub(in crate::types) fn template_value(&mut self, expr: BodyExpressionId, module: DeclarationId, fields: &[BodyFieldInitializer], expected: Option<&CheckedType>) -> Option<CheckedType> {
        self.param_block(fields, None, false);
        self.require_bound_params(expr, module, fields);
        self.require_const_params(fields);
        // a template of a generic module names its arguments or lets them be inferred (§8.4.3); they travel with the template
        let arguments = if self.state.design.declaration_data(module).generics_span.is_some() {
            let expected = match expected {
                Some(CheckedType::Module(wanted)) if wanted.declaration == module => Some(wanted),
                _ => None,
            };
            let substitution = self.generics().template_instantiation(expr, module, fields, expected)?;
            self.generics().generic_signature(module).parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect()
        } else {
            Vec::new()
        };
        if let Some(substitution) = &substitution {
            self.reach_given_defaults(substitution);
        }
        // the template's module is placed at elaboration, through a callable param whose module the checker never names
        self.reach(module);
        let ty = CheckedType::Module(Nominal { declaration: module, arguments });
        self.state.result.expressions[expr.index()] = Some(ty.clone());
        Some(ty)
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

    /// A template is evaluated at elaboration (§8.4.6): a param value that reads a port, a signal or a probe is `E0362`.
    fn require_const_params(&mut self, fields: &[BodyFieldInitializer]) {
        for field in fields {
            let Some(read) = self.runtime_read(field.value) else { continue };
            let (file, span) = (self.file_of_expression(field.value), self.state.design.expression_node(field.value).span);
            let message = format!("a template is a const expression and this param value reads {read} (§8.4.6)");
            self.report(file, Diagnostic::new("E0362", message, span, "not a const expression"));
        }
    }
}

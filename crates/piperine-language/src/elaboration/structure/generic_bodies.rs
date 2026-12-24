//! The bodies of a generic module (part III §8): a placement of a generic module folds the
//! arguments the checker recorded for it under the substitution of the body that places it, discharges the module's
//! `where` and length obligations for them, and asks for the body of that instance. Equal arguments share one body; a
//! chain of instances that grows without end is `E0341` past the instance depth of the evaluation limits (Appendix C.2, D7).

use super::StructureLowering;
use piperine_ir::TypeConstant;

use crate::elaboration::functions::instances::FunctionInstance;
use crate::elaboration::elaborator::ElaboratorScope;
use super::structural::BodyKey;
use crate::msl::{Diagnostic, Span};
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, BodyTypeId};
use crate::types::CheckedType;

impl StructureLowering<'_, '_, '_> {
    /// Whether `module` is a generic module: it has no body of its own, each instance is one.
    pub(in crate::elaboration) fn is_generic_module(&self, module: DeclarationId) -> bool {
        let data = self.state.design.declaration_data(module);
        matches!(data.kind, DeclarationKind::Module(_)) && data.generics_span.is_some()
    }

    /// The nature the node type `ty` is: the one it names, or the one the nature parameter it names takes in the
    /// instance being lowered.
    pub(super) fn nature_declaration_of(&self, ty: BodyTypeId) -> Option<DeclarationId> {
        self.state.design.nature_of(ty).or_else(|| match self.typed_written(ty)? {
            CheckedType::Node(nature) => Some(nature),
            _ => None,
        })
    }

    /// The instance the placement `call` of the generic module `module` makes, folded under the substitution of the body
    /// being lowered and the iteration `scope` is in, its `where` and length obligations discharged and its params planned. `None`
    /// after a diagnostic.
    fn module_instance(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, module: DeclarationId) -> Option<FunctionInstance> {
        let (file, span) = (self.state.design.declaration_data(self.state.design.expression_node(call).owner).file, self.state.design.expression_node(call).span);
        if self.state.types.instantiation(call).is_none() {
            // never a silent loss: a placement whose instance nothing recorded is refused where it stands
            self.internal_error("the checker recorded no arguments of this generic placement");
            return None;
        }
        // an argument over the index of a generation (`Cell::<{ i }>(a)`) is a constant of the iteration (§8.2.23)
        let keys = self.state.structure.body_keys.overlaid(&scope.values.unrolled);
        let outer = std::mem::replace(&mut self.state.structure.body_keys, keys);
        let instance = self.functions().concrete_instance(call);
        self.state.structure.body_keys = outer;
        let instance = instance?;
        self.admit_module_instance(module, instance, file, span)
    }

    /// The instance the placement `call` of the generic module `module` makes: the arguments of the template it goes through
    /// (`cell(c)`, `T(c)`, §8.4.3), else the ones recorded for the placement itself (`module_instance`). `None` after a diagnostic.
    pub(super) fn placement_instance(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, module: DeclarationId) -> Option<FunctionInstance> {
        let BodyExpressionKind::Call { class, .. } = self.state.design.expression_node(call).kind.clone() else { return None };
        let Ok(through) = self.template_through(scope, call, &class) else { return None };
        let Some(template) = through else { return self.module_instance(scope, call, module) };
        let (file, span) = (self.state.design.declaration_data(self.state.design.expression_node(call).owner).file, self.state.design.expression_node(call).span);
        let instance = FunctionInstance { item: module, arguments: template.arguments };
        let bindings = self.functions().instance_bindings(&instance);
        self.functions().discharge(&instance, &bindings)?;
        self.admit_module_instance(module, instance, file, span)
    }

    /// `instance` of `module` with its types held to the limit of their parts, its `where` discharged and its params planned.
    fn admit_module_instance(&mut self, module: DeclarationId, instance: FunctionInstance, file: FileId, span: Span) -> Option<FunctionInstance> {
        let under = self.instance_substitution(module, &instance.arguments);
        self.functions().admit_types(module, &under)?;
        self.discharge_module_where(module, &instance, file, span)?;
        self.plan_instance_params(module, &instance);
        Some(instance)
    }

    /// The `where` of `module` evaluated for `instance`: false is `E0317` naming the instance, as for the `where` of a param (§8.1.1).
    fn discharge_module_where(&mut self, module: DeclarationId, instance: &FunctionInstance, file: FileId, span: Span) -> Option<()> {
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return Some(()) };
        let Some(condition) = data.where_ else { return Some(()) };
        let bindings = self.functions().instance_bindings(instance);
        let outer = self.elaboration.state.constants.set_substitution(self.instance_substitution(instance.item, &instance.arguments));
        let value = self.state.constants.value(condition, &bindings);
        self.state.constants.set_substitution(outer);
        match value {
            Ok(TypeConstant::Bool(false)) => {
                let message = format!("the `where` of module `{}` is false for the instance", instance.name(self));
                self.report(file, Diagnostic::new("E0317", message, span, "a module `where` that is false"));
                None
            }
            Ok(_) => Some(()),
            Err(fault) => {
                self.const_fault(&fault, "a module `where` condition");
                None
            }
        }
    }

    /// Plans the params of `module` for `instance` once, their defaults folded under its arguments.
    pub(super) fn plan_instance_params(&mut self, module: DeclarationId, instance: &FunctionInstance) {
        if self.state.structure.instance_param_plans.contains_key(instance) {
            return;
        }
        let outer = self.elaboration.state.constants.set_substitution(self.instance_substitution(instance.item, &instance.arguments));
        let plans = self.plan_module_params(module);
        self.state.constants.set_substitution(outer);
        self.state.structure.instance_param_plans.insert(instance.clone(), plans);
    }

    /// Records how deep the body `key` sits, one below the body that asks for it; past the bound it is `E0341`.
    pub(super) fn admit_instance_depth(&mut self, key: &BodyKey) -> Option<()> {
        let depth = self.state.structure.lowering.as_ref().and_then(|asking| self.state.structure.body_depths.get(asking)).map_or(0, |asking| asking + 1);
        self.state.structure.body_depths.insert(key.clone(), depth);
        let limits = self.state.constants.limits();
        if limits.passed_by_instance_depth(depth) {
            let data = self.state.design.declaration_data(key.module);
            let name = key.instance.as_ref().map_or_else(|| data.name.as_ref().map_or_else(String::new, |n| n.text.clone()), |instance| instance.item_name(self));
            let message = format!("instantiating module `{name}` never ends: the chain of instantiations is deeper than {} (Appendix C.2)", limits.instance_depth);
            self.report(data.file, Diagnostic::new("E0341", message, data.span, "an instantiation chain that does not end"));
            return None;
        }
        Some(())
    }
}

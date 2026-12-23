//! Template literals folded by the constant evaluator (§8.4.1): `Name { params }` met in a `const`, in the result of
//! a function or in a param default is a value of the elaboration, interned as a number (`elab/templates.rs`).

use piperine_ir::TypeConstant;

use super::{Bindings, CompositeKind, ConstEval, ConstFault, ConstTree};
use crate::elaboration::functions::instances::ConcreteValue;
use crate::elaboration::structure::templates::{TemplateValue, Templates, WrittenField};
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyFieldInitializer, PomResolution};
use crate::types::{CheckedType, ConstTerm, GenericValue};

impl ConstEval<'_, '_> {
    /// The templates folded so far.
    pub(in crate::elaboration) fn templates(&self) -> &Templates {
        &self.templates
    }

    /// The number of `value`, interned in this evaluation.
    pub(in crate::elaboration) fn intern_template(&mut self, value: TemplateValue) -> TypeConstant {
        self.templates.intern(value)
    }

    /// A template literal `Name { params }` met in a `const`, a function's result or a param default (§8.4.1): the module
    /// it names and the value of each param its block binds, interned. The literal is a value of the elaboration, so every
    /// param value folds here; a template folded this way and one the placement folds are the same number.
    pub(in crate::elaboration) fn template_literal(&mut self, expr: BodyExpressionId, module: DeclarationId, fields: &[BodyFieldInitializer], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        self.hold_template_lengths(fields, bindings);
        let mut folded = Vec::new();
        for field in fields {
            let PomResolution::Declaration(param) = field.resolution else { continue };
            let mut value = self.fold(field.value, bindings)?;
            // a closure or a function a param holds is its number, as `StructureLowering::fold_param_value` holds it
            if matches!(self.types.value_type(field.value), Some(CheckedType::Fn(..))) {
                value = self.callable_constant(field.value, value)?;
            }
            self.known_callable(param, value)?;
            let mut tree = self.export(value);
            // a bare `T` bound to an `Option<T>` param is `Some` of it (§3.2.3), as `StructureLowering::fold_param_value` holds it
            if self.types.implicit_some(field.value) {
                tree = ConstTree::Composite { kind: CompositeKind::Option, parts: vec![tree] };
            }
            folded.push((param, tree, field.value));
        }
        let arguments = self.template_arguments(expr, bindings)?;
        let values: Vec<BodyExpressionId> = folded.iter().map(|(_, _, value)| *value).collect();
        let written = self.written_fields(&values, bindings);
        Ok(self.templates.intern(TemplateValue { module, arguments, fields: folded, written }))
    }

    /// The type each of `values`, those of a template's block, has where the template is written, with the lengths it is to compare
    /// where the template is placed: what a length there is written over is known here alone.
    pub(in crate::elaboration) fn written_fields(&mut self, values: &[BodyExpressionId], bindings: &Bindings) -> Vec<WrittenField> {
        let outer = self.set_frame_params(self.frame_params().overlaid(bindings));
        let written = values.iter().map(|value| WrittenField { value_type: self.typed(*value), lengths: self.given_lengths(&[*value], bindings) }).collect();
        self.set_frame_params(outer);
        written
    }

    /// The generic arguments the template `expr` names (§8.4.3), folded: the ones its head writes or its param values give, empty for
    /// a template of a module that is not generic.
    pub(in crate::elaboration) fn template_arguments(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<Vec<ConcreteValue>, ConstFault> {
        let Some(recorded) = self.types.instantiation(expr).cloned() else { return Ok(Vec::new()) };
        recorded.arguments.iter().map(|value| self.concrete_generic_value(expr, value, bindings)).collect()
    }

    /// The argument `value` of the template `expr` with the substitution of the instance being lowered applied and every const folded.
    fn concrete_generic_value(&mut self, expr: BodyExpressionId, value: &GenericValue, bindings: &Bindings) -> Result<ConcreteValue, ConstFault> {
        match value {
            GenericValue::Type(ty) => Ok(ConcreteValue::Type(self.substitution.apply(ty))),
            GenericValue::Function(function) => Ok(ConcreteValue::Function(*function)),
            GenericValue::Closure(closure) => Ok(ConcreteValue::Closure(*closure)),
            GenericValue::Const(term) => match self.substitution.apply_term(term) {
                ConstTerm::Value(number) => Ok(ConcreteValue::Const(number)),
                ConstTerm::Bool(flag) => Ok(ConcreteValue::Bool(flag)),
                // an integer expression over the const parameters is folded as the argument of a call is (`substitution_here`):
                // the check gives its literals no type of their own where the template is read as a value
                ConstTerm::Expression(folded) => match self.integer(folded).and_then(|count| i128::try_from(count).ok()) {
                    Some(count) => Ok(ConcreteValue::Const(count)),
                    None => match self.value(folded, bindings)? {
                        TypeConstant::Integer(number) => Ok(ConcreteValue::Const(number)),
                        TypeConstant::Bool(flag) => Ok(ConcreteValue::Bool(flag)),
                        _ => Err(ConstFault::mistyped(expr, "a const argument of a template that is not an integer or a `bool`")),
                    },
                },
                given @ (ConstTerm::Given(_) | ConstTerm::Placed(_)) => self.number_of(&given).map(ConcreteValue::Const).ok_or_else(|| ConstFault::mistyped(expr, "a const argument of a template that does not fold")),
                ConstTerm::Param(_) | ConstTerm::Width(_) | ConstTerm::Inferred(_) => Err(ConstFault::without_row(expr, "a generic argument of a template that is still a parameter")),
            },
        }
    }
}

impl ConstEval<'_, '_> {
    /// The value the param `name` takes in the template `number` (§3.1.4): what the template's block binds, else the
    /// default of the module's param, folded over the params of the template so far (a default may read an earlier param).
    pub(in crate::elaboration) fn template_param(&mut self, expr: BodyExpressionId, number: TypeConstant, name: &str) -> Result<TypeConstant, ConstFault> {
        let Some(template) = self.templates.get(number).cloned() else {
            return Err(ConstFault::mistyped(expr, "a field read of a value that is not a template"));
        };
        let Some(param) = self.design.declaration_data(template.module).children.iter().copied().find(|child| {
            let data = self.design.declaration_data(*child);
            matches!(data.kind, DeclarationKind::Param(_)) && data.name.as_ref().is_some_and(|own| own.text == name)
        }) else {
            return Err(ConstFault::mistyped(expr, &format!("a param `{}` the template's module does not have", name)));
        };
        self.template_bindings(&template)?.get(param).ok_or(ConstFault::mistyped(expr, &format!("the param `{}` of a template, which has no value", name)))
    }

    /// The value of every param of the module of `template` that has one: what its block binds, else the default, folded over
    /// the params before it (§8.1.16). A required param the block leaves out has none.
    pub(in crate::elaboration) fn template_bindings(&mut self, template: &TemplateValue) -> Result<Bindings, ConstFault> {
        let mut known = Bindings::new();
        for (param, tree, _) in &template.fields {
            match tree {
                ConstTree::Scalar(value) => known.bind(*param, *value),
                // a composite param is read taken apart (`path`), the marker being its handle in this evaluator
                ConstTree::Composite { .. } => {
                    let marker = self.adopt(tree);
                    known.bind_composite(*param, marker, tree.clone());
                }
            }
        }
        let params: Vec<DeclarationId> = self.design.declaration_data(template.module).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::Param(_))).collect();
        for param in params {
            if known.get(param).is_some() {
                continue;
            }
            if let DeclarationKind::Param(declared) = &self.design.declaration_data(param).kind
                && let Some(default) = declared.default
            {
                let value = self.fold(default, &known)?;
                known.bind(param, value);
            }
        }
        Ok(known)
    }
}

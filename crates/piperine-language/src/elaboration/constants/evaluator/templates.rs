//! Template literals folded by the constant evaluator (§8.4.1): `Name { params }` met in a `const`, in the result of
//! a function or in a param default is a value of the elaboration, interned as a number (`elab/templates.rs`).

use piperine_ir::TypeConstant;

use super::{Bindings, CompositeKind, ConstEval, ConstFault, ConstTree};
use crate::elaboration::functions::instances::ConcreteValue;
use crate::elaboration::structure::templates::{HeldTrees, TemplateValue, Templates, WrittenField};
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyFieldInitializer, PomResolution};
use crate::types::{CheckedType, ConstTerm, GenericValue};

impl ConstEval<'_, '_> {
    /// The templates folded so far.
    pub(in crate::elaboration) fn templates(&self) -> &Templates {
        &self.templates
    }

    /// The values of the params whose type holds a template or a `str` in a part.
    pub(in crate::elaboration) fn held_trees(&self) -> &HeldTrees {
        &self.held_trees
    }

    /// [`Self::held_trees`], to add one.
    pub(in crate::elaboration) fn held_trees_mut(&mut self) -> &mut HeldTrees {
        &mut self.held_trees
    }

    /// The number of `value`, interned in this evaluation: that of an equal template, else the next.
    pub(in crate::elaboration) fn intern_template(&mut self, value: TemplateValue) -> TypeConstant {
        let known = self.templates.numbered().find(|(_, known)| self.is_same_template(known, &value)).map(|(number, _)| number);
        match known {
            Some(number) => TypeConstant::Integer(number as i128),
            None => self.templates.add_template(value),
        }
    }

    /// Whether two templates are one value (§8.4): the module, its arguments and the value of each param.
    fn is_same_template(&self, left: &TemplateValue, right: &TemplateValue) -> bool {
        left.module == right.module
            && left.arguments == right.arguments
            && left.fields.len() == right.fields.len()
            && left.fields.iter().zip(&right.fields).all(|(one, other)| one.0 == other.0 && self.is_same_tree(&one.1, &other.1))
    }

    /// Whether two trees of one type are one value: a `str` by its text, held as an entry of the evaluator or as the index of its
    /// text in the design's table.
    fn is_same_tree(&self, left: &ConstTree, right: &ConstTree) -> bool {
        match (left, right) {
            (ConstTree::Composite { kind: CompositeKind::Text(held), .. }, other) | (other, ConstTree::Composite { kind: CompositeKind::Text(held), .. }) => {
                let text = self.held_text_at(*held);
                match other {
                    ConstTree::Composite { kind: CompositeKind::Text(other), .. } => self.held_text_at(*other) == text,
                    ConstTree::Scalar(TypeConstant::Integer(index)) => self.remembered_text(*index) == Some(text),
                    _ => false,
                }
            }
            (ConstTree::Scalar(one), ConstTree::Scalar(other)) => one == other,
            (ConstTree::Composite { kind: one, parts: left }, ConstTree::Composite { kind: other, parts: right }) => one == other && left.len() == right.len() && left.iter().zip(right).all(|(one, other)| self.is_same_tree(one, other)),
            _ => false,
        }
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
            if matches!(self.folded_type(field.value), Some(CheckedType::Fn(..))) {
                value = self.callable_constant(field.value, value)?;
            }
            self.known_callable(param, value)?;
            let mut tree = self.export(value);
            // a bare `T` bound to an `Option<T>` param is `Some` of it (§3.2.3), as `StructureLowering::fold_param_value` holds it
            if self.types.implicit_some(field.value) {
                tree = ConstTree::optional(self.design, Some(tree));
            }
            folded.push((param, tree, field.value));
        }
        let values: Vec<BodyExpressionId> = folded.iter().map(|(_, _, value)| *value).collect();
        let written = self.written_fields(&values, bindings);
        // `t { .. }` with `t` holding a template: its value bound further (P5.5)
        if let Some(base) = self.design.template_base(expr) {
            let number = self.template_of_declaration(expr, base, bindings)?;
            let held = self.templates.get(number).cloned().ok_or_else(|| ConstFault::mistyped(expr, "a template applied again that is no template"))?;
            return Ok(self.intern_template(held.bound_again(folded, written)));
        }
        let arguments = self.template_arguments(expr, bindings)?;
        Ok(self.intern_template(TemplateValue { module, arguments, fields: folded, written }))
    }

    /// The number of the template the declaration `held` holds, as `expr` applies it again: a param as `bindings` binds it, a
    /// body `let` or a `const` folded from its value.
    pub(in crate::elaboration) fn template_of_declaration(&mut self, expr: BodyExpressionId, held: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let value = match self.design.declaration_data(held).kind.clone() {
            DeclarationKind::Const(data) => data.value,
            // the name of a generation `for` is a constant of the iteration, bound as a param is
            DeclarationKind::Binding(_) if bindings.get(held).is_none() => ConstEval::body_let_value(self.design, held),
            _ => return bindings.get(held).ok_or(ConstFault::UnboundParam { expression: expr, param: held }),
        };
        let value = value.ok_or_else(|| ConstFault::mistyped(expr, "a template applied again that has no value"))?;
        self.fold(value, bindings)
    }

    /// The type each of `values`, those of a template's block, has where the template is written, with the lengths it is to compare
    /// where the template is placed: what a length there is written over is known here alone.
    pub(in crate::elaboration) fn written_fields(&mut self, values: &[BodyExpressionId], bindings: &Bindings) -> Vec<WrittenField> {
        let outer = self.set_frame_params(self.frame_params().overlaid(bindings));
        let written = values.iter().map(|value| WrittenField { value_type: self.folded_type(*value), lengths: self.given_lengths(&[*value], bindings) }).collect();
        self.set_frame_params(outer);
        written
    }

    /// The generic arguments the template `expr` names (§8.4.3), folded: the ones its head writes or its param values give, empty for
    /// a template of a module that is not generic.
    pub(in crate::elaboration) fn template_arguments(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<Vec<ConcreteValue>, ConstFault> {
        let Some(recorded) = self.types.instantiation(expr).cloned() else { return Ok(Vec::new()) };
        let arguments = recorded.arguments.iter().map(|value| self.concrete_generic_value(expr, value, bindings)).collect::<Result<Vec<ConcreteValue>, ConstFault>>()?;
        // an item read through a template has its type here, not where the arguments are checked (§8.4.8)
        let given: Vec<GenericValue> = arguments.iter().map(ConcreteValue::generic_value).collect();
        match crate::types::GenericSignature::of(self.design, recorded.item).refused_constant(&given) {
            Some((_, message)) => Err(ConstFault::Coded { expression: expr, code: "E0180", message, label: "a const argument of another type" }),
            None => Ok(arguments),
        }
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
                given @ (ConstTerm::Given(_) | ConstTerm::Placed(_) | ConstTerm::Width(_)) => self.number_of(&given).map(ConcreteValue::Const).ok_or_else(|| ConstFault::mistyped(expr, "a const argument of a template that does not fold")),
                ConstTerm::Param(_) | ConstTerm::Inferred(_) => Err(ConstFault::without_row(expr, "a generic argument of a template that is still a parameter")),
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

    /// The values the block of `template` gives its params, those a placement's own block `over` binds again left out (P5.5).
    pub(in crate::elaboration) fn block_bindings(&mut self, template: &TemplateValue, over: &[BodyFieldInitializer]) -> Bindings {
        let mut bindings = Bindings::new();
        for (param, tree, _) in &template.fields {
            if !over.iter().any(|field| field.resolution == PomResolution::Declaration(*param)) {
                self.bind_tree(&mut bindings, *param, tree);
            }
        }
        bindings
    }

    /// The value of every param of the module of `template` that has one: what its block binds, else the default, folded over
    /// the params before it (§8.1.16). A required param the block leaves out has none.
    pub(in crate::elaboration) fn template_bindings(&mut self, template: &TemplateValue) -> Result<Bindings, ConstFault> {
        let mut known = Bindings::new();
        for (param, tree, _) in &template.fields {
            self.bind_tree(&mut known, *param, tree);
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
                let tree = self.export(value);
                self.bind_tree(&mut known, param, &tree);
            }
        }
        Ok(known)
    }

    /// Binds `param` to the value `tree` in `bindings`: a composite is read taken apart (`path`), the marker being its handle in this
    /// evaluator.
    pub(super) fn bind_tree(&mut self, bindings: &mut Bindings, param: DeclarationId, tree: &ConstTree) {
        match tree {
            ConstTree::Scalar(value) => bindings.bind(param, *value),
            ConstTree::Composite { .. } => {
                let marker = self.adopt(tree);
                bindings.bind_composite(param, marker, tree.clone());
            }
        }
    }
}

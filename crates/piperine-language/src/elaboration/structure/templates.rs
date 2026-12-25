//! Template values: a param of module type holds a template `Name { params }` (§8.1.1, §8.4.4). The param is structural, so its value is a constant of the elaboration: the template
//! is folded to the module it names and the constants of its param block, interned, and the
//! param holds the template's number as a `Constant::Int`. Two equal templates are one number, so
//! they select one body variant (`structural.rs`); a placement through the param (`cell(c)`)
//! places the template's module with the template's values (`children.rs`).
//!
//! A param of a composite type that holds a template or a `str` in a part (`stages: [[Cell; 2]; 3]`, `(str, f64)`, `Cell?`) is
//! structural too. Its value has no form in the IR, so it is held as the tree the evaluator folds (`HeldTrees`), and the param
//! as the number of the tree; a read of a part that a run can hold is folded where it is written. An array of templates alone
//! (`[Cell; 2]`) is the array of their numbers.

use std::collections::BTreeMap;

use super::StructureLowering;
use super::callables::CallableValue;
use piperine_ir::{AggregateData, AggregateId, TypeConstant, ValueType};

use crate::elaboration::constants::{Bindings, CompositeKind, ConstFault, ConstTree, GivenLength};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::instances::ConcreteValue;
use crate::pom::{DeclarationId, DeclarationKind, BodyFieldInitializer, BodyExpressionId, BodyExpressionKind, PomResolution, StructClass};
use crate::types::Substitution;

/// A template folded: the module it names and the value each param of its block gives.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) struct TemplateValue {
    /// The module the template places.
    pub(in crate::elaboration) module: DeclarationId,
    /// The generic arguments of the module, in the order of its parameters (§8.4.3); empty for a module that is not generic.
    pub(in crate::elaboration) arguments: Vec<ConcreteValue>,
    /// The params the block binds: the param, its folded value and the expression that gave it. The value is held taken apart
    /// (`ConstTree`), so it belongs to no arena (the evaluator's and the IR's composites are numbered separately) and two
    /// templates with equal values are equal (§8.4: two equal templates are one value).
    pub(in crate::elaboration) fields: Vec<(DeclarationId, ConstTree, BodyExpressionId)>,
    /// What the text of each field's value says of its type where the template is written, one for each of `fields`: a placement in
    /// another module reads none of the names a length there is written over.
    pub(in crate::elaboration) written: Vec<WrittenField>,
}

/// The type of a value a template's block gives, read where the template is folded.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) struct WrittenField {
    /// The type of the value; `None` for one the check gave none.
    pub(in crate::elaboration) value_type: Option<crate::types::CheckedType>,
    /// The lengths the value has where the param it is given to declares one.
    pub(in crate::elaboration) lengths: Vec<GivenLength>,
}

impl TemplateValue {
    /// The lengths the values of its block have, to compare with those its module declares where it is placed by a placement whose own
    /// block is `over`: a param bound again there has no length here.
    pub(in crate::elaboration) fn lengths_beside(&self, over: &[BodyFieldInitializer]) -> Vec<GivenLength> {
        let bound_again = |param: DeclarationId| over.iter().any(|field| field.resolution == PomResolution::Declaration(param));
        self.fields.iter().zip(&self.written).filter(|((param, _, _), _)| !bound_again(*param)).flat_map(|(_, field)| field.lengths.iter().cloned()).collect()
    }

    /// This template with `fields` bound over it, a param bound again taking its new value (P5.5); `written` is one for each of
    /// `fields`.
    pub(in crate::elaboration) fn bound_again(self, fields: Vec<(DeclarationId, ConstTree, BodyExpressionId)>, written: Vec<WrittenField>) -> TemplateValue {
        let is_kept = |param: DeclarationId| !fields.iter().any(|(over, _, _)| *over == param);
        let kept: Vec<_> = self.fields.into_iter().zip(self.written).filter(|((param, _, _), _)| is_kept(*param)).collect();
        let (fields, written) = kept.into_iter().chain(fields.into_iter().zip(written)).unzip();
        TemplateValue { module: self.module, arguments: self.arguments, fields, written }
    }
}

/// The values of the params whose type holds a template or a `str` in a part, interned so far.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct HeldTrees {
    /// Each value once, by number, every `str` in it the index of its text in the design's table.
    trees: Vec<ConstTree>,
    /// The number each constant of the IR's arena made for one of them holds.
    constants: BTreeMap<AggregateId, usize>,
}

impl HeldTrees {
    /// The type the IR gives a param that holds one: the number of its tree, in a tuple of one so that it is no plain number.
    pub(in crate::elaboration) fn value_type() -> ValueType {
        ValueType::Tuple(vec![ValueType::UnsignedInteger(32)])
    }

    /// The number of `tree`: the one it was given before, else the next.
    pub(in crate::elaboration) fn intern(&mut self, tree: ConstTree) -> usize {
        match self.trees.iter().position(|known| *known == tree) {
            Some(number) => number,
            None => {
                self.trees.push(tree);
                self.trees.len() - 1
            }
        }
    }

    /// Remembers that the constant `constant` of the IR's arena holds the tree `number`.
    pub(in crate::elaboration) fn name(&mut self, constant: AggregateId, number: usize) {
        self.constants.insert(constant, number);
    }

    /// The tree the constant `constant` holds; `None` for a constant that is its own value.
    pub(in crate::elaboration) fn of(&self, constant: AggregateId) -> Option<&ConstTree> {
        self.constants.get(&constant).and_then(|number| self.trees.get(*number))
    }
}

/// A value of a param that fixes structure, held by its number.
#[derive(Debug)]
enum InternedValue {
    /// A template of a module.
    Template(TemplateValue),
    /// A closure or a function (`callables.rs`).
    Callable(CallableValue),
}

/// The templates and the function values interned so far, by number: a param of type `F: Fn(..)` holds either.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct Templates {
    /// Each value, by its number.
    values: Vec<InternedValue>,
}

impl Templates {
    /// The templates among the values, each with its number.
    pub(in crate::elaboration) fn numbered(&self) -> impl Iterator<Item = (usize, &TemplateValue)> {
        self.values.iter().enumerate().filter_map(|(number, value)| match value {
            InternedValue::Template(template) => Some((number, template)),
            InternedValue::Callable(_) => None,
        })
    }

    /// The number of the new template `value`: the caller found no equal one among [`Self::numbered`].
    pub(in crate::elaboration) fn add_template(&mut self, value: TemplateValue) -> TypeConstant {
        self.add(InternedValue::Template(value))
    }

    /// The number of the function value `value`: the one it was given before, else the next.
    pub(in crate::elaboration) fn intern_callable(&mut self, value: CallableValue) -> TypeConstant {
        match self.values.iter().position(|known| matches!(known, InternedValue::Callable(known) if *known == value)) {
            Some(number) => TypeConstant::Integer(number as i128),
            None => self.add(InternedValue::Callable(value)),
        }
    }

    /// Adds `value`: the number it is given.
    fn add(&mut self, value: InternedValue) -> TypeConstant {
        self.values.push(value);
        TypeConstant::Integer((self.values.len() - 1) as i128)
    }

    /// The template `number` names, `None` for a number that names no template.
    pub(in crate::elaboration) fn get(&self, number: TypeConstant) -> Option<&TemplateValue> {
        match self.interned(number)? {
            InternedValue::Template(value) => Some(value),
            InternedValue::Callable(_) => None,
        }
    }

    /// The function value `number` names, `None` for a number that names none.
    pub(in crate::elaboration) fn callable(&self, number: TypeConstant) -> Option<&CallableValue> {
        match self.interned(number)? {
            InternedValue::Callable(value) => Some(value),
            InternedValue::Template(_) => None,
        }
    }

    /// The value of number `number`, `None` for a number that was never handed out.
    fn interned(&self, number: TypeConstant) -> Option<&InternedValue> {
        match number {
            TypeConstant::Integer(n) => usize::try_from(n).ok().and_then(|n| self.values.get(n)),
            _ => None,
        }
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The constants the params of `template` are bound to, each added to the IR's arena: what a placement through the template
    /// binds (`children.rs`, `hoist.rs`). A value the placement's `Option` param takes from a bare `T` is `Some` of it (§3.2.3).
    pub(super) fn template_constants(&mut self, template: &TemplateValue) -> Result<Vec<(DeclarationId, TypeConstant, BodyExpressionId)>, ConstFault> {
        let outer = self.enter_template(template.module, &template.arguments);
        let constants = self.template_constants_here(template);
        self.elaboration.state.constants.set_substitution(outer);
        constants
    }

    /// The constants of [`template_constants`](Self::template_constants), the arguments of the template in force.
    fn template_constants_here(&mut self, template: &TemplateValue) -> Result<Vec<(DeclarationId, TypeConstant, BodyExpressionId)>, ConstFault> {
        let mut constants = Vec::with_capacity(template.fields.len());
        for ((param, tree, expr), written) in template.fields.iter().zip(&template.written) {
            // the type the value has where it is written, unless it holds a parameter only the placement gives
            let held = written.value_type.clone().filter(|held| !held.has_param()).or_else(|| self.folded_type(*expr));
            let value = self.typed_field_constant(*expr, tree, held)?;
            constants.push((*param, value, *expr));
        }
        Ok(constants)
    }

    /// Sets the substitution in force to itself with the parameters of `module` bound to `arguments`: the values of a template's
    /// block are typed under them (`points: [(f64, f64); N]` of `piecewise_linear::<3> { .. }` is an array of 3, §8.4.3), and under
    /// the substitution they are written in. The substitution that was in force.
    fn enter_template(&mut self, module: DeclarationId, arguments: &[ConcreteValue]) -> Substitution {
        let mut substitution = self.state.constants.substitution().clone();
        for (parameter, value) in self.instance_substitution(module, arguments).entries() {
            substitution.bind(parameter, value.clone());
        }
        self.elaboration.state.constants.set_substitution(substitution)
    }

    /// The tree `tree`, the value of the expression `expr` of a template's block, as a constant of the IR's arena. The value of a
    /// bare `T` bound to an `Option<T>` param is held as its `Some` (`fold_param_value`, `template_literal`), so it has that type.
    pub(in crate::elaboration) fn template_field_constant(&mut self, expr: BodyExpressionId, tree: &ConstTree) -> Result<TypeConstant, ConstFault> {
        let held = self.folded_type(expr);
        self.typed_field_constant(expr, tree, held)
    }

    /// [`template_field_constant`](Self::template_field_constant) of an expression of type `held`.
    fn typed_field_constant(&mut self, expr: BodyExpressionId, tree: &ConstTree, held: Option<crate::types::CheckedType>) -> Result<TypeConstant, ConstFault> {
        // an array of templates: the aggregate of the numbers of its elements (`fold_param_value`)
        if let Some(crate::types::CheckedType::Array(element, _)) = &held
            && matches!(**element, crate::types::CheckedType::Module(_))
            && !self.state.types.implicit_some(expr)
        {
            return self.import_template_numbers(expr, tree);
        }
        let checked = match held {
            Some(held) if self.state.types.implicit_some(expr) => crate::types::CheckedType::optional(self.state.design, held),
            other => other,
        };
        let tree = self.with_interned_texts(tree);
        if checked.as_ref().is_some_and(|ty| self.is_held_type(ty)) {
            return Ok(self.held_constant(tree));
        }
        let ty = checked.and_then(|ty| self.values().value_type(&ty));
        match (ty, tree) {
            (Some(ty), tree) => self.values().import_tree(expr, &tree, &ty),
            (None, ConstTree::Scalar(value)) => Ok(value),
            (None, ConstTree::Composite { .. }) => Err(ConstFault::internal(expr, "a composite param value whose type has no form in the IR")),
        }
    }

    /// `tree` with each `str` in it the index of its text in the design's table, as a `str` param holds one: equal texts are one
    /// constant.
    pub(super) fn with_interned_texts(&mut self, tree: &ConstTree) -> ConstTree {
        match tree {
            ConstTree::Scalar(value) => ConstTree::Scalar(*value),
            ConstTree::Composite { kind: CompositeKind::Text(held), .. } => {
                let text = self.state.constants.held_text_at(*held);
                ConstTree::Scalar(self.intern_text(&text))
            }
            ConstTree::Composite { kind, parts } => ConstTree::Composite { kind: *kind, parts: parts.iter().map(|part| self.with_interned_texts(part)).collect() },
        }
    }

    /// The value `expr` gives a param of a type that holds a template or a `str` in a part, as its constant. The value of a bare
    /// `T` given to a param of `Option<T>` is `Some` of it (§3.2.3).
    fn fold_held_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let mut tree = self.state.constants.tree(expr, bindings)?;
        if self.state.types.implicit_some(expr) {
            tree = ConstTree::optional(self.state.design, Some(tree));
        }
        let tree = self.with_interned_texts(&tree);
        Ok(self.held_constant(tree))
    }

    /// Whether the param `expr` gives a value holds a template or a `str` in a part of its value (`is_held_type`).
    fn gives_held_value(&self, expr: BodyExpressionId) -> bool {
        let given = match self.folded_type(expr) {
            Some(held) if self.state.types.implicit_some(expr) => crate::types::CheckedType::optional(self.state.design, held),
            other => other,
        };
        given.is_some_and(|ty| self.is_held_type(&ty))
    }

    /// The array of template numbers `tree` holds, as an aggregate of the IR's arena.
    fn import_template_numbers(&mut self, expr: BodyExpressionId, tree: &ConstTree) -> Result<TypeConstant, ConstFault> {
        let ConstTree::Composite { parts, .. } = tree else { return Err(ConstFault::mistyped(expr, "an array of templates that is not an array")) };
        let mut numbers = Vec::with_capacity(parts.len());
        for part in parts {
            let ConstTree::Scalar(number) = part else { return Err(ConstFault::mistyped(expr, "an array of templates with an element that is no template")) };
            numbers.push(*number);
        }
        let ty = ValueType::Array(Box::new(ValueType::UnsignedInteger(32)), numbers.len() as u64);
        Ok(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ty, variant: None, parts: numbers })))
    }

    /// Whether `param` holds a template, an array of them, or a composite with a template or a `str` in a part: it fixes structure
    /// (§8.4.6, §8.1.19).
    pub(super) fn is_template_param(&self, param: DeclarationId) -> bool {
        self.is_module_param(param) || self.template_array_length(param).is_some() || self.is_held_param(param)
    }

    /// The value `expr` gives a param: a template folded and interned (`Constant::Int` of its
    /// number), any other expression as `ConstEval::value` folds it over `bindings`. The lengths and the widths of its types read
    /// the params of `bindings`, as its value does.
    pub(in crate::elaboration) fn fold_param_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let params = self.state.constants.frame_params().overlaid(bindings);
        let outer = self.state.constants.set_frame_params(params);
        let folded = self.fold_param_value_here(expr, bindings);
        self.state.constants.set_frame_params(outer);
        folded
    }

    /// [`Self::fold_param_value`] with the params of `bindings` read by the types.
    fn fold_param_value_here(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        // a value with a template or a `str` in a part has no form in the IR
        if self.gives_held_value(expr) {
            return self.fold_held_value(expr, bindings);
        }
        let as_written = self.state.types.lifted(expr).is_none();
        let (BodyExpressionKind::Struct { fields: written, class: StructClass::Template(module), .. }, true) = (self.state.design.expression_node(expr).kind.clone(), as_written) else {
            // a closure or a function: the number of the function value it is (`callables.rs`)
            if matches!(self.folded_type(expr), Some(crate::types::CheckedType::Fn(..))) {
                return self.state.constants.callable_value(expr, bindings);
            }
            // an array of templates: the numbers of its elements (a param declared `[Cell; 2]`)
            if let Some(crate::types::CheckedType::Array(element, _)) = self.folded_type(expr)
                && matches!(*element, crate::types::CheckedType::Module(_))
            {
                let numbers = self.state.constants.tree(expr, bindings)?;
                return self.import_template_numbers(expr, &numbers);
            }
            // a `str` is the index of its text in the design's table
            if matches!(self.folded_type(expr), Some(crate::types::CheckedType::Str)) {
                let (_, text) = self.state.constants.text_of_expression(expr, bindings)?;
                return Ok(self.intern_text(&text));
            }
            // a value of `T` bound to a param of `Option<T>` is `Some` of it (§3.2.3)
            if self.state.types.implicit_some(expr) {
                return self.values().implicit_some_constant(expr, bindings);
            }
            // a composite folds to a constant of the IR's arena (`consts/imported.rs`)
            if self.folded_type(expr).is_some_and(|ty| ty.is_composite() || matches!(ty, crate::types::CheckedType::Enum(_))) {
                return self.values().composite_constant(expr, bindings);
            }
            return self.state.constants.value(expr, bindings);
        };
        // `t { .. }` with `t` holding a template: its value bound further (P5.5)
        if let Some(base) = self.state.design.template_base(expr) {
            return self.fold_applied_template(expr, base, &written, bindings);
        }
        // `Alias { .. }`: the chain's bindings, then the fields written (§8.6.9)
        let fields = self.state.design.fields_through_alias(self.state.design.alias_named_by(expr), &written);
        let arguments = self.state.constants.template_arguments(expr, bindings)?;
        let outer = self.enter_template(module, &arguments);
        let folded = self.fold_template_fields(&fields, bindings);
        let values: Vec<BodyExpressionId> = folded.iter().flatten().map(|(_, _, value)| *value).collect();
        let written = self.state.constants.written_fields(&values, bindings);
        self.elaboration.state.constants.set_substitution(outer);
        Ok(self.state.constants.intern_template(TemplateValue { module, arguments, fields: folded?, written }))
    }

    /// The template the declaration `base` holds with `written` bound over it, interned (P5.5).
    fn fold_applied_template(&mut self, expr: BodyExpressionId, base: DeclarationId, written: &[crate::pom::BodyFieldInitializer], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let number = self.state.constants.template_of_declaration(expr, base, bindings)?;
        let held = self.state.constants.templates().get(number).cloned().ok_or_else(|| ConstFault::mistyped(expr, "a template applied again that is no template"))?;
        let outer = self.enter_template(held.module, &held.arguments);
        let folded = self.fold_template_fields(written, bindings);
        let values: Vec<BodyExpressionId> = folded.iter().flatten().map(|(_, _, value)| *value).collect();
        let written = self.state.constants.written_fields(&values, bindings);
        self.elaboration.state.constants.set_substitution(outer);
        Ok(self.state.constants.intern_template(held.bound_again(folded?, written)))
    }

    /// The constant a param holds for `text`: its index in the design's table, which the constant evaluator remembers so a
    /// read of the param is the text again.
    pub(super) fn intern_text(&mut self, text: &str) -> TypeConstant {
        let index = i128::from(self.state.builder.text(text));
        self.state.constants.remember_text(index, text);
        TypeConstant::Integer(index)
    }

    /// Whether `param` is a param of type `str`.
    pub(super) fn is_text_param(&mut self, param: DeclarationId) -> bool {
        let DeclarationKind::Param(declared) = &self.state.design.declaration_data(param).kind else { return false };
        let declared = declared.value_type;
        matches!(self.typed_written(declared), Some(crate::types::CheckedType::Str))
    }

    /// The text the `str` param `param` is bound to where `scope` reads it: the value of the key param in the body's own
    /// frame, the constant its placement bound in a hoisted module's. `None` for a param no text is fixed for here.
    pub(in crate::elaboration) fn bound_param_text(&self, scope: &ElaboratorScope, param: DeclarationId) -> Option<String> {
        let value = if scope.values.frame == 0 { scope.values.keys.get(param) } else { self.state.structure.frames.get(scope.values.frame).and_then(|frame| frame.params.get(&param).copied()) };
        let TypeConstant::Integer(index) = value? else { return None };
        self.state.constants.remembered_text(index).map(|text| text.to_string())
    }

    /// The value each of `fields`, a template's block, binds its param to, folded over `bindings`.
    fn fold_template_fields(&mut self, fields: &[crate::pom::BodyFieldInitializer], bindings: &Bindings) -> Result<Vec<(DeclarationId, ConstTree, BodyExpressionId)>, ConstFault> {
        self.state.constants.hold_template_lengths(fields, bindings);
        let mut folded = Vec::new();
        for field in fields {
            let PomResolution::Declaration(param) = field.resolution else { continue };
            let value = self.fold_param_value(field.value, bindings)?;
            self.state.constants.known_callable(param, value)?;
            folded.push((param, self.imported_tree(value), field.value));
        }
        Ok(folded)
    }
}

//! Template values: a param of module type holds a template `Name { params }` (§8.1.1, §8.4.4). The param is structural, so its value is a constant of the elaboration: the template
//! is folded to the module it names and the constants of its param block, interned, and the
//! param holds the template's number as a `Constant::Int`. Two equal templates are one number, so
//! they select one body variant (`structural.rs`); a placement through the param (`cell(c)`)
//! places the template's module with the template's values (`children.rs`).

use super::StructureLowering;
use super::callables::CallableValue;
use piperine_ir::{AggregateData, TypeConstant, ValueType};

use crate::elaboration::constants::{Bindings, ConstEval, ConstFault, ConstTree, GivenLength};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::instances::ConcreteValue;
use crate::refusal::forms::StructureForm;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution, BodyStatementKind, StructClass};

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
    /// The lengths the values of its block have, to compare with those its module declares where it is placed.
    pub(in crate::elaboration) fn lengths(&self) -> Vec<GivenLength> {
        self.written.iter().flat_map(|field| field.lengths.iter().cloned()).collect()
    }
}

/// What holds the elements of an array of templates.
enum TemplateItems {
    /// The expressions of the elements.
    Written(Vec<BodyExpressionId>),
    /// The param declared as the array: its elements are in the bindings.
    Param(DeclarationId),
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
    /// The number of `value`: the one it was given before, else the next.
    pub(in crate::elaboration) fn intern(&mut self, value: TemplateValue) -> TypeConstant {
        let same = |known: &InternedValue| matches!(known, InternedValue::Template(known) if known.module == value.module && known.arguments == value.arguments && known.fields.iter().map(|f| (f.0, &f.1)).eq(value.fields.iter().map(|f| (f.0, &f.1))));
        match self.values.iter().position(same) {
            Some(number) => TypeConstant::Integer(number as i128),
            None => self.add(InternedValue::Template(value)),
        }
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
        let mut constants = Vec::with_capacity(template.fields.len());
        for ((param, tree, expr), written) in template.fields.iter().zip(&template.written) {
            // the type the value has where it is written, unless it holds a parameter only the placement gives
            let held = written.value_type.clone().filter(|held| !held.has_param()).or_else(|| self.typed(*expr));
            let value = self.typed_field_constant(*expr, tree, held)?;
            constants.push((*param, value, *expr));
        }
        Ok(constants)
    }

    /// The tree `tree`, the value of the expression `expr` of a template's block, as a constant of the IR's arena. The value of a
    /// bare `T` bound to an `Option<T>` param is held as its `Some` (`fold_param_value`, `template_literal`), so it has that type.
    pub(in crate::elaboration) fn template_field_constant(&mut self, expr: BodyExpressionId, tree: &ConstTree) -> Result<TypeConstant, ConstFault> {
        let held = self.typed(expr);
        self.typed_field_constant(expr, tree, held)
    }

    /// [`template_field_constant`](Self::template_field_constant) of an expression of type `held`.
    fn typed_field_constant(&mut self, expr: BodyExpressionId, tree: &ConstTree, held: Option<crate::types::CheckedType>) -> Result<TypeConstant, ConstFault> {
        // an array of templates: the aggregate of the numbers of its elements (`fold_template_array`)
        if let Some(crate::types::CheckedType::Array(element, _)) = &held
            && matches!(**element, crate::types::CheckedType::Module(_))
        {
            return self.import_template_numbers(expr, tree);
        }
        let checked = match held {
            Some(held) if self.state.types.implicit_some(expr) => crate::types::CheckedType::optional(self.state.design, held),
            other => other,
        };
        let ty = checked.and_then(|ty| self.values().value_type(&ty));
        match (ty, tree) {
            (Some(ty), _) => self.values().import_tree(expr, tree, &ty),
            (None, ConstTree::Scalar(value)) => Ok(*value),
            (None, ConstTree::Composite { .. }) => Err(ConstFault::refused(expr, StructureForm::CompositeValueOfTypeThatHasNo)),
        }
    }

    /// The array of template numbers `tree` holds, as the aggregate `fold_template_array` makes.
    fn import_template_numbers(&mut self, expr: BodyExpressionId, tree: &ConstTree) -> Result<TypeConstant, ConstFault> {
        let ConstTree::Composite { parts, .. } = tree else { return Err(ConstFault::refused(expr, StructureForm::ArrayOfTemplatesThatIsNotArray)) };
        let mut numbers = Vec::with_capacity(parts.len());
        for part in parts {
            let ConstTree::Scalar(number) = part else { return Err(ConstFault::refused(expr, StructureForm::ArrayOfTemplatesInsideArrayOfTemplates)) };
            numbers.push(*number);
        }
        let ty = ValueType::Array(Box::new(ValueType::UnsignedInteger(32)), numbers.len() as u64);
        Ok(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ty, variant: None, parts: numbers })))
    }

    /// The template at `index` of the array of templates `array`, folded (`Constant::Int` of its number).
    fn fold_template_element(&mut self, expr: BodyExpressionId, array: BodyExpressionId, index: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let items = self.template_items(array, 0)?.ok_or_else(|| ConstFault::refused(expr, StructureForm::ArrayOfTemplatesThatIsNotWritten))?;
        let TypeConstant::Integer(at) = self.state.constants.value(index, bindings)? else { return Err(ConstFault::refused(expr, StructureForm::IndexThatIsNotInteger)) };
        let length = match &items {
            TemplateItems::Written(items) => items.len(),
            TemplateItems::Param(param) => self.template_array_length(*param).unwrap_or(0),
        };
        let at = usize::try_from(at).ok().filter(|at| *at < length).ok_or_else(|| ConstFault::Panic { expression: expr, what: format!("the element {at} of an array of {length} templates (§1 rule 11)") })?;
        match items {
            TemplateItems::Written(items) => self.fold_param_value(items[at], bindings),
            TemplateItems::Param(param) => self.template_numbers(expr, param, bindings).map(|numbers| numbers[at]),
        }
    }

    /// The number of the template each element of the array param `param` holds, as `bindings` binds it.
    fn template_numbers(&self, expr: BodyExpressionId, param: DeclarationId, bindings: &Bindings) -> Result<Vec<TypeConstant>, ConstFault> {
        let Some(held) = bindings.get(param) else { return Err(ConstFault::UnboundParam { expression: expr, param }) };
        let TypeConstant::Aggregate(id) = held else { return Err(ConstFault::refused(expr, StructureForm::ArrayOfTemplatesThatIsNotArray)) };
        Ok(self.state.builder.aggregate_at(id).parts.clone())
    }

    /// The array of templates `expr` folded: the aggregate of the numbers of its templates, a param's value as it is bound.
    fn fold_template_array(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        // a choice of arrays folds its condition, then the array of the arm it takes (§8.4.6)
        if let BodyExpressionKind::If { condition: cond, then, else_ } = self.state.design.expression_node(self.peel_parentheses(expr)).kind.clone() {
            let TypeConstant::Bool(taken) = self.state.constants.value(cond, bindings)? else { return Err(ConstFault::refused(expr, StructureForm::ConditionThatIsNotBool)) };
            let arm = if taken { then.statements.last().and_then(|last| match &self.state.design.statement_node(*last).kind { BodyStatementKind::Expression { expression: expr, semi: false } => Some(*expr), _ => None }) } else { else_ };
            let arm = arm.ok_or_else(|| ConstFault::refused(expr, StructureForm::ChoiceOfArraysOfTemplatesWithNo))?;
            return self.fold_template_array(arm, bindings);
        }
        let items = self.template_items(expr, 0)?.ok_or_else(|| ConstFault::refused(expr, StructureForm::ArrayOfTemplatesThatIsNotWritten))?;
        let numbers = match items {
            TemplateItems::Param(param) => return bindings.get(param).ok_or(ConstFault::UnboundParam { expression: expr, param }),
            TemplateItems::Written(items) => items.into_iter().map(|item| self.fold_param_value(item, bindings)).collect::<Result<Vec<_>, _>>()?,
        };
        let ty = ValueType::Array(Box::new(ValueType::UnsignedInteger(32)), numbers.len() as u64);
        Ok(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ty, variant: None, parts: numbers })))
    }

    /// What holds the elements of the array of templates `array`: an array written out, or held by a `let` or a `const`, else a `param`.
    /// `None` for any other expression; the fault `E0104` for `[T { .. }; N]` past the limit of Appendix C.2.1.
    fn template_items(&mut self, array: BodyExpressionId, depth: usize) -> Result<Option<TemplateItems>, ConstFault> {
        if depth > 64 {
            return Ok(None);
        }
        let array = self.peel_parentheses(array);
        Ok(match self.state.design.expression_node(array).kind.clone() {
            BodyExpressionKind::Array(items) => Some(TemplateItems::Written(items)),
            // `[T { .. }; N]`: `N` equal templates; the length is a const expression the checker leaves untyped (§3.8.3), so it folds
            // as an array length does (over the const arguments and the frame's params)
            BodyExpressionKind::ArrayRepeat { element: elem, len } => {
                let Some(count) = self.state.constants.integer(len) else { return Ok(None) };
                Some(TemplateItems::Written(vec![elem; ConstEval::array_count(array, count)?]))
            }
            BodyExpressionKind::Path(path) => match self.state.design.path_node(path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) => match self.state.design.declaration_data(decl).kind.clone() {
                    DeclarationKind::Binding(_) => {
                        let Some(value) = self.body_let_value(decl) else { return Ok(None) };
                        self.template_items(value, depth + 1)?
                    }
                    DeclarationKind::Const(data) => match data.value {
                        Some(value) => self.template_items(value, depth + 1)?,
                        None => None,
                    },
                    DeclarationKind::Param(_) => self.template_array_length(decl).map(|_| TemplateItems::Param(decl)),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        })
    }

    /// Whether `param` holds a template or an array of them: it fixes structure (§8.4.6).
    pub(super) fn is_template_param(&self, param: DeclarationId) -> bool {
        self.is_module_param(param) || self.template_array_length(param).is_some()
    }

    /// The value `expr` gives a param: a template folded and interned (`Constant::Int` of its
    /// number), any other expression as `ConstEval::value` folds it over `bindings`.
    pub(in crate::elaboration) fn fold_param_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        // one element of an array of templates: the array's items, the index folded over `bindings` (§8.4.1, GAPS L88)
        if let BodyExpressionKind::Index { expression: array, index } = self.state.design.expression_node(expr).kind.clone()
            && self.typed(expr).is_some_and(|ty| matches!(ty, crate::types::CheckedType::Module(_)))
        {
            return self.fold_template_element(expr, array, index, bindings);
        }
        let BodyExpressionKind::Struct { fields: written, class: StructClass::Template(module), .. } = self.state.design.expression_node(expr).kind.clone() else {
            // a closure or a function: the number of the function value it is (`callables.rs`)
            if matches!(self.typed(expr), Some(crate::types::CheckedType::Fn(..))) {
                return self.state.constants.callable_value(expr, bindings);
            }
            // an array of templates: the numbers of its elements (a param declared `[Cell; 2]`)
            if let Some(crate::types::CheckedType::Array(element, _)) = self.typed(expr)
                && matches!(*element, crate::types::CheckedType::Module(_))
            {
                return self.fold_template_array(expr, bindings);
            }
            // a `str` is the index of its text in the design's table
            if matches!(self.typed(expr), Some(crate::types::CheckedType::Str)) {
                let (_, text) = self.state.constants.text_of_expression(expr, bindings)?;
                return Ok(self.intern_text(&text));
            }
            // a value of `T` bound to a param of `Option<T>` is `Some` of it (§3.2.3)
            if self.state.types.implicit_some(expr) {
                return self.values().implicit_some_constant(expr, bindings);
            }
            // a composite folds to a constant of the IR's arena (`consts/imported.rs`)
            if self.typed(expr).is_some_and(|ty| ty.is_composite() || matches!(ty, crate::types::CheckedType::Enum(_))) {
                return self.values().composite_constant(expr, bindings);
            }
            return self.state.constants.value(expr, bindings);
        };
        // `Alias { .. }`: the chain's bindings, then the fields written (§8.6.9)
        let fields = self.state.design.fields_through_alias(self.state.design.alias_named_by(expr), &written);
        let arguments = self.state.constants.template_arguments(expr, bindings)?;
        // the values of the block are typed under the template's arguments (`points: [(f64, f64); N]` of
        // `piecewise_linear::<3> { .. }` is an array of 3, §8.4.3), and under the substitution they are written in
        let mut substitution = self.state.constants.substitution().clone();
        for (parameter, value) in self.instance_substitution(module, &arguments).entries() {
            substitution.bind(parameter, value.clone());
        }
        let outer = self.elaboration.state.constants.set_substitution(substitution);
        let folded = self.fold_template_fields(&fields, bindings);
        let values: Vec<BodyExpressionId> = folded.iter().flatten().map(|(_, _, value)| *value).collect();
        let written = self.state.constants.written_fields(&values, bindings);
        self.elaboration.state.constants.set_substitution(outer);
        Ok(self.state.constants.intern_template(TemplateValue { module, arguments, fields: folded?, written }))
    }

    /// The constant a param holds for `text`: its index in the design's table, which the constant evaluator remembers so a
    /// read of the param is the text again.
    fn intern_text(&mut self, text: &str) -> TypeConstant {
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

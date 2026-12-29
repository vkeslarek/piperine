//! An instantiation of a generic function made concrete (part I §3.8): the arguments the checker recorded for a call, folded under the substitution of the
//! instance the call sits in, the obligations the definition deferred discharged for them, and the
//! instance named in the turbofish spelling of D8 (`clamp::<u8>`). A false `where` is `E0127`, two
//! array lengths that differ are `E0180`, and a const expression that does not fold is `E0104`, each
//! naming the item and its arguments.

use super::FunctionLowering;

use piperine_ir::TypeConstant;

use crate::elaboration::constants::Bindings;
use crate::evaluation::{ConstPosition, Evaluator};
use crate::elaboration::elaborator::Elaboration;
use crate::pom::{DeclarationId, DeclarationKind, DesignDiagnostic, BodyExpressionId, FileId, GenericParamData};
use crate::types::{ConstTerm, EvaluatedInstance, FoldValues, GenericSignature, GenericValue, Length, LengthMeasure, LengthMeeting, Obligation, CheckedType, RangeLength};
use crate::msl::{Diagnostic, Span};

/// One argument of an instance, with nothing left to fold.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) enum ConcreteValue {
    /// A type, with no parameter in it.
    Type(CheckedType),
    /// An integer const argument.
    Const(i128),
    /// A `bool` const argument.
    Bool(bool),
    /// A function named for an `Fn` bound.
    Function(DeclarationId),
    /// A closure written for an `Fn` bound.
    Closure(BodyExpressionId),
}

impl ConcreteValue {
    /// The generic argument `argument` as a concrete one; `None` for a const that is still a parameter.
    pub(in crate::elaboration) fn of(argument: &GenericValue) -> Option<ConcreteValue> {
        match argument {
            GenericValue::Type(ty) => Some(ConcreteValue::Type(ty.clone())),
            GenericValue::Const(ConstTerm::Value(value)) => Some(ConcreteValue::Const(*value)),
            GenericValue::Const(ConstTerm::Bool(value)) => Some(ConcreteValue::Bool(*value)),
            GenericValue::Const(_) => None,
            GenericValue::Function(function) => Some(ConcreteValue::Function(*function)),
            GenericValue::Closure(closure) => Some(ConcreteValue::Closure(*closure)),
        }
    }

    /// The argument as the generic argument it is.
    pub(in crate::elaboration) fn generic_value(&self) -> GenericValue {
        match self {
            ConcreteValue::Type(ty) => GenericValue::Type(ty.clone()),
            ConcreteValue::Const(value) => GenericValue::Const(ConstTerm::Value(*value)),
            ConcreteValue::Bool(value) => GenericValue::Const(ConstTerm::Bool(*value)),
            ConcreteValue::Function(function) => GenericValue::Function(*function),
            ConcreteValue::Closure(closure) => GenericValue::Closure(*closure),
        }
    }
}

/// A generic function and the concrete argument of each of its parameters: what one IR function is
/// made for (§3.8.10).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) struct FunctionInstance {
    /// The generic function.
    pub(in crate::elaboration) item: DeclarationId,
    /// The arguments, in the order of its parameters.
    pub(in crate::elaboration) arguments: Vec<ConcreteValue>,
}

impl FunctionInstance {
    /// The name of the instance in the turbofish spelling, `clamp::<u8>` (D8).
    pub(in crate::elaboration) fn name(&self, elaboration: &Elaboration<'_, '_>) -> String {
        let item = elaboration.impl_qualified_name(self.item);
        format!("{item}::<{}>", self.argument_names(elaboration).join(", "))
    }

    /// The name of the generic item without its arguments, `clamp`.
    pub(in crate::elaboration) fn item_name(&self, elaboration: &Elaboration<'_, '_>) -> String {
        elaboration.impl_qualified_name(self.item)
    }

    /// Each argument as the source spells it: a type as written, by the path of each declaration in it, a number, a function by its IR name, a closure by
    /// its item and its place in it, `closure$scaled$0`.
    pub(in crate::elaboration) fn argument_names(&self, elaboration: &Elaboration<'_, '_>) -> Vec<String> {
        let design = elaboration.state.design;
        self.arguments
            .iter()
            .map(|argument| match argument {
                ConcreteValue::Type(ty) => ty.path_name(design),
                ConcreteValue::Const(value) => value.to_string(),
                ConcreteValue::Bool(value) => value.to_string(),
                ConcreteValue::Function(function) => elaboration.impl_qualified_name(*function),
                ConcreteValue::Closure(closure) => elaboration.closure_name(*closure),
            })
            .collect()
    }
}

impl FunctionLowering<'_, '_, '_> {
    /// The instance the call `call` makes, from the instantiation the checker recorded folded under the
    /// substitution of the instance being lowered, with its obligations discharged. `None` after a diagnostic.
    pub(in crate::elaboration) fn concrete_instance(&mut self, call: BodyExpressionId) -> Option<FunctionInstance> {
        let recorded = self.state.types.instantiation(call)?.clone();
        let (file, span) = (self.state.design.declaration_data(self.state.design.expression_node(call).owner).file, self.state.design.expression_node(call).span);
        let mut arguments = Vec::new();
        for value in &recorded.arguments {
            arguments.push(self.fold_argument(value, file, span)?);
        }
        // an item read through a template has its type here, not where the call is checked (§8.4.8)
        let given: Vec<GenericValue> = arguments.iter().map(ConcreteValue::generic_value).collect();
        if let Some((_, message)) = GenericSignature::of(self.state.design, recorded.item).refused_constant(&given) {
            self.report(file, Diagnostic::new("E0180", message, span, "a const argument of another type"));
            return None;
        }
        let instance = FunctionInstance { item: recorded.item, arguments };
        let bindings = self.instance_bindings(&instance);
        self.discharge(&instance, &bindings)?;
        Some(instance)
    }

    /// The argument `value` with the enclosing instance's substitution applied and every const folded.
    pub(in crate::elaboration) fn concrete_argument(&mut self, value: &GenericValue, file: FileId, span: Span) -> Option<ConcreteValue> {
        self.fold_argument(value, file, span)
    }

    /// The argument `value`, folded under the substitution.
    fn fold_argument(&mut self, value: &GenericValue, file: FileId, span: Span) -> Option<ConcreteValue> {
        match value {
            // a closure or a function the instance was given for its own parameter, passed on (`Inner(a) { f: f }`)
            GenericValue::Type(CheckedType::Param(parameter)) if let Some(held @ (GenericValue::Function(_) | GenericValue::Closure(_))) = self.state.constants.substitution().get(*parameter).cloned() => self.fold_argument(&held, file, span),
            GenericValue::Type(ty) => {
                let ty = self.state.constants.substitution().apply(ty);
                if ty.has_param() {
                    self.internal_error("a generic argument that the substitution of the instance leaves a parameter");
                    return None;
                }
                Some(ConcreteValue::Type(ty))
            }
            GenericValue::Const(term) => self.fold_term(term, file, span),
            GenericValue::Function(function) => Some(ConcreteValue::Function(*function)),
            GenericValue::Closure(closure) => Some(ConcreteValue::Closure(*closure)),
        }
    }

    /// A const argument as a value: a number, a `bool`, a const parameter of the enclosing instance or an
    /// expression over them.
    fn fold_term(&mut self, term: &ConstTerm, file: FileId, span: Span) -> Option<ConcreteValue> {
        match self.state.constants.substitution().apply_term(term) {
            ConstTerm::Value(value) => Some(ConcreteValue::Const(value)),
            ConstTerm::Bool(value) => Some(ConcreteValue::Bool(value)),
            ConstTerm::Expression(expr) if RangeLength::of(self.state.design, expr).is_none() => {
                let bindings = self.enclosing_bindings();
                match ConstPosition::ConstArgument.evaluate_here(&mut Evaluator::over(&mut self.elaboration.state.constants), expr, &bindings).map(|known| known.scalar()) {
                    Ok(Some(TypeConstant::Integer(value))) => Some(ConcreteValue::Const(value)),
                    Ok(Some(TypeConstant::Bool(value))) => Some(ConcreteValue::Bool(value)),
                    Ok(_) => {
                        self.report(file, Diagnostic::new("E0180", "a const argument is an integer or a `bool`, and this one is neither (§3.8.3)".to_string(), span, "not a const argument"));
                        None
                    }
                    Err(fault) => {
                        self.const_fault(&fault, "a generic argument");
                        None
                    }
                }
            }
            given @ (ConstTerm::Expression(_) | ConstTerm::Given(_) | ConstTerm::Placed(_) | ConstTerm::Width(_)) => {
                let folded = self.number_of(&given, &self.enclosing_values());
                if folded.is_none() {
                    self.report(file, Diagnostic::new("E0104", "a const argument does not fold: it is negative, divides by zero or panics for these arguments".to_string(), span, "panics"));
                }
                folded.map(ConcreteValue::Const)
            }
            // a float literal's width is settled by the check, so one left open is a term no instance gives
            ConstTerm::Param(_) | ConstTerm::Inferred(_) => {
                self.internal_error("a const argument that the substitution of the instance leaves a parameter");
                None
            }
        }
    }

    /// The const parameters of the instance being lowered bound to their values, with the key params of the body being lowered: an
    /// argument `{ count }` reads the value the body was lowered for.
    fn enclosing_bindings(&self) -> Bindings {
        let mut bindings = self.state.structure.body_keys.clone();
        for (parameter, value) in self.state.constants.substitution().entries() {
            match value {
                GenericValue::Const(ConstTerm::Value(number)) => bindings.bind(parameter, TypeConstant::Integer(*number)),
                GenericValue::Const(ConstTerm::Bool(flag)) => bindings.bind(parameter, TypeConstant::Bool(*flag)),
                _ => {}
            }
        }
        bindings
    }

    /// The integer const arguments of the instance being lowered by parameter, and the key params of the body being lowered: what an
    /// expression read from another generic item folds over, once it is given its arguments.
    pub(super) fn enclosing_values(&self) -> FoldValues {
        let mut values = FoldValues::default();
        for (parameter, value) in self.state.constants.substitution().entries() {
            if let GenericValue::Const(ConstTerm::Value(number)) = value {
                u128::try_from(*number).into_iter().for_each(|number| values.bind_number(parameter, number));
            }
        }
        values.bind_params(&self.state.structure.body_keys);
        values
    }

    /// What each parameter of the substitution stands for: a const argument its integer, a type argument itself with its level
    /// count.
    pub(super) fn substituted_values(&self) -> FoldValues {
        let mut values = FoldValues::default();
        for (parameter, value) in self.state.constants.substitution().entries() {
            match value {
                GenericValue::Const(ConstTerm::Value(number)) => u128::try_from(*number).into_iter().for_each(|number| values.bind_number(parameter, number)),
                GenericValue::Type(ty) => values.bind_type(parameter, ty.clone(), self.level_count(ty)),
                _ => {}
            }
        }
        values
    }

    /// The integer const arguments of `instance` by parameter, and each type argument with its level count: what an array
    /// length folds over.
    pub(super) fn instance_values(&self, instance: &FunctionInstance) -> FoldValues {
        let signature = GenericSignature::of(self.state.design, instance.item);
        let mut values = FoldValues::default();
        for (parameter, argument) in signature.parameters().iter().zip(&instance.arguments) {
            match argument {
                ConcreteValue::Const(value) => u128::try_from(*value).into_iter().for_each(|value| values.bind_number(parameter.declaration, value)),
                // a length reads the constants of a type argument, its level count among them (`T::WIDTH`, §2)
                ConcreteValue::Type(ty) => values.bind_type(parameter.declaration, ty.clone(), self.level_count(ty)),
                _ => {}
            }
        }
        values
    }

    /// The const parameters of `instance`'s function bound to its const arguments.
    pub(in crate::elaboration) fn instance_bindings(&self, instance: &FunctionInstance) -> Bindings {
        let mut bindings = Bindings::new();
        let signature = GenericSignature::of(self.state.design, instance.item);
        for (parameter, argument) in signature.parameters().iter().zip(&instance.arguments) {
            if !matches!(self.state.design.declaration_data(parameter.declaration).kind, DeclarationKind::GenericParam(GenericParamData::Const { .. })) {
                continue;
            }
            match argument {
                ConcreteValue::Const(value) => bindings.bind(parameter.declaration, TypeConstant::Integer(*value)),
                ConcreteValue::Bool(flag) => bindings.bind(parameter.declaration, TypeConstant::Bool(*flag)),
                _ => {}
            }
        }
        bindings
    }

    /// Discharges what the definition of `instance`'s function deferred (Q1 (c)): the `where`, the pairs of
    /// array lengths and the const expressions, for these arguments. `None` after a diagnostic.
    pub(in crate::elaboration) fn discharge(&mut self, instance: &FunctionInstance, bindings: &Bindings) -> Option<()> {
        // the `where` reads the instance's own type arguments (`A::WIDTH == B::WIDTH`)
        let outer = self.elaboration.state.constants.set_substitution(self.instance_substitution(instance.item, &instance.arguments));
        let name = instance.name(self);
        // the substitution knows the parameters of the `impl` or the trait around the function as well as its own
        let mut values = self.instance_values(instance);
        values.extend(self.substituted_values());
        let discharged = self.discharge_under_substitution((instance.item, name.as_str()), &values, bindings);
        self.state.constants.set_substitution(outer);
        discharged
    }

    /// Discharges what the definition of a function deferred for an instance of it the evaluator ran.
    pub(in crate::elaboration) fn discharge_evaluated(&mut self, instance: EvaluatedInstance) {
        let EvaluatedInstance { function, substitution } = instance;
        let mut bindings = Bindings::new();
        let mut arguments = Vec::new();
        // a method takes the parameters of its `impl`, then its own (§3.8.5)
        let owner = self.state.design.declaration_data(function).parent.map(|owner| GenericSignature::of(self.state.design, owner));
        let own = GenericSignature::of(self.state.design, function);
        for parameter in owner.iter().flat_map(GenericSignature::parameters).chain(own.parameters()) {
            let argument = substitution.get(parameter.declaration).and_then(ConcreteValue::of);
            match argument {
                Some(ConcreteValue::Const(value)) => bindings.bind(parameter.declaration, TypeConstant::Integer(value)),
                Some(ConcreteValue::Bool(flag)) => bindings.bind(parameter.declaration, TypeConstant::Bool(flag)),
                _ => {}
            }
            arguments.extend(argument);
        }
        let name = FunctionInstance { item: function, arguments }.name(self);
        let outer = self.elaboration.state.constants.set_substitution(substitution);
        let values = self.substituted_values();
        self.discharge_under_substitution((function, name.as_str()), &values, &bindings);
        self.state.constants.set_substitution(outer);
    }

    /// [`FunctionLowering::discharge`] of the instance of `item` called `name`, whose substitution is set and whose parameters have
    /// `values`.
    fn discharge_under_substitution(&mut self, (item, name): (DeclarationId, &str), values: &FoldValues, bindings: &Bindings) -> Option<()> {
        let mut holds = true;
        for obligation in self.state.types.obligations(item).to_vec() {
            match obligation {
                Obligation::Where { item, condition } => match ConstPosition::FunctionWhere.evaluate_here(&mut Evaluator::over(&mut self.elaboration.state.constants), condition, bindings).map(|known| known.scalar()) {
                    Ok(Some(TypeConstant::Bool(true))) => {}
                    Ok(Some(TypeConstant::Bool(false))) => {
                        let data = self.state.design.declaration_data(item);
                        let span = self.state.design.expression_node(condition).span;
                        self.report(data.file, Diagnostic::new("E0127", format!("the `where` of `{name}` is false for these arguments (§3 rule 8)"), span, "a `where` that is false"));
                        holds = false;
                    }
                    Ok(_) => {}
                    Err(fault) => {
                        self.const_fault(&fault, &format!("the `where` of `{name}`"));
                        holds = false;
                    }
                },
                Obligation::SameLength { .. } | Obligation::Constant { .. } => {
                    if let Some((file, fault)) = self.length_fault(name, &obligation, values) {
                        self.report(file, fault);
                        holds = false;
                    }
                }
            }
        }
        holds.then_some(())
    }

    /// `values` with the const params of the callee or the placed module added, from what the call or the placement gives them
    /// (`under`) read over the instance's own `values` (`Obligation::SameLength`).
    pub(super) fn values_under(&self, under: &[(DeclarationId, ConstTerm)], values: &FoldValues) -> FoldValues {
        let mut merged = values.clone();
        for (parameter, term) in under {
            let value = match term {
                ConstTerm::Value(value) => u128::try_from(*value).ok(),
                ConstTerm::Param(own) => values.number(*own),
                ConstTerm::Expression(expr) => self.state.types.fold_with(*expr, values.clone()),
                ConstTerm::Given(_) | ConstTerm::Placed(_) => self.number_of(term, values).and_then(|value| u128::try_from(value).ok()),
                _ => None,
            };
            if let Some(value) = value {
                merged.bind_number(*parameter, value);
            }
        }
        merged
    }

    /// The integer the const term `term` is when the parameters of the instance have `values`, a type parameter its level count.
    /// An expression read from another generic item folds over the arguments it is given, each read over `values`.
    fn number_of(&self, term: &ConstTerm, values: &FoldValues) -> Option<i128> {
        match term {
            ConstTerm::Value(number) => Some(*number),
            ConstTerm::Param(parameter) => values.number(*parameter).and_then(|number| i128::try_from(number).ok()),
            ConstTerm::Width(ty) => match &**ty {
                CheckedType::Param(parameter) if let Some(levels) = values.number(*parameter) => i128::try_from(levels).ok(),
                open => {
                    let given = values.substitution().instantiate(&self.state.types, open);
                    let closed = self.state.constants.substitution().instantiate(&self.state.types, &given);
                    if closed.has_param() { None } else { self.level_count(&closed).map(i128::from) }
                }
            },
            ConstTerm::Expression(expression) => self.state.types.fold_with(*expression, values.clone()).and_then(|number| i128::try_from(number).ok()),
            ConstTerm::Given(given) => {
                let given_type = |ty: &CheckedType| {
                    let ty = self.state.constants.substitution().apply(ty);
                    let levels = self.level_count(&ty);
                    (ty, levels)
                };
                let arguments = given.values(&|argument| self.number_of(argument, values), &given_type);
                self.state.types.fold_with(given.expression(), arguments).and_then(|number| i128::try_from(number).ok())
            }
            // the body that reads a length through an instance knows it, whatever the parameters have
            ConstTerm::Placed(_) => self.state.constants.number_of(term),
            ConstTerm::Bool(_) | ConstTerm::Inferred(_) => None,
        }
    }

    /// Why the lengths `obligation` compares, or the const expression it folds, do not hold in `name` when its parameters have
    /// `values`: `E0180` for two lengths that differ, `E0104` for one that does not fold.
    pub(super) fn length_fault(&mut self, name: &str, obligation: &Obligation, values: &FoldValues) -> Option<(FileId, Diagnostic)> {
        match obligation {
            Obligation::Where { .. } => None,
            Obligation::SameLength { file, span, expected, found, under, meeting, measure } => {
                if [expected, found].into_iter().any(|length| self.is_length_given_what_does_not_fold(length, values)) {
                    let message = format!("{} in `{name}` does not fold: it is negative, divides by zero or panics for these arguments", Self::named(*measure));
                    return Some((*file, Diagnostic::new("E0104", message, *span, "panics")));
                }
                // a length given its arguments reads them in the definition, whatever the callee's params stand for
                let wanted = match expected {
                    Length::Generic(ConstTerm::Given(_)) => self.length_value(expected, values),
                    _ => self.length_value(expected, &self.values_under(under, values)),
                };
                let given = self.length_value(found, values);
                let (wanted, given) = self.compared((name, *measure), (*file, *span), (expected, wanted), (found, given))?;
                (wanted != given).then(|| (*file, Self::lengths_differ_in((*meeting, *measure), name, (wanted, given), *span)))
            }
            Obligation::Constant { expression, file, span, under } => {
                let value = self.state.types.fold_with(*expression, self.values_under(under, values));
                Self::constant_fault(name, (*file, *span), value)
            }
        }
    }

    /// `E0104` at `span` for `value`, what a const expression of `name` that is a length or a width folds to, when it has none or one
    /// past the limit.
    pub(super) fn constant_fault(name: &str, (file, span): (FileId, Span), value: Option<u128>) -> Option<(FileId, Diagnostic)> {
        let message = match value {
            // `N - 1` wraps to one past the limit where `N` is 0 (§1 rule 6, Appendix C.2.1)
            Some(value) if value > u128::from(Length::LIMIT) => format!("a length or a width of `{name}` is {value} for these arguments, past the limit of 2^32 (Appendix C.2.1)"),
            Some(_) => return None,
            None => format!("a const expression of `{name}` does not fold: it is negative, divides by zero or panics for these arguments"),
        };
        Some((file, Diagnostic::new("E0104", message, span, "panics")))
    }

    /// The two values a comparison of lengths or widths met at `span` in `name` reads, `expected` and `found`, each with the value it
    /// has. One with no value, or a width past what one may be, is kept: it refuses the run when nothing else says why.
    pub(super) fn compared(&mut self, (name, measure): (&str, LengthMeasure), (file, span): (FileId, Span), expected: (&Length, Option<i128>), found: (&Length, Option<i128>)) -> Option<(i128, i128)> {
        let is_one = |value: &i128| measure == LengthMeasure::Elements || *value <= i128::from(Length::LIMIT);
        let (wanted, given) = (expected.1.filter(is_one), found.1.filter(is_one));
        if let (Some(wanted), Some(given)) = (wanted, given) {
            return Some((wanted, given));
        }
        let open = if wanted.is_none() { expected.0 } else { found.0 };
        let open = open.name(self.state.design);
        let message = format!("{} in `{name}` has no value to compare: `{open}` does not fold for these arguments", Self::named(measure));
        self.state.open_comparisons.push(DesignDiagnostic { file, diagnostic: Diagnostic::new("E0104", message, span, "compared with no value") });
        None
    }

    /// What a message calls a const term of a type, for what it counts.
    fn named(measure: LengthMeasure) -> &'static str {
        match measure {
            LengthMeasure::Elements => "an array length",
            LengthMeasure::Bits => "a width",
        }
    }

    /// The diagnostic of an array of `given` elements, or a number of `given` bits, where `name` wants one of `wanted`, by the rule of
    /// their `meeting`.
    pub(super) fn lengths_differ_in((meeting, measure): (LengthMeeting, LengthMeasure), name: &str, (wanted, given): (i128, i128), span: Span) -> Diagnostic {
        match meeting {
            LengthMeeting::Value => Self::lengths_differ(measure, name, (wanted, given), span),
            LengthMeeting::Connection => {
                let counted = match measure {
                    LengthMeasure::Elements => "a length or a const argument",
                    LengthMeasure::Bits => "a width",
                };
                let message = format!("a carrier of another type is connected to a port in `{name}`: the port has {counted} of {wanted} where the carrier has {given} (§6.1.3, §8.1.10)");
                Diagnostic::new("E0251", message, span, "carrier of another type")
            }
            LengthMeeting::InitialValue if measure == LengthMeasure::Bits => Diagnostic::new("E0210", format!("an initial value of {given} bits for a carrier of {wanted} bits: the widths differ (§5.1.5)"), span, "another width"),
            LengthMeeting::InitialValue => Diagnostic::new("E0210", format!("an initial value of [{given}] for an array of [{wanted}]: the lengths differ (§5.1.5)"), span, "another length"),
        }
    }

    /// `E0180` for an array of `given` elements, or a number of `given` bits, where `name` wants one of `wanted`.
    pub(super) fn lengths_differ(measure: LengthMeasure, name: &str, (wanted, given): (i128, i128), span: Span) -> Diagnostic {
        let wanted = match measure {
            LengthMeasure::Elements => format!("an array of {wanted} elements"),
            LengthMeasure::Bits => format!("a number of {wanted} bits"),
        };
        Diagnostic::new("E0180", format!("mismatched types in `{name}`: {wanted} is expected, found one of {given}"), span, Self::label_of(measure))
    }

    /// Whether `length` was read from another generic item and has no value for what it is given: no other length can equal it.
    /// One given a param of a module has its value in the body lowered for that param, not here.
    fn is_length_given_what_does_not_fold(&self, length: &Length, values: &FoldValues) -> bool {
        let Length::Generic(term @ ConstTerm::Given(given)) = length else { return false };
        self.number_of(term, values).is_none() && !given.reads_module_param(self.state.design)
    }

    /// The number of elements `length` stands for when the const parameters have `values`, a type parameter its level count (§2) and a
    /// `bool` 0 or 1; `None` when it does not fold.
    pub(super) fn length_value(&self, length: &Length, values: &FoldValues) -> Option<i128> {
        match length {
            Length::Fixed(count) => Some(i128::from(*count)),
            Length::Generic(ConstTerm::Bool(flag)) => Some(i128::from(*flag)),
            Length::Generic(term) => self.number_of(term, values),
        }
    }
}

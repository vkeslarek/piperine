//! Inference of the generic arguments of a call (part I §3.8.5, §3.8.7, §1.4.4): the
//! arguments written with `::<..>` first, then unification of each parameter's type with the type
//! of its argument and of the result with the type the call is expected to have, a const argument
//! from the length of an array argument, then the defaults. A parameter left open is `E0181`
//! naming it. The call is then typed by the signature with the arguments substituted.

use std::collections::BTreeSet;

use crate::msl::Span;
use crate::pom::{BodyArgument, BodyFieldInitializer, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, GenericArgumentNode, GenericArgumentsNode, LanguageItem, PomResolution, BodyTypeKind};

use super::GenericsSolver;
use super::bounds::BoundCheck;
use super::generics::{GenericBound, GenericParameter, GenericSignature, ParameterKind};
use crate::types::{Capture, ConstTerm, GenericValue, Instantiation, Length, Nominal, Substitution, CheckedType};
use crate::types::value::call::CallParameters;
use crate::types::value::waiting::WaitingForm;
use crate::types::value::tables::LiftAlternatives;

/// What a call of a generic function has learnt about its parameters so far.
pub(in crate::types) struct Inference<'s> {
    /// The parameters of the function, in order.
    signature: &'s GenericSignature,
    /// The arguments found, by parameter.
    found: Substitution,
    /// The parameters that only the type the position expects of the call gave an argument.
    required: Vec<DeclarationId>,
    /// A call at a `Lift` position (§3.2.3), learnt once the arguments have spoken (`settle_deferred`).
    deferred: Option<DeferredCall>,
}

/// What a call of a generic item gives the one check of its bounds (`GenericsSolver::call_bounds_hold`): the signature the
/// bounds are read from and the item a refusal names, under `outer` (the `impl` around a method); the receiver, where the call has one, as
/// found and as the item's self type declares it; the parameters after the receiver and the arguments passed for them; the
/// substitution the call learned; the place of the call. Every call form (a function, a method with its own parameters,
/// a method of a generic `impl`) is checked through it, so each runs the same steps in the same order.
pub(in crate::types) struct BoundedCall<'a> {
    /// The signature whose bounds are checked: the function's, the method's or the `impl`'s.
    pub(in crate::types) signature: &'a GenericSignature,
    /// The item a refusal names: the function or the method called.
    pub(in crate::types) item: DeclarationId,
    /// The arguments of an `impl` around the item, under which its bounds are read.
    pub(in crate::types) outer: &'a Substitution,
    /// The receiver as found and the self type the item declares for it; `None` for a call with no receiver.
    pub(in crate::types) receiver: Option<(&'a CheckedType, &'a CheckedType)>,
    /// The parameters after the receiver, as declared.
    pub(in crate::types) params: &'a [CheckedType],
    /// The arguments passed for `params`, aligned with them.
    pub(in crate::types) arguments: &'a [BodyArgument],
    /// The arguments the call gives the item's parameters.
    pub(in crate::types) substitution: &'a Substitution,
    /// The file and span of the call.
    pub(in crate::types) at: (FileId, Span),
}

/// A call of a generic function at a `Lift` position (§3.2.3): what it leaves open is learnt from the types the position may
/// take once its arguments have spoken.
pub(in crate::types) struct DeferredCall {
    /// The call.
    pub(in crate::types) call: BodyExpressionId,
    /// The callee's result type.
    pub(in crate::types) result: CheckedType,
    /// The types the position may take: the parameter's own, when it gives the call one, then those `Lift` impls accept.
    pub(in crate::types) alternatives: LiftAlternatives,
}

/// The `Lift` impls that two or more types of a position accept a deferred call as: `count` of them, at `call` (`E0181`).
pub(in crate::types) struct AmbiguousCall {
    /// The call.
    pub(in crate::types) call: BodyExpressionId,
    /// How many types of the position the call fits.
    pub(in crate::types) count: usize,
    /// The `Lift` impls, by index, whose accepted type the call fits.
    pub(in crate::types) impls: std::collections::BTreeSet<usize>,
}

impl<'s> Inference<'s> {
    /// An inference with nothing known.
    pub(in crate::types) fn new(signature: &'s GenericSignature) -> Self {
        Inference { signature, found: Substitution::new(), required: Vec::new(), deferred: None }
    }

    /// Learns from the type `expected` of the position the result `result` of the call meets (`required`).
    fn require(&mut self, result: &CheckedType, expected: &CheckedType) {
        let open: Vec<DeclarationId> = self.open().iter().map(|parameter| parameter.declaration).collect();
        self.unify(result, expected);
        self.required.extend(open.into_iter().filter(|parameter| self.found.get(*parameter).is_some()));
    }

    /// This inference as it is without what the position alone gave: what the arguments are then learnt into on their own.
    fn without_the_position(&self) -> Inference<'s> {
        let mut found = Substitution::new();
        for (parameter, value) in self.found.entries().filter(|(parameter, _)| !self.required.contains(parameter)) {
            found.bind(parameter, value.clone());
        }
        Inference { signature: self.signature, found, required: Vec::new(), deferred: None }
    }

    /// `declared` once what is still open in it is learnt from `given`, which teaches this inference nothing.
    fn met_by(&self, declared: &CheckedType, given: &CheckedType) -> CheckedType {
        let mut met = Inference { signature: self.signature, found: self.found.clone(), required: Vec::new(), deferred: None };
        met.unify(declared, given);
        met.found.apply(declared)
    }

    /// Keeps the call, its `result` and the types its `Lift` position may take, to be learnt after the arguments.
    pub(super) fn defer(&mut self, deferred: DeferredCall) {
        self.deferred = Some(deferred);
    }

    /// Learns what a call at a `Lift` position (§3.2.3) leaves open from the types the position may take that agree with what
    /// its arguments gave its result and with which the arguments still fit (`arguments_fit`, given what would be found): the
    /// parameter's own type when it fits; else the one type a `Lift` impl accepts that fits, and two that fit and teach
    /// different things are ambiguous (the first is learnt, and the call is `E0181`). When the arguments fit none, the first
    /// that agrees is learnt, so an argument that fits no type of the position is judged where it is (`E0180`); a type that
    /// agrees with none teaches nothing, and the position then judges the call's type.
    pub(in crate::types) fn settle_deferred(&mut self, arguments_fit: &mut dyn FnMut(&Substitution) -> bool) -> Option<AmbiguousCall> {
        let DeferredCall { call, result, alternatives } = self.deferred.take()?;
        let before = self.found.clone();
        let mut agreeing = None;
        let mut fitting: Vec<Substitution> = Vec::new();
        let mut impls = std::collections::BTreeSet::new();
        let own = alternatives.own.iter().map(|own| (None, own));
        for (index, alternative) in own.chain(alternatives.accepted.iter().map(|(index, ty)| (Some(*index), ty))) {
            if !self.agrees(&result, alternative) {
                continue;
            }
            self.unify(&result, alternative);
            let fits = arguments_fit(&self.found);
            if fits && index.is_none() {
                return None;
            }
            if fits {
                impls.extend(index);
            }
            if fits && !fitting.contains(&self.found) {
                fitting.push(self.found.clone());
            }
            agreeing = agreeing.or_else(|| Some(self.found.clone()));
            self.found = before.clone();
        }
        let count = fitting.len();
        match fitting.into_iter().next().or(agreeing) {
            Some(first) => self.found = first,
            None => return None,
        }
        (count > 1).then_some(AmbiguousCall { call, count, impls })
    }

    /// Whether `declared`, with what is found so far, can be `given`: an open parameter can be anything, the rest of the
    /// two meet part by part.
    pub(super) fn agrees(&self, declared: &CheckedType, given: &CheckedType) -> bool {
        match (declared, given) {
            (CheckedType::Param(parameter), _) if self.owns(*parameter) => match self.found.get(*parameter) {
                Some(GenericValue::Type(found)) => given.fits(found) && found.fits(given),
                _ => true,
            },
            (CheckedType::Array(declared, _), CheckedType::Array(given, _)) => self.agrees(declared, given),
            (CheckedType::Carrier { nature, value: declared }, CheckedType::Carrier { nature: given_nature, value: given }) => (nature == given_nature || self.owns(*nature)) && self.agrees(declared, given),
            (CheckedType::Tuple(declared), CheckedType::Tuple(given)) => declared.len() == given.len() && declared.iter().zip(given).all(|(declared, given)| self.agrees(declared, given)),
            (CheckedType::Struct(declared), CheckedType::Struct(given)) | (CheckedType::Enum(declared), CheckedType::Enum(given)) => {
                declared.declaration == given.declaration
                    && declared.arguments.iter().zip(&given.arguments).all(|pair| match pair {
                        (GenericValue::Type(declared), GenericValue::Type(given)) => self.agrees(declared, given),
                        _ => true,
                    })
            }
            // `Int<N>` can be any signed integer type and never an unsigned one, a float or a `bool`; `Float<N>` any float type,
            // never an integer, an unsuffixed integer literal included (§1.4.3), or a `bool`
            (CheckedType::GenericInteger { signed, .. }, given) => match given {
                CheckedType::Integer(_) => *signed,
                CheckedType::UnsignedInteger(_) => !*signed,
                CheckedType::GenericInteger { signed: other, .. } => other == signed,
                other => !other.is_float() && !matches!(other, CheckedType::Bool),
            },
            (CheckedType::GenericFloat { .. }, given) => !given.is_integer() && !matches!(given, CheckedType::Bool),
            _ if declared.has_param() => std::mem::discriminant(declared) == std::mem::discriminant(given),
            _ => given.fits(declared),
        }
    }

    /// Records the argument written for the parameter at `index`.
    pub(super) fn give(&mut self, index: usize, value: GenericValue) {
        if let Some(parameter) = self.signature.parameters().get(index) {
            self.found.bind(parameter.declaration, value);
        }
    }

    /// The parameters nothing has given an argument yet.
    pub(super) fn open(&self) -> Vec<&'s GenericParameter> {
        self.signature.parameters().iter().filter(|parameter| self.found.get(parameter.declaration).is_none()).collect()
    }

    /// What is known.
    pub(in crate::types) fn found(&self) -> &Substitution {
        &self.found
    }

    /// Learns from a parameter of type `declared` meeting a value of type `given`: an open type
    /// parameter takes `given`, and the two are taken apart together, an element with an element, a
    /// generic argument with a generic argument, an array length with an array length.
    pub(in crate::types) fn unify(&mut self, declared: &CheckedType, given: &CheckedType) {
        match (declared, given) {
            (CheckedType::Param(parameter), _) if self.owns(*parameter) => {
                if self.found.get(*parameter).is_none() {
                    self.found.bind(*parameter, GenericValue::Type(given.clone()));
                }
            }
            (CheckedType::Array(declared, declared_length), CheckedType::Array(given, given_length)) => {
                self.unify(declared, given);
                self.unify_length(declared_length, given_length);
            }
            // a carrier meeting a carrier: what each holds (`Bit<T>` meeting `Bit<u8>`)
            (CheckedType::Carrier { nature, value: declared }, CheckedType::Carrier { nature: given_nature, value: given }) if self.owns(*nature) => {
                // the carrier of a nature parameter: the parameter takes the nature given, and what it holds is unified too
                if self.found.get(*nature).is_none() {
                    self.found.bind(*nature, GenericValue::Type(CheckedType::Node(*given_nature)));
                }
                self.unify(declared, given);
            }
            (CheckedType::Carrier { value: declared, .. }, CheckedType::Carrier { value: given, .. }) => self.unify(declared, given),
            // `UInt<N>` meeting `u4` gives `N = 4`; meeting `UInt<M>` gives `N = M`; meeting an integer literal no use fixed yet
            // gives `N` the literal's own width variable, which the end of the body settles as it settles the literal (§1.4.9)
            (CheckedType::GenericInteger { signed, width: ConstTerm::Param(parameter) }, found) if self.owns(*parameter) && self.found.get(*parameter).is_none() => {
                let width = match found {
                    CheckedType::UnsignedInteger(n) if !signed => Some(ConstTerm::Value(i128::from(*n))),
                    CheckedType::Integer(n) if *signed => Some(ConstTerm::Value(i128::from(*n))),
                    CheckedType::GenericInteger { signed: other, width } if other == signed => Some(width.clone()),
                    CheckedType::OpenInteger(variable) => Some(ConstTerm::Inferred(*variable)),
                    _ => None,
                };
                if let Some(width) = width {
                    self.found.bind(*parameter, GenericValue::Const(width));
                }
            }
            // `Float<N>` meeting `f32` gives `N = 32`; meeting `Float<M>` gives `N = M`
            (CheckedType::GenericFloat { width: ConstTerm::Param(parameter) }, found) if self.owns(*parameter) && self.found.get(*parameter).is_none() => {
                let width = match found {
                    CheckedType::GenericFloat { width } => Some(width.clone()),
                    other => other.float_width().map(|width| ConstTerm::Value(i128::from(width))),
                };
                if let Some(width) = width {
                    self.found.bind(*parameter, GenericValue::Const(width));
                }
            }
            (CheckedType::Tuple(declared), CheckedType::Tuple(given)) if declared.len() == given.len() => declared.iter().zip(given).for_each(|(declared, given)| self.unify(declared, given)),
            (CheckedType::Fn(declared, declared_result, _), CheckedType::Fn(given, given_result, _)) if declared.len() == given.len() => {
                declared.iter().zip(given).for_each(|(declared, given)| self.unify(declared, given));
                self.unify(declared_result, given_result);
            }
            (CheckedType::Range { element: declared, .. }, CheckedType::Range { element: given, .. }) | (CheckedType::Iterator { element: declared, .. }, CheckedType::Iterator { element: given, .. }) => self.unify(declared, given),
            (CheckedType::Struct(declared), CheckedType::Struct(given)) | (CheckedType::Enum(declared), CheckedType::Enum(given)) if declared.declaration == given.declaration && declared.arguments.len() == given.arguments.len() => {
                for (declared, given) in declared.arguments.iter().zip(&given.arguments) {
                    self.unify_value(declared, given);
                }
            }
            _ => {}
        }
    }

    /// Learns from one generic argument meeting another: a type with a type, an open const parameter with the const it meets.
    pub(in crate::types) fn unify_value(&mut self, declared: &GenericValue, given: &GenericValue) {
        match (declared, given) {
            (GenericValue::Type(declared), GenericValue::Type(given)) => self.unify(declared, given),
            (GenericValue::Const(ConstTerm::Param(parameter)), GenericValue::Const(term)) if self.owns(*parameter) && self.found.get(*parameter).is_none() => {
                self.found.bind(*parameter, GenericValue::Const(term.clone()));
            }
            _ => {}
        }
    }

    /// Learns the length of an array written in place with `items` items at a position of type `declared`: it is known before
    /// any item has a type (`[]`, `[None, None]`, §1.4.4).
    fn learn_written_length(&mut self, declared: &CheckedType, items: usize) {
        if let (CheckedType::Array(_, declared), Ok(items)) = (declared, u64::try_from(items)) {
            self.unify_length(declared, &Length::Fixed(items));
        }
    }

    /// A const parameter that is the whole length of an array takes the length of the array it meets.
    fn unify_length(&mut self, declared: &Length, given: &Length) {
        let Length::Generic(ConstTerm::Param(parameter)) = declared else { return };
        if !self.owns(*parameter) || self.found.get(*parameter).is_some() {
            return;
        }
        let term = match given {
            Length::Fixed(n) => ConstTerm::Value(i128::from(*n)),
            Length::Generic(term) => term.clone(),
        };
        self.found.bind(*parameter, GenericValue::Const(term));
    }

    /// After a mismatch was reported: the open parameters of `declared` take `given`, so that the one error is the only one (a
    /// parameter nothing gives would be `E0181` on top of it).
    pub(in crate::types) fn settle_open_parameters(&mut self, declared: &CheckedType, given: &CheckedType) {
        match declared {
            CheckedType::Param(parameter) if self.owns(*parameter) && self.found.get(*parameter).is_none() => self.found.bind(*parameter, GenericValue::Type(given.clone())),
            CheckedType::Fn(parameters, result, _) => parameters.iter().chain(std::iter::once(&**result)).for_each(|part| self.settle_open_parameters(part, given)),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => nominal.arguments.iter().for_each(|argument| {
                if let GenericValue::Type(held) = argument {
                    self.settle_open_parameters(held, given);
                }
            }),
            CheckedType::Array(inner, _) => self.settle_open_parameters(inner, given),
            CheckedType::Tuple(items) => items.iter().for_each(|item| self.settle_open_parameters(item, given)),
            _ => {}
        }
    }

    /// Whether every parameter `ty` mentions is one of the item's own: a type this inference alone gives, which no parameter
    /// of another item (a method's own, inside an `impl`) keeps open.
    pub(in crate::types) fn owns_every_parameter_of(&self, ty: &CheckedType) -> bool {
        let term = |term: &ConstTerm| match term {
            ConstTerm::Param(parameter) => self.owns(*parameter),
            ConstTerm::Width(_) | ConstTerm::Expression(_) | ConstTerm::Given(_) | ConstTerm::Placed(_) => false,
            _ => true,
        };
        match ty {
            CheckedType::Param(parameter) => self.owns(*parameter),
            CheckedType::GenericInteger { width, .. } | CheckedType::GenericFloat { width } => term(width),
            CheckedType::Fn(params, ret, _) => params.iter().all(|param| self.owns_every_parameter_of(param)) && self.owns_every_parameter_of(ret),
            CheckedType::Range { element: inner, .. } | CheckedType::Iterator { element: inner, .. } | CheckedType::Carrier { value: inner, .. } => self.owns_every_parameter_of(inner),
            CheckedType::Tuple(items) => items.iter().all(|item| self.owns_every_parameter_of(item)),
            CheckedType::Array(element, length) => self.owns_every_parameter_of(element) && !matches!(length, Length::Generic(generic) if !term(generic)),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) | CheckedType::Module(nominal) => nominal.arguments.iter().all(|argument| match argument {
                GenericValue::Type(inner) => self.owns_every_parameter_of(inner),
                GenericValue::Const(constant) => term(constant),
                _ => true,
            }),
            CheckedType::Record(_) => !ty.has_param(),
            _ => true,
        }
    }

    /// Whether `parameter` is one of the function's own parameters.
    fn owns(&self, parameter: DeclarationId) -> bool {
        self.signature.parameters().iter().any(|own| own.declaration == parameter)
    }
}

impl GenericsSolver<'_, '_> {
    /// A call of the generic function `function`: its generic arguments found, its signature
    /// substituted, its arguments bound and checked against the substituted parameters. `None` when
    /// an argument cannot be found (`E0181`) or one is refused.
    pub(in crate::types) fn generic_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let own = self.generic_signature(function);
        // an associated function of a generic `impl`: the parameters of the `impl`, then its own, found together (§3.8.5)
        let owner = self.expressions().generic_impl_of(function);
        let around = owner.map_or_else(GenericSignature::default, |owner| self.generic_signature(owner));
        let signature = around.followed_by(&own);
        let (mut params, ret) = self.expressions().declared_signature(function)?;
        // the arguments the call writes after the function's name are placed in its own list, which is first here
        let learnt = own.followed_by(&around);
        let mut inference = Inference::new(&learnt);
        if let Some(owner) = owner {
            self.expressions().learn_from_type_segment(&mut inference, callee, owner);
        }
        // §3.2.12: the fields of a named variadic form the record type its parameter takes; the other arguments bind the
        // other parameters
        let record_call = match self.state.design.named_variadic(function) {
            Some(variadic) => {
                let record_call = self.expressions().record_call(expr, function, variadic, args)?;
                if let Some(declared) = params.pop() {
                    inference.unify(&declared, &record_call.record);
                }
                Some(record_call)
            }
            None => None,
        };
        let args = record_call.as_ref().map_or(args, |record_call| record_call.bound.as_slice());
        self.explicit_arguments(&mut inference, &own, callee, function, file, span)?;
        let written = inference.found().clone();
        self.learn_from_expected(&mut inference, expr, &ret);
        self.refuse_expected_off_bound(&inference, &written, &signature, (expr, function))?;
        // the arguments teach the parameters the one binder gives them (§3.2)
        let (aligned, given) = CallParameters::declared(&mut self.expressions(), function, 0, &params).aligned(&params, args);
        self.argument_types(&mut inference, &aligned, &given);
        self.callable_arguments(&mut inference, &aligned, &given, &Substitution::new())?;
        self.learn_from_literal_pattern(&mut inference, &signature, function, args);
        self.learn_through_bounds(&mut inference, &signature);
        self.refuse_misfit_argument(&inference, &aligned, &given)?;
        let substitution = self.complete_arguments(&mut inference, &signature, owner.unwrap_or(function), function, file, span)?;
        let mut arguments: Vec<GenericValue> = signature.parameters().iter().filter_map(|parameter| self.recorded_argument(parameter, &aligned, &given, &substitution)).collect();
        let no_impl = Substitution::new();
        self.call_bounds_hold(&BoundedCall { signature: &signature, item: function, outer: &no_impl, receiver: None, params: &aligned, arguments: &given, substitution: &substitution, at: (file, span) }, &arguments)?;
        if owner.is_some() {
            self.state.result.method_arguments.insert(expr, arguments.split_off(around.parameters().len().min(arguments.len())));
        }
        self.state.result.instantiations.insert(expr, Instantiation { item: owner.unwrap_or(function), arguments });
        let params: Vec<CheckedType> = params.iter().map(|param| self.substitute(&substitution, param)).collect();
        let ret = self.substitute(&substitution, &ret);
        self.state.result.expressions[callee.index()] = Some(CheckedType::Fn(params.clone(), Box::new(ret.clone()), Capture::nothing()));
        // a length of the callee over its own params meets the arguments under what this call gives those params
        let outer = self.state.generics.replace_length_under(substitution.const_terms());
        let finished = self.expressions().finish_call(expr, callee, function, params, ret, args);
        self.state.generics.replace_length_under(outer);
        finished
    }

    /// The type of the call `expr` of `function`, whose result `result` is a type parameter no parameter writes, so the
    /// call gives no value: the argument `::<..>` writes, else the type the position expects, else `!`, which fits every
    /// position (§1.5.16).
    pub(in crate::types) fn diverging_result(&mut self, expr: BodyExpressionId, function: DeclarationId, result: &CheckedType) -> Option<CheckedType> {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let signature = self.generic_signature(function);
        let mut inference = Inference::new(&signature);
        if let BodyExpressionKind::Call { callee, .. } = self.state.design.expression_node(expr).kind {
            self.explicit_arguments(&mut inference, &signature, callee, function, file, span)?;
        }
        if self.substitute(inference.found(), result).has_param() {
            self.learn_from_expected(&mut inference, expr, result);
        } else {
            // the written argument decides alone; a position that wants another type reports it once, where it stands
            self.state.values.take_expected_call_type(expr);
        }
        let ty = self.substitute(inference.found(), result);
        Some(if ty.has_param() { CheckedType::Never } else { ty })
    }

    /// The generic function `function` used as a value by the name `expr`: its arguments learnt from the types `params` of the
    /// function type wanted or of the arguments of its first call, and from the `result` wanted. Records the instantiation
    /// at `expr` and gives the function type. `None` when an argument cannot be found (`E0181`) or does not satisfy its
    /// bound (`E0187`).
    pub(in crate::types) fn generic_function_value(&mut self, expr: BodyExpressionId, function: DeclarationId, params: &[Option<CheckedType>], result: Option<&CheckedType>) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let signature = self.generic_signature(function);
        let (declared, ret) = self.expressions().declared_signature(function)?;
        let mut inference = Inference::new(&signature);
        self.explicit_arguments(&mut inference, &signature, expr, function, file, span)?;
        for (declared, given) in declared.iter().zip(params) {
            if let Some(given) = given {
                inference.unify(declared, given);
            }
        }
        if let Some(result) = result {
            inference.unify(&ret, result);
        }
        let substitution = self.complete_arguments(&mut inference, &signature, function, function, file, span)?;
        let arguments: Vec<GenericValue> = signature.parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect();
        self.arguments_satisfy_bounds(&signature, &arguments, (function, &Substitution::new()), file, span)?;
        self.state.result.instantiations.insert(expr, Instantiation { item: function, arguments });
        let declared: Vec<CheckedType> = declared.iter().map(|param| self.substitute(&substitution, param)).collect();
        let ret = self.substitute(&substitution, &ret);
        Some(CheckedType::Fn(declared, Box::new(ret), Capture::nothing()))
    }

    /// The arguments a call of the generic method `function` gives its own parameters (§3.8.5): learnt from the arguments
    /// `args` of the parameters `params` after `self` (the `impl`'s parameters already replaced, by `outer`) and from the type
    /// the call is expected to have, as for a generic function; a closure or a function passed for a parameter bounded by
    /// `Fn(A) -> R` is recorded as itself (D9). Gives the substitution of the parameters and the arguments in their order.
    /// `None` when one cannot be found (`E0181`) or one does not satisfy its bound (`E0187`).
    pub(in crate::types) fn method_arguments(&mut self, expr: BodyExpressionId, function: DeclarationId, (params, ret): (&[CheckedType], &CheckedType), outer: &Substitution, args: &[BodyArgument], (file, span): (FileId, Span)) -> Option<(Substitution, Vec<GenericValue>)> {
        let signature = self.generic_signature(function);
        let mut inference = Inference::new(&signature);
        // the arguments written after the method's name, `x.m::<N>(..)`, as for a function (§3.8.5)
        if let BodyExpressionKind::MethodCall { generics, .. } = &self.state.design.expression_node(expr).kind {
            let nodes = Self::angle_arguments(generics.clone());
            self.give_written_arguments(&mut inference, &signature, &nodes, function, (&Substitution::new(), file, span))?;
        }
        // and those of the path of the same call, `W::m::<N>(x, ..)`
        if let BodyExpressionKind::Call { callee, .. } = self.state.design.expression_node(expr).kind {
            self.explicit_arguments(&mut inference, &signature, callee, function, file, span)?;
        }
        self.learn_from_expected(&mut inference, expr, ret);
        // the arguments after `self` teach the parameters the one binder gives them (§3.2)
        let (aligned, given) = CallParameters::declared(&mut self.expressions(), function, 1, params).aligned(params, args);
        self.argument_types(&mut inference, &aligned, &given);
        self.callable_arguments(&mut inference, &aligned, &given, outer)?;
        self.learn_through_bounds(&mut inference, &signature);
        self.refuse_misfit_argument(&inference, &aligned, &given)?;
        let substitution = self.complete_arguments(&mut inference, &signature, function, function, file, span)?;
        let arguments: Vec<GenericValue> = signature.parameters().iter().filter_map(|parameter| self.recorded_argument(parameter, &aligned, &given, &substitution)).collect();
        self.call_bounds_hold(&BoundedCall { signature: &signature, item: function, outer, receiver: None, params: &aligned, arguments: &given, substitution: &substitution, at: (file, span) }, &arguments)?;
        Some((substitution, arguments))
    }

    /// The argument the instantiation records for `parameter`: the closure or the function a call
    /// passes for a parameter bound by `Fn(A) -> R` (D9, §3.8.6), else what the substitution gives.
    fn recorded_argument(&mut self, parameter: &GenericParameter, declared: &[CheckedType], args: &[BodyArgument], substitution: &Substitution) -> Option<GenericValue> {
        let callable = parameter.bounds.iter().any(|bound| matches!(bound, GenericBound::Callable { .. }));
        let passed = declared.iter().position(|ty| *ty == CheckedType::Param(parameter.declaration)).and_then(|index| args.get(index));
        // a generic function passed for such a parameter is held as the value its instance is (§3.8.6)
        if let (true, Some(arg)) = (callable, passed)
            && self.expressions().generic_function_named(arg.value).is_none()
        {
            if let Some(closure) = self.expressions().closure_expression(arg.value) {
                return Some(GenericValue::Closure(closure));
            }
            if let Some(PomResolution::Declaration(decl)) = self.expressions().callee_resolution(arg.value) {
                if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Fn(_)) {
                    return Some(GenericValue::Function(decl));
                }
                if let Some(closure) = self.state.values.closure_of(decl) {
                    return Some(GenericValue::Closure(closure));
                }
            }
        }
        substitution.get(parameter.declaration).cloned()
    }

    /// The arguments written with `::<..>` after the function's name, in the order of its
    /// parameters (§3.8.5); more than the list takes is `E0187`. `None` after a refusal.
    pub(in crate::types) fn explicit_arguments(&mut self, inference: &mut Inference<'_>, signature: &GenericSignature, callee: BodyExpressionId, function: DeclarationId, file: FileId, span: Span) -> Option<()> {
        // a template written in place (`G::<2> { k: 3.0 }(x)`, §8.4.3) names its arguments on the path of its head
        let (BodyExpressionKind::Path(path) | BodyExpressionKind::Struct { path, .. }) = &self.state.design.expression_node(callee).kind else { return Some(()) };
        let segment = self.state.design.path_node(*path).segments.last();
        // a head that names an alias gives the module the arguments the alias's target writes (§8.6.12)
        if let Some(PomResolution::Declaration(alias)) = segment.map(|s| s.resolution)
            && matches!(self.state.design.declaration_data(alias).kind, DeclarationKind::Alias(_))
        {
            return self.alias_arguments(inference, signature, (*path, alias), file, span);
        }
        let nodes = Self::angle_arguments(segment.and_then(|segment| segment.arguments.clone()));
        self.give_written_arguments(inference, signature, &nodes, function, (&Substitution::new(), file, span))
    }

    /// The arguments written in `<..>` on a path's segment; none for a segment without them.
    pub(in crate::types) fn angle_arguments(arguments: Option<GenericArgumentsNode>) -> Vec<GenericArgumentNode> {
        match arguments {
            Some(GenericArgumentsNode::Angle { arguments, .. }) => arguments,
            _ => Vec::new(),
        }
    }

    /// Gives `inference` each argument of `nodes` for the parameter at its position, with `given` applied to it: the
    /// arguments of the alias around it replaced in a target's arguments. More arguments than parameters is `E0187`; `_` is as
    /// if left out (§1.2.12).
    pub(super) fn give_written_arguments(&mut self, inference: &mut Inference<'_>, signature: &GenericSignature, nodes: &[GenericArgumentNode], function: DeclarationId, (given, file, span): (&Substitution, FileId, Span)) -> Option<()> {
        if nodes.len() > signature.parameters().len() {
            let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
            let message = format!("`{name}` takes at most {} generic arguments, found {} (§3.8.7)", signature.parameters().len(), nodes.len());
            self.coded(file, "E0187", span, message, "the wrong number of generic arguments");
            return None;
        }
        for (index, node) in nodes.iter().enumerate() {
            // `_` is as if left out (§1.2.12): the connections give the argument, else its default
            if matches!(node, GenericArgumentNode::Type(ty) if matches!(self.state.design.type_node(*ty).kind, BodyTypeKind::Infer)) {
                continue;
            }
            let value = self.generic_argument(&signature.parameters()[index], node, file)?;
            inference.give(index, given.apply_value(&value));
        }
        Some(())
    }

    /// The arguments a placement or template whose head is `alias` gives its module (§8.6.12): the head's own arguments
    /// are the alias's, completed by their defaults and held to their bounds; each target of the chain writes its arguments
    /// over the parameters of the alias before it, and the module's are the last target's. A parameter of an alias nothing
    /// gives is `E0181`: the connections give the module's parameters, not the alias's.
    fn alias_arguments(&mut self, inference: &mut Inference<'_>, signature: &GenericSignature, (head, alias): (crate::pom::PathId, DeclarationId), file: FileId, span: Span) -> Option<()> {
        let alias_signature = self.generic_signature(alias);
        let mut alias_inference = Inference::new(&alias_signature);
        let nodes = Self::angle_arguments(self.state.design.path_node(head).segments.last().and_then(|segment| segment.arguments.clone()));
        self.give_written_arguments(&mut alias_inference, &alias_signature, &nodes, alias, (&Substitution::new(), file, span))?;
        let mut given = self.complete_arguments(&mut alias_inference, &alias_signature, alias, alias, file, span)?;
        let arguments: Vec<GenericValue> = alias_signature.parameters().iter().filter_map(|parameter| given.get(parameter.declaration).cloned()).collect();
        self.arguments_satisfy_bounds(&alias_signature, &arguments, (alias, &Substitution::new()), file, span)?;
        for link in self.state.design.alias_chain(alias) {
            let (DeclarationKind::Alias(data), Some(target)) = (&self.state.design.declaration_data(link).kind, self.state.design.alias_target(link)) else { return Some(()) };
            let nodes = Self::angle_arguments(self.state.design.path_node(data.target).segments.last().and_then(|segment| segment.arguments.clone()));
            if !matches!(self.state.design.declaration_data(target).kind, DeclarationKind::Alias(_)) {
                return self.give_written_arguments(inference, signature, &nodes, target, (&given, file, span));
            }
            let target_signature = self.generic_signature(target);
            let mut target_inference = Inference::new(&target_signature);
            self.give_written_arguments(&mut target_inference, &target_signature, &nodes, target, (&given, file, span))?;
            given = self.complete_arguments(&mut target_inference, &target_signature, target, target, file, span)?;
        }
        Some(())
    }

    /// What the block of the alias `alias` of `module` is checked under where it is declared (§8.6.4): the arguments the
    /// targets of its chain write, its own generic parameters and those of the aliases it goes through left as written, and
    /// the `bindings` whose param type names no parameter of the module that is left open.
    pub(in crate::types) fn alias_block_arguments(&mut self, alias: DeclarationId, module: DeclarationId, bindings: &[BodyFieldInitializer]) -> (Substitution, Vec<BodyFieldInitializer>) {
        let signature = self.generic_signature(module);
        let mut inference = Inference::new(&signature);
        let file = self.state.design.declaration_data(alias).file;
        let mut given = Substitution::new();
        for link in self.state.design.alias_chain(alias) {
            let (DeclarationKind::Alias(data), Some(target)) = (&self.state.design.declaration_data(link).kind, self.state.design.alias_target(link)) else { break };
            let span = self.state.design.path_node(data.target).span;
            let mut nodes = Self::angle_arguments(self.state.design.path_node(data.target).segments.last().and_then(|segment| segment.arguments.clone()));
            if !matches!(self.state.design.declaration_data(target).kind, DeclarationKind::Alias(_)) {
                // a list longer than the target's is refused at the head that writes through the alias (§8.6.12)
                nodes.truncate(signature.parameters().len());
                self.give_written_arguments(&mut inference, &signature, &nodes, target, (&given, file, span));
                break;
            }
            let target_signature = self.generic_signature(target);
            let mut target_inference = Inference::new(&target_signature);
            nodes.truncate(target_signature.parameters().len());
            self.give_written_arguments(&mut target_inference, &target_signature, &nodes, target, (&given, file, span));
            given = target_inference.found().clone();
        }
        let checkable = bindings.iter().filter(|field| {
            let PomResolution::Declaration(param) = field.resolution else { return true };
            let DeclarationKind::Param(data) = &self.state.design.declaration_data(param).kind else { return true };
            let value_type = data.value_type;
            let declared = self.expressions().lower_type_quietly(value_type);
            !declared.is_some_and(|declared| self.mentions_open_parameter(&declared, &inference))
        }).cloned().collect();
        (inference.found().clone(), checkable)
    }

    /// The type the alias `alias`, written at `path` as the head of an `impl`, names (§8.6.11): its module with the generic
    /// arguments the alias fixes over those `path` writes, `Fifo<u8>` for `alias F8 = Fifo::<u8>`. `None` for an alias with
    /// no module (`E0380`, `E0381`) and after a diagnostic.
    pub(in crate::types) fn alias_module_type(&mut self, alias: DeclarationId, path: crate::pom::PathId, file: FileId, span: Span) -> Option<CheckedType> {
        let module = self.state.design.alias_module(alias)?;
        let signature = self.generic_signature(module);
        let mut inference = Inference::new(&signature);
        self.alias_arguments(&mut inference, &signature, (path, alias), file, span)?;
        let substitution = self.complete_arguments(&mut inference, &signature, module, module, file, span)?;
        let arguments = signature.parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect();
        Some(CheckedType::Module(Nominal { declaration: module, arguments }))
    }

    /// Learns from the arguments: each argument whose type does not depend on its context first, in
    /// order, then the literals, which take the type already found (`larger(3u8, 200)`) or else their default (§1.4.2).
    pub(in crate::types) fn learn_from_arguments(&mut self, inference: &mut Inference<'_>, params: &[CheckedType], args: &[BodyArgument]) {
        self.argument_types(inference, params, args);
    }

    /// Updates generic inference from argument types, leaving callable arguments to their own pass (`learn_in_stages`).
    pub(super) fn argument_types(&mut self, inference: &mut Inference<'_>, params: &[CheckedType], args: &[BodyArgument]) {
        let given: Vec<(CheckedType, BodyExpressionId)> = args.iter().zip(params).map(|(arg, declared)| (declared.clone(), arg.value)).collect();
        self.learn_in_stages(inference, &given);
    }

    /// Learns from each value of `given` meeting the type declared for it (§1.4.4), in three stages: the values whose
    /// parameter takes no lift, in order; then those whose parameter a `Lift` impl may lift into (§3.2.3), which teach only what
    /// is still open, since such a value may be lifted; then, after the types a `Lift` position may take
    /// (`settle_deferred`), the values that wait for their type (a literal with no suffix, `None`, `Some` of one), which take
    /// what was found or else their default (§1.4.2). The order of the arguments decides nothing between stages.
    pub(in crate::types) fn learn_in_stages(&mut self, inference: &mut Inference<'_>, given: &[(CheckedType, BodyExpressionId)]) {
        let known = inference.found().clone();
        let staged: Vec<(CheckedType, BodyExpressionId, ArgumentStage)> = given.iter().map(|(declared, value)| (declared.clone(), *value, self.argument_stage(declared, *value))).collect();
        let mut lifted: Vec<(CheckedType, CheckedType)> = Vec::new();
        for stage in ArgumentStage::ORDER {
            if stage == ArgumentStage::Waiting {
                let waiting: Vec<(CheckedType, WaitingForm)> = staged.iter().filter_map(|(declared, value, _)| self.expressions().waiting_form(*value).map(|form| (declared.clone(), form))).collect();
                if let Some(ambiguous) = inference.settle_deferred(&mut |found| self.arguments_fit(found, &waiting, &lifted)) {
                    self.expressions().ambiguous_call(ambiguous);
                }
            }
            for (declared, value, _) in staged.iter().filter(|(_, _, of)| *of == stage) {
                // a generic function's name takes its arguments from its parameter, so it teaches nothing: it is judged where
                // the argument is checked (§1.4.4)
                if self.expressions().generic_function_named(*value).is_some() {
                    continue;
                }
                if self.callable_bound_of(declared).is_some() || (Self::closed(declared, &known) && !self.mentions_open_parameter(declared, inference)) || (stage != ArgumentStage::Own && !self.mentions_open_parameter(declared, inference)) {
                    continue;
                }
                if let BodyExpressionKind::Array(items) = &self.state.design.expression_node(*value).kind {
                    inference.learn_written_length(declared, items.len());
                    // nothing but the length was open, or there is no item to give the rest
                    if items.is_empty() || (stage == ArgumentStage::Waiting && !self.mentions_open_parameter(declared, inference)) {
                        continue;
                    }
                }
                if self.modules().is_bundle_type(declared) {
                    self.modules().note_bundle_position(*value);
                }
                if let Some(found) = self.argument_type(declared, *value) {
                    inference.unify(declared, &found);
                    if let Some((wanted, held)) = self.history_of_a_param(declared, *value) {
                        inference.unify(&wanted, &held);
                    }
                    if stage == ArgumentStage::Lifted {
                        lifted.push((declared.clone(), found));
                    }
                }
            }
        }
    }

    /// The type the argument `value` meets the written type `declared` of its parameter with (§3.1.6, §3.8.7): where `declared` names a
    /// reference (`Bit<T>`, `[Bit<T>; N]`, `N: Discrete<T>`, one that may be left out), the type of the reference `value` names, else
    /// the type it is read as. A plain `T` names no reference: a carrier given for it is the value it holds.
    pub(in crate::types) fn argument_type(&mut self, declared: &CheckedType, value: BodyExpressionId) -> Option<CheckedType> {
        let design = self.state.design;
        let left_out = declared.optional_payload(design);
        let reference = left_out.unwrap_or(declared);
        if !reference.is_carrier_element() && !self.modules().takes_reference(reference.innermost()) {
            return self.expressions().infer(value);
        }
        let found = self.modules().infer_carrier(value)?;
        // a parameter that may be left out takes the reference itself (§3.2.8)
        match left_out {
            Some(_) if found.is_carrier_element() => CheckedType::optional(design, found),
            _ => Some(found),
        }
    }

    /// Whether the arguments of a call at a `Lift` position fit what `found` would make of their parameters (§3.2.3): each
    /// `waiting` form may become its parameter's type, and each type `lifted` from an argument at a parameter a `Lift` impl
    /// may lift into is that type or one it lifts from (`ExpressionTyping::takes_form`, `ExpressionTyping::takes_type`).
    fn arguments_fit(&mut self, found: &Substitution, waiting: &[(CheckedType, WaitingForm)], lifted: &[(CheckedType, CheckedType)]) -> bool {
        for (declared, form) in waiting {
            if !self.expressions().takes_form(declared, &found.apply(declared), form) {
                return false;
            }
        }
        for (declared, given) in lifted {
            if !self.expressions().takes_type(declared, &found.apply(declared), given) {
                return false;
            }
        }
        true
    }

    /// The stage at which `value`, given for a parameter of type `declared`, teaches the inference (`learn_in_stages`).
    fn argument_stage(&mut self, declared: &CheckedType, value: BodyExpressionId) -> ArgumentStage {
        // a literal with no suffix has a type of its own, `Float<_>` or `{integer}`, which the call's other uses fix (§1.4.4)
        if self.expressions().waiting_form(value).is_some_and(|form| !form.is_literal()) {
            ArgumentStage::Waiting
        } else if self.expressions().may_lift_into(declared) {
            ArgumentStage::Lifted
        } else {
            ArgumentStage::Own
        }
    }

    /// Unifies each of `params` that names a parameter `inference` has not found yet with the type of its argument: what
    /// the arguments of a method call give the `impl`'s parameters its receiver leaves open (`M` of
    /// `impl<const N: usize, const M: usize> Shl<UInt<M>> for UInt<N>`, §3.8.5).
    pub(in crate::types) fn open_argument_types(&mut self, inference: &mut Inference<'_>, params: &[CheckedType], args: &[BodyArgument]) {
        for (arg, declared) in args.iter().zip(params) {
            if !self.mentions_open_parameter(declared, inference) || self.callable_bound_of(declared).is_some() || self.expressions().generic_function_named(arg.value).is_some() {
                continue;
            }
            if let Some(given) = self.argument_type(declared, arg.value) {
                inference.unify(declared, &given);
            }
        }
    }

    /// Types the arguments passed for parameters bounded by `Fn(A) -> R` last, against the function
    /// type the bound writes with what is known substituted (§3.8.6), and the parameters of an enclosing item by `outer` (the
    /// `impl` of a generic method): a closure with parameters of no written type takes them from it, a `fn` name or a typed
    /// closure gives its own, and what it gives is learnt in turn (`F: Fn(T) -> U` finds `U` from the closure's result). `None` after
    /// the refusal of an argument whose own type is not the one the position gives, or of a function the bound does not hold for.
    pub(super) fn callable_arguments(&mut self, inference: &mut Inference<'_>, params: &[CheckedType], args: &[BodyArgument], outer: &Substitution) -> Option<()> {
        self.arguments_meet_the_position(inference, params, args, outer)?;
        for (arg, declared) in args.iter().zip(params) {
            let Some(wanted) = self.callable_bound_of(declared) else { continue };
            let wanted = outer.apply(&wanted);
            let expected = inference.found().apply(&wanted);
            let generic = self.expressions().generic_function_named(arg.value);
            let ty = if let (CheckedType::Fn(parameters, ..), Some(function)) = (&expected, generic)
                && !parameters.iter().any(|parameter| self.mentions_open_parameter(parameter, inference))
            {
                // a generic function's name is the instance the bound's parameters pick; its result gives the open one
                let given = self.expressions().generic_function_for(arg.value, function, parameters, None);
                self.function_value_fixes_literals(&expected, given.as_ref(), inference);
                given
            } else if generic.is_none() && !self.mentions_open_parameter(&expected, inference) && self.named_function_misses_bound(arg.value, declared, &expected) {
                // the bound's own type stands for it, so the parameter is not reported as open too
                Some(expected.clone())
            } else if self.expressions().is_function_value(arg.value) && !self.mentions_open_parameter(&expected, inference) {
                self.expressions().check(arg.value, &expected);
                self.state.result.expressions[arg.value.index()].clone()
            } else if let (CheckedType::Fn(parameters, ..), Some(closure)) = (&expected, self.expressions().closure_expression(arg.value))
                && !parameters.iter().any(|parameter| self.mentions_open_parameter(parameter, inference))
            {
                // only the result is open (`map<U, F: Fn(T) -> U>`): the closure takes its parameters from the bound and its body gives the result
                self.expressions().closure_typed_in_place(arg.value, parameters, None);
                // a body that gives no type was refused where it is written: the open result is no second mistake
                let typed = Some(self.state.result.expressions[closure.index()].clone()?);
                if self.closure_result_mismatch(closure, &expected, typed.as_ref())
                    && let Some(CheckedType::Fn(_, found, _)) = &typed
                {
                    inference.settle_open_parameters(&expected, found);
                }
                typed
            } else {
                let given = self.expressions().infer(arg.value);
                self.function_parameters_fit(arg.value, (declared, &expected), given.as_ref(), inference)?;
                self.function_value_fixes_literals(&expected, given.as_ref(), inference);
                given
            };
            if let Some(ty) = ty {
                inference.unify(declared, &ty);
                // a value of a type parameter bounded by `Fn(A) -> R`, forwarded, gives what that bound writes (§3.8.6)
                let called = self.callable_bound_of(&ty).unwrap_or(ty);
                inference.unify(&wanted, &called);
            }
        }
        Some(())
    }

    /// Whether every argument with a type of its own has the one the type expected of the call gives its parameter (§1.4.4): an expected
    /// type helps an argument that is open, and one that has its type and misses it is the mismatch, `E0180` at that argument, before a
    /// function is weighed against a bound the expected type wrote (`let given: bool = held.iter().fold(x0, x1);` with a `u16` and an
    /// `fn(u16, u8) -> u16`). A call with no function among its arguments is judged argument by argument where it is finished.
    /// `None` after the refusal.
    fn arguments_meet_the_position(&mut self, inference: &Inference<'_>, params: &[CheckedType], args: &[BodyArgument], outer: &Substitution) -> Option<()> {
        if inference.required.is_empty() {
            return Some(());
        }
        let bounds: Vec<Option<CheckedType>> = params.iter().map(|declared| self.callable_bound_of(declared).map(|bound| outer.apply(&bound))).collect();
        if bounds.iter().all(Option::is_none) {
            return Some(());
        }
        let mut own = inference.without_the_position();
        for ((declared, arg), _) in params.iter().zip(args).zip(&bounds).filter(|(_, bound)| bound.is_none()) {
            let Some(found) = self.own_type_of_argument(declared, arg.value) else { continue };
            self.argument_meets_the_position(arg.value, (inference, &own), declared, &found)?;
            // a literal takes the type the position gives, so it says nothing of its own
            if !self.state.literals.holds_open_integer(&found) && found.inferred_widths().is_empty() {
                own.unify(declared, &found);
            }
        }
        for (arg, bound) in args.iter().zip(&bounds) {
            let Some(bound) = bound else { continue };
            if self.expressions().generic_function_named(arg.value).is_some() || self.expressions().closure_expression(arg.value).is_some() {
                continue;
            }
            let Some(given @ CheckedType::Fn(..)) = self.expressions().infer(arg.value) else { continue };
            self.argument_meets_the_position(arg.value, (inference, &own), bound, &given)?;
            own.unify(bound, &given);
        }
        Some(())
    }

    /// `E0180` at `argument`, of the type `given`, when it is not the type `declared` has in `inference` and is the one it has in `own`,
    /// where the position gave nothing: only what the position expects refuses it. `None` after the refusal.
    fn argument_meets_the_position(&mut self, argument: BodyExpressionId, (inference, own): (&Inference<'_>, &Inference<'_>), declared: &CheckedType, given: &CheckedType) -> Option<()> {
        let (expected, free) = (inference.met_by(declared, given).read_value(), own.met_by(declared, given).read_value());
        if self.is_taken_as(given, &expected) || !self.is_taken_as(given, &free) {
            return Some(());
        }
        let (file, span) = (self.file_of_expression(argument), self.state.design.expression_node(argument).span);
        self.expressions().mismatch(file, span, &expected, given);
        None
    }

    /// Whether a value of the type `given` is one of the type `wanted`, an open literal of it taking `wanted`.
    fn is_taken_as(&self, given: &CheckedType, wanted: &CheckedType) -> bool {
        given.fits(wanted) || self.state.literals.takes_as(given, wanted)
    }

    /// The type the argument `value`, given for a parameter of the type `declared`, has whatever its position expects; `None` for a value
    /// that waits for its type or that may be lifted, and for a reference or a value that is never given.
    fn own_type_of_argument(&mut self, declared: &CheckedType, value: BodyExpressionId) -> Option<CheckedType> {
        if !declared.has_param() || self.expressions().generic_function_named(value).is_some() || self.expressions().waits_for_its_type(value) || self.argument_stage(declared, value) != ArgumentStage::Own {
            return None;
        }
        let known = self.state.result.expressions[value.index()].clone();
        known.or_else(|| self.expressions().infer(value)).filter(|found| found.is_value() && *found != CheckedType::Never)
    }

    /// A function value of any form (a field read, a tuple part, an `if` that chooses one) fixes the open literals the bound
    /// carries, as a function's name checked against the bound does: `fold(0.0, (t.0))` with `t.0` an `fn(f64, f64) -> f64` reads
    /// the `0.0` as an `f64` (§1.4.4, §22.10). A result the function value is still to give (`U` of `map`) leaves the parameters to be met
    /// alone. Met only where the two agree; a function value that does not is the bound's `E0187`.
    fn function_value_fixes_literals(&mut self, expected: &CheckedType, given: Option<&CheckedType>, inference: &Inference<'_>) {
        let (Some(given @ CheckedType::Fn(_, result, _)), CheckedType::Fn(parameters, wanted, capture)) = (given, expected) else { return };
        let wanted = if self.mentions_open_parameter(wanted, inference) { result } else { wanted };
        let expected = &CheckedType::Fn(parameters.clone(), wanted.clone(), capture.clone());
        if self.mentions_open_parameter(expected, inference) || !self.state.literals.takes_as(given, expected) {
            return;
        }
        // `takes_as` met the two in a copy without a conflict: the same meet here cannot conflict
        let _met = self.state.literals.meet(given, expected);
    }

    /// Whether `argument` is the name of a function whose type is not one the bound `expected` of `declared` holds for, which it reports. A
    /// function has a type of its own, so it is weighed against the bound like any generic argument; a closure takes its type
    /// from the bound, and what disagrees with it is an expression of its body.
    fn named_function_misses_bound(&mut self, argument: BodyExpressionId, declared: &CheckedType, expected: &CheckedType) -> bool {
        let inner = self.state.design.inside_parentheses(argument);
        let named = self.state.design.path_declaration(inner).is_some_and(|named| matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Fn(_)));
        if !named {
            return false;
        }
        let Some(given @ CheckedType::Fn(..)) = self.expressions().infer(argument) else { return false };
        if given.fits(expected) || self.state.literals.takes_as(&given, expected) {
            return false;
        }
        self.unmet_callable_bound(argument, declared, expected, &given);
        true
    }

    /// `E0187` at `argument`, a function value of the type `given`, which the bound `expected` of the parameter `declared` does not hold
    /// for (§3.8.6, §3.8.7).
    fn unmet_callable_bound(&mut self, argument: BodyExpressionId, declared: &CheckedType, expected: &CheckedType, given: &CheckedType) {
        let (file, span) = (self.file_of_expression(argument), self.state.design.expression_node(argument).span);
        let bound = match expected {
            CheckedType::Fn(parameters, result, _) => {
                let parameters: Vec<String> = parameters.iter().map(|parameter| parameter.name(self.state.design)).collect();
                format!("Fn({}) -> {}", parameters.join(", "), result.name(self.state.design))
            }
            other => other.name(self.state.design),
        };
        let message = format!("`{}` does not satisfy the bound `{bound}` of `{}` (§3.8.7)", given.name(self.state.design), declared.name(self.state.design));
        self.coded(file, "E0187", span, message, "a function the bound does not hold for");
    }

    /// A function value (a function's name, a closure variable) whose parameters are not the ones the bound writes, with only
    /// the result of the bound open: `E0187`, as it is where the result is known (§3.8.6, §3.8.7). `None` after it: the bounds of the
    /// call would refuse the same function again.
    fn function_parameters_fit(&mut self, argument: BodyExpressionId, (declared, expected): (&CheckedType, &CheckedType), given: Option<&CheckedType>, inference: &Inference<'_>) -> Option<()> {
        let (CheckedType::Fn(wanted, ..), Some(given @ CheckedType::Fn(found, ..))) = (expected, given) else { return Some(()) };
        if wanted.len() != found.len() || wanted.iter().any(|parameter| self.mentions_open_parameter(parameter, inference)) || wanted.iter().zip(found).all(|(wanted, found)| found.fits(wanted)) {
            return Some(());
        }
        self.unmet_callable_bound(argument, declared, expected, given);
        None
    }

    /// A closure whose body is of another kind of type than the bound's result names (`Option<U>` and a `u8`): `E0180`, as a
    /// closure against a result already known, where the open parameter alone would leave only `E0181`.
    /// Whether it reported one.
    fn closure_result_mismatch(&mut self, closure: BodyExpressionId, expected: &CheckedType, typed: Option<&CheckedType>) -> bool {
        let (CheckedType::Fn(_, wanted, _), Some(CheckedType::Fn(_, found, _))) = (expected, typed) else { return false };
        if matches!(**wanted, CheckedType::Param(_)) || std::mem::discriminant(&**wanted) == std::mem::discriminant(&**found) {
            return false;
        }
        let (file, span) = (self.file_of_expression(closure), self.state.design.expression_node(closure).span);
        self.expressions().mismatch(file, span, wanted, found);
        true
    }

    /// The function type `declared` is bound to when it is a type parameter bounded by `Fn(A) -> R`.
    fn callable_bound_of(&mut self, declared: &CheckedType) -> Option<CheckedType> {
        let CheckedType::Param(parameter) = declared else { return None };
        self.callable_of(*parameter)
    }

    /// What the type the context expects of the call `expr` teaches the parameters (§1.4.4): unified with `result`, the
    /// callee's result type, before the arguments, so an argument of a parameter it closes is checked against that type
    /// where the call is finished, not inferred on its own (`let p: Pair<f32> = Pair(1.5, 2.5)` types `1.5` as an `f32`).
    pub(in crate::types) fn learn_from_expected(&mut self, inference: &mut Inference<'_>, expr: BodyExpressionId, result: &CheckedType) {
        // a call that is an argument at a `Lift` position learns from the types it may take after its arguments (§3.2.3)
        if let Some(alternatives) = self.state.values.take_deferred_call(expr) {
            inference.defer(DeferredCall { call: expr, result: result.clone(), alternatives });
            return;
        }
        if let Some(expected) = self.state.values.take_expected_call_type(expr) {
            // an `Event` is judged where the call stands, which may read it as a `bool` (§13 rules 2, 8 and 9)
            if *result == CheckedType::Event {
                return;
            }
            // a result that cannot be the expected type is the mismatch of the position, not a parameter left open
            if !inference.agrees(result, &expected) && !expected.has_param() {
                // the operator the call is an operand of says whether it takes what the call gives
                if self.state.values.is_offered_its_type(expr) {
                    return;
                }
                let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
                self.expressions().mismatch(file, span, &expected, result);
                return;
            }
            inference.require(result, &expected);
        }
    }

    /// Whether `declared` names a parameter and `known`, what the written arguments and the expected type gave before any
    /// argument is read, closes every one it names: its argument teaches nothing more and is checked against the closed type
    /// where the call is finished (§1.4.4).
    pub(in crate::types) fn closed(declared: &CheckedType, known: &Substitution) -> bool {
        declared.has_param() && !known.apply(declared).has_param()
    }

    /// Whether `declared` is, or holds, a parameter the inference has not found yet.
    pub(super) fn mentions_open_parameter(&self, declared: &CheckedType, inference: &Inference<'_>) -> bool {
        match declared {
            CheckedType::Param(parameter) => inference.open().iter().any(|open| open.declaration == *parameter),
            CheckedType::GenericInteger { width: ConstTerm::Param(parameter), .. } | CheckedType::GenericFloat { width: ConstTerm::Param(parameter) } => inference.open().iter().any(|open| open.declaration == *parameter),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => nominal.arguments.iter().any(|argument| match argument {
                GenericValue::Type(ty) => self.mentions_open_parameter(ty, inference),
                GenericValue::Const(ConstTerm::Param(parameter)) => inference.open().iter().any(|open| open.declaration == *parameter),
                _ => false,
            }),
            // an array teaches its length too: `[T; N]` with `T` found still has `N` to learn
            CheckedType::Array(element, length) => self.mentions_open_parameter(element, inference) || matches!(length, Length::Generic(ConstTerm::Param(parameter)) if inference.open().iter().any(|open| open.declaration == *parameter)),
            // `Bit<T>` holds a `T`; the carrier of a nature parameter (`N: Discrete<u8>`) is of that parameter too
            CheckedType::Carrier { nature, value } => inference.open().iter().any(|open| open.declaration == *nature) || self.mentions_open_parameter(value, inference),
            CheckedType::Tuple(items) => items.iter().any(|item| self.mentions_open_parameter(item, inference)),
            CheckedType::Fn(params, result, _) => params.iter().any(|param| self.mentions_open_parameter(param, inference)) || self.mentions_open_parameter(result, inference),
            _ => false,
        }
    }

    /// A parameter the type the position expects gave a type (`[Row; N]` met by `[(f64, Option<()>); 1]` gives `Row`) whose bound
    /// it does not satisfy is a mismatch of the position, `E0180` (§22.6.4 rule 7): the annotation is what to change, not an
    /// argument. A parameter an explicit argument gave is the `E0187` of any bound. `None` after the diagnostic.
    fn refuse_expected_off_bound(&mut self, inference: &Inference<'_>, written: &Substitution, signature: &GenericSignature, (expr, function): (BodyExpressionId, DeclarationId)) -> Option<()> {
        for parameter in signature.parameters() {
            let (Some(GenericValue::Type(ty)), None) = (inference.found().get(parameter.declaration), written.get(parameter.declaration)) else { continue };
            if ty.has_param() {
                continue;
            }
            // the bound's own arguments read the parameters as the call found them (`T: LogicalOr<T, T>` with `T` a `bool`)
            let found = inference.found().clone();
            let Some(bound) = parameter.bounds.iter().find(|bound| !matches!(bound, GenericBound::Callable { .. }) && !BoundCheck::under(self, found.clone()).satisfies(ty, bound)).cloned() else { continue };
            let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
            let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |written| written.text.clone());
            let message = format!("mismatched types: the type expected here gives `{}` of `{name}` the type `{}`, which does not satisfy the bound `{}`", parameter.name, ty.source_name(self.state.design), self.bound_name(&bound));
            self.coded(file, "E0180", span, message, "a type the bound refuses");
            return None;
        }
        Some(())
    }

    /// The one check of a call's bounds, for every call form (§3.8.7): the receiver, where there is one, meets the self type
    /// the item declares; every argument meets its parameter (`arguments_meet_their_parameters`); only then do the bounds
    /// choose among their impls (`LiteralVariables::choose`, through `arguments_satisfy_bounds`), so a float width that any
    /// argument fixes is fixed before a bound reads it, whichever argument fixes it. `arguments` are the values the call gives
    /// the item's parameters, in their order. `None` after a refusal.
    pub(in crate::types) fn call_bounds_hold(&mut self, call: &BoundedCall<'_>, arguments: &[GenericValue]) -> Option<()> {
        if let Some((found, declared)) = call.receiver {
            let wanted = self.substitute(call.substitution, declared);
            // an integer literal takes the type even when it does not hold its value, and is judged in it at the end of the body
            // (`E0909`, §1.4.9); for any other type `takes_as` met the two in a copy without a conflict, so the same meet cannot
            if found.is_open_integer() || self.state.literals.takes_as(found, &wanted) {
                let _met = self.state.literals.meet(found, &wanted);
            }
        }
        self.arguments_meet_their_parameters(call.params, call.arguments, call.substitution);
        if self.bound_refused_by_a_let_default(call, arguments) {
            return None;
        }
        let judged = self.signature_met_by_param_names(call);
        self.arguments_satisfy_bounds(judged.as_ref().unwrap_or(call.signature), arguments, (call.item, call.outer), call.at.0, call.at.1)
    }

    /// The `V` a parameter of type `declared`, a type parameter bounded by `Changes<V>` or an array of it, writes, and the type of the param of
    /// a module that the argument `value` names for it, or of the params an array of them does: a param name has the `changed()` and the `prev()` of its type (§3.7.7, §5.3.1), and names the param, not
    /// the value it reads (§3.1.6). `None` for any other parameter or argument.
    pub(in crate::types) fn history_of_a_param(&mut self, declared: &CheckedType, value: BodyExpressionId) -> Option<(CheckedType, CheckedType)> {
        let wanted = self.carriers().history_of_parameter(declared.innermost())?;
        self.modules().params_named(value, declared.array_levels()).map(|held| (wanted, held))
    }

    /// The signature `signature` without the bound `Changes<V>` of the type parameter `parameter`, which the name of a param meets.
    pub(in crate::types) fn without_history_of(&mut self, signature: &GenericSignature, parameter: &CheckedType) -> GenericSignature {
        match (parameter, self.carriers().trait_of_method(LanguageItem::ChangesChanged)) {
            (CheckedType::Param(parameter), Some(changes)) => signature.without_bound(&BTreeSet::from([*parameter]), changes),
            _ => signature.clone(),
        }
    }

    /// The signature of `call` without the bound `Changes<V>` of each parameter whose every argument names a param that holds a `V`: the
    /// engine's impl for the name meets it (§3.7.7), which the type of the param has none of. `None` when no parameter is given one.
    fn signature_met_by_param_names(&mut self, call: &BoundedCall<'_>) -> Option<GenericSignature> {
        let mut met = BTreeSet::new();
        let mut others = BTreeSet::new();
        for (declared, argument) in call.params.iter().zip(call.arguments) {
            let CheckedType::Param(parameter) = declared.innermost() else { continue };
            let history = self.history_of_a_param(declared, argument.value);
            let is_met = history.is_some_and(|(wanted, held)| self.substitute(call.substitution, &wanted) == held);
            if is_met {
                self.modules().note_param_arrays(argument.value);
                met.insert(*parameter);
            } else {
                others.insert(*parameter);
            }
        }
        met.retain(|parameter| !others.contains(parameter));
        let changes = self.carriers().trait_of_method(LanguageItem::ChangesChanged)?;
        (!met.is_empty()).then(|| call.signature.without_bound(&met, changes))
    }

    /// Whether a bound of the call, unmet by the type an argument gives its parameter, would be met had no `let` defaulted a
    /// float width of that type: then the argument is a later use that needs another float type, `E0181` naming the local it
    /// reads (§1.4.2, §1.4.4), as the operator and the method refuse it.
    fn bound_refused_by_a_let_default(&mut self, call: &BoundedCall<'_>, arguments: &[GenericValue]) -> bool {
        let mut device = call.outer.clone();
        for (parameter, argument) in call.signature.parameters().iter().zip(arguments) {
            device.bind(parameter.declaration, argument.clone());
        }
        for (parameter, argument) in call.signature.parameters().iter().zip(arguments) {
            let GenericValue::Type(ty) = argument else { continue };
            let widths = ty.inferred_widths();
            // the argument that carries the defaulted width: the one whose type holds a width of `ty`
            let carrying = call.arguments.iter().map(|argument| argument.value).find(|value| {
                self.state.result.expressions[value.index()].as_ref().is_some_and(|found| found.inferred_widths().iter().any(|width| widths.contains(width)))
            });
            let Some(carrying) = carrying else { continue };
            // the type as the bounds read it: a `let`-defaulted width is its `f64` there
            let read = self.state.literals.read_for_choice(ty);
            for bound in parameter.bounds.iter().filter(|bound| !matches!(bound, GenericBound::Callable { .. })) {
                if BoundCheck::under(self, device.clone()).satisfies(&read, bound) {
                    continue;
                }
                let under = device.clone();
                if self.expressions().refused_by_a_let_default(carrying, ty, |this| BoundCheck::under(this, under).self_type_meeting(ty, bound)) {
                    return true;
                }
            }
        }
        false
    }

    /// Each argument of `args` meets the open float widths of its parameter in `params`, read under the call's `substitution`:
    /// `same(G { v: 0.2 }, b)` with `b: G<f32>` makes `T` a `G<f32>` before the bounds of `T` choose among their impls, so a
    /// later argument fixes a width as an earlier one does (§1.4.2). An argument that does not take its parameter is left
    /// for the binder to refuse.
    fn arguments_meet_their_parameters(&mut self, params: &[CheckedType], args: &[BodyArgument], substitution: &Substitution) {
        for (declared, arg) in params.iter().zip(args) {
            if !declared.has_param() || self.callable_bound_of(declared).is_some() || self.expressions().generic_function_named(arg.value).is_some() {
                continue;
            }
            // the type the argument was already found to have, else its own type when it has one (a call of a generic `impl`'s
            // method types no argument its receiver settles): one that waits for its type (`None`) or may be lifted is not
            // typed here
            let recorded = self.state.result.expressions[arg.value.index()].clone();
            let found = match recorded {
                Some(found) => Some(found),
                None if !self.expressions().waits_for_its_type(arg.value) && self.argument_stage(declared, arg.value) == ArgumentStage::Own => self.expressions().infer(arg.value),
                None => None,
            };
            let Some(found) = found else { continue };
            // a parameter of the method's own the call has not given yet (`U` of `fn tie<U>(self, p: P2<T, U>)` in an `impl<T>`)
            // stands for a fresh variable: it takes what the argument holds there, and only the parameters given meet
            // a reference was found as the value it holds, so it meets the value its parameter's reference holds
            let wanted = self.substitute(substitution, declared).read_value().with_open_parameters_from(&found);
            if self.state.literals.takes_as(&found, &wanted) {
                // `takes_as` met the two in a copy without a conflict: the same meet here cannot conflict
                let _met = self.state.literals.meet(&found, &wanted);
            }
        }
    }

    /// An argument that cannot be the type its parameter declares, while a parameter of the call is still open, is the mismatch
    /// of that argument (`matches_bits(x, "1")` with `x: u8` is `E0180`, `misfit_code`, not an `N` nothing gives): the open
    /// parameter is the consequence. What is no carrier, given for one of a nature the bound writes (`N: Discrete<f64>`), is the unsatisfied bound, `E0187`.
    /// `None` after the diagnostic.
    pub(in crate::types) fn refuse_misfit_argument(&mut self, inference: &Inference<'_>, params: &[CheckedType], args: &[BodyArgument]) -> Option<()> {
        if inference.open().is_empty() {
            return Some(());
        }
        for (declared, arg) in params.iter().zip(args) {
            let names_a_parameter = declared.has_param() || self.mentions_open_parameter(declared, inference);
            if !names_a_parameter || self.callable_bound_of(declared).is_some() || self.expressions().generic_function_named(arg.value).is_some() {
                continue;
            }
            let Some(found) = self.argument_type(declared, arg.value) else { continue };
            if !inference.agrees(declared, &found) {
                let (file, span) = (self.file_of_expression(arg.value), self.state.design.expression_node(arg.value).span);
                // `N: Discrete<f64>` is the nature of a carrier: what is none does not satisfy the bound (§5.3.12, §3.8.7)
                if matches!(declared.innermost(), CheckedType::Carrier { nature, .. } if inference.owns(*nature)) && !matches!(found.innermost(), CheckedType::Carrier { .. }) {
                    let message = format!("`{}` does not satisfy the bound of `{}`, which only a discrete carrier does (§3.8.7)", found.name(self.state.design), declared.innermost().name(self.state.design));
                    self.coded(file, "E0187", span, message, "no carrier");
                    return None;
                }
                let message = format!("mismatched types: expected `{}`, found `{}`", declared.name(self.state.design), found.name(self.state.design));
                let code = self.expressions().misfit_code(arg.value);
                self.coded(file, code, span, message, "the argument does not fit the parameter");
                return None;
            }
        }
        Some(())
    }

    /// The width `N` of `logic("10xz")` where nothing else gave it (§22.1.4 rule 3): the length of the literal pattern, to the one
    /// const parameter the function has, when the expected type left it open.
    fn learn_from_literal_pattern(&mut self, inference: &mut Inference<'_>, signature: &GenericSignature, function: DeclarationId, args: &[BodyArgument]) {
        let Some(width) = self.expressions().literal_pattern_width(function, args) else { return };
        let Some(index) = signature.parameters().iter().position(|parameter| matches!(parameter.kind, ParameterKind::Const(_)) && inference.found().get(parameter.declaration).is_none()) else { return };
        inference.give(index, GenericValue::Const(ConstTerm::Value(i128::from(width))));
    }

    /// What a parameter whose type the call found says about the parameters its trait bound writes (`I: IntoIterator<U>` met by
    /// `[f64; 3]` gives `U = f64`): the one `impl` of the trait the type has gives the arguments, as its header writes them
    /// under what the type gives the `impl`'s own parameters. A type with several `impl`s of the trait, or one the header
    /// leaves open, teaches nothing.
    pub(in crate::types) fn learn_through_bounds(&mut self, inference: &mut Inference<'_>, signature: &GenericSignature) {
        for parameter in signature.parameters() {
            let Some(GenericValue::Type(found)) = inference.found().get(parameter.declaration).cloned() else { continue };
            self.learn_from_a_carrier(inference, parameter.declaration, &found);
            if found.has_param() {
                continue;
            }
            for bound in self.bounds_of(parameter.declaration) {
                let GenericBound::Trait { declaration, arguments } = bound else { continue };
                if arguments.is_empty() {
                    continue;
                }
                if let Some(wanted) = BoundCheck::new(self).written_values(declaration, &arguments, &found) {
                    self.learn_from_only_implementation(inference, declaration, &found, &wanted);
                }
            }
        }
    }

    /// The `V` of a bound `Discrete<V>`, `Changes<V>` or `Shared<V>` of the parameter `parameter`, met by the carrier `found`, is what the carrier holds
    /// (§4 rule 11, §5.3). A carrier of a nature parameter holds what a bound of that parameter writes (`N: Discrete<u8>`): one that only
    /// the clause of a supertrait says (`W: Resolve<Driven>`) is no type the use gives, and teaches nothing (§3.8.7).
    fn learn_from_a_carrier(&mut self, inference: &mut Inference<'_>, parameter: DeclarationId, found: &CheckedType) {
        let found = match found {
            CheckedType::Carrier { nature, .. } if self.holds_by_a_clause(*nature) => &CheckedType::Param(*nature),
            other => other,
        };
        let held = match found {
            CheckedType::Carrier { value, .. } => Some((**value).clone()),
            other => self.carriers().history_of_parameter(other).or_else(|| self.carriers().shared_value(other)),
        };
        let Some(held) = held else { return };
        let bounded = CheckedType::Param(parameter);
        let declared = match self.carriers().carrier_of_parameter(bounded.clone()) {
            Some(CheckedType::Carrier { value, .. }) => Some(*value),
            _ => self.carriers().history_of_parameter(&bounded).or_else(|| self.carriers().shared_value(&bounded)),
        };
        if let Some(declared) = declared {
            inference.unify(&declared, &held);
        }
    }

    /// Whether `nature` is a parameter whose bounds write no `Discrete<V>`: what its carriers hold comes from the clause of a supertrait.
    fn holds_by_a_clause(&self, nature: DeclarationId) -> bool {
        matches!(self.state.design.declaration_data(nature).kind, DeclarationKind::GenericParam(_)) && GenericSignature::discrete_bound(self.state.design, nature).is_none()
    }

    /// Unifies the arguments `wanted` a bound writes for the trait `declaration` with those the only `impl` of the trait for
    /// `found` gives it, read under what `found` gives that `impl`'s parameters.
    fn learn_from_only_implementation(&mut self, inference: &mut Inference<'_>, declaration: DeclarationId, found: &CheckedType, wanted: &[GenericValue]) {
        let table = std::rc::Rc::clone(&self.state.traits);
        let entries: Vec<DeclarationId> = {
            let checker = &mut *self;
            table.implementing(found, declaration, &mut |candidate, bound| BoundCheck::new(&mut *checker).satisfies(candidate, bound)).iter().map(|entry| entry.declaration).collect()
        };
        let [entry] = entries.as_slice() else { return };
        let Some((Some(declared), header)) = BoundCheck::new(self).impl_header(*entry, declaration, found) else { return };
        let entry_signature = self.generic_signature(*entry);
        let mut under = Inference::new(&entry_signature);
        under.unify(&declared, found);
        for (wanted, given) in wanted.iter().zip(&header) {
            let given = under.found().apply_value(given);
            if !matches!(&given, GenericValue::Type(ty) if ty.has_param()) {
                inference.unify_value(wanted, &given);
            }
        }
    }

    /// The substitution for every parameter: what was found, else the default, else `E0181` naming
    /// the first parameter left open, a template parameter (`Fn` bound) included. A type found is opened: the values that
    /// give a parameter meet in it (§1.2.11).
    pub(in crate::types) fn complete_arguments(&mut self, inference: &mut Inference<'_>, signature: &GenericSignature, item: DeclarationId, function: DeclarationId, file: FileId, span: Span) -> Option<Substitution> {
        // with no argument to fit, the parameter's own type, which is first, settles the call
        inference.settle_deferred(&mut |_| true);
        let mut substitution = Substitution::new();
        for parameter in signature.parameters() {
            let value = match inference.found().get(parameter.declaration) {
                Some(value) => Some(value.clone()),
                None if parameter.default.is_some() => self.default_argument(parameter, &substitution, file),
                None => None,
            };
            let value = value.map(|value| match value {
                GenericValue::Type(ty) => GenericValue::Type(self.expressions().opened(&ty)),
                other => other,
            });
            let Some(value) = value else {
                let (name, turbofish) = self.callee_names(item, function);
                let (kind, how) = match parameter.kind {
                    ParameterKind::Const(_) => ("const parameter", "an array argument or"),
                    _ => ("type parameter", "an argument or"),
                };
                let message = format!("cannot infer the {kind} `{}` of `{name}`: no argument or expected type gives it; write it as `{turbofish}` (§3.8.7)", parameter.name);
                self.coded(file, "E0181", span, message, &format!("{how} turbofish would give `{}`", parameter.name));
                return None;
            };
            substitution.bind(parameter.declaration, value);
        }
        Some(substitution)
    }

    /// What a diagnostic about the arguments of `item` calls the callee and how the turbofish is written: the item's own
    /// name, or for an `impl` (which has none) `Type::function` and `Type::<..>::function`, naming the function called.
    fn callee_names(&self, item: DeclarationId, function: DeclarationId) -> (String, String) {
        let own = self.state.design.declaration_data(item).name.as_ref().map(|n| n.text.clone());
        if let Some(name) = own {
            return (name.clone(), format!("{name}::<..>"));
        }
        let function_name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let DeclarationKind::Impl(data) = &self.state.design.declaration_data(item).kind else { return (function_name.clone(), format!("{function_name}::<..>")) };
        let PomResolution::Declaration(owner) = self.state.design.type_resolution(data.self_value_type) else { return (function_name.clone(), format!("{function_name}::<..>")) };
        let type_name = self.state.design.declaration_data(owner).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        (format!("{type_name}::{function_name}"), format!("{type_name}::<..>::{function_name}"))
    }
}

/// The stage of `GenericsSolver::learn_in_stages` at which an argument teaches the inference of a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArgumentStage {
    /// An argument with a type of its own, for a parameter no `Lift` impl lifts into.
    Own,
    /// An argument with a type of its own, for a parameter a `Lift` impl may lift into (§3.2.3).
    Lifted,
    /// An argument that waits for the type its position gives (`WaitingForm`).
    Waiting,
}

impl ArgumentStage {
    /// The stages, in the order they teach.
    const ORDER: [ArgumentStage; 3] = [ArgumentStage::Own, ArgumentStage::Lifted, ArgumentStage::Waiting];
}

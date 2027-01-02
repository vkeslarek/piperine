//! Method calls of a const expression: a row of Appendix H applied to the constants of its receiver and arguments (§3.7).

use super::{Bindings, ConstEval, ConstFault};
use piperine_ir::{TypeConstant, ValueMethod};
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind};
use crate::types::{Callee, CalleeMethod, GenericSignature, GenericValue, Substitution};
use super::control::FnValue;
use super::operator_plan::CalledOperator;

impl ConstEval<'_, '_> {
    /// The function the method call `expr` on `recv` runs: a method of the project, or the `impl` a bound picks for the concrete
    /// receiver. `None` for a method of the catalogue.
    pub(super) fn called_method(&mut self, expr: BodyExpressionId, recv: BodyExpressionId) -> Option<DeclarationId> {
        match self.types.callee(expr) {
            Some(Callee::Method(function)) => Some(function),
            Some(Callee::Bound { item }) => self.typed(recv).and_then(|receiver| self.bound_implementation(expr, item, &receiver)),
            _ => None,
        }
    }

    /// `run` under the instance the method call `expr` of `function` on `recv` is: a trait's own body with `Self` the receiver's
    /// type and the trait's parameters the chosen `impl`'s arguments, a function of a generic `impl` with the `impl`'s parameters
    /// the receiver and the call give, and a generic method's own parameters the arguments the check recorded (§3.8.5).
    pub(super) fn in_method_instance<R>(&mut self, expr: BodyExpressionId, function: DeclarationId, recv: BodyExpressionId, run: impl FnOnce(&mut Self) -> Result<R, ConstFault>) -> Result<R, ConstFault> {
        let own = match self.trait_body_substitution(expr, function, recv) {
            Some(own) => Some(own),
            None => self.impl_body_substitution(expr, function, recv)?,
        };
        let own = self.method_own_substitution(expr, function, own);
        // the expressions of the caller are still read inside (`e` of `e.encode()`), so what the enclosing instance binds
        // stays bound under what the method binds over it
        let own = own.map(|own| own.compose(&self.substitution));
        let outer = own.map(|own| self.set_substitution(own));
        let result = run(self);
        if let Some(outer) = outer {
            self.set_substitution(outer);
        }
        result
    }

    /// A method call: a row of the Appendix H catalogue applied to
    /// its receiver and arguments.
    pub(super) fn method(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        // an operator written by its trait's function that the engine runs is that operator (H.10 rule 5, `operator_plan.rs`)
        match self.called_operator(expr) {
            Some(CalledOperator::Unary(operator, operand)) => return self.unary(expr, operator, operand, bindings),
            Some(CalledOperator::Binary(operator, left, right)) => return self.binary(expr, operator, left, right, bindings),
            None => {}
        }
        // a method of the project, or the `impl` a bound picks for the concrete receiver: the function's body over the receiver,
        // then the arguments (generics T35, `dispatch.rs`)
        let row = self.called_row(expr);
        if row.is_none()
            && let Some(function) = self.called_method(expr, recv)
        {
            return self.in_method_instance(expr, function, recv, |this| {
                let operands: Vec<BodyExpressionId> = std::iter::once(recv).chain(args.iter().copied()).collect();
                this.bound_arguments(expr, &operands, bindings).and_then(|arguments| this.apply_value(expr, FnValue::Named(function), arguments, bindings))
            });
        }
        if let Some(method) = row {
            // the rows over arrays, ranges, iterators and `Option`s take closures and composites (`composite.rs`)
            if let Some(result) = self.sequence_row(expr, method, recv, args, bindings) {
                return result;
            }
            if let Some(result) = self.option_row(expr, method, recv, bindings) {
                return result;
            }
            if let Some(result) = self.option_making_row(expr, method, recv, args, bindings) {
                return result;
            }
        }
        if let Some(levels) = self.encoded_levels(expr, recv, args, bindings) {
            return levels;
        }
        let receiver = self.fold(recv, bindings);
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            values.push(self.fold(*arg, bindings));
        }
        if self.types.builtin(expr).is_some() {
            return Err(ConstFault::without_row(expr, "this method in a const expression"));
        }
        let Some(method) = row else {
            return Err(ConstFault::internal(expr, "a method outside the catalogue reached lowering"));
        };
        let (receiver, values) = (receiver?, values.into_iter().collect::<Result<Vec<_>, _>>()?);
        self.known_method(expr, recv, args, method, receiver, values)
    }

    /// `around` (the substitution of the method's `impl` or trait, if any) with the method `function`'s own parameters bound to
    /// the arguments the check recorded for the call `expr`, each read under the substitution being evaluated. `around`
    /// unchanged for a method with no parameters of its own.
    pub(super) fn method_own_substitution(&self, expr: BodyExpressionId, function: DeclarationId, around: Option<Substitution>) -> Option<Substitution> {
        let Some(own) = self.types.method_arguments(expr) else { return around };
        let mut substitution = around.unwrap_or_else(|| self.substitution.clone());
        for (parameter, value) in GenericSignature::of(self.design, function).parameters().iter().zip(own) {
            substitution.bind(parameter.declaration, self.substitution.apply_value(value));
        }
        Some(substitution)
    }

    /// What the body of `function` reads its generic parameters as when it is a trait's own function the call `expr` runs on
    /// `recv`: `Self` the receiver's type, and the trait's own parameters the arguments the chosen `impl` gives the trait
    /// (§3.7.8). `None` for any other function, or a receiver with no type.
    fn trait_body_substitution(&self, expr: BodyExpressionId, function: DeclarationId, recv: BodyExpressionId) -> Option<Substitution> {
        let owner = self.design.declaration_data(function).parent.filter(|owner| matches!(self.design.declaration_data(*owner).kind, DeclarationKind::Trait(_)))?;
        let receiver = self.typed(recv)?;
        let arguments = self.trait_arguments_of_call(expr, owner, &receiver);
        let mut substitution = Substitution::of(&GenericSignature::of(self.design, owner), &arguments);
        substitution.bind(owner, GenericValue::Type(receiver));
        Some(substitution)
    }

    /// What the body of `function` reads the parameters of its generic `impl` as at the call `expr` on `recv`: what the
    /// receiver's type fixes, else the instantiation the check recorded, else what the bound the call is made through chose
    /// (`T = S` of `impl<T: P> A<3, u8> for T`). `None` for a function of no generic `impl`, or when none gives every parameter.
    fn impl_body_substitution(&mut self, expr: BodyExpressionId, function: DeclarationId, recv: BodyExpressionId) -> Result<Option<Substitution>, ConstFault> {
        let Some(owner) = self.design.declaration_data(function).parent.filter(|owner| matches!(self.design.declaration_data(*owner).kind, DeclarationKind::Impl(_)) && self.design.declaration_data(*owner).generics_span.is_some()) else { return Ok(None) };
        let Some(receiver) = self.typed(recv) else { return Ok(None) };
        let arguments = self.types.impl_arguments(function, &receiver).or_else(|| {
            self.types.instantiation(expr).filter(|instantiation| instantiation.item == owner).map(|instantiation| instantiation.arguments.clone())
        }).or_else(|| self.bound_impl_arguments(expr, &receiver));
        let Some(arguments) = arguments else { return Ok(None) };
        // the arguments may be written over the parameters of the instance the call stands in (`M = N`): read here (§3.8.5)
        self.substitution_here(expr, owner, &arguments).map(Some)
    }

    /// `x.encode()` of a `T: Repr` parameter (§2 rules 2 and 3): the levels of the receiver in the layout of the type the instance
    /// gives `T`, level 0 first, as an array of `bool` (`levels.rs`). `None` when the call is no such `encode`.
    pub(super) fn encoded_levels(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        let BodyExpressionKind::MethodCall { method, .. } = &self.design.expression_node(expr).kind else { return None };
        if !self.design.is_library_name(&method.text, crate::pom::LanguageItem::ReprEncode) || !args.is_empty() || self.types.method(expr).is_some() || self.types.builtin(expr).is_some() {
            return None;
        }
        let ty = self.typed(recv)?;
        Some(self.fold(recv, bindings).and_then(|value| self.encoded(expr, &ty, value)))
    }

    /// A catalogue row applied to constants.
    pub(super) fn known_method(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyExpressionId], method: CalleeMethod, receiver: TypeConstant, values: Vec<TypeConstant>) -> Result<TypeConstant, ConstFault> {
        if let Some(number) = self.number_method(expr, recv, args, method, receiver, &values) {
            return number;
        }
        if let TypeConstant::Integer(x) = receiver {
            let ints: Vec<i128> = values.iter().filter_map(|v| if let TypeConstant::Integer(i) = v { Some(*i) } else { None }).collect();
            return match (method, ints.as_slice()) {
                (CalleeMethod::Numeric(ValueMethod::Min), [y]) => Ok(TypeConstant::Integer(x.min(*y))),
                (CalleeMethod::Numeric(ValueMethod::Max), [y]) => Ok(TypeConstant::Integer(x.max(*y))),
                (CalleeMethod::Numeric(ValueMethod::Clamp), [lo, hi]) if lo > hi => Err(ConstFault::crossed_clamp(expr, &lo.to_string(), &hi.to_string())),
                (CalleeMethod::Numeric(ValueMethod::Clamp), [lo, hi]) => Ok(TypeConstant::Integer(x.max(*lo).min(*hi))),
                (CalleeMethod::Numeric(ValueMethod::RemEuclid), [0]) => Err(ConstFault::Panic { expression: expr, what: "a `rem_euclid` by zero".to_string() }),
                (CalleeMethod::Numeric(ValueMethod::RemEuclid), [d]) => Ok(TypeConstant::Integer(x.rem_euclid(*d))),
                (CalleeMethod::Numeric(ValueMethod::Abs | ValueMethod::Signum | ValueMethod::Pow | ValueMethod::SaturatingAdd | ValueMethod::SaturatingSub | ValueMethod::SaturatingMul), _) => {
                    let Some(width) = self.width(expr) else { return Err(ConstFault::without_row(expr, "this method of an integer")) };
                    match (method, ints.as_slice()) {
                        // Arithmetic wraps (§1): `(-128i8).abs()` is `-128`, `2u8.pow(9)` is 0.
                        (CalleeMethod::Numeric(ValueMethod::Abs), []) => Ok(width.wrap(x.abs())),
                        (CalleeMethod::Numeric(ValueMethod::Signum), []) => Ok(TypeConstant::Integer(x.signum())),
                        (CalleeMethod::Numeric(ValueMethod::Pow), [e]) => {
                            let (mut base, mut acc, mut e) = (x, 1i128, *e);
                            while e > 0 {
                                if e & 1 == 1 {
                                    acc = width.wrapped(acc.wrapping_mul(base));
                                }
                                base = width.wrapped(base.wrapping_mul(base));
                                e >>= 1;
                            }
                            Ok(width.wrap(acc))
                        }
                        (CalleeMethod::Numeric(ValueMethod::SaturatingAdd), [y]) => Ok(TypeConstant::Integer(width.clamp(x + *y))),
                        (CalleeMethod::Numeric(ValueMethod::SaturatingSub), [y]) => Ok(TypeConstant::Integer(width.clamp(x - *y))),
                        (CalleeMethod::Numeric(ValueMethod::SaturatingMul), [y]) => Ok(TypeConstant::Integer(width.clamp(x.saturating_mul(*y)))),
                        _ => Err(ConstFault::without_row(expr, "this method of an integer")),
                    }
                }
                (CalleeMethod::Numeric(ValueMethod::AbsDiff) | CalleeMethod::WrappingAdd | CalleeMethod::WrappingSub | CalleeMethod::WrappingMul | CalleeMethod::Numeric(ValueMethod::LeadingZeros | ValueMethod::TrailingZeros | ValueMethod::CountOnes | ValueMethod::RotateLeft | ValueMethod::RotateRight | ValueMethod::DivEuclid), _) => {
                    self.surveyed_integer_method(expr, recv, method, x, &ints)
                }
                _ => Err(ConstFault::without_row(expr, "this method of an integer")),
            };
        }
        // an `f64` row goes through the path of the other float formats, the platform's routines the run calls (Appendix C.2.4)
        let pattern = u128::from(Self::real(recv, receiver)?.to_bits());
        let mut arguments = Vec::with_capacity(values.len());
        for (arg, value) in args.iter().zip(&values) {
            match value {
                TypeConstant::Integer(_) if method == CalleeMethod::Numeric(ValueMethod::Powi) => {}
                _ => arguments.push(u128::from(Self::real(*arg, *value)?.to_bits())),
            }
        }
        let exponent = match values.as_slice() {
            [TypeConstant::Integer(exponent)] => i32::try_from(*exponent).ok(),
            _ => None,
        };
        Self::float_row::<f64>(expr, method, pattern, &arguments, exponent)
    }

    /// The integer rows of the survey (H.1 rules 9 to 13) over an integer of at most 64 bits: `abs_diff` to `div_euclid`, each
    /// computed on the pattern of the receiver's width, as the compiled code does.
    fn surveyed_integer_method(&self, expr: BodyExpressionId, recv: BodyExpressionId, method: CalleeMethod, x: i128, ints: &[i128]) -> Result<TypeConstant, ConstFault> {
        let Some(width) = self.width(recv) else { return Err(ConstFault::without_row(expr, "this method of an integer")) };
        let bits = width.bits;
        let pattern = x.rem_euclid(1i128 << bits) as u128;
        let rotated = |amount: u128| {
            let places = (amount % u128::from(bits)) as u32;
            width.wrap((((pattern << places) | (pattern >> (bits - places))) & ((1u128 << bits) - 1)) as i128)
        };
        match (method, ints) {
            (CalleeMethod::Numeric(ValueMethod::AbsDiff), [y]) => Ok(TypeConstant::Integer((x - *y).abs())),
            (CalleeMethod::WrappingAdd, [y]) => Ok(width.wrap(x + *y)),
            (CalleeMethod::WrappingSub, [y]) => Ok(width.wrap(x - *y)),
            (CalleeMethod::WrappingMul, [y]) => Ok(width.wrap(x.wrapping_mul(*y))),
            (CalleeMethod::Numeric(ValueMethod::LeadingZeros), []) => Ok(TypeConstant::Integer(i128::from(pattern.leading_zeros() - (128 - bits)))),
            (CalleeMethod::Numeric(ValueMethod::TrailingZeros), []) => Ok(TypeConstant::Integer(if pattern == 0 { i128::from(bits) } else { i128::from(pattern.trailing_zeros()) })),
            (CalleeMethod::Numeric(ValueMethod::CountOnes), []) => Ok(TypeConstant::Integer(i128::from(pattern.count_ones()))),
            (CalleeMethod::Numeric(ValueMethod::RotateLeft), [n]) => Ok(rotated(*n as u128)),
            (CalleeMethod::Numeric(ValueMethod::RotateRight), [n]) => Ok(rotated(u128::from(bits) - (*n as u128) % u128::from(bits))),
            (CalleeMethod::Numeric(ValueMethod::DivEuclid), [0]) => Err(ConstFault::Panic { expression: expr, what: "a `div_euclid` by zero".to_string() }),
            (CalleeMethod::Numeric(ValueMethod::DivEuclid), [d]) => Ok(width.wrap(x.div_euclid(*d))),
            _ => Err(ConstFault::without_row(expr, "this method of an integer")),
        }
    }
}

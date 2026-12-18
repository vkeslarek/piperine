//! Method calls of a const expression: a row of Appendix H applied to the constants of its receiver and arguments (§3.7).

use super::{Bindings, ConstEval, ConstFault};
use piperine_ir::{TypeConstant, IrReal};
use crate::refusal::forms::{ConstantForm, ValueForm};
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind};
use crate::types::{Callee, CalleeMethod, CheckedType, GenericSignature, GenericValue, Substitution};
use super::control::FnValue;
use super::CompositeKind;
use super::floats::Ieee754;

impl ConstEval<'_, '_> {
    /// A method call: a row of the Appendix H catalogue applied to
    /// its receiver and arguments.
    pub(super) fn method(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        // a method of the project, or the `impl` a bound picks for the concrete receiver: the function's body over the receiver,
        // then the arguments (generics T35, `dispatch.rs`)
        let called = match self.types.callee(expr) {
            Some(Callee::Method(function)) => Some(function),
            Some(Callee::Bound { item }) => self.typed(recv).and_then(|receiver| self.bound_implementation(expr, item, &receiver)),
            _ => None,
        };
        if let Some(function) = called {
            // a trait's own body runs with `Self` the receiver's type and the trait's parameters the chosen `impl`'s arguments; a
            // function of a generic `impl` with the `impl`'s parameters the receiver and the call give
            let own = self.trait_body_substitution(expr, function, recv).or_else(|| self.impl_body_substitution(expr, function, recv));
            // a generic method reads its own parameters as the arguments the check recorded for this call, after its `impl`'s
            // (§3.8.5), as a body's method call does
            let own = self.method_own_substitution(expr, function, own);
            let outer = own.map(|own| self.set_substitution(own));
            let operands: Vec<BodyExpressionId> = std::iter::once(recv).chain(args.iter().copied()).collect();
            let result = self.bound_arguments(expr, &operands, bindings).and_then(|arguments| self.apply_value(expr, FnValue::Named(function), arguments, bindings));
            if let Some(outer) = outer {
                self.set_substitution(outer);
            }
            return result;
        }
        if let Some(method) = self.types.method(expr) {
            // the rows over arrays, ranges, iterators and `Option`s take closures and composites (`composite.rs`)
            if let Some(result) = self.sequence_row(expr, method, recv, args, bindings) {
                return result;
            }
            if let Some(result) = self.option_row(expr, method, recv, args, bindings) {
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
            return Err(ConstFault::refused(expr, ConstantForm::MethodInConstExpression));
        }
        let Some(method) = self.types.method(expr) else {
            return Err(ConstFault::refused(expr, ValueForm::MethodOutsideCatalogue));
        };
        let (receiver, values) = (receiver?, values.into_iter().collect::<Result<Vec<_>, _>>()?);
        self.known_method(expr, recv, args, method, receiver, values)
    }

    /// `around` (the substitution of the method's `impl` or trait, if any) with the method `function`'s own parameters bound to
    /// the arguments the check recorded for the call `expr`, each read under the substitution being evaluated. `around`
    /// unchanged for a method with no parameters of its own.
    fn method_own_substitution(&self, expr: BodyExpressionId, function: DeclarationId, around: Option<Substitution>) -> Option<Substitution> {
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
    fn impl_body_substitution(&self, expr: BodyExpressionId, function: DeclarationId, recv: BodyExpressionId) -> Option<Substitution> {
        let owner = self.design.declaration_data(function).parent.filter(|owner| matches!(self.design.declaration_data(*owner).kind, DeclarationKind::Impl(_)) && self.design.declaration_data(*owner).generics_span.is_some())?;
        let receiver = self.typed(recv)?;
        let arguments = self.types.impl_arguments(function, &receiver).or_else(|| {
            self.types.instantiation(expr).filter(|instantiation| instantiation.item == owner).map(|instantiation| instantiation.arguments.clone())
        }).or_else(|| self.bound_impl_arguments(expr, &receiver))?;
        Some(Substitution::of(&GenericSignature::of(self.design, owner), &arguments))
    }

    /// `x.encode()` of a `T: Repr` parameter at `bool`, an integer or `f64` (§2 rules 2 and 3): the levels of the receiver,
    /// least significant first, as an array of `bool`. `None` when the call is no such `encode`.
    pub(super) fn encoded_levels(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        let BodyExpressionKind::MethodCall { method, .. } = &self.design.expression_node(expr).kind else { return None };
        if !self.design.is_library_name(&method.text, crate::pom::LanguageItem::ReprEncode) || !args.is_empty() || self.types.method(expr).is_some() || self.types.builtin(expr).is_some() {
            return None;
        }
        let width = match self.typed(recv)? {
            CheckedType::Bool => 1,
            CheckedType::UnsignedInteger(bits) | CheckedType::Integer(bits) => u32::from(bits),
            CheckedType::F64 => 64,
            _ => return None,
        };
        let word = match self.fold(recv, bindings) {
            Ok(TypeConstant::Bool(high)) => i128::from(high),
            Ok(TypeConstant::Integer(value)) => value,
            Ok(TypeConstant::Real(real)) => i128::from(real.get().to_bits()),
            Ok(_) => return Some(Err(ConstFault::refused(expr, ConstantForm::EncodeOfValueThatIsNoScalar))),
            Err(fault) => return Some(Err(fault)),
        };
        let levels = (0..width).map(|level| TypeConstant::Bool((word >> level) & 1 == 1)).collect();
        Some(Ok(self.make(CompositeKind::Array, levels)))
    }

    /// A catalogue row applied to constants.
    pub(super) fn known_method(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyExpressionId], method: CalleeMethod, receiver: TypeConstant, values: Vec<TypeConstant>) -> Result<TypeConstant, ConstFault> {
        if let Some(number) = self.number_method(expr, recv, args, method, receiver, &values) {
            return number;
        }
        let crossed = || Err(ConstFault::Panic { expression: expr, what: "a `clamp` whose lower bound is above its upper bound".to_string() });
        if let TypeConstant::Integer(x) = receiver {
            let ints: Vec<i128> = values.iter().filter_map(|v| if let TypeConstant::Integer(i) = v { Some(*i) } else { None }).collect();
            return match (method, ints.as_slice()) {
                (CalleeMethod::Min, [y]) => Ok(TypeConstant::Integer(x.min(*y))),
                (CalleeMethod::Max, [y]) => Ok(TypeConstant::Integer(x.max(*y))),
                (CalleeMethod::Clamp, [lo, hi]) if lo > hi => crossed(),
                (CalleeMethod::Clamp, [lo, hi]) => Ok(TypeConstant::Integer(x.max(*lo).min(*hi))),
                (CalleeMethod::RemEuclid, [0]) => Err(ConstFault::Panic { expression: expr, what: "a `rem_euclid` by zero".to_string() }),
                (CalleeMethod::RemEuclid, [d]) => Ok(TypeConstant::Integer(x.rem_euclid(*d))),
                (CalleeMethod::IntegerAbs | CalleeMethod::Signum | CalleeMethod::Pow | CalleeMethod::SaturatingAdd | CalleeMethod::SaturatingSub | CalleeMethod::SaturatingMul, _) => {
                    let Some(width) = self.width(expr) else { return Err(ConstFault::refused(expr, ConstantForm::MethodOfInteger)) };
                    match (method, ints.as_slice()) {
                        // Arithmetic wraps (§1): `(-128i8).abs()` is `-128`, `2u8.pow(9)` is 0.
                        (CalleeMethod::IntegerAbs, []) => Ok(width.wrap(x.abs())),
                        (CalleeMethod::Signum, []) => Ok(TypeConstant::Integer(x.signum())),
                        (CalleeMethod::Pow, [e]) => {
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
                        (CalleeMethod::SaturatingAdd, [y]) => Ok(TypeConstant::Integer(width.clamp(x + *y))),
                        (CalleeMethod::SaturatingSub, [y]) => Ok(TypeConstant::Integer(width.clamp(x - *y))),
                        (CalleeMethod::SaturatingMul, [y]) => Ok(TypeConstant::Integer(width.clamp(x.saturating_mul(*y)))),
                        _ => Err(ConstFault::refused(expr, ConstantForm::MethodOfInteger)),
                    }
                }
                (CalleeMethod::AbsDiff | CalleeMethod::WrappingAdd | CalleeMethod::WrappingSub | CalleeMethod::WrappingMul | CalleeMethod::LeadingZeros | CalleeMethod::TrailingZeros | CalleeMethod::CountOnes | CalleeMethod::RotateLeft | CalleeMethod::RotateRight | CalleeMethod::DivEuclid, _) => {
                    self.surveyed_integer_method(expr, recv, method, x, &ints)
                }
                _ => Err(ConstFault::refused(expr, ConstantForm::MethodOfInteger)),
            };
        }
        let x = Self::real(recv, receiver)?;
        if let Some(answer) = self.float_row_of_f64(expr, method, x, &values) {
            return answer;
        }
        let mut reals = Vec::with_capacity(values.len());
        for (arg, value) in args.iter().zip(values) {
            reals.push(Self::real(*arg, value)?);
        }
        let result = match (method, reals.as_slice()) {
            (CalleeMethod::Exp, []) => x.exp(),
            (CalleeMethod::Ln, []) => x.ln(),
            (CalleeMethod::Sqrt, []) => x.sqrt(),
            (CalleeMethod::Abs, []) => x.abs(),
            (CalleeMethod::Floor, []) => x.floor(),
            (CalleeMethod::Min, [y]) => x.min(*y),
            (CalleeMethod::Max, [y]) => x.max(*y),
            // `f64::clamp` panics on crossed or NaN bounds, as the compiled code does.
            (CalleeMethod::Clamp, [lo, hi]) if lo.is_nan() || hi.is_nan() || lo > hi => return crossed(),
            (CalleeMethod::Clamp, [lo, hi]) => x.clamp(*lo, *hi),
            (_, []) => return Ieee754::unary(x, method).map(|value| TypeConstant::Real(IrReal::new(value))).ok_or_else(|| ConstFault::refused(expr, ConstantForm::MethodInConstExpression)),
            (_, [other]) => return Ieee754::binary(x, method, *other).map(|value| TypeConstant::Real(IrReal::new(value))).ok_or_else(|| ConstFault::refused(expr, ConstantForm::MethodInConstExpression)),
            (_, [first, second]) => return Ieee754::ternary(x, method, *first, *second).map(|value| TypeConstant::Real(IrReal::new(value))).ok_or_else(|| ConstFault::refused(expr, ConstantForm::MethodInConstExpression)),
            _ => return Err(ConstFault::refused(expr, ConstantForm::MethodInConstExpression)),
        };
        Ok(TypeConstant::Real(IrReal::new(result)))
    }

    /// The integer rows of the survey (H.1 rules 9 to 13) over an integer of at most 64 bits: `abs_diff` to `div_euclid`, each
    /// computed on the pattern of the receiver's width, as the compiled code does.
    fn surveyed_integer_method(&self, expr: BodyExpressionId, recv: BodyExpressionId, method: CalleeMethod, x: i128, ints: &[i128]) -> Result<TypeConstant, ConstFault> {
        let Some(width) = self.width(recv) else { return Err(ConstFault::refused(expr, ConstantForm::MethodOfInteger)) };
        let bits = width.bits;
        let pattern = x.rem_euclid(1i128 << bits) as u128;
        let rotated = |amount: u128| {
            let places = (amount % u128::from(bits)) as u32;
            width.wrap((((pattern << places) | (pattern >> (bits - places))) & ((1u128 << bits) - 1)) as i128)
        };
        match (method, ints) {
            (CalleeMethod::AbsDiff, [y]) => Ok(TypeConstant::Integer((x - *y).abs())),
            (CalleeMethod::WrappingAdd, [y]) => Ok(width.wrap(x + *y)),
            (CalleeMethod::WrappingSub, [y]) => Ok(width.wrap(x - *y)),
            (CalleeMethod::WrappingMul, [y]) => Ok(width.wrap(x.wrapping_mul(*y))),
            (CalleeMethod::LeadingZeros, []) => Ok(TypeConstant::Integer(i128::from(pattern.leading_zeros() - (128 - bits)))),
            (CalleeMethod::TrailingZeros, []) => Ok(TypeConstant::Integer(if pattern == 0 { i128::from(bits) } else { i128::from(pattern.trailing_zeros()) })),
            (CalleeMethod::CountOnes, []) => Ok(TypeConstant::Integer(i128::from(pattern.count_ones()))),
            (CalleeMethod::RotateLeft, [n]) => Ok(rotated(*n as u128)),
            (CalleeMethod::RotateRight, [n]) => Ok(rotated(u128::from(bits) - (*n as u128) % u128::from(bits))),
            (CalleeMethod::DivEuclid, [0]) => Err(ConstFault::Panic { expression: expr, what: "a `div_euclid` by zero".to_string() }),
            (CalleeMethod::DivEuclid, [d]) => Ok(width.wrap(x.div_euclid(*d))),
            _ => Err(ConstFault::refused(expr, ConstantForm::MethodOfInteger)),
        }
    }

    /// The rows of Appendix H.2 that give an `f64` method a result that is no `f64`, or take an integer argument: the three
    /// tests of a float (`bool`) and `powi` (an `i32` exponent), `None` for any other row.
    fn float_row_of_f64(&self, expr: BodyExpressionId, method: CalleeMethod, x: f64, values: &[TypeConstant]) -> Option<Result<TypeConstant, ConstFault>> {
        match (method, values) {
            (CalleeMethod::IsNan, []) => Some(Ok(TypeConstant::Bool(x.is_nan()))),
            (CalleeMethod::IsFinite, []) => Some(Ok(TypeConstant::Bool(x.is_finite()))),
            (CalleeMethod::IsInfinite, []) => Some(Ok(TypeConstant::Bool(x.is_infinite()))),
            (CalleeMethod::Powi, [TypeConstant::Integer(exponent)]) => Some(i32::try_from(*exponent).map(|e| TypeConstant::Real(IrReal::new(x.powi(e)))).map_err(|_| ConstFault::refused(expr, ConstantForm::PowiByNonConstantExponent))),
            (CalleeMethod::Powi, _) => Some(Err(ConstFault::refused(expr, ConstantForm::PowiByNonConstantExponent))),
            _ => None,
        }
    }
}

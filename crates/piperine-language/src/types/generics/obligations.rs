//! What a definition defers to each instantiation (Q1 (c), part I §3 rule 9, §3.8.9): the
//! `where` of a generic function, an array length built from const parameters meeting another
//! length, and a const expression over const parameters. The checker accepts a generic length
//! wherever a length is wanted and records the obligation under the item; the elaborator
//! discharges it when it instantiates the item, naming the item and its arguments in the
//! error. A call substitutes the arguments it infers and folds the lengths they decide.

use std::collections::BTreeMap;

use crate::msl::Span;
use crate::pom::{DeclarationId, BodyExpressionId, FileId};

use super::GenericsSolver;
use crate::types::{CheckedType, ConstTerm, GenericValue, Length, Nominal, Substitution};

/// One check a generic item owes at each instantiation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Obligation {
    /// The `where` of a generic function: false for an instantiation is `E0127`.
    Where {
        /// The function.
        item: DeclarationId,
        /// The condition, a `bool` const expression over its const parameters.
        condition: BodyExpressionId,
    },
    /// Two array lengths the definition accepted because one is built from const parameters; they
    /// are compared by value for the instantiation.
    SameLength {
        /// Where the two lengths met.
        file: FileId,
        /// The span where they met.
        span: Span,
        /// The length that was wanted.
        expected: Length,
        /// The length that was found.
        found: Length,
        /// What the callee's const params stand for in the definition, when `expected` is a length of the module a generic module
        /// places (`Tri::<M>`): the callee's own params are not the definition's (`GenericsTables::length_under`).
        under: Vec<(DeclarationId, ConstTerm)>,
    },
    /// A const expression over const parameters (an array length `N + 1`), which must fold for the
    /// instantiation.
    Constant {
        /// The expression.
        expression: BodyExpressionId,
        /// Where the expression is written.
        file: FileId,
        /// The expression's span.
        span: Span,
        /// What the callee's const params stand for in the definition, when the expression is written in the module a generic module
        /// places (`Tri::<M>`).
        under: Vec<(DeclarationId, ConstTerm)>,
    },
}

impl GenericsSolver<'_, '_> {
    /// Records `obligation` under the generic function being checked, when there is one.
    pub(in crate::types) fn defer(&mut self, obligation: Obligation) {
        if let Some(item) = self.state.generics.generic_item {
            let list = self.state.result.obligations.entry(item).or_default();
            if !list.contains(&obligation) {
                list.push(obligation);
            }
        }
    }

    /// Whether a value of type `found` may stand where `expected` is wanted ([`CheckedType::fits`]); each pair
    /// of lengths the definition could only accept, not decide, is recorded as an obligation at `at`.
    pub(in crate::types) fn compatible(&mut self, at: BodyExpressionId, found: &CheckedType, expected: &CheckedType) -> bool {
        let (file, span) = (self.file_of_expression(at), self.state.design.expression_node(at).span);
        self.compatible_at(file, span, found, expected)
    }

    /// [`GenericsSolver::compatible`] where the two meet at `span` of `file`, which no expression is.
    pub(in crate::types) fn compatible_at(&mut self, file: FileId, span: Span, found: &CheckedType, expected: &CheckedType) -> bool {
        if !found.fits(expected) || found.fixes_an_opaque_width(expected, &|parameter| self.state.literals.is_caller_parameter(parameter)) {
            return false;
        }
        let deferred = found.deferred_lengths(expected);
        if deferred.iter().any(|(found, expected)| self.lengths_of_the_definition_differ(found, expected)) {
            return false;
        }
        for (found, expected) in deferred {
            let under = self.state.generics.length_under.clone();
            self.defer(Obligation::SameLength { file, span, expected, found, under });
        }
        true
    }

    /// Records the const expression `expr` over const parameters under the generic function being
    /// checked: it must fold for each instantiation.
    pub(in crate::types) fn defer_constant(&mut self, expr: BodyExpressionId) {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let under = self.state.generics.length_under.clone();
        self.defer(Obligation::Constant { expression: expr, file, span, under });
    }

    /// `ty` with the arguments of `substitution` replaced, and each array length, integer width and const
    /// argument that is an expression over const parameters folded now that their values are known (§3.8.3):
    /// `Int<{ N + M }>` of a call with `N = 16` and `M = 8` is `Int<24>`.
    pub(in crate::types) fn substitute(&self, substitution: &Substitution, ty: &CheckedType) -> CheckedType {
        self.fold_expressions(&substitution.apply(ty), &substitution.const_values())
    }

    /// The value of the const expression `expr` over the const parameters in `values`, `None` when it does not fold.
    fn folded(&self, expr: BodyExpressionId, values: &BTreeMap<DeclarationId, u128>) -> Option<u128> {
        crate::types::value::lengths::IntegerFolder::with_values(self.state.design, values.clone()).fold(expr, 16)
    }

    /// `nominal` with its arguments folded, as [`Self::fold_expressions`] does for any type.
    fn fold_nominal(&self, nominal: &Nominal, values: &BTreeMap<DeclarationId, u128>) -> Nominal {
        let arguments = nominal.arguments.iter().map(|argument| match argument {
            GenericValue::Type(held) => GenericValue::Type(self.fold_expressions(held, values)),
            GenericValue::Const(ConstTerm::Expression(expr)) => GenericValue::Const(self.folded(*expr, values).and_then(|n| i128::try_from(n).ok()).map_or(ConstTerm::Expression(*expr), ConstTerm::Value)),
            other => other.clone(),
        });
        Nominal { declaration: nominal.declaration, arguments: arguments.collect() }
    }

    /// Folds the lengths, widths and const arguments of `ty` that are expressions, with the const parameters in `values`.
    fn fold_expressions(&self, ty: &CheckedType, values: &BTreeMap<DeclarationId, u128>) -> CheckedType {
        match ty {
            CheckedType::Array(element, length) => {
                let folded = match length {
                    Length::Generic(ConstTerm::Expression(expr)) => self.folded(*expr, values).and_then(|n| u64::try_from(n).ok()).map_or_else(|| length.clone(), Length::Fixed),
                    other => other.clone(),
                };
                CheckedType::Array(Box::new(self.fold_expressions(element, values)), folded)
            }
            CheckedType::Struct(nominal) => CheckedType::Struct(self.fold_nominal(nominal, values)),
            CheckedType::Enum(nominal) => CheckedType::Enum(self.fold_nominal(nominal, values)),
            CheckedType::Tuple(items) => CheckedType::Tuple(items.iter().map(|item| self.fold_expressions(item, values)).collect()),
            CheckedType::Fn(params, ret, capture) => CheckedType::Fn(params.iter().map(|param| self.fold_expressions(param, values)).collect(), Box::new(self.fold_expressions(ret, values)), capture.clone()),
            CheckedType::GenericInteger { signed, width: ConstTerm::Expression(expr) } => match self.folded(*expr, values).and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0) {
                Some(width) if *signed => CheckedType::Integer(width),
                Some(width) => CheckedType::UnsignedInteger(width),
                None => ty.clone(),
            },
            other => other.clone(),
        }
    }
}

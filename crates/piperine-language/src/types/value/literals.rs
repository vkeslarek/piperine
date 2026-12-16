//! A bare integer literal bound by a `let` takes the type its later uses fix (§1.4.4): in
//! `let mut total = 0; total += k;` with `k: u32`, `total` is a `u32`. The binding starts with
//! the default `i32` (§1.4.2) and stays *open* until a use decides it: a use that requires an
//! integer type fixes it to that type, any read that requires none closes it at `i32`.

use crate::pom::{DeclarationId, BodyExpressionId, BodyExpressionKind, PomResolution};
use crate::msl::lexer::NumberLiteral;

use super::ExpressionTyping;
use crate::types::CheckedType;

impl ExpressionTyping<'_, '_> {
    /// Opens `binding` when its initializer is a bare integer literal that fits `i32`, so a later
    /// use may still give it another integer type.
    pub(super) fn wait_for_use(&mut self, binding: DeclarationId, init: BodyExpressionId) {
        let fits = self.integer_literal_waits(init) && self.integer_literal_value(init).is_some_and(|v| v <= i32::MAX as u128);
        if fits {
            self.state.values.open_literals.insert(binding, init);
        } else if self.float_literal_expression(init) {
            self.state.values.defaulted_floats.insert(binding);
        }
    }

    /// Whether `expr` is a float literal with no suffix, or built of such literals alone by parentheses, negation and arithmetic
    /// (`-1.5`, `(1.5 + 2.5) * 0.5`): its type is the default `f64` unless its position requires another (§1.4.4), whatever
    /// expression holds the literal.
    fn float_literal_expression(&self, expr: BodyExpressionId) -> bool {
        use crate::pom::{BinaryOperator, SyntaxUnaryOperator};
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: inner } => self.float_literal_expression(*inner),
            BodyExpressionKind::Binary { op: BinaryOperator::Add | BinaryOperator::Sub | BinaryOperator::Mul | BinaryOperator::Div | BinaryOperator::Rem, left, right } => self.float_literal_expression(*left) && self.float_literal_expression(*right),
            _ => self.bare_float_literal(expr),
        }
    }

    /// A use of a local bound to a bare float literal where a float type other than `f64` is required: the literal had its
    /// default type, only this later use would fix another, which no later use does (`E0181`, §1.4.4). Whether `expr` was such
    /// a use.
    pub(super) fn refuse_float_fixed_later(&mut self, expr: BodyExpressionId, expected: &CheckedType) -> bool {
        let Some(local) = self.defaulted_float_local(expr).filter(|_| expected.is_other_float()) else { return false };
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let name = self.state.design.declaration_data(local).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let message = format!("the type of `{name}` is fixed only by a later use, as `{}`: a float literal has its default type `f64` (write the literal where `{}` is required, or type `{name}`, §1.4.4)", expected.name(self.state.design), expected.name(self.state.design));
        self.coded(file, "E0181", span, message, "type fixed only by a later use");
        true
    }

    /// The local bound to a float literal expression that `expr` names, through parentheses.
    fn defaulted_float_local(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.defaulted_float_local(*inner),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) if self.state.values.defaulted_floats.contains(&decl) => Some(decl),
                _ => None,
            },
            _ => None,
        }
    }

    /// The value of the bare integer literal `expr`, through parentheses.
    fn integer_literal_value(&self, expr: BodyExpressionId) -> Option<u128> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.integer_literal_value(*inner),
            BodyExpressionKind::Literal(lit) => match &lit.kind {
                crate::pom::LiteralKind::Integer(text) => NumberLiteral::new(text).integer_value(),
                _ => None,
            },
            _ => None,
        }
    }

    /// The open local `expr` names, through parentheses.
    pub(super) fn open_literal_local(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.open_literal_local(*inner),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) if self.state.values.open_literals.contains_key(&decl) => Some(decl),
                _ => None,
            },
            _ => None,
        }
    }

    /// A use of an open local where `expected` is required: an integer type fixes the local and
    /// its literal to it (the literal is range-checked against the new type); any other type
    /// leaves the local open for the plain read, which closes it and reports the mismatch.
    /// Whether `expr` was such a use.
    pub(super) fn fix_open_literal(&mut self, expr: BodyExpressionId, expected: &CheckedType) -> bool {
        let Some(local) = self.open_literal_local(expr) else { return false };
        if !expected.is_integer() {
            return false;
        }
        let Some(literal) = self.state.values.open_literals.remove(&local) else { return false };
        if *expected != CheckedType::Integer(32) {
            let file = self.file_of_expression(literal);
            let span = self.state.design.expression_node(literal).span;
            if let Some(text) = self.integer_literal_text(literal) {
                self.integer_literal(file, span, &text, Some(expected), false);
            }
            self.state.result.expressions[literal.index()] = Some(expected.clone());
            self.state.result.locals.insert(local, expected.clone());
        }
        true
    }
}

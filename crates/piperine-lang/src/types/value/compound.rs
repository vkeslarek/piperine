//! Compound value types (DIG-03): unit enums (part I §2 rule 5), `Option<T>` with `Some`,
//! `None` and the implicit `Some` of an argument (§3.2.3), and tuple `let`s.
//!
//! An enum of the subset has unit variants only and derives `Repr`: its tag is its value. A
//! variant with a payload, an explicit discriminant or a `#[repr]` attribute is outside the
//! subset and refused by name. A tuple is the initializer of a tuple `let` and nothing else:
//! the elaborator gives each component its own local.

use crate::refusal::forms::ValueForm;
use crate::msl::Span;
use crate::pom::{BodyArgument, DeclarationId, BodyExpressionId, BodyExpressionKind, FileId, GenericArgumentNode, GenericArgumentsNode, LanguageItem, PathId};

use super::ExpressionTyping;
use crate::types::CheckedType;

impl ExpressionTyping<'_, '_> {
    /// Whether `decl` carries `#[derive(.., Tr, ..)]` where `Tr` is the library trait `item`.
    pub(in crate::types) fn derives(&self, decl: DeclarationId, item: LanguageItem) -> bool {
        crate::types::traits::derives::DerivedTrait::is_listed(self.state.design, decl, item)
    }

    /// `Option<T>` written with its one type argument.
    pub(in crate::types) fn option_type(&mut self, file: FileId, span: Span, path: PathId) -> Option<CheckedType> {
        let args = self.state.design.path_node(path).segments.last().and_then(|s| s.arguments.clone());
        match &args {
            Some(GenericArgumentsNode::Angle { arguments: args, .. }) if args.len() == 1 => match &args[0] {
                GenericArgumentNode::Type(t) => Some(CheckedType::Option(Box::new(self.lower_type(*t)?))),
                GenericArgumentNode::Const(_) => {
                    self.refuse(file, span, ValueForm::OptionOfConstArgument);
                    None
                }
            },
            _ => {
                self.refuse(file, span, ValueForm::OptionWithoutOneTypeArgument);
                None
            }
        }
    }

    /// `Some(e)`: `Option` of the type of `e`, or of `inner` when the position expects
    /// `Option<inner>`.
    pub(super) fn some(&mut self, expr: BodyExpressionId, args: &[BodyArgument], inner: Option<&CheckedType>) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let [arg] = args else {
            let span = self.state.design.expression_node(expr).span;
            self.arity_mismatch(file, span, 1, args);
            return None;
        };
        match inner {
            Some(inner) => {
                self.check(arg.value, inner);
                Some(CheckedType::Option(Box::new(inner.clone())))
            }
            None => Some(CheckedType::Option(Box::new(self.infer(arg.value)?))),
        }
    }

    /// Whether `expr` is the built-in `None`, through parens.
    pub(super) fn is_none_literal(&self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.is_none_literal(*inner),
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().is_some_and(|segment| self.state.design.language_items().names(segment.resolution, LanguageItem::OptionNone)),
            _ => false,
        }
    }

    /// Whether `expr` is a call of the built-in `Some`, through parens.
    fn is_some_call(&self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.is_some_call(*inner),
            BodyExpressionKind::Call { callee, .. } => self.callee_resolution(*callee).is_some_and(|resolution| self.state.design.language_items().names(resolution, LanguageItem::OptionSome)),
            _ => false,
        }
    }

    /// An argument for a parameter of type `Option<inner>` (§3.2.3): an `Option` as it is, or a
    /// value of type `inner`, read as `Some` of it and recorded so.
    pub(in crate::types) fn option_argument(&mut self, expr: BodyExpressionId, expected: &CheckedType, inner: &CheckedType) {
        if self.is_none_literal(expr) || self.is_some_call(expr) {
            self.check(expr, expected);
            return;
        }
        if self.integer_literal_waits(expr) {
            self.check(expr, inner);
            self.state.result.somes.insert(expr);
            return;
        }
        let Some(found) = self.infer(expr) else { return };
        if self.generics().compatible(expr, &found, expected) {
            return;
        }
        if found == *inner {
            self.state.result.somes.insert(expr);
            return;
        }
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        self.mismatch(file, span, expected, &found);
    }
}

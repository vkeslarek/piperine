//! The forms that take their type from their position (§1.4.2, §1.4.4): an integer or float literal with no suffix, `None`
//! and `Some` of such a form. An argument of a generic call written so teaches the call nothing on its own: the call learns
//! from its other arguments first, then from the type its position gives, and the form takes what they found.

use crate::pom::{BodyExpressionId, BodyExpressionKind, LanguageItem};

use super::ExpressionTyping;
use crate::types::CheckedType;

/// A form whose type its position gives, by what it may become.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::types) enum WaitingForm {
    /// An integer literal with no suffix: any integer type.
    Integer,
    /// A float literal with no suffix: any float type.
    Float,
    /// `None`: any `Option`.
    Nothing,
    /// `Some(e)`: an `Option` whose payload `e` may become.
    Something(Box<WaitingForm>),
}

impl WaitingForm {
    /// Whether the form may become a value of `ty`; a type parameter still open may be anything.
    pub(in crate::types) fn fits(&self, ty: &CheckedType) -> bool {
        match (self, ty) {
            (_, CheckedType::Param(_)) => true,
            (WaitingForm::Integer, ty) => ty.is_integer(),
            (WaitingForm::Float, ty) => ty.is_float() || matches!(ty, CheckedType::GenericFloat { .. }),
            (WaitingForm::Nothing, CheckedType::Option(_)) => true,
            (WaitingForm::Something(payload), CheckedType::Option(inner)) => payload.fits(inner),
            _ => false,
        }
    }
}

impl ExpressionTyping<'_, '_> {
    /// The form `expr` is when its type is the one its position gives, through parentheses; `None` for an expression with a
    /// type of its own (a suffixed literal among them).
    pub(in crate::types) fn waiting_form(&self, expr: BodyExpressionId) -> Option<WaitingForm> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.waiting_form(*inner),
            BodyExpressionKind::Literal(_) if self.integer_literal_waits(expr) => Some(WaitingForm::Integer),
            BodyExpressionKind::Literal(_) if self.bare_float_literal(expr) => Some(WaitingForm::Float),
            BodyExpressionKind::Path(_) if self.is_none_literal(expr) => Some(WaitingForm::Nothing),
            BodyExpressionKind::Call { callee, arguments, .. } if arguments.len() == 1 && self.callee_resolution(*callee).is_some_and(|resolution| self.state.design.language_items().names(resolution, LanguageItem::OptionSome)) => {
                self.waiting_form(arguments[0].value).map(|payload| WaitingForm::Something(Box::new(payload)))
            }
            _ => None,
        }
    }
}

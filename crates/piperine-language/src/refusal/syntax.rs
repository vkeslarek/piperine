//! The forms of the syntax a kind of the object model names: what the checker refuses when it meets an expression or a type
//! it does not type, and the name of a declaration kind. Every `match` is exhaustive with no wildcard arm, so a
//! new kind fails to compile until it is classified.

use super::forms::ValueForm;
use super::RefusedForm;
use crate::pom::{BodyExpressionKind, BodyTypeKind, DeclarationKind};

impl RefusedForm {
    /// The form of an expression the checker does not type.
    pub fn expression(kind: &BodyExpressionKind) -> RefusedForm {
        match kind {
            BodyExpressionKind::Literal(_) => ValueForm::LiteralExpression.into(),
            BodyExpressionKind::Path(_) => ValueForm::PathExpression.into(),
            BodyExpressionKind::Unary { .. } => ValueForm::UnaryExpression.into(),
            BodyExpressionKind::Binary { .. } => ValueForm::BinaryExpression.into(),
            BodyExpressionKind::Assign { .. } => ValueForm::Assignment.into(),
            BodyExpressionKind::Cast { .. } => ValueForm::AsCast.into(),
            BodyExpressionKind::Call { .. } => ValueForm::Call.into(),
            BodyExpressionKind::MethodCall { .. } => ValueForm::MethodCall.into(),
            BodyExpressionKind::Field { .. } => ValueForm::FieldAccess.into(),
            BodyExpressionKind::Index { .. } => ValueForm::IndexExpression.into(),
            BodyExpressionKind::Range { .. } => ValueForm::RangeExpression.into(),
            BodyExpressionKind::Parenthesized(_) => ValueForm::ParenthesizedExpression.into(),
            BodyExpressionKind::Tuple(_) => ValueForm::TupleExpression.into(),
            BodyExpressionKind::Array(_) => ValueForm::ArrayExpression.into(),
            BodyExpressionKind::ArrayRepeat { .. } => ValueForm::ArrayRepeatExpression.into(),
            BodyExpressionKind::Struct { .. } => ValueForm::StructExpression.into(),
            BodyExpressionKind::Block(_) => ValueForm::BlockExpression.into(),
            BodyExpressionKind::If { .. } => ValueForm::IfExpression.into(),
            BodyExpressionKind::Let { .. } => ValueForm::IfLetCondition.into(),
            BodyExpressionKind::Match { .. } => ValueForm::MatchExpression.into(),
            BodyExpressionKind::While { .. } => ValueForm::WhileLoop.into(),
            BodyExpressionKind::Loop { .. } => ValueForm::Loop.into(),
            BodyExpressionKind::For { .. } => ValueForm::ForLoop.into(),
            BodyExpressionKind::Break(_) => ValueForm::Break.into(),
            BodyExpressionKind::Continue => ValueForm::Continue.into(),
            BodyExpressionKind::Return(_) => ValueForm::Return.into(),
            BodyExpressionKind::Closure { .. } => ValueForm::Closure.into(),
            BodyExpressionKind::Try(_) => ValueForm::TryExpression.into(),
            BodyExpressionKind::Error => ValueForm::MalformedExpression.into(),
        }
    }

    /// The form of a type outside the supported subset.
    pub fn type_form(kind: &BodyTypeKind) -> RefusedForm {
        match kind {
            BodyTypeKind::Path(_) => ValueForm::TypeName.into(),
            BodyTypeKind::Array { .. } => ValueForm::ArrayType.into(),
            BodyTypeKind::Tuple(items) if items.is_empty() => ValueForm::UnitType.into(),
            BodyTypeKind::Tuple(_) => ValueForm::TupleType.into(),
            BodyTypeKind::Flip(_) => ValueForm::FlipType.into(),
            // `T?` is never refused: it lowers to `Option<T>`, refused only through its inner type.
            BodyTypeKind::Optional(_) => ValueForm::TypeName.into(),
            BodyTypeKind::FnPointer { .. } => ValueForm::FunctionType.into(),
            BodyTypeKind::Infer => ValueForm::InferredType.into(),
        }
    }

    /// The name of a declaration kind where the subset has none to give: a reached item, or a
    /// name that resolves to one.
    pub fn declaration_name(kind: &DeclarationKind) -> &'static str {
        match kind {
            DeclarationKind::Namespace(_) => "`mod` item",
            DeclarationKind::Use(_) => "`use` item",
            DeclarationKind::Const(_) => "`const` item",
            DeclarationKind::Fn(_) => "`fn` item",
            DeclarationKind::FnParam(_) => "function parameter",
            DeclarationKind::Struct(_) => "`struct` item",
            DeclarationKind::Field(_) => "field",
            DeclarationKind::Enum(_) => "`enum` item",
            DeclarationKind::Variant(_) => "`enum` variant",
            DeclarationKind::Trait(_) => "`trait` item",
            DeclarationKind::Impl(_) => "`impl` item",
            DeclarationKind::GenericParam(_) => "generic parameter",
            DeclarationKind::Nature(_) => "`nature` item",
            DeclarationKind::Module(_) => "`module` item",
            DeclarationKind::Alias(_) => "`alias` item",
            DeclarationKind::Port(_) => "module port",
            DeclarationKind::Param(_) => "module param",
            DeclarationKind::Signal(_) => "`signal` item",
            DeclarationKind::Let(_) => "module-body `let`",
            DeclarationKind::Binding(_) => "binding",
            DeclarationKind::Definition(_) => "definition `=`",
            DeclarationKind::Generation(_) => "generation `for`/`if`",
            DeclarationKind::Behavior(_) => "behavior block",
            DeclarationKind::Reaction(_) => "`on` reaction",
            DeclarationKind::Error => "malformed item",
        }
    }
}

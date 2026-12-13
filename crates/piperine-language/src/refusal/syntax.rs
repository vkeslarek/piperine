//! The forms of the syntax a kind of the object model names: what the checker refuses when it meets an expression, an
//! operator, a statement, a pattern or a type it does not type. Every `match` is exhaustive with no wildcard arm, so a
//! new kind fails to compile until it is classified.

use super::forms::{ItemForm, PatternForm, ValueForm};
use super::RefusedForm;
use crate::pom::{BinaryOperator, DeclarationKind, BodyExpressionKind, BodyPatternKind, BodyStatementKind, BodyTypeKind};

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

    /// The form of a binary operator the checker does not type; `None` for `%`, which every number types (§1.5.22).
    pub fn binary_operator(op: BinaryOperator) -> Option<RefusedForm> {
        Some(match op {
            BinaryOperator::Add => ValueForm::OperatorAdd.into(),
            BinaryOperator::Sub => ValueForm::OperatorSubtract.into(),
            BinaryOperator::Mul => ValueForm::OperatorMultiply.into(),
            BinaryOperator::Div => ValueForm::OperatorDivide.into(),
            BinaryOperator::Rem => return None,
            BinaryOperator::BitXor => ValueForm::OperatorBitXor.into(),
            BinaryOperator::BitAnd => ValueForm::OperatorBitAnd.into(),
            BinaryOperator::BitOr => ValueForm::OperatorBitOr.into(),
            BinaryOperator::Shl => ValueForm::OperatorShiftLeft.into(),
            BinaryOperator::Shr => ValueForm::OperatorShiftRight.into(),
            BinaryOperator::And => ValueForm::OperatorLogicalAnd.into(),
            BinaryOperator::Or => ValueForm::OperatorLogicalOr.into(),
            BinaryOperator::Eq => ValueForm::OperatorEqual.into(),
            BinaryOperator::Ne => ValueForm::OperatorNotEqual.into(),
            BinaryOperator::LessThan => ValueForm::OperatorLess.into(),
            BinaryOperator::LessEqual => ValueForm::OperatorLessOrEqual.into(),
            BinaryOperator::GreaterThan => ValueForm::OperatorGreater.into(),
            BinaryOperator::GreaterEqual => ValueForm::OperatorGreaterOrEqual.into(),
        })
    }

    /// The form of a statement the checker does not type.
    pub fn statement(kind: &BodyStatementKind) -> RefusedForm {
        match kind {
            BodyStatementKind::Let { else_: Some(_), .. } => ValueForm::LetElse.into(),
            BodyStatementKind::Let { .. } => ValueForm::LetStatement.into(),
            BodyStatementKind::Expression { .. } => ValueForm::ExpressionStatement.into(),
            BodyStatementKind::Item(_) => ValueForm::ItemInsideBlock.into(),
            BodyStatementKind::Contribution { .. } => ValueForm::Contribution.into(),
            BodyStatementKind::Commit { .. } => ValueForm::Commit.into(),
            BodyStatementKind::Empty => ValueForm::EmptyStatement.into(),
            BodyStatementKind::Signal(_) => ValueForm::SignalStatement.into(),
            BodyStatementKind::Reaction(_) => ItemForm::OnReaction.into(),
        }
    }

    /// The form of a pattern the checker does not type.
    pub fn pattern(kind: &BodyPatternKind) -> RefusedForm {
        match kind {
            BodyPatternKind::Wild => PatternForm::WildcardPattern.into(),
            BodyPatternKind::Rest => PatternForm::RestPattern.into(),
            BodyPatternKind::Identifier { sub: Some(_), .. } => PatternForm::Pattern.into(),
            BodyPatternKind::Identifier { .. } => PatternForm::BindingPattern.into(),
            BodyPatternKind::Literal(_) => PatternForm::LiteralPattern.into(),
            BodyPatternKind::Path(_) => PatternForm::PathPattern.into(),
            BodyPatternKind::Tuple(_) => PatternForm::TuplePattern.into(),
            BodyPatternKind::TupleStruct { .. } => PatternForm::TupleStructPattern.into(),
            BodyPatternKind::Struct { .. } => PatternForm::StructPattern.into(),
            BodyPatternKind::Or(_) => PatternForm::OrPattern.into(),
            BodyPatternKind::Range { .. } => PatternForm::RangePattern.into(),
            BodyPatternKind::Array(_) => PatternForm::ArrayPattern.into(),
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

    /// The form of a declaration the checker does not type where it is reached.
    pub fn item(kind: &DeclarationKind) -> RefusedForm {
        match kind {
            DeclarationKind::Namespace(_) => ItemForm::ModItem.into(),
            DeclarationKind::Use(_) => ItemForm::UseItem.into(),
            DeclarationKind::Const(_) => ItemForm::ConstItem.into(),
            DeclarationKind::Fn(_) => ItemForm::FnItem.into(),
            DeclarationKind::FnParam(_) => ItemForm::FunctionParameter.into(),
            DeclarationKind::Struct(_) => ItemForm::StructItem.into(),
            DeclarationKind::Field(_) => ItemForm::Field.into(),
            DeclarationKind::Enum(_) => ItemForm::EnumItem.into(),
            DeclarationKind::Variant(_) => ItemForm::EnumVariant.into(),
            DeclarationKind::Trait(_) => ItemForm::TraitItem.into(),
            DeclarationKind::Impl(_) => ItemForm::ImplItem.into(),
            DeclarationKind::GenericParam(_) => ItemForm::GenericParameter.into(),
            DeclarationKind::Nature(_) => ItemForm::NatureItem.into(),
            DeclarationKind::Quantity(_) => ItemForm::NatureQuantity.into(),
            DeclarationKind::Module(_) => ItemForm::ModuleItem.into(),
            // the checker takes an alias at its placements and never reaches it as a declaration; were it reached, it is the
            // item of a module under another name
            DeclarationKind::Alias(_) => ItemForm::ModuleItem.into(),
            DeclarationKind::Port(_) => ItemForm::ModulePort.into(),
            DeclarationKind::Param(_) => ItemForm::ModuleParam.into(),
            DeclarationKind::Signal(_) => ItemForm::SignalItem.into(),
            DeclarationKind::Let(_) => ItemForm::ModuleBodyLet.into(),
            DeclarationKind::Binding(_) => PatternForm::BindingPattern.into(),
            DeclarationKind::Definition(_) => ItemForm::Definition.into(),
            DeclarationKind::Generation(_) => ItemForm::GenerationForIf.into(),
            DeclarationKind::Behavior(_) => ItemForm::BehaviorBlock.into(),
            DeclarationKind::Reaction(_) => ItemForm::OnReaction.into(),
            DeclarationKind::Error => ItemForm::MalformedItem.into(),
        }
    }

    /// The name of a pattern form.
    pub fn pattern_name(kind: &BodyPatternKind) -> &'static str {
        match kind {
            BodyPatternKind::Wild => "wildcard pattern",
            BodyPatternKind::Rest => "rest pattern",
            BodyPatternKind::Identifier { sub: Some(_), .. } => "`@` pattern",
            BodyPatternKind::Identifier { .. } => "binding",
            BodyPatternKind::Literal(_) => "literal pattern",
            BodyPatternKind::Path(_) => "path pattern",
            BodyPatternKind::Tuple(_) => "tuple pattern",
            BodyPatternKind::TupleStruct { .. } => "tuple-struct pattern",
            BodyPatternKind::Struct { .. } => "struct pattern",
            BodyPatternKind::Or(_) => "or-pattern",
            BodyPatternKind::Range { .. } => "range pattern",
            BodyPatternKind::Array(_) => "array pattern",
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
            DeclarationKind::Quantity(_) => "nature quantity",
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

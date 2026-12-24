//! The number widths in the checker: the float type a
//! literal's text names, a float literal typed by its position (§1.4.2), and the range of a float
//! literal in its own format (A.2 rule 8 read per format, `E0909`).

use piperine_numbers::decimal::DecimalText;
use piperine_numbers::format::{BinaryFormat, FloatClass};

use crate::msl::lexer::NumberLiteral;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyExpressionId, BodyExpressionKind, FileId, LiteralKind};

use crate::types::CheckedType;
use super::waiting::OpenLiteralKind;
use super::ExpressionTyping;

/// The text of a literal that is spelled as an integer and carries a float suffix (`2f32`, `2f64`).
pub struct FloatText;

impl FloatText {
    /// The float type the suffix of `text` names, `None` for a text with no float suffix.
    pub fn suffix(text: &str) -> Option<CheckedType> {
        if text.ends_with("f64") {
            Some(CheckedType::F64)
        } else if text.ends_with("f32") {
            Some(CheckedType::F32)
        } else {
            None
        }
    }

    /// Whether `text` is an integer-spelled literal with a float suffix.
    pub fn is(text: &str) -> bool {
        Self::suffix(text).is_some()
    }

    /// The decimal text of a float literal without its type suffix, `_` separators kept for the reader.
    pub fn digits(text: &str) -> &str {
        let trimmed = text.trim_end_matches("f64").trim_end_matches("f32");
        trimmed.strip_suffix('_').unwrap_or(trimmed)
    }

    /// The format a float type is read in; `None` for a type that is no float.
    pub fn format(ty: &CheckedType) -> Option<BinaryFormat> {
        match ty {
            CheckedType::F16 => Some(BinaryFormat::HALF),
            CheckedType::F32 => Some(BinaryFormat::SINGLE),
            CheckedType::F64 => Some(BinaryFormat::DOUBLE),
            CheckedType::F128 => Some(BinaryFormat::QUAD),
            _ => None,
        }
    }
}

impl ExpressionTyping<'_, '_> {
    /// The kind of the number literal with no type suffix `expr` is, through parentheses: a literal whose type is an inference
    /// variable, fixed by its uses (§1.4.2, §1.4.4). `None` for any other expression.
    pub(super) fn open_literal(&self, expr: BodyExpressionId) -> Option<OpenLiteralKind> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.open_literal(*inner),
            BodyExpressionKind::Literal(lit) => match &lit.kind {
                LiteralKind::Float { raw, .. } if NumberLiteral::new(raw).float_suffix().is_empty() => Some(OpenLiteralKind::Float),
                LiteralKind::Integer(text) if !FloatText::is(text) && NumberLiteral::new(text).integer_suffix_text().is_empty() => Some(OpenLiteralKind::Integer),
                _ => None,
            },
            _ => None,
        }
    }

    /// A float literal typed `ty`: `E0909` when its value read in `ty`'s own format is infinite (A.2 rule 8
    /// per format, QD5). `raw` is the literal's text as written, suffix included.
    pub(super) fn check_float_literal(&mut self, file: FileId, span: Span, raw: &str, ty: &CheckedType) {
        let Some(format) = FloatText::format(ty) else { return };
        let digits = FloatText::digits(raw);
        let Some(pattern) = DecimalText::nearest(digits, format) else { return };
        if format.classify(pattern) == FloatClass::Infinite {
            let name = ty.name(self.state.design);
            let message = format!("`{raw}` is out of range: a float literal beyond the range of `{name}`");
            self.report(file, Diagnostic::new("E0909", message, span, "literal out of range").with_help("write a value the type holds, or a wider type"));
        }
    }
}

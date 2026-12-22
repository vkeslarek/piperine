//! The functions of `std` that read the characters of a `str` (`matches_bits`, `logic`, `table_model`, `parse_table`,
//! `parse_hex`; §22.1.4, §22.2.15, §22.6.4): each is typed from the signature its `extern "intrinsic"` declaration writes, as any
//! generic function is, its const generics read from the arguments and from the type the position expects (§1.4.4). What the
//! signature cannot say is the pattern of `logic` and `matches_bits`: one character per level, each of `0 1 x z`, as many
//! as `N` (rule 2 of §22.1.4, `E0702`), and the width `logic("10xz")` gives `N` when no type is expected (rule 3). That the
//! text is known at elaboration the signature says: its parameter is `#[stage(const)]` (row 1 of T1, `E0188`).
//! A project's own function of the same name is another declaration, an ordinary function (§22 rule 3).

use crate::pom::{BodyArgument, BodyExpressionId, BodyExpressionKind, DeclarationId, LanguageItem};

use super::ExpressionTyping;
use crate::types::{ConstTerm, GenericValue, LogicPattern, CheckedType};

impl ExpressionTyping<'_, '_> {
    /// The functions of `std` that read the characters of a `str` the declaration `function` is, by its language item.
    fn text_reader_of(&self, function: DeclarationId) -> Option<LanguageItem> {
        self.state.design.language_items().item(function).filter(|item| item.reads_text())
    }

    /// The number of levels of a `Logic<N>` type, `None` for any other type.
    pub(in crate::types) fn logic_width(&self, ty: &CheckedType) -> Option<u64> {
        let CheckedType::Struct(nominal) = ty else { return None };
        if Some(nominal.declaration) != self.state.design.language_items().declaration(LanguageItem::Logic) {
            return None;
        }
        match nominal.arguments.first() {
            Some(GenericValue::Const(ConstTerm::Value(width))) => u64::try_from(*width).ok(),
            _ => None,
        }
    }

    /// The text of a string literal argument, `None` for any other expression.
    fn literal_pattern(&self, arg: &BodyArgument) -> Option<String> {
        match &self.state.design.expression_node(arg.value).kind {
            BodyExpressionKind::Literal(lit) => lit.str_value(),
            _ => None,
        }
    }

    /// The width `N` of the `Logic<N>` a call of `logic` with a literal pattern gives when no type is expected of it (§22.1.4
    /// rule 3): the pattern's characters. `None` for any other call.
    pub(in crate::types) fn literal_pattern_width(&self, function: DeclarationId, args: &[BodyArgument]) -> Option<u64> {
        if self.text_reader_of(function) != Some(LanguageItem::LogicFunction) {
            return None;
        }
        self.literal_pattern(args.first()?).map(|text| text.chars().count() as u64)
    }

    /// `E0702` when the literal pattern `text` holds another character than `0`, `1`, `x` and `z`, or a length other than
    /// `width` (§22.1.4 rule 2). `None` after the diagnostic.
    fn checked_pattern(&mut self, arg: &BodyArgument, text: &str, width: Option<u64>) -> Option<()> {
        let file = self.file_of_expression(arg.value);
        let span = self.state.design.expression_node(arg.value).span;
        let pattern = match LogicPattern::parse(text) {
            Ok(pattern) => pattern,
            Err(character) => {
                let message = format!("the pattern `{text}` holds `{character}`, which is none of `0`, `1`, `x` and `z` (§22.1.4 rule 2)");
                self.coded(file, "E0702", span, message, "not a level of a pattern");
                return None;
            }
        };
        if let Some(width) = width.filter(|width| *width != pattern.width() as u64) {
            let message = format!("the pattern `{text}` has {} characters, and a `Logic<{width}>` has {width} levels (§22.1.4 rule 2)", pattern.width());
            self.coded(file, "E0702", span, message, "one character per level");
            return None;
        }
        Some(())
    }

    /// What the signature of a call of `function` leaves to the contract: the literal pattern of `logic` and of `matches_bits`
    /// is one character per level of the `Logic<N>` the call is typed at. `result` is the type the call was given.
    pub(in crate::types) fn check_text_reader_call(&mut self, expr: BodyExpressionId, function: DeclarationId, args: &[BodyArgument], result: Option<&CheckedType>) {
        // the width of a `Logic<N>` is read off the struct `std` declares: a `std` without it is a defect, never a pattern left unjudged
        if matches!(self.text_reader_of(function), Some(LanguageItem::LogicFunction | LanguageItem::MatchesBits)) && self.state.design.language_items().declaration(LanguageItem::Logic).is_none() {
            let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
            self.missing_language_item(file, span, LanguageItem::Logic);
            return;
        }
        // that the text is known at stage `const` is the `#[stage(const)]` of its parameter in `std` (row 1, `E0188`)
        let Some(reader) = self.text_reader_of(function) else { return };
        let (levels, pattern) = match Some(reader) {
            Some(LanguageItem::LogicFunction) => (result.and_then(|ty| self.logic_width(ty)), args.first()),
            Some(LanguageItem::MatchesBits) => (args.first().and_then(|subject| self.state.result.expressions[subject.value.index()].clone()).and_then(|ty| self.logic_width(&ty)), args.get(1)),
            _ => return,
        };
        if let Some(pattern) = pattern
            && let Some(text) = self.literal_pattern(pattern)
        {
            self.checked_pattern(pattern, &text, levels);
        }
    }
}

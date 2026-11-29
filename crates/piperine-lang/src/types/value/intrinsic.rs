//! The functions of §22.1, §22.2.15 and §22.6.4 that read the characters of a `str` or a file (`logic`, `matches_bits`, `parse_table`, `parse_hex`,
//! `table_model`), typed by their normative contract at the concrete type; `cast` and `same` are ordinary generic
//! functions of `std/values.msl` since `generics` T55. Each is the stdlib's own declaration, found as a
//! [`LanguageItem`] by its `std` path; a call of one never reaches `signature_parts`, which refuses a generic function
//! and an `extern` one. A project's own function of the same name is another declaration, an ordinary function
//! (§22 rule 3).

use crate::refusal::forms::AnalogForm;
use crate::pom::{BodyArgument, DeclarationId, BodyExpressionId, BodyExpressionKind, LanguageItem};

use super::ExpressionTyping;
use crate::types::generics::bounds::BoundCheck;
use crate::types::{Callee, GenericSignature, ConstTerm, GenericValue, LogicPattern, Nominal, CheckedType};

/// A function of §22.1 the checker types by its contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intrinsic {
    /// `parse_table<Row, const N: usize>(text: str) -> [Row; N]`: the type of the `const` being initialized
    /// gives `Row` and `N` (§22.6.4 rule 2, PI-09).
    ParseTable,
    /// `parse_hex<T, const N: usize>(text: str) -> [T; N]`, `T` an integer type (§22.6.4, PI-09).
    ParseHex,
    /// `table_model<const N: usize>(x: f64, table: [(f64, f64); N], control: str) -> f64` (§22.2.15, PI-10).
    TableModel,
    /// `logic<const N: usize>(pattern: str) -> Logic<N>` (§22.1.4): `N` from the type the context expects, else from the
    /// length of a literal pattern.
    Logic,
    /// `matches_bits<const N: usize>(s: Logic<N>, pattern: str) -> bool` (§22.1.4).
    MatchesBits,
}

impl Intrinsic {
    /// The function the language item `item` is, if it is one of them.
    fn of_item(item: LanguageItem) -> Option<Intrinsic> {
        match item {
            LanguageItem::ParseTable => Some(Intrinsic::ParseTable),
            LanguageItem::ParseHex => Some(Intrinsic::ParseHex),
            LanguageItem::TableModel => Some(Intrinsic::TableModel),
            LanguageItem::LogicFunction => Some(Intrinsic::Logic),
            LanguageItem::MatchesBits => Some(Intrinsic::MatchesBits),
            _ => None,
        }
    }
}

impl ExpressionTyping<'_, '_> {
    /// Which §22.1 function `function` is, when it is the stdlib's own declaration of one.
    pub(super) fn intrinsic_of(&self, function: DeclarationId) -> Option<Intrinsic> {
        self.state.design.language_items().item(function).and_then(Intrinsic::of_item)
    }

    /// A call of one of the two: its type from the arguments, the turbofish or the type the
    /// context expects, the contract's errors reported (`E0701`, `E0702`), the callee recorded.
    pub(super) fn intrinsic_call(&mut self, expr: BodyExpressionId, function: DeclarationId, intrinsic: Intrinsic, args: &[BodyArgument]) -> Option<CheckedType> {
        let expected = self.state.values.call_expected.take().filter(|(at, _)| *at == expr).map(|(_, ty)| ty);
        let result = match intrinsic {
            Intrinsic::ParseTable | Intrinsic::ParseHex => self.parsed_array(expr, function, intrinsic, args, expected)?,
            Intrinsic::TableModel => self.table_model_call(expr, args)?,
            Intrinsic::Logic => self.logic_call(expr, args, expected)?,
            Intrinsic::MatchesBits => self.matches_bits_call(expr, args)?,
        };
        self.state.result.callees.insert(expr, Callee::Intrinsic(intrinsic));
        Some(result)
    }

    /// `parse_table(text)` and `parse_hex(text)`: the text is a `str`, the result the type the `const` being
    /// initialized gives (§22.6.4 rule 2): an array of `f64` or of a tuple of `f64` for a table, of one integer
    /// type for a hex image. `None` after a diagnostic.
    fn parsed_array(&mut self, expr: BodyExpressionId, function: DeclarationId, intrinsic: Intrinsic, args: &[BodyArgument], expected: Option<CheckedType>) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        self.apply(expr, &[CheckedType::Str], args)?;
        let name = if intrinsic == Intrinsic::ParseTable { "parse_table" } else { "parse_hex" };
        let Some(array) = expected.filter(|ty| matches!(ty, CheckedType::Array(..))) else {
            self.refuse_with(file, span, AnalogForm::WhoseResultTypeIsNotWrittenArray, [name.to_string()]);
            return None;
        };
        let CheckedType::Array(element, _) = &array else { return None };
        let element_bound = GenericSignature::of(self.state.design, function).parameters().first().and_then(|parameter| parameter.bounds.first().cloned());
        if let Some(bound) = element_bound
            && !BoundCheck::new(self.checker).satisfies(element, &bound)
        {
            let bound_name = self.checker.generics().bound_name(&bound);
            let message = format!("`{name}` needs an array of `{bound_name}` elements, not `{}` (§22.6.4)", array.name(self.state.design));
            self.coded(file, "E0180", span, message, "the array type does not fit");
            return None;
        }
        Some(array)
    }

    /// `table_model(x, table, control)`: `x` an `f64`, `table` an array of `(f64, f64)` pairs of any length and
    /// `control` a `str`; the value is an `f64` (§22.2.15). `None` after a diagnostic.
    fn table_model_call(&mut self, expr: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let pair = CheckedType::Tuple(vec![CheckedType::F64, CheckedType::F64]);
        let table = match args.get(1).and_then(|arg| self.infer(arg.value)) {
            Some(table @ CheckedType::Array(..)) => table,
            Some(other) => {
                let span = self.state.design.expression_node(args[1].value).span;
                self.checker.mismatch_text(file, span, "[(f64, f64); N]", &other.name(self.checker.state.design));
                return None;
            }
            None => return None,
        };
        if let CheckedType::Array(element, _) = &table
            && **element != pair
        {
            let span = self.state.design.expression_node(args[1].value).span;
            self.checker.mismatch_text(file, span, "[(f64, f64); N]", &table.name(self.checker.state.design));
            return None;
        }
        self.apply(expr, &[CheckedType::F64, table, CheckedType::Str], args)?;
        Some(CheckedType::F64)
    }
}

impl ExpressionTyping<'_, '_> {
    /// The struct `Logic` of the standard library (`std/logic.msl`), when the design holds it.
    fn library_logic(&self) -> Option<DeclarationId> {
        self.state.design.language_items().declaration(LanguageItem::Logic)
    }

    /// The number of levels of a `Logic<N>` type, `None` for any other type.
    pub(in crate::types) fn logic_width(&self, ty: &CheckedType) -> Option<u64> {
        let CheckedType::Struct(nominal) = ty else { return None };
        if Some(nominal.declaration) != self.library_logic() {
            return None;
        }
        match nominal.arguments.first() {
            Some(GenericValue::Const(ConstTerm::Value(width))) => u64::try_from(*width).ok(),
            _ => None,
        }
    }

    /// The text of a string literal argument, `None` for any other expression.
    fn literal_logic_pattern(&self, arg: &BodyArgument) -> Option<String> {
        match &self.state.design.expression_node(arg.value).kind {
            BodyExpressionKind::Literal(lit) => lit.str_value(),
            _ => None,
        }
    }

    /// `E0702` when the literal pattern `text` holds another character than `0`, `1`, `x` and `z`, or a length other than
    /// `width` (§22.1.4 rule 2). The levels it names, `None` after the diagnostic.
    fn checked_pattern(&mut self, arg: &BodyArgument, text: &str, width: Option<u64>) -> Option<usize> {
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
        Some(pattern.width())
    }

    /// `logic(pattern)`: a `Logic<N>`, `N` from the expected type or from the length of the literal pattern.
    fn logic_call(&mut self, expr: BodyExpressionId, args: &[BodyArgument], expected: Option<CheckedType>) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        self.apply(expr, &[CheckedType::Str], args)?;
        let Some(logic) = self.library_logic() else {
            self.missing_language_item(file, span, LanguageItem::Logic);
            return None;
        };
        let wanted = expected.as_ref().and_then(|ty| self.logic_width(ty));
        let literal = self.literal_logic_pattern(&args[0]);
        let width = match (&literal, wanted) {
            (Some(text), wanted) => {
                let length = self.checked_pattern(&args[0], text, wanted)?;
                wanted.unwrap_or(length as u64)
            }
            (None, Some(wanted)) => wanted,
            (None, None) => {
                self.refuse(file, span, AnalogForm::LogicOfPatternThatIsNoLiteral);
                return None;
            }
        };
        let width = i128::from(width);
        let nominal = Nominal { declaration: logic, arguments: vec![GenericValue::Const(ConstTerm::Value(width))] };
        Some(CheckedType::Struct(nominal))
    }

    /// `matches_bits(s, pattern)`: `s` is a `Logic<N>`, a literal pattern has `N` characters; a `bool`.
    fn matches_bits_call(&mut self, expr: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let [subject, pattern] = args else {
            self.apply(expr, &[CheckedType::Unit, CheckedType::Str], args)?;
            return None;
        };
        let found = self.infer(subject.value)?;
        let Some(width) = self.logic_width(&found) else {
            let span = self.state.design.expression_node(subject.value).span;
            self.checker.mismatch_text(file, span, "a `Logic<N>`", &found.name(self.checker.state.design));
            return None;
        };
        self.apply(expr, &[found, CheckedType::Str], args)?;
        if let Some(text) = self.literal_logic_pattern(pattern) {
            self.checked_pattern(pattern, &text, Some(width))?;
        }
        Some(CheckedType::Bool)
    }
}

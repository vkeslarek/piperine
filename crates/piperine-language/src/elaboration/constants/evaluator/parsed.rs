//! `parse_table` and `parse_hex` in a const context (§22.6.4): the text of an `include_str`, or of a
//! `const` that holds one, is read as the array the `const`'s own type asks for (rule 2) and becomes a
//! composite of the evaluator, exactly as an array written out would.

use std::sync::Arc;

use piperine_ir::TypeConstant;
use piperine_numbers::dynamic::DynamicInteger;

use super::composite::CompositeKind;
use super::table_cells::TableRowSite;
use super::{Bindings, ConstEval, ConstFault, Width};
use crate::refusal::forms::ConstantForm;
use crate::elaboration::value::tables::{HexText, TableFault, TableText};
use crate::pom::{BinaryOperator, ConstData, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};
use crate::pom::LanguageItem;
use crate::types::{Callee, Length, CheckedType};

impl ConstEval<'_, '_> {
    /// The function of `std` that reads the characters of a `str` the call `expr` calls (`parse_table`, `logic`, ..), by the
    /// language item of the function the check recorded; `None` for any other call.
    pub(super) fn text_reader(&self, expr: BodyExpressionId) -> Option<LanguageItem> {
        let Some(Callee::Function(function)) = self.types.callee(expr) else { return None };
        self.design.language_items().item(function).filter(|item| item.reads_text())
    }

    /// `parse_table(text)` or `parse_hex(text)` at `expr`, the array its type says: `E0614` when the text does not
    /// fit that type, `E0706` when it is not in the format (`ConstFault::Coded`).
    pub(super) fn parse_array(&mut self, expr: BodyExpressionId, reader: LanguageItem, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let [text_expr] = args else {
            return Err(ConstFault::refused(expr, ConstantForm::ParserCalledWithOtherThanOneText));
        };
        let Some(CheckedType::Array(element, length)) = self.typed(expr) else {
            return Err(ConstFault::refused(expr, ConstantForm::ParserWhoseArrayTypeCheckerDidNot));
        };
        let (source, text) = self.text_of(*text_expr, bindings)?;
        let count = match length {
            Length::Fixed(length) => usize::try_from(length).map_err(|_| ConstFault::refused(expr, ConstantForm::ArrayTooLongToParse))?,
            Length::Generic(_) => return Err(ConstFault::refused(expr, ConstantForm::ParsedArrayWhoseLengthIsGenericArgument)),
        };
        let table = |fault: TableFault| ConstFault::Coded { expression: expr, code: fault.code, message: fault.message, label: "the text parsed here" };
        let elements: Vec<TypeConstant> = match (reader, &*element) {
            (LanguageItem::ParseTable, row_type) => self.parse_table_rows(expr, &source, &text, row_type, count)?,
            (LanguageItem::ParseHex, ty) if ty.is_wide_integer() => {
                let Some((bits, signed)) = ty.integer_shape() else { return Err(ConstFault::refused(expr, ConstantForm::HexImageOfOtherThanIntegers)) };
                let patterns = HexText::new(&source, &text).wide_words(count, bits).map_err(table)?;
                patterns.iter().map(|limbs| self.integer_constant(&DynamicInteger::from_pattern(bits, signed, limbs))).collect()
            }
            (LanguageItem::ParseHex, ty) => {
                let Some(width) = Width::of(ty) else {
                    return Err(ConstFault::refused(expr, ConstantForm::HexImageOfOtherThanIntegers));
                };
                HexText::new(&source, &text).words(count, width.bits, width.signed).map_err(table)?.into_iter().map(TypeConstant::Integer).collect()
            }
            _ => return Err(ConstFault::refused(expr, ConstantForm::ParserOverThisElementType)),
        };
        Ok(self.make(CompositeKind::Array, elements))
    }

    /// The `count` rows of `text`, each a value of `row_type` read cell by cell.
    fn parse_table_rows(&mut self, expr: BodyExpressionId, source: &str, text: &str, row_type: &CheckedType, count: usize) -> Result<Vec<TypeConstant>, ConstFault> {
        let columns = self.table_columns(expr, row_type)?;
        let table = TableText::new(source, text);
        let fault = |fault: TableFault| ConstFault::Coded { expression: expr, code: fault.code, message: fault.message, label: "the text parsed here" };
        let rows = table.cells(columns).map_err(fault)?;
        let mut values = Vec::with_capacity(rows.len());
        for (row, tokens) in rows {
            let site = TableRowSite { expression: expr, source, row };
            values.push(self.read_table_cell(&site, row_type, &mut tokens.iter())?);
        }
        table.ensure_count(values.len(), count).map_err(fault)?;
        Ok(values)
    }

    /// The text `expr` stands for, for a caller outside the evaluator (the control string of a `table_model`).
    pub(in crate::elaboration) fn text_of_expression(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<(String, Arc<str>), ConstFault> {
        self.text_of(expr, bindings)
    }

    /// The text `expr` stands for and how a diagnostic names it: an `include_str` (the resolved file) whose path is itself such
    /// a text (§20: any expression of stage `const` the evaluator reads as a text), a `const` or a module-body `let` that holds
    /// one, or a string literal.
    fn text_of(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<(String, Arc<str>), ConstFault> {
        match self.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.text_of(inner, bindings),
            BodyExpressionKind::Literal(lit) => match lit.str_value() {
                Some(text) => Ok(("a string literal".to_string(), Arc::from(text))),
                None => Err(ConstFault::refused(expr, ConstantForm::StringWithUndefinedEscape)),
            },
            _ if let Some(argument) = self.design.include_str_argument(expr) => {
                if let BodyExpressionKind::Literal(lit) = &self.design.expression_node(argument).kind
                    && lit.str_value().is_none()
                {
                    return Err(ConstFault::refused(expr, ConstantForm::IncludeStrPathWithUndefinedEscape));
                }
                let (_, path) = self.text_of(argument, bindings)?;
                let text = self.included_text(expr, &path)?;
                Ok((format!("`{path}`"), text))
            }
            BodyExpressionKind::Path(_) => match self.path_target(expr) {
                Some(decl) => match &self.design.declaration_data(decl).kind {
                    DeclarationKind::Const(ConstData { value: Some(value), .. }) => {
                        let value = *value;
                        self.text_of(value, bindings)
                    }
                    _ => match Self::body_let_value(self.design, decl) {
                        Some(value) => self.text_of(value, bindings),
                        None => Err(ConstFault::refused(expr, ConstantForm::TextThatIsNoIncludeStrOr)),
                    },
                },
                None => Err(ConstFault::refused(expr, ConstantForm::TextThatIsNoIncludeStrOr)),
            },
            _ => Err(ConstFault::refused(expr, ConstantForm::TextThatIsNoIncludeStrOr)),
        }
    }

    /// The text of the file `path` names, as the call of `include_str` at `call` reads it: resolved against the directory of
    /// the source that holds the call and read the first time it is named (§20 rules 2 to 4); `E0612` or `E0613` at `call`
    /// when it has no text.
    pub(crate) fn included_text(&mut self, call: BodyExpressionId, path: &str) -> Result<Arc<str>, ConstFault> {
        let owner = self.design.declaration_data(self.design.expression_node(call).owner).file;
        let source = self.design.file_data(owner).path.clone();
        self.files.text(source.as_deref(), path).map_err(|fault| ConstFault::File { expression: call, fault })
    }

    /// `a == b`, `a != b`, `a < b`, `a <= b`, `a > b` or `a >= b` of two `str` at `expr`: the `bool` of how their texts compare, by
    /// code point (§1.5, `impl PartialOrd for str`), each text read as [`Self::text_of`] reads it.
    pub(super) fn text_comparison(&mut self, expr: BodyExpressionId, op: BinaryOperator, (lhs, rhs): (BodyExpressionId, BodyExpressionId), bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let (_, left) = self.text_of(lhs, bindings)?;
        let (_, right) = self.text_of(rhs, bindings)?;
        let order = left.cmp(&right);
        Ok(TypeConstant::Bool(match op {
            BinaryOperator::Eq => order.is_eq(),
            BinaryOperator::Ne => order.is_ne(),
            BinaryOperator::LessThan => order.is_lt(),
            BinaryOperator::LessEqual => order.is_le(),
            BinaryOperator::GreaterThan => order.is_gt(),
            BinaryOperator::GreaterEqual => order.is_ge(),
            _ => return Err(ConstFault::refused(expr, ConstantForm::FormInConstExpression)),
        }))
    }

    /// The declaration a path expression names, if it names one.
    fn path_target(&self, expr: BodyExpressionId) -> Option<crate::pom::DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(expr).kind else { return None };
        match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
            Some(PomResolution::Declaration(decl)) => Some(decl),
            _ => None,
        }
    }
}

//! `parse_table` and `parse_hex` in a const context (§22.6.4): the text of an `include_str`, or of a
//! `const` that holds one, is read as the array the `const`'s own type asks for (rule 2) and becomes a
//! composite of the evaluator, exactly as an array written out would. A `str` is a value of the evaluator like any other
//! (§1.2.9): an entry of its arena of texts, which a function that reads characters reads.

use std::sync::Arc;

use piperine_ir::TypeConstant;
use piperine_numbers::dynamic::DynamicInteger;

use super::composite::CompositeKind;
use super::table_cells::TableRowSite;
use crate::elaboration::constants::HeldConstant;
use super::{Bindings, ConstEval, ConstFault, Width};
use crate::elaboration::value::tables::{HexText, TableFault, TableText};
use crate::pom::{BinaryOperator, BodyExpressionId, DeclarationId, BodyExpressionKind, LiteralKind};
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
            return Err(ConstFault::mistyped(expr, "a parser called with other than one text"));
        };
        let Some(CheckedType::Array(element, length)) = self.typed(expr) else {
            return Err(ConstFault::mistyped(expr, "a parser whose array type the checker did not give"));
        };
        let (source, text) = self.text_of(*text_expr, bindings)?;
        let count = match length {
            Length::Fixed(length) => Self::array_count(expr, u128::from(length))?,
            Length::Generic(_) => return Err(ConstFault::without_row(expr, "a parsed array whose length is a generic argument")),
        };
        let table = |fault: TableFault| ConstFault::Coded { expression: expr, code: fault.code, message: fault.message, label: "the text parsed here" };
        let elements: Vec<TypeConstant> = match (reader, &*element) {
            (LanguageItem::ParseTable, row_type) => self.parse_table_rows(expr, &source, &text, row_type, count)?,
            (LanguageItem::ParseHex, ty) if ty.is_wide_integer() => {
                let Some((bits, signed)) = ty.integer_shape() else { return Err(ConstFault::mistyped(expr, "a hex image of other than integers")) };
                let patterns = HexText::new(&source, &text).wide_words(count, bits).map_err(table)?;
                patterns.iter().map(|limbs| self.integer_constant(&DynamicInteger::from_pattern(bits, signed, limbs))).collect()
            }
            (LanguageItem::ParseHex, ty) => {
                let Some(width) = Width::of(ty) else {
                    return Err(ConstFault::mistyped(expr, "a hex image of other than integers"));
                };
                HexText::new(&source, &text).words(count, width.bits, width.signed).map_err(table)?.into_iter().map(TypeConstant::Integer).collect()
            }
            _ => return Err(ConstFault::mistyped(expr, "this parser over this element type")),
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
    pub(crate) fn text_of_expression(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<(String, Arc<str>), ConstFault> {
        self.text_of(expr, bindings)
    }

    /// The text the `Option<str>` `expr` holds, whatever its form: `None` when it holds none. An `expr` of type `str` holds its own.
    pub(crate) fn optional_text_of_expression(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<Option<Arc<str>>, ConstFault> {
        let value = self.fold(expr, bindings)?;
        let held = match self.composite_of(value) {
            Some(option) if matches!(option.kind, CompositeKind::Variant(_)) => option.parts.first().copied(),
            _ => Some(value),
        };
        held.map(|text| self.held_text(expr, text).map(|(_, text)| text)).transpose()
    }

    /// The text `expr` stands for and how a diagnostic names it: the `str` value it evaluates to (§1.2.9), whatever its form (a
    /// string literal, an `include_str`, a `const`, a `let`, a call of a function that returns one, an `if` that chooses one).
    fn text_of(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<(String, Arc<str>), ConstFault> {
        let value = self.fold(expr, bindings)?;
        self.held_text(expr, value)
    }

    /// The text the `str` value `value` of `expr` holds and how a diagnostic names it.
    pub(super) fn held_text(&self, expr: BodyExpressionId, value: TypeConstant) -> Result<(String, Arc<str>), ConstFault> {
        match self.composite_of(value).map(|composite| composite.kind) {
            Some(CompositeKind::Text(index)) => {
                let held = &self.texts[index as usize];
                Ok((held.name.clone(), held.text.clone()))
            }
            // a `str` param holds the index of its text in the design's table (`ValueType::Text`)
            _ if let TypeConstant::Integer(index) = value && let Some(text) = self.remembered_text(index) => Ok(("a `str` param".to_string(), text)),
            _ => Err(ConstFault::mistyped(expr, "a text read from a value that is no `str`")),
        }
    }

    /// The text of the entry `held` of the arena of texts: what a `str` in a tree the evaluator gave out is.
    pub(in crate::elaboration) fn held_text_at(&self, held: u32) -> Arc<str> {
        self.texts[held as usize].text.clone()
    }

    /// The `str` value of the text `text`, named in a diagnostic as `name`: an entry of the arena of texts, which no scope
    /// truncates, so the value stays good wherever it is copied.
    pub(super) fn text_value(&mut self, name: String, text: Arc<str>) -> TypeConstant {
        self.texts.push(HeldText { name, text });
        self.make(CompositeKind::Text((self.texts.len() - 1) as u32), Vec::new())
    }

    /// Binds `name` to the `str` value of `text` in `bindings`: a name the code around an evaluation gives a text (a `str`
    /// param of an inlined function, a `let` of a body).
    pub(in crate::elaboration) fn bind_text(&mut self, bindings: &mut Bindings, name: DeclarationId, text: Arc<str>) {
        let value = self.text_value("a `str` of the body".to_string(), text);
        let tree = self.export(value);
        bindings.bind_composite(name, value, tree);
    }

    /// What the text `text` of an operand that ran already is to a fold.
    pub(in crate::elaboration) fn hold_text(&mut self, text: &str) -> HeldConstant {
        let value = self.text_value("a `str` of the body".to_string(), Arc::from(text));
        HeldConstant::Composite(self.export(value))
    }

    /// The value of the string literal `lit` at `expr`: its text, or the refusal of an undefined escape.
    pub(super) fn literal_text(&mut self, expr: BodyExpressionId, lit: &LiteralKind) -> Result<TypeConstant, ConstFault> {
        let LiteralKind::Str { text, .. } = lit else { return Err(ConstFault::without_row(expr, "this literal")) };
        let (value, bad) = crate::msl::Lexer::unescape(text);
        if !bad.is_empty() {
            return Err(ConstFault::without_row(expr, "a string with an undefined escape"));
        }
        Ok(self.text_value("a string literal".to_string(), Arc::from(value)))
    }

    /// The value of the call `call` of `include_str` whose path is `argument`: the text of the file the path names, read as
    /// any `str` is (§20), named in a diagnostic by the path.
    pub(super) fn include_str_value(&mut self, call: BodyExpressionId, argument: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        if let BodyExpressionKind::Literal(lit) = &self.design.expression_node(argument).kind
            && lit.str_value().is_none()
        {
            return Err(ConstFault::without_row(call, "an `include_str!` path with an undefined escape"));
        }
        let (_, path) = self.text_of(argument, bindings)?;
        let text = self.included_text(call, &path)?;
        Ok(self.text_value(format!("`{path}`"), text))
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
            _ => return Err(ConstFault::without_row(expr, "this operator over two `str`")),
        }))
    }
}

/// One `str` value the evaluator holds: its text, and how a diagnostic names where it came from (a file, a string literal).
#[derive(Debug, Clone)]
pub(super) struct HeldText {
    /// How a diagnostic names the text.
    name: String,
    /// The characters.
    text: Arc<str>,
}

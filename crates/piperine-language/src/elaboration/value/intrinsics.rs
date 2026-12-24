//! The functions of §22.1 that read the characters of a `str`, which no definition can, so they stay intrinsic
//! (`types::value::text_readers`); `cast` and `same` are ordinary generic functions of `std/values.msl` since the `generics` feature:
//!
//! - `logic(p)` is the `Logic<N>` struct whose two planes the pattern names.
//! - `matches_bits(s, p)` compares the planes of `s` against the masks of the pattern; `x` constrains no level.

use super::ValueLowering;
use super::residual_lowering::ResidualValueLowering;
use crate::evaluation::{Evaluator, ResidualLowering};
use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::BodyExpressionId;
use crate::pom::LanguageItem;
use crate::types::{ConstTerm, GenericValue, LogicPattern, Nominal, CheckedType};
use piperine_ir::BinaryOp;

impl ValueLowering<'_, '_, '_> {
    /// A call of the function of `std` `reader` that reads the characters of a `str`, whose call expression is `expr` and its
    /// arguments `args`.
    pub(super) fn lower_intrinsic(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, reader: LanguageItem, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        match (reader, args) {
            (LanguageItem::LogicFunction, [pattern]) => self.lower_logic_pattern(scope, expr, *pattern, origin),
            (LanguageItem::MatchesBits, [subject, pattern]) => self.lower_matches_bits(scope, expr, *subject, *pattern, origin),
            (LanguageItem::TableModel, _) => self.lower_table_model(scope, expr, args, origin),
            (LanguageItem::ParseTable | LanguageItem::ParseHex, _) => self.lower_parsed_array(scope, expr),
            _ => {
                self.elaboration.broken_invariant(scope.values.file, self.state.design.expression_node(expr).span, "a function of §22.1 called with the wrong number of arguments reached lowering");
                None
            }
        }
    }

    /// `parse_table(text)` or `parse_hex(text)` at `expr` wherever it stands: its text is of stage `const` (row 1 of T1, the
    /// `#[stage(const)]` of the parameter), so the call is read at elaboration (§22.6.4 rule 1) and lowers to the array it
    /// reads, as the same call in a `const` does. A text that does not fit or is not in the format is reported as there
    /// (`E0614`, `E0706`).
    fn lower_parsed_array(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        let position = scope.values.position;
        let mut lowering = ResidualValueLowering::new(self, scope);
        let environment = lowering.environment();
        match Evaluator::over(lowering.engine()).known(expr, &environment) {
            Ok(known) => lowering.known(expr, &known),
            Err(fault) => {
                lowering.fault(&fault, position);
                None
            }
        }
    }

    /// The levels of the `Logic<N>` type `ty` (after the instance's substitution), `None` for any other type.
    fn logic_levels(&self, ty: &CheckedType) -> Option<u32> {
        let CheckedType::Struct(Nominal { arguments, .. }) = ty else { return None };
        match arguments.first() {
            Some(GenericValue::Const(ConstTerm::Value(width))) => u32::try_from(*width).ok(),
            _ => None,
        }
    }

    /// The pattern a call names: its text (a literal, or a `str` the front end knows), parsed, and `E0702` for a character
    /// that names no level or a length other than `levels` (§22.1.4 rule 2). `None` after a diagnostic.
    fn call_pattern(&mut self, scope: &ElaboratorScope, pattern: BodyExpressionId, levels: u32) -> Option<LogicPattern> {
        let span = self.state.design.expression_node(pattern).span;
        let Some(text) = self.digital().text_of(scope, pattern) else {
            self.broken_invariant(scope.values.file, span, "a pattern that is not a text known where it is read reached lowering");
            return None;
        };
        let parsed = match LogicPattern::parse(&text) {
            Ok(parsed) => parsed,
            Err(character) => {
                let message = format!("the pattern `{text}` holds `{character}`, which is none of `0`, `1`, `x` and `z` (§22.1.4 rule 2)");
                self.report(scope.values.file, crate::msl::Diagnostic::new("E0702", message, span, "not a level of a pattern"));
                return None;
            }
        };
        if parsed.width() != levels as usize {
            let message = format!("the pattern `{text}` has {} characters, and a `Logic<{levels}>` has {levels} levels (§22.1.4 rule 2)", parsed.width());
            self.report(scope.values.file, crate::msl::Diagnostic::new("E0702", message, span, "one character per level"));
            return None;
        }
        Some(parsed)
    }

    /// `logic(p)`: the struct of the two planes the pattern names.
    fn lower_logic_pattern(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, pattern: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let ty = self.typed(expr)?;
        let (Some(levels), Some(stored)) = (self.logic_levels(&ty), self.value_type(&ty)) else {
            self.elaboration.broken_invariant(scope.values.file, self.state.design.expression_node(expr).span, "a `logic` call whose type is not a `Logic<N>` of known width reached lowering");
            return None;
        };
        let (binary, value) = self.call_pattern(scope, pattern, levels)?.planes();
        let ValueType::Struct(id) = stored else { return None };
        let plane = ValueType::UnsignedInteger(levels);
        let fields = vec![self.emit(Expression::Integer(binary as i128), plane.clone(), origin.clone()), self.emit(Expression::Integer(value as i128), plane, origin.clone())];
        Some(self.emit(Expression::StructOf { value_type: id, fields }, stored, origin))
    }

    /// `matches_bits(s, p)`: both planes of `s` under the masks of the pattern equal what the pattern wants.
    fn lower_matches_bits(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, subject: BodyExpressionId, pattern: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let subject_type = self.typed(subject)?;
        let Some(levels) = self.logic_levels(&subject_type) else {
            self.elaboration.broken_invariant(scope.values.file, self.state.design.expression_node(expr).span, "a `matches_bits` subject that is not a `Logic<N>` of known width reached lowering");
            return None;
        };
        let masks = self.call_pattern(scope, pattern, levels)?.masks();
        let subject = self.lower_expression(scope, subject)?;
        let mut statements = Vec::new();
        let subject = self.read_once(scope, &mut statements, "subject", subject, &origin);
        let plane = ValueType::UnsignedInteger(levels);
        let mut checks = Vec::new();
        for (index, mask, wanted) in [(0u32, masks.binary_mask, masks.binary_wanted), (1, masks.value_mask, masks.value_wanted)] {
            let field = self.emit(Expression::Field { expression: subject, index }, plane.clone(), origin.clone());
            let mask = self.emit(Expression::Integer(mask as i128), plane.clone(), origin.clone());
            let wanted = self.emit(Expression::Integer(wanted as i128), plane.clone(), origin.clone());
            let held = self.emit(Expression::Binary { operator: BinaryOp::BitAnd, left: field, right: mask }, plane.clone(), origin.clone());
            checks.push(self.emit(Expression::Binary { operator: BinaryOp::Eq, left: held, right: wanted }, ValueType::Bool, origin.clone()));
        }
        let matches = self.emit(Expression::Binary { operator: BinaryOp::And, left: checks[0], right: checks[1] }, ValueType::Bool, origin.clone());
        Some(self.after(statements, matches, &origin))
    }
}

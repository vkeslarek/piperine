//! The history of a part of a carrier's value (part II §5.1.7): `s.a.changed()`, `v[1].prev()`. A part has a history of its own, that
//! of an internal carrier an undelayed definition gives the part: it changes where the part does, and its previous value is the part
//! before that change, however the other parts of the carrier moved. A part an index of the run names (`v[k]`) is read as an
//! element of an array of carriers is: each element the indexes can name has its history, in one internal array carrier, and the
//! read takes the one the indexes name when it runs.

use super::elements::{ElementLookup, ElementRef};
use super::DigitalLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind};
use crate::types::{CheckedType, Length};
use piperine_ir::{Carrier, CarrierRole, Drive, Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, ValueType};

/// An index of a part that only the run knows, and the number of elements it chooses among.
#[derive(Clone, Copy)]
struct RunIndex {
    /// The index expression, as written.
    index: BodyExpressionId,
    /// The length of the array it indexes.
    length: u64,
}

impl DigitalLowering<'_, '_, '_> {
    /// The internal carrier that follows the part `expr` of a carrier's value, whose indexes all fold. `None` after a diagnostic.
    pub(super) fn history_carrier(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<u32> {
        if !self.run_indexes(scope, expr)?.is_empty() {
            self.internal_error("the history of a part an index of the run names, read as one carrier");
            return None;
        }
        let origin = self.expression_origin(expr);
        let (value, _) = self.lower_drive_value(scope, expr, None)?;
        let carrier = self.history_of(scope, self.type_of(value), None, &origin);
        self.define_whole(carrier, value, origin);
        Some(carrier)
    }

    /// The element of the histories of the part `expr` that its indexes name, when one of them is known only in the run; `No` for a
    /// part whose indexes all fold, whose history is one carrier ([`Self::history_carrier`]).
    pub(super) fn history_element(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> ElementLookup {
        match self.run_indexes(scope, expr) {
            Some(indexes) if indexes.is_empty() => ElementLookup::No,
            Some(indexes) => self.histories(scope, expr, &indexes).map_or(ElementLookup::Failed, ElementLookup::Found),
            None => ElementLookup::Failed,
        }
    }

    /// The array carrier of the histories of every element `indexes` can name of the part `expr`, each element defined by the part
    /// at those indexes, and the element the indexes name. `None` after a diagnostic.
    fn histories(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, indexes: &[RunIndex]) -> Option<ElementRef> {
        let origin = self.expression_origin(expr);
        let count: u64 = indexes.iter().map(|run| run.length).product();
        let mut values = Vec::new();
        for element in 0..count {
            values.push(self.part_at(scope, expr, indexes, element, &origin)?);
        }
        let held = self.type_of(*values.first()?);
        let carrier = self.history_of(scope, held, Some(count), &origin);
        for (element, value) in (0..count).zip(values) {
            self.state.digital.structure.drives.push(Drive { carrier, value, after: None, origin: origin.clone(), element: Some(element), path: Vec::new() });
        }
        let index = self.chosen_history(scope, expr, indexes, &origin)?;
        Some(ElementRef { carrier, separate: None, index, constant: None })
    }

    /// A new internal carrier of `value_type`, an array of `count` of them when it holds the histories of several elements.
    fn history_of(&mut self, scope: &ElaboratorScope, value_type: ValueType, count: Option<u64>, origin: &IrOrigin) -> u32 {
        let name = format!("{}part${}", self.state.structure.frames[scope.values.frame].prefix, self.state.digital.structure.carriers.len());
        self.add_carrier(Carrier { name, value_type, role: CarrierRole::Internal, initial_value: None, origin: origin.clone(), count })
    }

    /// The part `expr` with each of `indexes` at its place in `element`, the last index varying fastest. `None` after a diagnostic.
    fn part_at(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId, indexes: &[RunIndex], element: u64, origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut fixed = ElaboratorScope::sub_scope(scope);
        let mut left = element;
        for run in indexes.iter().rev() {
            let at = self.wide_integer(left % run.length, origin);
            fixed.digital.array_indexes.insert(run.index, at);
            left /= run.length;
        }
        Some(self.lower_drive_value(&fixed, expr, None)?.0)
    }

    /// The element of the histories the indexes name in the run. With several indexes the part is read first, so one out of range
    /// faults as any read does and never names another element.
    fn chosen_history(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, indexes: &[RunIndex], origin: &IrOrigin) -> Option<LoweredExpr> {
        let [first, rest @ ..] = indexes else { return None };
        let mut chosen = self.values().lower_expression(scope, first.index)?;
        if rest.is_empty() {
            return Some(chosen);
        }
        // the part at the indexes the run gives, read as a part whose indexes are fixed
        let mut fixed = ElaboratorScope::sub_scope(scope);
        for run in indexes {
            let at = self.values().lower_expression(scope, run.index)?;
            fixed.digital.array_indexes.insert(run.index, at);
        }
        let read = self.values().lower_expression(&mut fixed, expr)?;
        let read = self.statement(Statement::Expression(read));
        let wide = ValueType::UnsignedInteger(64);
        chosen = self.emit(Expression::Cast { expression: chosen, to: wide.clone() }, wide.clone(), origin.clone());
        for run in rest {
            let length = self.wide_integer(run.length, origin);
            let scaled = self.emit(Expression::Binary { operator: piperine_ir::BinaryOp::Mul, left: chosen, right: length }, wide.clone(), origin.clone());
            let next = self.values().lower_expression(scope, run.index)?;
            let next = self.emit(Expression::Cast { expression: next, to: wide.clone() }, wide.clone(), origin.clone());
            chosen = self.emit(Expression::Binary { operator: piperine_ir::BinaryOp::Add, left: scaled, right: next }, wide.clone(), origin.clone());
        }
        Some(self.emit(Expression::Block { statements: vec![read], value: Some(chosen) }, wide, origin.clone()))
    }

    /// The indexes written in the part `expr` that do not fold, the outermost array's first. `None` after a diagnostic.
    fn run_indexes(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Vec<RunIndex>> {
        let mut found = Vec::new();
        let mut at = expr;
        loop {
            match self.state.design.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = inner,
                BodyExpressionKind::Field { expression, .. } => at = expression,
                BodyExpressionKind::Index { expression, index } => {
                    // an index given a value stands for it: the part at one element of the histories
                    let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
                    if !scope.digital.array_indexes.contains_key(&index) && self.state.constants.value(index, &bindings).is_err() {
                        let indexed = match self.typed(expression) {
                            Some(CheckedType::Carrier { value, .. }) => Some(*value),
                            other => other,
                        };
                        let Some(CheckedType::Array(_, Length::Fixed(length))) = indexed else {
                            self.internal_error("an index of the run into a value that is no array of a known length");
                            return None;
                        };
                        found.push(RunIndex { index, length });
                    }
                    at = expression;
                }
                _ => break,
            }
        }
        found.reverse();
        Some(found)
    }
}

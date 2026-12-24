//! An array of references written in place (§3.1.6): `let r: [Bit<u8>; 2] = [x, y];` holds no value, and `r` stands for the array
//! literal, each of whose elements names a carrier or a node.
//!
//! An element at an index fixed at elaboration (`r[1]`) is the expression written there, and every form that takes a carrier or a
//! node takes that one ([`DigitalLowering::written_element`]). An element the run picks (`r[n]`) is a reference the run chooses as
//! any other is (`references.rs`): the pair `(which, element)` of the element at the position `n`. An element that is itself such a
//! choice (`[if c { x } else { y }, m[n]]`) is evaluated once, where the array is bound, and held as a reference of its own.
//!
//! An inner array the run picks whole (`w[n]` of `[[x, y], m]`) is that array element by element: read, it is the array of their
//! values; committed to, it is one commit of each inner array under the test of its position; bound to a name, the index is held where
//! the name is bound (`references.rs`).

use super::DigitalLowering;
use super::drive_overlaps::DriveWay;
use super::element_commits::ElementCommitStep;
use super::reactions::{CommitOperand, CommitOperands};
use super::references::{BoundReference, GivenReference, ReferenceName, ReferenceSelection};
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt, TypeConstant, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind};
use crate::types::CheckedType;

impl DigitalLowering<'_, '_, '_> {
    /// Whether `expr` is an array of carriers, of nodes or of params written in place: a literal the checker typed as one, not as the
    /// values it reads.
    pub(super) fn is_written_array(&self, expr: BodyExpressionId) -> bool {
        matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Array(_) | BodyExpressionKind::ArrayRepeat { .. }) && (self.state.types.is_param_array(expr) || matches!(self.typed(expr), Some(ty @ CheckedType::Array(..)) if ty.is_carrier_element()))
    }

    /// The elements of the array `array` written in place, in order: of `[x; N]`, `x` as many times as it has elements.
    pub(super) fn written_items(&self, array: BodyExpressionId) -> Vec<BodyExpressionId> {
        match &self.state.design.expression_node(array).kind {
            BodyExpressionKind::Array(items) => items.clone(),
            BodyExpressionKind::ArrayRepeat { element, len } => {
                let count = self.state.constants.integer(*len).and_then(|count| usize::try_from(count).ok()).unwrap_or(0);
                vec![*element; count]
            }
            _ => Vec::new(),
        }
    }

    /// What names the carrier or the node `expr` is: `named_place`, and of an element of
    /// an array written in place, at an index that folds, the expression written there.
    pub(in crate::elaboration) fn written_element(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> BodyExpressionId {
        let mut at = self.named_place(scope, expr);
        while let Some(element) = self.element_at_its_index(scope, at) {
            at = element;
        }
        at
    }

    /// The expression written at the index of `indexed` in the array it indexes. `None` where that is no array written in place, where
    /// the index does not fold, and where it is past the end.
    fn element_at_its_index(&mut self, scope: &ElaboratorScope, indexed: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Index { expression, index } = self.state.design.expression_node(indexed).kind else { return None };
        let base = self.written_element(scope, expression);
        let array = self.referenced_array(scope, base).map_or(base, |array| self.state.design.inside_parentheses(array));
        if !self.is_written_array(array) {
            return None;
        }
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let Ok(TypeConstant::Integer(at)) = self.state.constants.value(index, &bindings) else { return None };
        let element = self.written_items(array).get(usize::try_from(at).ok()?).copied()?;
        Some(self.item_named(scope, element))
    }

    /// What the element `item` of an array written in place names, as written: a call that returns its own argument is that argument.
    fn item_named(&mut self, scope: &ElaboratorScope, item: BodyExpressionId) -> BodyExpressionId {
        let item = self.named_place(scope, item);
        self.returned_argument(item).unwrap_or(item)
    }

    /// Evaluates once, where the array `array` written in place is bound, each element of it the run chooses: the reference is held by
    /// a local whose `let` is appended to `out`. `None` after a diagnostic.
    pub(super) fn hold_chosen_elements(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, array: BodyExpressionId) -> Option<()> {
        if !self.is_written_array(array) {
            return Some(());
        }
        // the one expression of `[x; N]` is evaluated once
        let mut items = self.written_items(array);
        items.dedup();
        for element in items {
            let element = self.item_named(scope, element);
            // what the element stood for at the array's binding before, in the iteration before of an unrolled loop, is gone
            scope.digital.references.remove(&ReferenceName::Element(element));
            if self.is_written_array(element) {
                self.hold_chosen_elements(scope, out, element)?;
            } else if matches!(self.typed(element), Some(CheckedType::Node(_) | CheckedType::AnyNode)) {
                // a node is no value of the run: what chooses it is judged where it is probed
            } else if matches!(self.element_type(array), Some(CheckedType::Array(..))) {
                self.held_array_reference(scope, out, element)?;
            } else if let GivenReference::Chosen(reference) = self.given_reference(scope, out, element)? {
                scope.digital.references.insert(ReferenceName::Element(element), reference);
            }
        }
        Some(())
    }

    /// The type of the elements of the array `array` written in place.
    fn element_type(&self, array: BodyExpressionId) -> Option<CheckedType> {
        match self.typed(array) {
            Some(CheckedType::Array(element, _)) => Some(*element),
            _ => None,
        }
    }

    /// The value of the carrier the element `element` of an array written in place names. `None` after a diagnostic.
    pub(in crate::elaboration) fn read_written_element(&mut self, scope: &mut ElaboratorScope, element: BodyExpressionId, origin: &IrOrigin) -> Option<LoweredExpr> {
        if let Some(reference) = self.chosen_reference(scope, element) {
            return self.read_reference(scope, &reference, origin.clone());
        }
        match self.is_written_array(element) {
            true => self.read_written_array(scope, element, origin),
            false => self.values().lower_expression(scope, element),
        }
    }

    /// The array of the values of the carriers the array `array` written in place names (§3.1.6: element by element). `None` after a
    /// diagnostic.
    fn read_written_array(&mut self, scope: &mut ElaboratorScope, array: BodyExpressionId, origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut values = Vec::new();
        for element in self.written_items(array) {
            let element = self.item_named(scope, element);
            values.push(self.read_written_element(scope, element, origin)?);
        }
        let element = match values.first() {
            Some(first) => self.type_of(*first),
            None => self.element_type(array).and_then(|element| self.value_type(&element.read_value()))?,
        };
        let value_type = ValueType::Array(Box::new(element), values.len() as u64);
        Some(self.emit(Expression::Array(values), value_type, origin.clone()))
    }

    /// The pair `(which, element)` of the carrier `indexes` name in the array `array` written in place, the first of them one the run
    /// computes: that of each element, under the test of its position. `None` after a diagnostic.
    pub(super) fn lower_picked_element(&mut self, scope: &mut ElaboratorScope, (array, indexes): (BodyExpressionId, &[BodyExpressionId]), origin: &IrOrigin) -> Option<LoweredExpr> {
        let (index, below) = indexes.split_first()?;
        let items = self.written_items(array);
        let index = self.values().lower_expression(scope, *index)?;
        let position = self.checked_position(index, items.len() as u64, origin);
        let mut statements = Vec::new();
        let position = self.held(scope, &mut statements, "reference.position", position, origin);
        let mut pairs = Vec::with_capacity(items.len());
        for item in items {
            let item = self.item_named(scope, item);
            pairs.push(self.values().lower_in_block(scope, |values, scope| values.digital().lower_picked_item(scope, (item, below), origin))?);
        }
        // an array of no element has no position the run could compute
        let Some(mut chosen) = pairs.pop() else { return Some(self.fault_of_no_element(&ReferenceSelection::value_type(), origin)) };
        for (at, pair) in pairs.into_iter().enumerate().rev() {
            let wanted = self.wide_integer(at as u64, origin);
            let condition = self.emit(Expression::Binary { operator: BinaryOp::Eq, left: position, right: wanted }, ValueType::Bool, origin.clone());
            chosen = self.emit(Expression::If { condition, then: pair, otherwise: chosen }, ReferenceSelection::value_type(), origin.clone());
        }
        Some(self.values().after_statements(statements, chosen))
    }

    /// The pair of the carrier the indexes `below` name in the element `item` of an array written in place, `item` itself with none.
    /// `None` after a diagnostic.
    fn lower_picked_item(&mut self, scope: &mut ElaboratorScope, (item, below): (BodyExpressionId, &[BodyExpressionId]), origin: &IrOrigin) -> Option<LoweredExpr> {
        let item = self.written_element(scope, item);
        if below.is_empty() {
            return self.lower_reference_given(scope, item, origin);
        }
        let array = self.array_reference(scope, item)?;
        let (root, mut indexes) = self.indexed_name(scope, array);
        indexes.extend(below);
        if self.is_written_array(root) {
            return self.lower_picked_element(scope, (root, &indexes), origin);
        }
        let named = self.element_at(scope, array, (root, indexes));
        self.lower_looked_up_place(scope, array, named, origin)
    }

    /// The reference a read or a commit at `expr` goes through where it is no one carrier: the choice made before that it names, or the
    /// one made now, held by a local whose `let` is appended to `out`: the element of an array written in place the run picks.
    /// `Some(None)` where `expr` names one carrier, `None` after a diagnostic.
    pub(super) fn reference_at(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, expr: BodyExpressionId) -> Option<Option<BoundReference>> {
        let named = self.written_element(scope, expr);
        if let Some(reference) = self.chosen_reference(scope, named) {
            return Some(Some(reference));
        }
        let (root, indexes) = self.indexed_name(scope, named);
        let is_picked = !indexes.is_empty() && self.is_written_array(root);
        // an element read where the array was bound with no statement before it (a parameter of a closure)
        let is_chosen_element = named != self.named_place(scope, expr) && !self.names_one_carrier(scope, named, 0);
        if !is_picked && !is_chosen_element {
            return Some(None);
        }
        self.bound_reference(scope, out, named).map(Some)
    }

    /// The fault of an element of an array of no carrier, at the type `value_type` (§1 rule 11).
    pub(in crate::elaboration) fn fault_of_no_element(&mut self, value_type: &ValueType, origin: &IrOrigin) -> LoweredExpr {
        let text = self.state.builder.text("the element is out of range for an array of 0 carriers (§1 rule 11)");
        let why = self.emit(Expression::Integer(i128::from(text)), ValueType::Text, origin.clone());
        self.values().emit_panic(why, None, value_type, origin.clone())
    }

    /// What `read` gives of the reference the receiver `receiver` goes through, once the choice is made. `None` where the receiver names
    /// one carrier, `Some(None)` after a diagnostic.
    pub(super) fn read_through_reference(&mut self, scope: &mut ElaboratorScope, receiver: BodyExpressionId, origin: IrOrigin, read: impl FnOnce(&mut Self, &ElaboratorScope, &BoundReference, IrOrigin) -> Option<LoweredExpr>) -> Option<Option<LoweredExpr>> {
        let mut statements = Vec::new();
        let reference = match self.reference_at(scope, &mut statements, receiver) {
            Some(Some(reference)) => reference,
            Some(None) => return None,
            None => return Some(None),
        };
        let value = read(self, scope, &reference, origin);
        Some(value.map(|value| self.values().after_statements(statements, value)))
    }

    /// The commit of the array `operands` give to the array `array` written in place, whole: that of each element of it to the carrier
    /// written there (§5.1.8), the value and the delay evaluated once. `false` after a diagnostic.
    pub(super) fn commit_written_array(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, array: BodyExpressionId, operands: CommitOperands) -> bool {
        let origin = self.expression_origin(array);
        let Some((value, after)) = self.held_operands(scope, out, operands, &origin) else { return false };
        for (at, element) in self.written_items(array).into_iter().enumerate() {
            let element = self.item_named(scope, element);
            let part = self.array_part(value, at as u64, &origin);
            let of_element = CommitOperands { value: CommitOperand::Lowered(part), after: after.map(CommitOperand::Lowered) };
            if !self.commit_operands(scope, out, element, of_element) {
                return false;
            }
        }
        true
    }

    /// The array written in place and the indexes of the inner array of it `place` names whole (`w[n]` of `[[x, y], m]`), the first of
    /// them one the run computes: no one carrier, so a commit to it is that of each element. `None` for any other place.
    pub(super) fn picked_array(&mut self, scope: &ElaboratorScope, place: BodyExpressionId) -> Option<(BodyExpressionId, Vec<BodyExpressionId>)> {
        let (array, indexes) = self.indexed_name(scope, place);
        let is_picked = !indexes.is_empty() && self.is_written_array(array) && self.typed(array)?.array_levels() > indexes.len();
        is_picked.then_some((array, indexes))
    }

    /// The commit of the array `operands` give to the inner array the indexes `indexes` name in the array `array` written in place, for
    /// the commit written at `place`: that of each element of it (§5.1.8), the value and the delay evaluated once, the indexes before. `false`
    /// after a diagnostic.
    pub(super) fn commit_picked_array(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (place, array, indexes): (BodyExpressionId, BodyExpressionId, &[BodyExpressionId]), operands: CommitOperands) -> bool {
        let origin = self.expression_origin(place);
        let Some(given) = self.held_operands(scope, out, operands, &origin) else { return false };
        self.commit_picked(scope, out, (place, array, indexes), given, &origin).is_some()
    }

    /// [`Self::commit_picked_array`] of the value and the delay `given`: the commit to each element of `array` under the test of its
    /// position, appended to `out`. `None` after a diagnostic.
    fn commit_picked(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (place, array, indexes): (BodyExpressionId, BodyExpressionId, &[BodyExpressionId]), given: (LoweredExpr, Option<LoweredExpr>), origin: &IrOrigin) -> Option<()> {
        let (index, below) = indexes.split_first()?;
        let items = self.written_items(array);
        if items.is_empty() {
            let fault = self.fault_of_no_element(&ValueType::Unit, origin);
            out.push(self.statement(Statement::Expression(fault)));
            return Some(());
        }
        let index = self.values().lower_expression(scope, *index)?;
        let position = self.checked_position(index, items.len() as u64, origin);
        let position = self.held(scope, out, "reference.position", position, origin);
        let mut commits = Vec::with_capacity(items.len());
        for item in items {
            commits.push(self.values().lower_in_block(scope, |values, scope| {
                let mut statements = Vec::new();
                values.digital().commit_picked_item(scope, &mut statements, (place, item, below), given, origin)?;
                Some(values.emit(Expression::Block { statements, value: None }, ValueType::Unit, origin.clone()))
            })?);
        }
        let mut chosen = commits.pop()?;
        for (at, commit) in commits.into_iter().enumerate().rev() {
            let wanted = self.wide_integer(at as u64, origin);
            let condition = self.emit(Expression::Binary { operator: BinaryOp::Eq, left: position, right: wanted }, ValueType::Bool, origin.clone());
            chosen = self.emit(Expression::If { condition, then: commit, otherwise: chosen }, ValueType::Unit, origin.clone());
        }
        out.push(self.statement(Statement::Expression(chosen)));
        Some(())
    }

    /// The commit of `given` to the array the indexes `below` name in the element `item` of an array written in place, `item` itself with
    /// none, for the commit written at `place`. `None` after a diagnostic.
    fn commit_picked_item(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (place, item, below): (BodyExpressionId, BodyExpressionId, &[BodyExpressionId]), given: (LoweredExpr, Option<LoweredExpr>), origin: &IrOrigin) -> Option<()> {
        let item = self.item_named(scope, item);
        if below.is_empty() {
            let operands = CommitOperands { value: CommitOperand::Lowered(given.0), after: given.1.map(CommitOperand::Lowered) };
            return self.commit_operands(scope, out, item, operands).then_some(());
        }
        let array = self.array_reference(scope, item)?;
        let (root, mut indexes) = self.indexed_name(scope, array);
        indexes.extend(below);
        if self.is_written_array(root) {
            return self.commit_picked(scope, out, (place, root, &indexes), given, origin);
        }
        let steps = indexes.into_iter().map(ElementCommitStep::Index).collect();
        let target = self.target_of_steps(scope, item, (root, steps))?;
        self.record_drive_site(&target, DriveWay::Commit, scope.values.file, self.state.design.expression_node(place).span);
        self.commit_target(scope, out, (place, &target), given).then_some(())
    }
}

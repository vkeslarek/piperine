//! Ranges and iterators held as values (Appendix H.6 and H.7 rule 1): given by a call, held in a field, chosen in the run,
//! assigned.
//!
//! A chain written where it is read is lowered as the loop it is (`iterators.rs`), and a `let` or a parameter bound to one
//! stands for it. Everywhere else the value is one of its MSL type:
//!
//! - `Range<T>` is the tuple `(low, high, has_low, has_high, inclusive)`; a bound the range does not have is the zero of `T`, read
//!   under its flag only.
//! - `Iterator<T>` is the tuple `(length)`: the number of positions, and the function that gives what stands at a position,
//!   `(true, element)`, or `(false, zero)` where a `filter` left the element out. `at` captures by value the sources, evaluated once
//!   where the iterator is made, and what the closures of its adaptors read. A closure runs when a position is asked (H.7 rule 4);
//!   the ones before an `enumerate` or a `zip` of filtered elements run once where the iterator is made, which gathers what passes
//!   (`filtered_sequences.rs`); the closures of a `const` ran when it was folded, and its elements are constants: no closure has an effect, so when one runs shows nowhere but in how often it does.

use super::iterators::{LoopBody, SequenceReading};
use super::ValueLowering;
use piperine_ir::{BinaryOp, BuildFunctionSpec, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Place, Statement, StatementId as LoweredStmt, UnaryOp, ValueType};

use crate::elaboration::constants::ConstTree;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind};
use crate::types::{CalleeMethod, CheckedType};

/// A range value held in a local, its parts read.
pub(super) struct HeldRange {
    /// The low bound, the zero of its type when the range has none.
    pub(super) low: LoweredExpr,
    /// The high bound, the zero of its type when the range has none.
    pub(super) high: LoweredExpr,
    /// Whether the range has a low bound.
    has_low: LoweredExpr,
    /// Whether the range has a high bound.
    has_high: LoweredExpr,
    /// Whether the high bound is included.
    pub(super) inclusive: LoweredExpr,
}

/// An iterator value held in locals.
pub(super) struct HeldIterator {
    /// The local holding the function that gives what stands at a position.
    pub(super) function: u32,
    /// The type of an element.
    pub(super) element: ValueType,
    /// The number of positions, a local read.
    pub(super) length: LoweredExpr,
}

impl ValueLowering<'_, '_, '_> {
    /// The IR type of a range over `element`.
    pub(super) fn range_type(element: ValueType) -> ValueType {
        ValueType::Tuple(vec![element.clone(), element, ValueType::Bool, ValueType::Bool, ValueType::Bool])
    }

    /// The IR type of an iterator over `element`.
    pub(super) fn iterator_type(element: ValueType) -> ValueType {
        let position = ValueType::UnsignedInteger(64);
        ValueType::Tuple(vec![position.clone(), ValueType::Fn(vec![position], Box::new(ValueType::Tuple(vec![ValueType::Bool, element])))])
    }

    /// Whether the name `name`, bound to `source` by a `let` or a call, stands for the chain written there and holds no value: it
    /// is a range or an iterator nothing assigns, `source` is written as one, and no local it reads is assigned after it.
    pub(in crate::elaboration) fn stands_for_sequence(&mut self, scope: &ElaboratorScope, name: DeclarationId, source: BodyExpressionId) -> bool {
        let sequence = matches!(self.typed_local(name), Some(CheckedType::Iterator { .. } | CheckedType::Range { .. }));
        if !sequence || self.state.types.is_assigned(name) || !self.is_written_sequence(scope, source) {
            return false;
        }
        // the caller's locals are not assigned while the call runs
        matches!(self.state.design.declaration_data(name).kind, DeclarationKind::FnParam(_)) || self.analog().chooses_as_bound(source)
    }

    /// Whether `expr` is written as a chain: a range expression, or adaptors over an array, a range or a name that stands for one.
    /// Its bounds and its arrays run where the chain is read, so each only gives its value: a chain over any other is a value,
    /// made where it is written.
    fn is_written_sequence(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let expr = self.state.design.inside_parentheses(expr);
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Range { low, high, .. } => [low, high].into_iter().flatten().all(|bound| self.only_gives_its_value(bound)),
            BodyExpressionKind::Path(_) => self.written_source(scope, expr).is_some(),
            _ if self.gives_iterator(expr) => {
                // the receiver, and the other source of a `zip`: an adaptor's closure is no source
                let sources = if self.state.constants.called_row(expr) == Some(CalleeMethod::IteratorZip) { 2 } else { 1 };
                self.state.design.called_operands(expr).into_iter().take(sources).all(|source| match self.typed(source) {
                    Some(CheckedType::Array(..)) => self.only_gives_its_value(source),
                    _ => self.is_written_sequence(scope, source),
                })
            }
            _ => false,
        }
    }

    /// Whether the call `expr` of a method, by the dot or by its path, is `iter()` of an array or an adaptor of H.7.
    fn gives_iterator(&mut self, expr: BodyExpressionId) -> bool {
        matches!(
            self.state.constants.called_row(expr),
            Some(CalleeMethod::ArrayIter | CalleeMethod::IteratorMap | CalleeMethod::IteratorFilter | CalleeMethod::IteratorEnumerate | CalleeMethod::IteratorZip | CalleeMethod::IteratorRev)
        )
    }

    /// The chain the name `expr` stands for ([`Self::stands_for_sequence`]); `None` for any other expression.
    pub(super) fn written_source(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let name = self.state.design.path_declaration(expr)?;
        if scope.values.local_index.contains_key(&name) {
            return None;
        }
        let source = scope.values.let_sources.get(&name).copied()?;
        self.stands_for_sequence(scope, name, source).then_some(source)
    }

    /// The value of type `ty` the range or the iterator `expr` is, where it is written as one or named by a name that stands for
    /// one. `None` for any other expression, whose form gives its value; `Some(None)` after a diagnostic.
    pub(super) fn lower_sequence_value(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: &ValueType, origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        if !matches!(ty, ValueType::Tuple(_)) || !matches!(self.typed(expr), Some(CheckedType::Iterator { .. } | CheckedType::Range { .. })) {
            return None;
        }
        match self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Range { low, high, inclusive } => Some(self.lower_range_value(scope, (low, high, inclusive), ty, origin)),
            _ if self.gives_iterator(expr) => Some(self.lower_iterator_value(scope, expr, ty, origin)),
            BodyExpressionKind::Path(_) => {
                self.written_source(scope, expr)?;
                let name = self.state.design.path_declaration(expr)?;
                Some(self.read_let_source(scope, name))
            }
            _ => None,
        }
    }

    /// The range expression with the bounds `low` and `high` as a value of type `ty`. `None` after a diagnostic.
    fn lower_range_value(&mut self, scope: &mut ElaboratorScope, (low, high, inclusive): (Option<BodyExpressionId>, Option<BodyExpressionId>, bool), ty: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut parts = Vec::with_capacity(5);
        for bound in [low, high] {
            parts.push(match (bound, ty) {
                (Some(bound), _) => self.lower_expression(scope, bound)?,
                (None, ValueType::Tuple(types)) => self.zero(types.first()?, origin.clone())?,
                (None, _) => return None,
            });
        }
        for flag in [low.is_some(), high.is_some(), inclusive] {
            parts.push(self.emit(Expression::Bool(flag), ValueType::Bool, origin.clone()));
        }
        Some(self.emit(Expression::Tuple(parts), ty.clone(), origin.clone()))
    }

    /// The chain `expr` as a value of type `ty`: its sources evaluated once, then the function of its positions. `None` after a
    /// diagnostic.
    fn lower_iterator_value(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        // the closures of the adaptors capture by value where the iterator is made (§1.4.6)
        let (restored, mut statements) = self.copy_captured(scope, expr);
        let parts = self.lower_iterator_parts(scope, expr, ty, &mut statements, origin);
        scope.values.local_index.extend(restored);
        let value = self.emit(Expression::Tuple(parts?), ty.clone(), origin.clone());
        Some(self.emit(Expression::Block { statements, value: Some(value) }, ty.clone(), origin.clone()))
    }

    /// The length and the function of the iterator `expr` of type `ty`, what they need evaluated into `prelude`. `None` after a
    /// diagnostic.
    fn lower_iterator_parts(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: &ValueType, prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin) -> Option<Vec<LoweredExpr>> {
        let Some((function_type, given)) = Self::function_of_positions(ty) else {
            self.internal_error("an iterator whose value is not its length and its function");
            return None;
        };
        let sequence = self.sequence(scope, expr)?;
        let prepared = self.prepare(scope, (&sequence, SequenceReading::ByPosition), prelude, origin)?;
        let position = self.position_local(scope);
        let body = self.lower_from_root(scope, |values, scope| {
            let at = values.read(scope, position, origin);
            let mut body = LoopBody::default();
            let element = values.element(scope, &prepared, prepared.stages.len(), at, &mut body, origin)?;
            values.element_given(scope, (body, element), given, origin)
        });
        let function = self.emit(Expression::Closure { params: vec![position], body: body? }, function_type.clone(), origin.clone());
        Some(vec![prepared.length, function])
    }

    /// The iterator of type `ty` a `const` folded to `elements`: its length, and a function of the design that reads the constants
    /// by position. `None` for a type that is no iterator's, or an element with no constant form at its type.
    pub(super) fn constant_iterator(&mut self, elements: &[ConstTree], ty: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        let (function_type, given) = Self::function_of_positions(ty)?;
        let ValueType::Tuple(parts) = given else { return None };
        let element = parts.last()?;
        let body = if elements.is_empty() {
            self.zero(given, origin.clone())?
        } else {
            let held = elements.iter().map(|part| self.tree_expression(part, element, origin)).collect::<Option<Vec<_>>>()?;
            let array = self.emit(Expression::Array(held), ValueType::Array(Box::new(element.clone()), elements.len() as u64), origin.clone());
            let index = self.emit(Expression::Local(0), ValueType::UnsignedInteger(64), origin.clone());
            let read = self.emit(Expression::Index { expression: array, index }, element.clone(), origin.clone());
            let present = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
            self.emit(Expression::Tuple(vec![present, read]), given.clone(), origin.clone())
        };
        let id = self.state.functions.variants.reserve_synthetic(given.clone());
        let position = Local { name: "position".to_string(), value_type: ValueType::UnsignedInteger(64), mutable: false };
        let name = format!("constant_iterator$fn{}", id.index());
        self.state.functions.variants.fill_synthetic(id, BuildFunctionSpec { name, origin: origin.clone(), params: vec![position.clone()], return_type: given.clone(), locals: vec![position], body });
        let function = self.emit(Expression::FunctionRef(id), function_type.clone(), origin.clone());
        let length = self.count_of(elements.len() as u64, origin);
        Some(self.emit(Expression::Tuple(vec![length, function]), ty.clone(), origin.clone()))
    }

    /// The type of the function of the iterator type `ty`, and the type of what that function gives.
    fn function_of_positions(ty: &ValueType) -> Option<(&ValueType, &ValueType)> {
        let ValueType::Tuple(parts) = ty else { return None };
        match parts.as_slice() {
            [_, function @ ValueType::Fn(_, given)] => Some((function, given)),
            _ => None,
        }
    }

    /// What the function of an iterator gives at one position: `(true, element)` after the statements of `body`, and `(false, zero)`
    /// where a guard of `body` fails. `None` after a diagnostic.
    fn element_given(&mut self, scope: &mut ElaboratorScope, (mut body, element): (LoopBody, LoweredExpr), given: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        let present = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
        let held = self.emit(Expression::Tuple(vec![present, element]), given.clone(), origin.clone());
        if body.guards.is_empty() {
            return Some(self.emit(Expression::Block { statements: body.statements, value: Some(held) }, given.clone(), origin.clone()));
        }
        let absent = self.zero(given, origin.clone())?;
        let mut statements = Vec::new();
        let result = self.hold_mutable(scope, &mut statements, "given", absent);
        body.statements.push(self.statement(Statement::Assign { place: Place { local: result, path: Vec::new() }, operator: None, value: held }));
        statements.extend(self.guarded(body, origin));
        let value = self.read(scope, result, origin);
        Some(self.emit(Expression::Block { statements, value: Some(value) }, given.clone(), origin.clone()))
    }

    /// Part `index` of the tuple held in `local`.
    fn tuple_part(&mut self, scope: &ElaboratorScope, local: u32, index: u32, ty: ValueType, origin: &IrOrigin) -> LoweredExpr {
        let whole = self.read(scope, local, origin);
        self.emit(Expression::Field { expression: whole, index }, ty, origin.clone())
    }

    /// The range value `expr` held for its parts to be read: in a local bound in `prelude`, or computed at each read in a scope
    /// that holds no locals. `None` after a diagnostic.
    pub(super) fn held_range(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin) -> Option<HeldRange> {
        let value = self.lower_expression(scope, expr)?;
        let ValueType::Tuple(parts) = self.type_of(value) else {
            self.internal_error("a range whose value is not the tuple of its bounds");
            return None;
        };
        let element = parts.into_iter().next()?;
        let whole = if scope.digital.no_locals { value } else { self.read_once(scope, prelude, "range", value, origin) };
        let mut part = |index: u32, ty: ValueType| {
            let range = self.read_again(whole);
            self.emit(Expression::Field { expression: range, index }, ty, origin.clone())
        };
        Some(HeldRange {
            low: part(0, element.clone()),
            high: part(1, element),
            has_low: part(2, ValueType::Bool),
            has_high: part(3, ValueType::Bool),
            inclusive: part(4, ValueType::Bool),
        })
    }

    /// Appends to `prelude` the panic of an iteration over `range` when it lacks a bound (H.6 rule 3): `Range<T>` names a range with
    /// any bounds, so only its value says whether it has an end.
    pub(super) fn require_both_bounds(&mut self, range: &HeldRange, prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin) {
        let bounded = self.test(BinaryOp::And, range.has_low, range.has_high, origin);
        let text = self.state.builder.text("an iteration over a range without a lower or an upper bound (H.6 rule 3)");
        let message = self.emit(Expression::Integer(i128::from(text)), ValueType::Text, origin.clone());
        let refused = self.emit_panic(message, None, &ValueType::Unit, origin.clone());
        let accepted = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let judged = self.emit(Expression::If { condition: bounded, then: accepted, otherwise: refused }, ValueType::Unit, origin.clone());
        prelude.push(self.statement(Statement::Expression(judged)));
    }

    /// The iterator value `expr` held in locals by statements of `prelude`. `None` after a diagnostic.
    pub(super) fn held_iterator(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin) -> Option<HeldIterator> {
        let value = self.lower_expression(scope, expr)?;
        let ty = self.type_of(value);
        let Some((function_type, ValueType::Tuple(given))) = Self::function_of_positions(&ty) else {
            self.internal_error("an iterator whose value is not its length and its function");
            return None;
        };
        let element = given.last()?.clone();
        let local = self.hold(scope, prelude, "sequence", value);
        let length = self.tuple_part(scope, local, 0, ValueType::UnsignedInteger(64), origin);
        let length = self.hold(scope, prelude, "len", length);
        let function = self.tuple_part(scope, local, 1, function_type.clone(), origin);
        let function = self.hold(scope, prelude, "at", function);
        Some(HeldIterator { function, element, length: self.read(scope, length, origin) })
    }

    /// The element of type `element` the function held in local `function` gives at position `j`, read in `body`, whose later
    /// statements sit under the guard that there is one.
    pub(super) fn called_element(&mut self, scope: &mut ElaboratorScope, (function, element): (u32, &ValueType), j: LoweredExpr, body: &mut LoopBody, origin: &IrOrigin) -> LoweredExpr {
        let callee = self.read(scope, function, origin);
        let given = ValueType::Tuple(vec![ValueType::Bool, element.clone()]);
        let called = self.emit(Expression::CallValue { callee, arguments: vec![j] }, given, origin.clone());
        let local = self.hold(scope, &mut body.statements, "given", called);
        let present = self.tuple_part(scope, local, 0, ValueType::Bool, origin);
        body.guards.push((body.statements.len(), present));
        self.tuple_part(scope, local, 1, element.clone(), origin)
    }

    /// The test `left operator right`.
    fn test(&mut self, operator: BinaryOp, left: LoweredExpr, right: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Binary { operator, left, right }, ValueType::Bool, origin.clone())
    }

    /// The test that `test` does not hold.
    fn fails(&mut self, test: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Unary { operator: UnaryOp::Not, expression: test }, ValueType::Bool, origin.clone())
    }

    /// Whether `value` is below the high bound of `range`, or is that bound when it is included.
    fn within_high(&mut self, range: &HeldRange, value: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        let below = self.test(BinaryOp::LessThan, value, range.high, origin);
        let last = self.test(BinaryOp::Eq, value, range.high, origin);
        let included = self.test(BinaryOp::And, range.inclusive, last, origin);
        self.test(BinaryOp::Or, below, included, origin)
    }

    /// `r.contains(x)` of the range `range` (H.6 rule 1): each bound it has is tested. The range and then the value sought are
    /// evaluated once each (§1.5.18). `None` after a diagnostic.
    pub(super) fn held_range_contains(&mut self, scope: &mut ElaboratorScope, range: BodyExpressionId, sought: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let mut statements = Vec::new();
        let range = self.held_range(scope, range, &mut statements, &origin)?;
        let sought = self.lower_expression(scope, sought)?;
        let value = if scope.digital.no_locals { sought } else { self.read_once(scope, &mut statements, "sought", sought, &origin) };
        let (open_low, open_high) = (self.fails(range.has_low, &origin), self.fails(range.has_high, &origin));
        let above = self.test(BinaryOp::LessEqual, range.low, value, &origin);
        let above = self.test(BinaryOp::Or, open_low, above, &origin);
        let again = self.read_again(value);
        let below = self.within_high(&range, again, &origin);
        let below = self.test(BinaryOp::Or, open_high, below, &origin);
        let contained = self.test(BinaryOp::And, above, below, &origin);
        Some(self.emit(Expression::Block { statements, value: Some(contained) }, ValueType::Bool, origin))
    }

    /// `r.is_empty()` of the range value `range` (H.6 rule 2): no value lies between its bounds. A range without a bound is not
    /// empty. `None` after a diagnostic.
    pub(super) fn held_range_is_empty(&mut self, scope: &mut ElaboratorScope, range: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let mut statements = Vec::new();
        let range = self.held_range(scope, range, &mut statements, &origin)?;
        let ordered = self.within_high(&range, range.low, &origin);
        let crossed = self.fails(ordered, &origin);
        let bounded = self.test(BinaryOp::And, range.has_low, range.has_high, &origin);
        let empty = self.test(BinaryOp::And, bounded, crossed, &origin);
        Some(self.emit(Expression::Block { statements, value: Some(empty) }, ValueType::Bool, origin))
    }
}

//! A whole array of carriers, or a sub-array of a nested one, read, defined and committed (§5.1.8, §8.2.10): every form
//! applies to each element. A read is the array of the elements' values, nested as the array is declared. A definition
//! is one drive per element, so each element keeps its own driver. A commit holds its value and its delay once and
//! commits element by element in one loop: one statement, whose delay is per element as any commit's is (§12.1.4).

use super::DigitalLowering;
use piperine_ir::{BinaryOp, CommitTarget, Drive, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Statement, StatementId as LoweredStmt, ValueType};

use super::carrier_arrays::ArrayShape;
use super::element_commits::PlaceTarget;
use super::elements::{ArrayBase, DigitalElementPart, ElementRef};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId};

/// Consecutive elements of an array of carriers a source form names: the whole array, or a sub-array of a nested one.
#[derive(Clone, Debug)]
pub(in crate::elaboration) struct ElementRun {
    /// The first element.
    pub(in crate::elaboration) first: ElementRef,
    /// The lengths of the levels the form leaves unnamed, outermost first.
    pub(in crate::elaboration) shape: ArrayShape,
}

/// Where the commits of one run go, the same for each of its elements.
#[derive(Clone, Copy, Debug)]
struct RunCommit {
    /// The array carrier of the body.
    carrier: u32,
    /// The delay, evaluated once.
    after: Option<LoweredExpr>,
}

impl DigitalLowering<'_, '_, '_> {
    /// The elements of the array at `base` of shape `shape` that `(fixed, indexes)` name, fewer than its levels: the
    /// levels generation fixes, then the written indexes. `None` after a diagnostic.
    pub(super) fn named_run(&mut self, scope: &mut ElaboratorScope, base: ArrayBase, shape: &ArrayShape, (fixed, indexes): (&[u64], &[BodyExpressionId]), span: crate::msl::Span) -> Option<ElementRun> {
        let levels = fixed.len() + indexes.len();
        let below = ArrayShape::dense(shape.dims[levels..].to_vec());
        let origin = self.state.locator.origin(scope.values.file, span);
        if levels == 0 {
            self.stored_run(scope.values.file, span, shape, &[], " carriers")?;
            let index = self.wide_integer(0, &origin);
            return Some(ElementRun { first: base.element(index, Some(0)), shape: below });
        }
        let named = self.flat_element(scope, base, shape, (fixed, indexes), span)?;
        let first = match named.constant {
            Some(_) => named,
            None => {
                let wide = ValueType::UnsignedInteger(64);
                let at = self.emit(Expression::Cast { expression: named.index, to: wide.clone() }, wide, origin.clone());
                let index = self.wide_scaled(at, below.count(), &origin);
                base.element(index, None)
            }
        };
        Some(ElementRun { first, shape: below })
    }

    /// The value of the elements `run`, an array nested as they are declared.
    pub(in crate::elaboration) fn run_read(&mut self, scope: &ElaboratorScope, run: &ElementRun, origin: &IrOrigin) -> LoweredExpr {
        self.levels_read(scope, run.first, &run.shape.dims, origin)
    }

    /// The array of carriers `declaration`, the carrier `carrier` of the body, read whole. An array of one level is one read of
    /// the carrier; the `analog` block reads each element through its mirror, and a nested array is the array of its rows.
    /// `None` after a diagnostic.
    pub(in crate::elaboration) fn whole_array_read(&mut self, scope: &mut ElaboratorScope, declaration: DeclarationId, carrier: u32, origin: IrOrigin) -> Option<LoweredExpr> {
        let (shape, _) = self.carrier_array_shape(declaration, scope.values.frame)?;
        if shape.dims.len() == 1 && !scope.analog.in_analog_block {
            return Some(self.carrier_read(carrier, origin));
        }
        Some(self.whole_read(scope, ArrayBase::of_carrier(carrier), shape, &origin))
    }

    /// The value of every element of the array at `base` of shape `shape`, nested as it is declared.
    pub(in crate::elaboration) fn whole_read(&mut self, scope: &ElaboratorScope, base: ArrayBase, shape: ArrayShape, origin: &IrOrigin) -> LoweredExpr {
        let index = self.wide_integer(0, origin);
        self.run_read(scope, &ElementRun { first: base.element(index, Some(0)), shape }, origin)
    }

    /// The array of the levels `lengths` from the element `first` on; that element's value when no level is left.
    fn levels_read(&mut self, scope: &ElaboratorScope, first: ElementRef, lengths: &[u64], origin: &IrOrigin) -> LoweredExpr {
        let Some((length, below)) = lengths.split_first() else { return self.element_part(scope, first, DigitalElementPart::Value, origin.clone()) };
        let stride: u64 = below.iter().product();
        let parts: Vec<LoweredExpr> = (0..*length)
            .map(|at| {
                let element = self.element_after(first, at * stride, origin);
                self.levels_read(scope, element, below, origin)
            })
            .collect();
        let element = self.state.digital.structure.carriers[first.carrier as usize].value_type.clone();
        let nested = lengths.iter().rev().fold(element, |level, length| ValueType::Array(Box::new(level), *length));
        self.emit(Expression::Array(parts), nested, origin.clone())
    }

    /// The element `distance` elements after `first`.
    fn element_after(&mut self, first: ElementRef, distance: u64, origin: &IrOrigin) -> ElementRef {
        match first.constant {
            Some(at) => ElementRef { index: self.wide_integer(at + distance, origin), constant: Some(at + distance), ..first },
            None => {
                let distance = self.wide_integer(distance, origin);
                ElementRef { index: self.wide_sum(first.index, distance, origin), ..first }
            }
        }
    }

    /// The undelayed or delayed definition of the elements `target` names, `shape` of them, as one drive per element of the
    /// matching element of `value`.
    pub(super) fn define_run(&mut self, target: &PlaceTarget, shape: &ArrayShape, (value, after): (LoweredExpr, Option<LoweredExpr>), origin: &IrOrigin) {
        let first = target.constant.unwrap_or(0);
        for at in 0..shape.count() {
            let mut part = value;
            for index in shape.indexes(at) {
                part = self.array_part(part, index, origin);
            }
            let (carrier, element) = target.placed(Some(first + at));
            self.state.digital.structure.drives.push(Drive { carrier, value: part, after, origin: origin.clone(), element, path: Vec::new() });
        }
    }

    /// The element `at` of the array `array`, taken where it is written: the item of an array literal, the element of an array of
    /// carriers read whole, that of each arm of an `if`; else an index into the array. A definition of one element then reads
    /// what that element's value reads and no more. What each part reads whole, an array no form takes apart or the condition of
    /// an `if`, is computed for each: an expression has one parent.
    pub(in crate::elaboration) fn array_part(&mut self, array: LoweredExpr, at: u64, origin: &IrOrigin) -> LoweredExpr {
        let ValueType::Array(element, _) = self.type_of(array) else {
            self.internal_error("an element of a value that is no array, which the checker typed as one");
            return array;
        };
        match self.state.builder.expression_kind(array).cloned() {
            Some(Expression::Array(items)) if (at as usize) < items.len() => items[at as usize],
            Some(Expression::ArrayRepeat { element, .. }) => self.own_copy(element),
            Some(Expression::Carrier(carrier)) if self.state.digital.structure.carriers[carrier as usize].count.is_some() => {
                let index = self.wide_integer(at, origin);
                self.emit(Expression::CarrierElement { carrier, index }, *element, origin.clone())
            }
            Some(Expression::If { condition, then, otherwise }) => {
                let then = self.array_part(then, at, origin);
                let otherwise = self.array_part(otherwise, at, origin);
                let condition = self.own_copy(condition);
                self.emit(Expression::If { condition, then, otherwise }, *element, origin.clone())
            }
            _ => {
                let index = self.wide_integer(at, origin);
                let array = self.own_copy(array);
                self.emit(Expression::Index { expression: array, index }, *element, origin.clone())
            }
        }
    }

    /// The commit of `value` after `after` to the elements `target` names, of shape `shape`, appended to `out`: the value, the
    /// delay and the first element are evaluated once, then each element is committed its part.
    pub(super) fn commit_run(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (target, shape): (&PlaceTarget, &ArrayShape), (value, after): (LoweredExpr, Option<LoweredExpr>), origin: &IrOrigin) {
        let Some(first) = target.element else {
            self.internal_error("a commit of a run of elements that names no first element");
            return;
        };
        let value = self.held(scope, out, "array.value", value, origin);
        let after = after.map(|after| self.held(scope, out, "array.delay", after, origin));
        let first = if target.constant.is_some() { first } else { self.held(scope, out, "array.first", first, origin) };
        let statement = self.commit_level(scope, RunCommit { carrier: target.carrier, after }, &shape.dims, (value, first), origin);
        out.push(statement);
    }

    /// The commit of `value` to the elements from `first` on that the levels `lengths` hold: a loop over the outermost level, or
    /// the commit of the one element when no level is left.
    fn commit_level(&mut self, scope: &mut ElaboratorScope, commit: RunCommit, lengths: &[u64], (value, first): (LoweredExpr, LoweredExpr), origin: &IrOrigin) -> LoweredStmt {
        let Some((length, below)) = lengths.split_first() else {
            let target = Some(CommitTarget { element: Some(first), path: Vec::new() });
            return self.statement(Statement::Commit { carrier: commit.carrier, value, after: commit.after, target });
        };
        let wide = ValueType::UnsignedInteger(64);
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("array$position{local}"), value_type: wide.clone(), mutable: false });
        let position = self.emit(Expression::Local(local), wide, origin.clone());
        let element = match self.type_of(value) {
            ValueType::Array(element, _) => *element,
            other => other,
        };
        let part = self.emit(Expression::Index { expression: value, index: position }, element, origin.clone());
        let distance = self.wide_scaled(position, below.iter().product(), origin);
        let at = self.wide_sum(first, distance, origin);
        let inner = self.commit_level(scope, commit, below, (part, at), origin);
        let (low, high) = (self.wide_integer(0, origin), self.wide_integer(*length, origin));
        let looped = self.emit(Expression::ForRange { local, low, high, inclusive: false, reverse: false, body: vec![inner] }, ValueType::Unit, origin.clone());
        self.statement(Statement::Expression(looped))
    }

    /// Whether the place `place` is an array of carriers of no element, written whole: a drive of it drives nothing.
    pub(super) fn is_empty_place(&mut self, scope: &ElaboratorScope, place: BodyExpressionId) -> bool {
        let place = self.state.design.inside_parentheses(place);
        if matches!(self.state.design.expression_node(place).kind, BodyExpressionKind::Index { .. }) {
            return false;
        }
        let Some(declaration) = self.root_declaration(scope, place) else { return false };
        self.state.structure.frames.get(scope.values.frame).is_some_and(|frame| frame.empty_arrays.contains(&declaration))
    }

    /// The constant `value`, a 64-bit unsigned integer: an element of an array of carriers.
    pub(in crate::elaboration) fn wide_integer(&mut self, value: u64, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Integer(i128::from(value)), ValueType::UnsignedInteger(64), origin.clone())
    }

    /// `value * by` in 64 bits; `value` itself when `by` is 1.
    fn wide_scaled(&mut self, value: LoweredExpr, by: u64, origin: &IrOrigin) -> LoweredExpr {
        if by == 1 {
            return value;
        }
        let by = self.wide_integer(by, origin);
        self.emit(Expression::Binary { operator: BinaryOp::Mul, left: value, right: by }, ValueType::UnsignedInteger(64), origin.clone())
    }

    /// `left + right` in 64 bits; the other one when either is the constant 0.
    pub(super) fn wide_sum(&mut self, left: LoweredExpr, right: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        let is_zero = |this: &Self, id| matches!(this.state.builder.expression_kind(id), Some(Expression::Integer(0)));
        match (is_zero(self, left), is_zero(self, right)) {
            (true, _) => right,
            (_, true) => left,
            _ => self.emit(Expression::Binary { operator: BinaryOp::Add, left, right }, ValueType::UnsignedInteger(64), origin.clone()),
        }
    }
}

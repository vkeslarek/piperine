//! The elements a `filter` lets pass, numbered by one walk (Appendix H.7 rule 4: a closure runs once per element, in order).
//!
//! `enumerate` and `zip` need the number of an element among those that passed, which is not its position in the source. A chain
//! a `for` or a consumer reads is one loop, and the number is a counter beside it: `enumerate` takes the counter, `zip` reads the
//! other sequence at it, and where the other sequence is the filtered one, looks for its next element from where the last search
//! stopped. An iterator held as a value is read at any position, so the loop runs where the iterator is made and gathers what
//! passed: into one array of the source's length when elaboration knows it, else into arrays of [`BLOCK`] elements, each full one
//! joined to those before it by the function that reads them by number.

use super::iterators::{IteratorBound, IteratorStage, LoopBody, Prepared, SequenceReading, ZippedReading};
use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, Place, Projection, Statement, StatementId as LoweredStmt, UnaryOp, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Span;

/// The length of the longest source whose elements are gathered into one array, a local of the generated code.
const LONGEST_ARRAY: u64 = 4096;

/// The number of elements an array holds of a source of another length.
const BLOCK: u64 = 64;

/// The locals the elements that pass are gathered in.
struct KeptElements {
    /// The array the next element is written to.
    array: u32,
    /// The number of elements gathered.
    count: u32,
    /// The function that reads the elements of the full arrays by number; `None` where one array holds them all.
    earlier: Option<u32>,
    /// The type of an element.
    element: ValueType,
}

impl ValueLowering<'_, '_, '_> {
    /// The number of integers of the range `low..high` (`low..=high` when `inclusive`) when both bounds are constants.
    pub(super) fn known_count(&self, low: LoweredExpr, high: LoweredExpr, inclusive: bool) -> Option<u64> {
        let known = |bound: LoweredExpr| match self.state.builder.expression_kind(bound) {
            Some(Expression::Integer(value)) => Some(*value),
            _ => None,
        };
        let count = known(high)?.checked_sub(known(low)?)?.checked_add(i128::from(inclusive))?;
        u64::try_from(count.max(0)).ok()
    }

    /// What numbers the elements of `prepared` for `enumerate`: `None` where the position does, and the local of a counter where a
    /// `filter` left some out and they are read in order. `None` after a diagnostic.
    pub(super) fn element_counter(&mut self, scope: &mut ElaboratorScope, (prepared, reading): (&mut Prepared, SequenceReading), prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin, at: Span) -> Option<Option<u32>> {
        if !prepared.filtered {
            return Some(None);
        }
        if reading == SequenceReading::ByPosition {
            self.gather(scope, prepared, prelude, origin, at)?;
            return Some(None);
        }
        let zero = self.count_of(0, origin);
        Some(Some(self.hold_mutable(scope, prelude, "count", zero, at)))
    }

    /// `zip` of `prepared` with `other`, both read as `reading` says, added to the stages of `prepared`. `None` after a diagnostic.
    pub(super) fn zip_with(&mut self, scope: &mut ElaboratorScope, (prepared, mut other, reading): (&mut Prepared, Prepared, SequenceReading), prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin, at: Span) -> Option<()> {
        let zipped = if other.filtered && reading == SequenceReading::InOrder {
            let zero = self.count_of(0, origin);
            ZippedReading::Next(self.hold_mutable(scope, prelude, "next", zero, at))
        } else {
            self.element_counter(scope, (&mut other, reading), prelude, origin, at)?;
            match self.element_counter(scope, (&mut *prepared, reading), prelude, origin, at)? {
                Some(counter) => ZippedReading::AtCount(counter),
                None => ZippedReading::AtPosition,
            }
        };
        if matches!(zipped, ZippedReading::AtPosition) {
            prepared.length = self.shorter(scope, prelude, prepared.length, other.length, origin, at);
        }
        prepared.most = match (prepared.most, other.most) {
            (Some(first), Some(second)) => Some(first.min(second)),
            (first, second) => first.or(second),
        };
        prepared.stages.push(IteratorStage::Zip(Box::new(other), zipped));
        Some(())
    }

    /// The number held in `counter`, which counts one more from here.
    pub(super) fn take_number(&mut self, scope: &mut ElaboratorScope, counter: u32, body: &mut LoopBody, origin: &IrOrigin) -> LoweredExpr {
        let current = self.read(scope, counter, origin);
        let taken = self.hold(scope, &mut body.statements, "index", current, body.span);
        let counted = self.count_one(counter, origin);
        body.statements.push(counted);
        self.read(scope, taken, origin)
    }

    /// Ends the loop `body` is of where `counter` elements are all `other` has: a `zip` asks for no element past its end.
    pub(super) fn leave_at_end(&mut self, scope: &ElaboratorScope, counter: u32, other: &Prepared, body: &mut LoopBody, origin: &IrOrigin) {
        let taken = self.read(scope, counter, origin);
        let ended = self.emit(Expression::Binary { operator: BinaryOp::GreaterEqual, left: taken, right: other.length }, ValueType::Bool, origin.clone());
        self.leave_when(body, ended, Vec::new(), origin);
    }

    /// The next element of `other` that passes, looked for from the position held in `next`, which moves past it; the loop `body`
    /// is of ends where there is none. `None` after a diagnostic.
    pub(super) fn next_element(&mut self, scope: &mut ElaboratorScope, other: &Prepared, next: u32, body: &mut LoopBody, origin: &IrOrigin) -> Option<LoweredExpr> {
        let position = self.position_local(scope);
        let mut search = LoopBody::at(body.span);
        let (j, one) = (self.read(scope, position, origin), self.count_of(1, origin));
        let after = self.emit(Expression::Binary { operator: BinaryOp::Add, left: j, right: one }, ValueType::UnsignedInteger(64), origin.clone());
        search.statements.push(self.assign(next, after));
        let element = self.element(scope, other, other.stages.len(), j, &mut search, origin)?;
        let element_type = self.type_of(element);
        let (nothing, no) = (self.zero(&element_type, origin.clone())?, self.emit(Expression::Bool(false), ValueType::Bool, origin.clone()));
        let joined = self.hold_mutable(scope, &mut body.statements, "joined", nothing, body.span);
        let found = self.hold_mutable(scope, &mut body.statements, "found", no, body.span);
        let yes = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
        search.statements.push(self.assign(joined, element));
        search.statements.push(self.assign(found, yes));
        search.statements.push(self.leave_loop(origin));
        let guarded = self.guarded(search, origin);
        let from = self.read(scope, next, origin);
        body.statements.push(self.position_loop(position, (from, other.length), guarded, origin));
        let found = self.read(scope, found, origin);
        let ended = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: found }, ValueType::Bool, origin.clone());
        self.leave_when(body, ended, Vec::new(), origin);
        Some(self.read(scope, joined, origin))
    }

    /// Reads the elements of `prepared` once, in order, by a loop of `prelude`, and makes the ones that pass its source: each
    /// position of it is then an element. `None` after a diagnostic.
    fn gather(&mut self, scope: &mut ElaboratorScope, prepared: &mut Prepared, prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin, at: Span) -> Option<()> {
        let position = self.position_local(scope);
        let j = self.read(scope, position, origin);
        let mut body = LoopBody::at(at);
        let element = self.element(scope, prepared, prepared.stages.len(), j, &mut body, origin)?;
        let whole = prepared.most.filter(|most| *most <= LONGEST_ARRAY);
        let element_type = self.type_of(element);
        let kept = self.kept_elements(scope, (element_type, whole), prelude, origin, at)?;
        let number = self.read(scope, kept.count, origin);
        let slot = if whole.is_some() { number } else { self.number_in_block(number, origin) };
        body.statements.push(self.statement(Statement::Assign { place: Place { local: kept.array, path: vec![Projection::Index(slot)] }, operator: None, value: element }));
        let counted = self.count_one(kept.count, origin);
        body.statements.push(counted);
        self.join_full_block(scope, &kept, &mut body, origin);
        let guarded = self.guarded(body, origin);
        prelude.push(self.loop_over(prepared, position, guarded, origin));
        let counted = self.read(scope, kept.count, origin);
        let length = self.hold(scope, prelude, "len", counted, at);
        prepared.bound = self.gathered_source(scope, &kept, prelude, origin, at);
        prepared.stages.clear();
        prepared.length = self.read(scope, length, origin);
        prepared.filtered = false;
        Some(())
    }

    /// The locals elements of type `element` are gathered in: one array of `whole` elements, or arrays of [`BLOCK`] when the length
    /// is not known. `None` for a type with no zero, which no element has.
    fn kept_elements(&mut self, scope: &mut ElaboratorScope, (element, whole): (ValueType, Option<u64>), prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin, at: Span) -> Option<KeptElements> {
        let empty = self.zero(&ValueType::Array(Box::new(element.clone()), whole.unwrap_or(BLOCK)), origin.clone())?;
        let array = self.hold_mutable(scope, prelude, "kept", empty, at);
        let zero = self.count_of(0, origin);
        let count = self.hold_mutable(scope, prelude, "count", zero, at);
        let earlier = match whole {
            Some(_) => None,
            None => {
                let none = self.zero(&Self::reader_type(&element), origin.clone())?;
                Some(self.hold_mutable(scope, prelude, "earlier", none, at))
            }
        };
        Some(KeptElements { array, count, earlier, element })
    }

    /// The type of the function that reads gathered elements of type `element` by number.
    fn reader_type(element: &ValueType) -> ValueType {
        ValueType::Fn(vec![ValueType::UnsignedInteger(64)], Box::new(element.clone()))
    }

    /// The place in its array of the element numbered `number`.
    fn number_in_block(&mut self, number: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        let block = self.count_of(BLOCK, origin);
        self.emit(Expression::Binary { operator: BinaryOp::Rem, left: number, right: block }, ValueType::UnsignedInteger(64), origin.clone())
    }

    /// Where the array of `kept` is full, joins it to the ones before it, by a statement of `body`. Nothing where one array
    /// holds every element.
    fn join_full_block(&mut self, scope: &mut ElaboratorScope, kept: &KeptElements, body: &mut LoopBody, origin: &IrOrigin) {
        let Some(earlier) = kept.earlier else { return };
        let mut statements = Vec::new();
        let (count, block) = (self.read(scope, kept.count, origin), self.count_of(BLOCK, origin));
        let first = self.emit(Expression::Binary { operator: BinaryOp::Sub, left: count, right: block }, ValueType::UnsignedInteger(64), origin.clone());
        let reader = self.joined_reader(scope, (kept, earlier), first, &mut statements, origin, body.span);
        statements.push(self.assign(earlier, reader));
        let count = self.read(scope, kept.count, origin);
        let (place, zero) = (self.number_in_block(count, origin), self.count_of(0, origin));
        let full = self.emit(Expression::Binary { operator: BinaryOp::Eq, left: place, right: zero }, ValueType::Bool, origin.clone());
        let then = self.emit(Expression::Block { statements, value: None }, ValueType::Unit, origin.clone());
        let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let join = self.emit(Expression::If { condition: full, then, otherwise }, ValueType::Unit, origin.clone());
        body.statements.push(self.statement(Statement::Expression(join)));
    }

    /// The function that reads an element by number: from the array of `kept`, whose first element is numbered `first`, or by
    /// `earlier` below it. What it reads is held by statements of `statements`, so it is of this moment.
    fn joined_reader(&mut self, scope: &mut ElaboratorScope, (kept, earlier): (&KeptElements, u32), first: LoweredExpr, statements: &mut Vec<LoweredStmt>, origin: &IrOrigin, at: Span) -> LoweredExpr {
        let first = self.hold(scope, statements, "first", first, at);
        let (array, before) = (self.read(scope, kept.array, origin), self.read(scope, earlier, origin));
        let array = self.hold(scope, statements, "block", array, at);
        let before = self.hold(scope, statements, "before", before, at);
        let number = self.position_local(scope);
        let wanted = self.read(scope, number, origin);
        let start = self.read(scope, first, origin);
        let here = self.emit(Expression::Binary { operator: BinaryOp::GreaterEqual, left: wanted, right: start }, ValueType::Bool, origin.clone());
        let place = self.emit(Expression::Binary { operator: BinaryOp::Sub, left: wanted, right: start }, ValueType::UnsignedInteger(64), origin.clone());
        let array = self.read(scope, array, origin);
        let then = self.emit(Expression::Index { expression: array, index: place }, kept.element.clone(), origin.clone());
        let callee = self.read(scope, before, origin);
        let otherwise = self.emit(Expression::CallValue { callee, arguments: vec![wanted] }, kept.element.clone(), origin.clone());
        let body = self.emit(Expression::If { condition: here, then, otherwise }, kept.element.clone(), origin.clone());
        self.emit(Expression::Closure { params: vec![number], body }, Self::reader_type(&kept.element), origin.clone())
    }

    /// The elements gathered in `kept` as the source of a sequence, held in `prelude` after the loop that gathered them.
    fn gathered_source(&mut self, scope: &mut ElaboratorScope, kept: &KeptElements, prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin, at: Span) -> IteratorBound {
        let element = kept.element.clone();
        let Some(earlier) = kept.earlier else {
            let array = self.read(scope, kept.array, origin);
            return IteratorBound::Array { local: self.hold(scope, prelude, "array", array, at), element };
        };
        let count = self.read(scope, kept.count, origin);
        let last = self.number_in_block(count, origin);
        let first = self.emit(Expression::Binary { operator: BinaryOp::Sub, left: count, right: last }, ValueType::UnsignedInteger(64), origin.clone());
        let reader = self.joined_reader(scope, (kept, earlier), first, prelude, origin, at);
        IteratorBound::Gathered { reader: self.hold(scope, prelude, "at", reader, at), element }
    }

    /// `local = value`, as one statement.
    fn assign(&mut self, local: u32, value: LoweredExpr) -> LoweredStmt {
        self.statement(Statement::Assign { place: Place { local, path: Vec::new() }, operator: None, value })
    }

    /// `counter += 1`, as one statement.
    fn count_one(&mut self, counter: u32, origin: &IrOrigin) -> LoweredStmt {
        let one = self.count_of(1, origin);
        self.statement(Statement::Assign { place: Place { local: counter, path: Vec::new() }, operator: Some(BinaryOp::Add), value: one })
    }
}

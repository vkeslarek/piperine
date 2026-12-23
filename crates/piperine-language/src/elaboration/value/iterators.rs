//! Arrays, ranges and iterators of Appendix H (H.5 to H.7).
//!
//! An iterator is a value that does nothing by itself (H.7 rule 4): the chain a `for` or a consumer
//! (`fold`, `sum`, `count`, `any`, `all`, `contains`) reads is written out as one counting loop over
//! the positions of its source, which is an array, a range, or a range or an iterator held as a
//! value (`sequence_values.rs`). The elements of the source (an
//! array's, or `a + j` of a range) are read by position `j`; `map`, `enumerate`, `zip` and `rev`
//! are functions of the position, and `filter` is a guard the rest of the loop body sits under, so
//! the closures run once per element, in the order of the sequence. A `for` over an array reads
//! the elements by value (§1.8.9). `first`, `last` and `get` give an `Option` (H.5 rule 4 and 5).
//!
//! A chain is read where it is used: a `let` of a chain written there binds no value, the name
//! stands for the chain, whose closures capture by value (§1.4.6). Any other range or iterator is
//! held as a value.

use super::patterns::PatternSubject;
use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Place, Statement, StatementId as LoweredStmt, UnaryOp, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::ValueForm;
use crate::msl::Span;
use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, PatternId, BodyPatternKind};
use crate::types::{CalleeMethod, CheckedType};

/// Where the elements of a sequence come from.
enum IteratorSource {
    /// The elements of the array the expression gives, by value, from index 0.
    Array(BodyExpressionId),
    /// The integers of `lo..hi` (or `lo..=hi`).
    Range {
        /// The first value.
        low: BodyExpressionId,
        /// The bound.
        high: BodyExpressionId,
        /// Whether `hi` is included.
        inclusive: bool,
    },
    /// The integers of the range the expression gives, a value with both bounds.
    RangeValue(BodyExpressionId),
    /// The elements of the iterator the expression gives, a value.
    IteratorValue(BodyExpressionId),
}

/// One adaptor of H.7, in the order the source writes them.
enum Adaptor {
    /// `map(f)`: the closure literal.
    Map(BodyExpressionId),
    /// `filter(f)`: the closure literal.
    Filter(BodyExpressionId),
    /// `enumerate()`.
    Enumerate,
    /// `zip(other)`.
    Zip(Box<Sequence>),
    /// `rev()`.
    Rev,
}

/// A sequence as the source writes it: a source and its adaptors.
pub(in crate::elaboration) struct Sequence {
    /// Where the elements start.
    source: IteratorSource,
    /// What each element goes through, first to last.
    adaptors: Vec<Adaptor>,
}

/// The source of a sequence, evaluated once before its loop.
enum IteratorBound {
    /// The array held in this local.
    Array {
        /// The local holding the array.
        local: u32,
        /// The type of an element.
        element: ValueType,
    },
    /// The range whose first value is held in this local.
    Range {
        /// The local holding the first value.
        low: u32,
        /// The integer type of the range.
        element: ValueType,
    },
    /// The iterator whose element at each position the function held in this local gives (`sequence_values.rs`).
    Iterator {
        /// The local holding the function.
        function: u32,
        /// The type of an element.
        element: ValueType,
    },
}

/// One adaptor with what it needs from before the loop.
pub(super) enum IteratorStage {
    /// `map(f)`.
    Map(BodyExpressionId),
    /// `filter(f)`.
    Filter(BodyExpressionId),
    /// `enumerate()`: the counter local when a `filter` came before it (the index counts the
    /// elements that pass), else the position itself.
    Enumerate(Option<u32>),
    /// `zip(other)`.
    Zip(Box<Prepared>),
    /// `rev()` over this many positions.
    Rev(LoweredExpr),
    /// The elements a `filter` let pass, numbered from 0: position `j` is the `j`-th of these many positions whose guards
    /// hold. It makes the positions the elements again, for a stage that reads an element by its number.
    Passing(LoweredExpr),
}

/// A sequence with its source evaluated: ready to be read by position.
pub(super) struct Prepared {
    /// The source.
    bound: IteratorBound,
    /// The adaptors, first to last.
    pub(super) stages: Vec<IteratorStage>,
    /// The number of positions, a `usize` that is a constant or a local read.
    pub(super) length: LoweredExpr,
    /// Whether a `filter` is among the stages: the positions are then not the elements.
    filtered: bool,
}

/// The statements of a loop body being built and the guards the later ones sit under.
pub(super) struct LoopBody {
    /// The statements, in order.
    pub(super) statements: Vec<LoweredStmt>,
    /// Each `filter` condition and the number of statements before it.
    pub(super) guards: Vec<(usize, LoweredExpr)>,
    /// Where the sequence stands: the span the locals of the body are bound at.
    span: Span,
}

impl LoopBody {
    /// The body of a loop over the sequence at `span`, with nothing in it.
    pub(super) fn at(span: Span) -> LoopBody {
        LoopBody { statements: Vec::new(), guards: Vec::new(), span }
    }
}

/// How the elements of a sequence are read, which decides whether a count can be kept in a local as they are.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SequenceReading {
    /// Each once, from the first position to the last, by one loop.
    InOrder,
    /// Each by its position, at any time and any number of times.
    ByPosition,
}

/// The value `contains` looks for: the local that holds it, the call, and the type of the elements, whose `==` compares them.
struct SearchedElement {
    /// The local the value sought is held in.
    local: u32,
    /// The `contains` call.
    call: BodyExpressionId,
    /// The type of the elements.
    element: CheckedType,
}

/// What a consumer does with each element.
enum Consumer {
    /// `sum()`.
    Sum,
    /// `count()`.
    Count,
    /// `fold(init, f)`: the closure literal.
    Fold(BodyExpressionId),
    /// `any(f)`: the closure literal.
    Any(BodyExpressionId),
    /// `all(f)`: the closure literal.
    All(BodyExpressionId),
    /// `contains(x)` of an array: the value sought, held in a local, compared with each element by the element type's `==`.
    Contains(SearchedElement),
}

impl ValueLowering<'_, '_, '_> {
    /// The sequence `expr` is: an array (read by value), a range, or a chain of adaptors over
    /// either, a `let`-bound name standing for what it was bound to; any other range or iterator is
    /// the value the expression gives. `None` after a diagnostic.
    pub(in crate::elaboration) fn sequence(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Sequence> {
        let expr = self.peel_parentheses(expr);
        if matches!(self.typed(expr), Some(CheckedType::Array(..))) {
            return Some(Sequence { source: IteratorSource::Array(expr), adaptors: Vec::new() });
        }
        if let Some(source) = self.written_source(scope, expr) {
            return self.sequence(scope, source);
        }
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Range { low: Some(low), high: Some(high), inclusive } => Some(Sequence { source: IteratorSource::Range { low, high, inclusive }, adaptors: Vec::new() }),
            BodyExpressionKind::MethodCall { receiver, .. } if self.state.types.method(expr) == Some(CalleeMethod::ArrayIter) => Some(Sequence { source: IteratorSource::Array(receiver), adaptors: Vec::new() }),
            BodyExpressionKind::MethodCall { receiver, arguments, .. } if let Some(adaptor) = self.adaptor(scope, expr, &arguments) => {
                let mut inner = self.sequence(scope, receiver)?;
                inner.adaptors.push(adaptor?);
                Some(inner)
            }
            _ => self.held_sequence(expr),
        }
    }

    /// The adaptor the method call `expr` with `arguments` is; `None` for a call that is none, `Some(None)` after a diagnostic.
    fn adaptor(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId, arguments: &[crate::pom::BodyArgument]) -> Option<Option<Adaptor>> {
        Some(match (self.state.types.method(expr)?, arguments) {
            (CalleeMethod::IteratorMap, [function]) => Some(Adaptor::Map(function.value)),
            (CalleeMethod::IteratorFilter, [function]) => Some(Adaptor::Filter(function.value)),
            (CalleeMethod::IteratorEnumerate, []) => Some(Adaptor::Enumerate),
            (CalleeMethod::IteratorRev, []) => Some(Adaptor::Rev),
            (CalleeMethod::IteratorZip, [other]) => self.sequence(scope, other.value).map(|other| Adaptor::Zip(Box::new(other))),
            _ => return None,
        })
    }

    /// The range or the iterator `expr` gives as a value: a call's result, a field, a choice, a local.
    fn held_sequence(&mut self, expr: BodyExpressionId) -> Option<Sequence> {
        let source = match self.typed(expr) {
            Some(CheckedType::Range { iterable: true, .. }) => IteratorSource::RangeValue(expr),
            Some(CheckedType::Iterator { .. }) => IteratorSource::IteratorValue(expr),
            _ => {
                self.internal_error("the checker admitted a sequence that is no array, no integer range and no iterator");
                return None;
            }
        };
        Some(Sequence { source, adaptors: Vec::new() })
    }

    /// Evaluates the source of `sequence` and its adaptors' state into `prelude`: the array and the
    /// range bounds once, the counters, the number of positions. `None` after a diagnostic.
    pub(super) fn prepare(&mut self, scope: &mut ElaboratorScope, (sequence, reading): (&Sequence, SequenceReading), prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin, at: Span) -> Option<Prepared> {
        let mut prepared = self.prepare_source(scope, &sequence.source, prelude, origin, at)?;
        // `zip` and `rev` read what comes before them by its number
        let by_number = sequence.adaptors.iter().any(|adaptor| matches!(adaptor, Adaptor::Zip(_) | Adaptor::Rev));
        let reading = if by_number { SequenceReading::ByPosition } else { reading };
        for adaptor in &sequence.adaptors {
            match adaptor {
                Adaptor::Map(closure) => prepared.stages.push(IteratorStage::Map(*closure)),
                Adaptor::Filter(closure) => {
                    prepared.filtered = true;
                    prepared.stages.push(IteratorStage::Filter(*closure));
                }
                Adaptor::Enumerate if prepared.filtered && reading == SequenceReading::InOrder => {
                    let zero = self.count_of(0, origin);
                    let counter = self.hold_mutable(scope, prelude, "count", zero, at);
                    prepared.stages.push(IteratorStage::Enumerate(Some(counter)));
                }
                Adaptor::Enumerate => {
                    self.number_passing(scope, &mut prepared, prelude, origin, at)?;
                    prepared.stages.push(IteratorStage::Enumerate(None));
                }
                Adaptor::Zip(other) => {
                    let mut other = self.prepare(scope, (other.as_ref(), SequenceReading::ByPosition), prelude, origin, at)?;
                    self.number_passing(scope, &mut prepared, prelude, origin, at)?;
                    self.number_passing(scope, &mut other, prelude, origin, at)?;
                    prepared.length = self.shorter(scope, prelude, prepared.length, other.length, origin, at);
                    prepared.stages.push(IteratorStage::Zip(Box::new(other)));
                }
                Adaptor::Rev => {
                    self.number_passing(scope, &mut prepared, prelude, origin, at)?;
                    prepared.stages.push(IteratorStage::Rev(prepared.length));
                }
            }
        }
        Some(prepared)
    }

    /// The source `source` evaluated into `prelude`, with no adaptor yet. `None` after a diagnostic.
    fn prepare_source(&mut self, scope: &mut ElaboratorScope, source: &IteratorSource, prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin, at: Span) -> Option<Prepared> {
        let (bound, length, filtered) = match source {
            IteratorSource::Array(array) => {
                let value = self.lower_expression(scope, *array)?;
                let ValueType::Array(element, count) = self.type_of(value) else {
                    self.elaboration.refuse(scope.values.file, self.state.design.expression_node(*array).span, ValueForm::ArrayThatIsNotArrayValue);
                    return None;
                };
                let local = self.hold(scope, prelude, "array", value, at);
                (IteratorBound::Array { local, element: *element }, self.count_of(count, origin), false)
            }
            IteratorSource::Range { low: lo, high: hi, inclusive } => {
                let (low, high) = (self.lower_expression(scope, *lo)?, self.lower_expression(scope, *hi)?);
                let element = self.type_of(low);
                if !element.is_integer() {
                    self.elaboration.refuse(scope.values.file, self.state.design.expression_node(*lo).span, ValueForm::RangeOfAnythingButIntegers);
                    return None;
                }
                let (low_local, high_local) = (self.hold(scope, prelude, "low", low, at), self.hold(scope, prelude, "high", high, at));
                let length = self.range_length(scope, prelude, (low_local, high_local), &element, *inclusive, origin, at);
                (IteratorBound::Range { low: low_local, element }, length, false)
            }
            IteratorSource::RangeValue(range) => {
                let range = self.held_range(scope, *range, prelude, origin, at)?;
                let (low, high) = (self.hold(scope, prelude, "low", range.low, at), self.hold(scope, prelude, "high", range.high, at));
                let element = scope.values.locals[low as usize].value_type.clone();
                let below = self.range_length(scope, prelude, (low, high), &element, false, origin, at);
                let length = self.closed_length(scope, prelude, ((low, high), range.inclusive, below), origin, at);
                (IteratorBound::Range { low, element }, length, false)
            }
            IteratorSource::IteratorValue(iterator) => {
                let held = self.held_iterator(scope, *iterator, prelude, origin, at)?;
                // only what H.7 rule 3 lets run backwards is known to hold an element at every position
                let filtered = !matches!(self.typed(*iterator), Some(CheckedType::Iterator { reversible: true, .. }));
                (IteratorBound::Iterator { function: held.function, element: held.element }, held.length, filtered)
            }
        };
        Some(Prepared { bound, stages: Vec::new(), length, filtered })
    }

    /// Makes each position of `prepared` an element: where a `filter` may have left some out, the elements that pass are
    /// counted in `prelude` and [`IteratorStage::Passing`] numbers them. `None` after a diagnostic.
    fn number_passing(&mut self, scope: &mut ElaboratorScope, prepared: &mut Prepared, prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin, at: Span) -> Option<()> {
        if !prepared.filtered {
            return Some(());
        }
        let zero = self.count_of(0, origin);
        let passing = self.hold_mutable(scope, prelude, "passing", zero, at);
        let position = self.position_local(scope);
        let j = self.read(scope, position, origin);
        let mut body = LoopBody::at(at);
        self.element(scope, prepared, prepared.stages.len(), j, &mut body, origin)?;
        let one = self.count_of(1, origin);
        body.statements.push(self.statement(Statement::Assign { place: Place { local: passing, path: Vec::new() }, operator: Some(BinaryOp::Add), value: one }));
        let guarded = self.guarded(body, origin);
        prelude.push(self.position_loop(position, prepared.length, guarded, origin));
        prepared.stages.push(IteratorStage::Passing(prepared.length));
        let counted = self.read(scope, passing, origin);
        let length = self.hold(scope, prelude, "len", counted, at);
        prepared.length = self.read(scope, length, origin);
        prepared.filtered = false;
        Some(())
    }

    /// The position of the `j`-th element of `prepared` after its first `upto` stages, over `positions` positions, some of which
    /// a `filter` left out: a loop added to `body` that stops at it. `None` after a diagnostic.
    fn passing_position(&mut self, scope: &mut ElaboratorScope, (prepared, upto): (&Prepared, usize), positions: LoweredExpr, j: LoweredExpr, body: &mut LoopBody, origin: &IrOrigin) -> Option<LoweredExpr> {
        let zero = self.count_of(0, origin);
        let found = self.hold_mutable(scope, &mut body.statements, "found", zero, body.span);
        let before = self.hold_mutable(scope, &mut body.statements, "before", j, body.span);
        let position = self.position_local(scope);
        let at = self.read(scope, position, origin);
        let mut search = LoopBody::at(body.span);
        self.element(scope, prepared, upto, at, &mut search, origin)?;
        let (left, zero) = (self.read(scope, before, origin), self.count_of(0, origin));
        let reached = self.emit(Expression::Binary { operator: BinaryOp::Eq, left, right: zero }, ValueType::Bool, origin.clone());
        self.settle_and_leave(&mut search, reached, (found, at), origin);
        let one = self.count_of(1, origin);
        search.statements.push(self.statement(Statement::Assign { place: Place { local: before, path: Vec::new() }, operator: Some(BinaryOp::Sub), value: one }));
        let guarded = self.guarded(search, origin);
        body.statements.push(self.position_loop(position, positions, guarded, origin));
        Some(self.read(scope, found, origin))
    }

    /// The `usize` constant `count`.
    fn count_of(&mut self, count: u64, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Integer(i128::from(count)), ValueType::UnsignedInteger(64), origin.clone())
    }

    /// `length`, the number of integers from the first bound held in `bounds` below the second, and one more when `inclusive`
    /// holds and the second is not below the first; held in a local.
    fn closed_length(&mut self, scope: &mut ElaboratorScope, prelude: &mut Vec<LoweredStmt>, (bounds, inclusive, length): ((u32, u32), LoweredExpr, LoweredExpr), origin: &IrOrigin, at: Span) -> LoweredExpr {
        let (low, high) = (self.read(scope, bounds.0, origin), self.read(scope, bounds.1, origin));
        let ordered = self.emit(Expression::Binary { operator: BinaryOp::LessEqual, left: low, right: high }, ValueType::Bool, origin.clone());
        let closed = self.emit(Expression::Binary { operator: BinaryOp::And, left: inclusive, right: ordered }, ValueType::Bool, origin.clone());
        let (one, zero) = (self.count_of(1, origin), self.count_of(0, origin));
        let last = self.emit(Expression::If { condition: closed, then: one, otherwise: zero }, ValueType::UnsignedInteger(64), origin.clone());
        let whole = self.emit(Expression::Binary { operator: BinaryOp::Add, left: length, right: last }, ValueType::UnsignedInteger(64), origin.clone());
        let local = self.hold(scope, prelude, "len", whole, at);
        self.read(scope, local, origin)
    }

    /// `value` bound to a fresh immutable local named after `what`, added to `stmts` (`bind_let`; `span` is the sequence's).
    pub(super) fn hold(&mut self, scope: &mut ElaboratorScope, stmts: &mut Vec<LoweredStmt>, what: &str, value: LoweredExpr, span: Span) -> u32 {
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("_it${what}{local}"), value_type: self.type_of(value), mutable: false });
        self.bind_let(scope, stmts, local, value, span);
        local
    }

    /// `value` bound to a fresh assignable local named after `what`, added to `stmts`.
    pub(super) fn hold_mutable(&mut self, scope: &mut ElaboratorScope, stmts: &mut Vec<LoweredStmt>, what: &str, value: LoweredExpr, span: Span) -> u32 {
        let local = self.hold(scope, stmts, what, value, span);
        scope.values.locals[local as usize].mutable = true;
        local
    }

    /// A read of local `local` of `scope`.
    pub(super) fn read(&mut self, scope: &ElaboratorScope, local: u32, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Local(local), scope.values.locals[local as usize].value_type.clone(), origin.clone())
    }

    /// The number of integers of the range of `element` whose bounds are held in `bounds`, a
    /// `usize` held in a local (H.6 rule 3): nothing when the bound is not above the first value.
    fn range_length(&mut self, scope: &mut ElaboratorScope, prelude: &mut Vec<LoweredStmt>, bounds: (u32, u32), element: &ValueType, inclusive: bool, origin: &IrOrigin, at: Span) -> LoweredExpr {
        let usize_ty = ValueType::UnsignedInteger(64);
        let wide = if matches!(element, ValueType::Integer(_)) { ValueType::Integer(64) } else { usize_ty.clone() };
        let (low, high) = (self.read(scope, bounds.0, origin), self.read(scope, bounds.1, origin));
        let test = if inclusive { BinaryOp::GreaterEqual } else { BinaryOp::GreaterThan };
        let nonempty = self.emit(Expression::Binary { operator: test, left: high, right: low }, ValueType::Bool, origin.clone());
        let (high, low) = (self.read(scope, bounds.1, origin), self.read(scope, bounds.0, origin));
        let (high, low) = (self.emit(Expression::Cast { expression: high, to: wide.clone() }, wide.clone(), origin.clone()), self.emit(Expression::Cast { expression: low, to: wide.clone() }, wide.clone(), origin.clone()));
        let span = self.emit(Expression::Binary { operator: BinaryOp::Sub, left: high, right: low }, wide.clone(), origin.clone());
        let mut count = self.emit(Expression::Cast { expression: span, to: usize_ty.clone() }, usize_ty.clone(), origin.clone());
        if inclusive {
            let one = self.emit(Expression::Integer(1), usize_ty.clone(), origin.clone());
            count = self.emit(Expression::Binary { operator: BinaryOp::Add, left: count, right: one }, usize_ty.clone(), origin.clone());
        }
        let zero = self.emit(Expression::Integer(0), usize_ty.clone(), origin.clone());
        let length = self.emit(Expression::If { condition: nonempty, then: count, otherwise: zero }, usize_ty, origin.clone());
        let local = self.hold(scope, prelude, "len", length, at);
        self.read(scope, local, origin)
    }

    /// The smaller of two position counts, held in a local.
    fn shorter(&mut self, scope: &mut ElaboratorScope, prelude: &mut Vec<LoweredStmt>, a: LoweredExpr, b: LoweredExpr, origin: &IrOrigin, at: Span) -> LoweredExpr {
        let cond = self.emit(Expression::Binary { operator: BinaryOp::LessThan, left: a, right: b }, ValueType::Bool, origin.clone());
        let smaller = self.emit(Expression::If { condition: cond, then: a, otherwise: b }, ValueType::UnsignedInteger(64), origin.clone());
        let local = self.hold(scope, prelude, "len", smaller, at);
        self.read(scope, local, origin)
    }

    /// The element of `prepared` after its first `upto` stages at position `j`, its statements added
    /// to `body`. The result is a read of a local, so it can be used more than once.
    pub(super) fn element(&mut self, scope: &mut ElaboratorScope, prepared: &Prepared, upto: usize, j: LoweredExpr, body: &mut LoopBody, origin: &IrOrigin) -> Option<LoweredExpr> {
        let Some(stage) = upto.checked_sub(1).map(|k| &prepared.stages[k]) else {
            return Some(self.source_element(scope, prepared, j, body, origin));
        };
        match stage {
            IteratorStage::Map(closure) => {
                let inner = self.element(scope, prepared, upto - 1, j, body, origin)?;
                let result = self.apply(scope, *closure, &[inner], body)?;
                self.bind_element(scope, body, "map", result, origin)
            }
            IteratorStage::Filter(closure) => {
                let inner = self.element(scope, prepared, upto - 1, j, body, origin)?;
                let keep = self.apply(scope, *closure, &[inner], body)?;
                body.guards.push((body.statements.len(), keep));
                Some(inner)
            }
            IteratorStage::Enumerate(counter) => {
                let inner = self.element(scope, prepared, upto - 1, j, body, origin)?;
                let index = match counter {
                    Some(counter) => {
                        let current = self.read(scope, *counter, origin);
                        let taken = self.hold(scope, &mut body.statements, "index", current, body.span);
                        let one = self.emit(Expression::Integer(1), ValueType::UnsignedInteger(64), origin.clone());
                        body.statements.push(self.statement(Statement::Assign { place: Place { local: *counter, path: Vec::new() }, operator: Some(BinaryOp::Add), value: one }));
                        self.read(scope, taken, origin)
                    }
                    None => j,
                };
                let pair_ty = ValueType::Tuple(vec![ValueType::UnsignedInteger(64), self.type_of(inner)]);
                let pair = self.emit(Expression::Tuple(vec![index, inner]), pair_ty, origin.clone());
                self.bind_element(scope, body, "pair", pair, origin)
            }
            IteratorStage::Zip(other) => {
                let first = self.element(scope, prepared, upto - 1, j, body, origin)?;
                let second = self.element(scope, other, other.stages.len(), j, body, origin)?;
                let pair_ty = ValueType::Tuple(vec![self.type_of(first), self.type_of(second)]);
                let pair = self.emit(Expression::Tuple(vec![first, second]), pair_ty, origin.clone());
                self.bind_element(scope, body, "pair", pair, origin)
            }
            IteratorStage::Rev(length) => {
                let one = self.emit(Expression::Integer(1), ValueType::UnsignedInteger(64), origin.clone());
                let last = self.emit(Expression::Binary { operator: BinaryOp::Sub, left: *length, right: one }, ValueType::UnsignedInteger(64), origin.clone());
                let from_end = self.emit(Expression::Binary { operator: BinaryOp::Sub, left: last, right: j }, ValueType::UnsignedInteger(64), origin.clone());
                self.element(scope, prepared, upto - 1, from_end, body, origin)
            }
            IteratorStage::Passing(positions) => {
                let found = self.passing_position(scope, (prepared, upto - 1), *positions, j, body, origin)?;
                self.element(scope, prepared, upto - 1, found, body, origin)
            }
        }
    }

    /// The element of the source of `prepared` at position `j`: `a[j]`, `low + j`, or what the function of an iterator gives.
    fn source_element(&mut self, scope: &mut ElaboratorScope, prepared: &Prepared, j: LoweredExpr, body: &mut LoopBody, origin: &IrOrigin) -> LoweredExpr {
        let (read, ty) = match &prepared.bound {
            IteratorBound::Array { local, element } => {
                let array = self.read(scope, *local, origin);
                (self.emit(Expression::Index { expression: array, index: j }, element.clone(), origin.clone()), element.clone())
            }
            IteratorBound::Range { low, element } => {
                let low = self.read(scope, *low, origin);
                let offset = self.emit(Expression::Cast { expression: j, to: element.clone() }, element.clone(), origin.clone());
                (self.emit(Expression::Binary { operator: BinaryOp::Add, left: low, right: offset }, element.clone(), origin.clone()), element.clone())
            }
            IteratorBound::Iterator { function, element } => {
                let span = body.span;
                (self.called_element(scope, (*function, element), j, body, (origin, span)), element.clone())
            }
        };
        let local = self.hold(scope, &mut body.statements, "item", read, body.span);
        scope.values.locals[local as usize].value_type = ty;
        self.read(scope, local, origin)
    }

    /// `value` held in a local of the loop body.
    fn bind_element(&mut self, scope: &mut ElaboratorScope, body: &mut LoopBody, what: &str, value: LoweredExpr, origin: &IrOrigin) -> Option<LoweredExpr> {
        let local = self.hold(scope, &mut body.statements, what, value, body.span);
        Some(self.read(scope, local, origin))
    }

    /// The closure `closure` called with `values`. A literal is inlined: its parameters bound by statements added to `body`,
    /// then its body lowered; anything else is called as a function value. `None` after a diagnostic.
    fn apply(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, values: &[LoweredExpr], body: &mut LoopBody) -> Option<LoweredExpr> {
        let node = self.state.design.expression_node(closure).clone();
        // a function's name or a closure variable, which an `Fn` bound admits as a closure does (§3.8.6), and a closure that leaves
        // early, whose `return` and `?` leave it alone (§1.5.15), are called as function values
        let inlined = match node.kind {
            BodyExpressionKind::Closure { params, body, .. } if !self.leaves_early(body) => Some((params, body)),
            _ => None,
        };
        let Some((params, closure_body)) = inlined else {
            let origin = self.expression_origin(closure);
            return self.call_function_value(scope, closure, values, origin);
        };
        if params.len() != values.len() {
            self.refuse(scope.values.file, node.span, ValueForm::ClosureWithAnotherNumberOfParametersThan);
            return None;
        }
        for (param, value) in params.iter().zip(values) {
            self.bind_pattern(scope, param.pattern, *value, &mut body.statements)?;
        }
        scope.analog.nesting += 1;
        let lowered = self.lower_expression(scope, closure_body);
        scope.analog.nesting -= 1;
        lowered
    }

    /// The irrefutable pattern `pat` bound to `value` (§1.6.11, checked by `irrefutable_pattern`),
    /// the bindings added to `stmts`. `None` after a diagnostic.
    fn bind_pattern(&mut self, scope: &mut ElaboratorScope, pat: PatternId, value: LoweredExpr, stmts: &mut Vec<LoweredStmt>) -> Option<()> {
        let node = self.state.design.pattern_node(pat).clone();
        match node.kind {
            // a name is a local of the value's type (`bind_names`)
            BodyPatternKind::Identifier { binding, sub: None, .. } => {
                let names = self.bind_names(scope, &[(binding, value)])?;
                let lets = self.binding_lets(scope, &names, node.span);
                stmts.extend(lets);
                Some(())
            }
            BodyPatternKind::Wild => Some(()),
            BodyPatternKind::Tuple(pats) => {
                let ValueType::Tuple(parts) = self.type_of(value) else {
                    self.refuse(scope.values.file, node.span, ValueForm::TuplePatternOverValueThatIsNot);
                    return None;
                };
                let origin = self.state.values.expression_origins[value.index()].clone();
                for (k, (sub, part)) in pats.iter().zip(parts).enumerate() {
                    let field = self.emit(Expression::Field { expression: value, index: k as u32 }, part, origin.clone());
                    self.bind_pattern(scope, *sub, field, stmts)?;
                }
                Some(())
            }
            // any other shape is matched over the value held once, as a `let` matches it
            _ => {
                let ty = self.type_of(value);
                let local = self.hold(scope, stmts, "element", value, node.span);
                let matched = self.test_pattern(scope, &PatternSubject::Local(local, ty), pat)?;
                let names = self.bind_names(scope, &matched.bindings)?;
                let lets = self.binding_lets(scope, &names, node.span);
                stmts.extend(lets);
                Some(())
            }
        }
    }

    /// The statements of `body` with each guard wrapping what follows it in an `if` of `()`.
    pub(super) fn guarded(&mut self, body: LoopBody, origin: &IrOrigin) -> Vec<LoweredStmt> {
        let mut stmts = body.statements;
        for (at, cond) in body.guards.into_iter().rev() {
            let inner = stmts.split_off(at);
            let then = self.emit(Expression::Block { statements: inner, value: None }, ValueType::Unit, origin.clone());
            let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
            let whole = self.emit(Expression::If { condition: cond, then, otherwise }, ValueType::Unit, origin.clone());
            stmts.push(self.statement(Statement::Expression(whole)));
        }
        stmts
    }

    /// The counting loop of `counter` over `length` positions with `body` (already guarded), as one statement.
    fn position_loop(&mut self, counter: u32, length: LoweredExpr, body: Vec<LoweredStmt>, origin: &IrOrigin) -> LoweredStmt {
        let low = self.count_of(0, origin);
        let looped = self.emit(Expression::ForRange { local: counter, low, high: length, inclusive: false, reverse: false, body }, ValueType::Unit, origin.clone());
        self.statement(Statement::Expression(looped))
    }

    /// A fresh loop counter local.
    pub(super) fn position_local(&mut self, scope: &mut ElaboratorScope) -> u32 {
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("_it$position{local}"), value_type: ValueType::UnsignedInteger(64), mutable: false });
        local
    }

    /// `for pat in iter { body }` over an array, a range with adaptors or an iterator chain: the
    /// counting loop of the module doc. `None` after a diagnostic.
    pub(super) fn lower_sequence_for(&mut self, scope: &mut ElaboratorScope, pat: PatternId, iter: BodyExpressionId, body: &BlockNode, origin: IrOrigin) -> Option<LoweredExpr> {
        let sequence = self.sequence(scope, iter)?;
        let mut stmts = Vec::new();
        let span = self.state.design.expression_node(iter).span;
        let prepared = self.prepare(scope, (&sequence, SequenceReading::InOrder), &mut stmts, &origin, span)?;
        let counter = self.position_local(scope);
        let j = self.read(scope, counter, &origin);
        let mut loop_body = LoopBody::at(span);
        let element = self.element(scope, &prepared, prepared.stages.len(), j, &mut loop_body, &origin)?;
        self.bind_pattern(scope, pat, element, &mut loop_body.statements)?;
        let user = self.lower_loop_body(scope, body)?;
        loop_body.statements.extend(user);
        let guarded = self.guarded(loop_body, &origin);
        stmts.push(self.position_loop(counter, prepared.length, guarded, &origin));
        Some(self.emit(Expression::Block { statements: stmts, value: None }, ValueType::Unit, origin))
    }

    /// A row of H.5 to H.7 read as a value: `len`, `is_empty`, `contains` of an array or a range,
    /// and the consumers `fold`, `sum`, `count`, `any`, `all`. `None` after a diagnostic.
    pub(super) fn lower_sequence_method(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        match method {
            CalleeMethod::ArrayLen => {
                let array = self.lower_expression(scope, recv)?;
                Some(self.emit(Expression::Length(array), ValueType::UnsignedInteger(64), origin))
            }
            CalleeMethod::ArrayIsEmpty => {
                let array = self.lower_expression(scope, recv)?;
                let length = self.emit(Expression::Length(array), ValueType::UnsignedInteger(64), origin.clone());
                let zero = self.emit(Expression::Integer(0), ValueType::UnsignedInteger(64), origin.clone());
                Some(self.emit(Expression::Binary { operator: BinaryOp::Eq, left: length, right: zero }, ValueType::Bool, origin))
            }
            CalleeMethod::RangeContains => self.lower_range_contains(scope, recv, args[0], origin),
            CalleeMethod::RangeIsEmpty => self.lower_range_is_empty(scope, recv, origin),
            CalleeMethod::ArrayContains => {
                let sought = self.lower_expression(scope, args[0])?;
                let mut stmts = Vec::new();
                let local = self.hold(scope, &mut stmts, "sought", sought, span);
                let element = match self.typed(recv) {
                    Some(CheckedType::Array(element, _)) => *element,
                    _ => self.typed(args[0])?,
                };
                let sought = SearchedElement { local, call: expr, element };
                self.lower_consumer(scope, stmts, Sequence { source: IteratorSource::Array(recv), adaptors: Vec::new() }, Consumer::Contains(sought), ty, origin, span)
            }
            CalleeMethod::IteratorSum | CalleeMethod::IteratorCount | CalleeMethod::IteratorFold | CalleeMethod::IteratorAny | CalleeMethod::IteratorAll => {
                let consumer = match (method, args) {
                    (CalleeMethod::IteratorSum, []) => Consumer::Sum,
                    (CalleeMethod::IteratorCount, []) => Consumer::Count,
                    (CalleeMethod::IteratorFold, [_, f]) => Consumer::Fold(*f),
                    (CalleeMethod::IteratorAny, [f]) => Consumer::Any(*f),
                    (CalleeMethod::IteratorAll, [f]) => Consumer::All(*f),
                    _ => {
                        self.refuse(scope.values.file, span, ValueForm::IteratorConsumerWithOtherArgumentsThanRow);
                        return None;
                    }
                };
                let sequence = self.sequence(scope, recv)?;
                let mut stmts = Vec::new();
                if let Consumer::Fold(_) = consumer {
                    let init = self.lower_expression(scope, args[0])?;
                    let local = self.hold_mutable(scope, &mut stmts, "acc", init, span);
                    return self.lower_consumer_with(scope, stmts, sequence, consumer, Some(local), ty, origin, span);
                }
                self.lower_consumer(scope, stmts, sequence, consumer, ty, origin, span)
            }
            other => {
                self.refuse_with(scope.values.file, span, ValueForm::RowReadAsValue, [format!("{:?}", other)]);
                None
            }
        }
    }

    /// A consumer with no accumulator of its own to start from.
    fn lower_consumer(&mut self, scope: &mut ElaboratorScope, prelude: Vec<LoweredStmt>, sequence: Sequence, consumer: Consumer, ty: ValueType, origin: IrOrigin, span: Span) -> Option<LoweredExpr> {
        self.lower_consumer_with(scope, prelude, sequence, consumer, None, ty, origin, span)
    }

    /// The loop of a consumer: the accumulator (`started` when the row gave its first value) is the
    /// block's value. `prelude` holds what was evaluated before the sequence.
    fn lower_consumer_with(&mut self, scope: &mut ElaboratorScope, mut stmts: Vec<LoweredStmt>, sequence: Sequence, consumer: Consumer, started: Option<u32>, ty: ValueType, origin: IrOrigin, span: Span) -> Option<LoweredExpr> {
        let prepared = self.prepare(scope, (&sequence, SequenceReading::InOrder), &mut stmts, &origin, span)?;
        let accumulator = match started {
            Some(local) => local,
            None => {
                let first = match (&consumer, &ty) {
                    (Consumer::Any(_) | Consumer::Contains(_), _) => self.emit(Expression::Bool(false), ValueType::Bool, origin.clone()),
                    (Consumer::All(_), _) => self.emit(Expression::Bool(true), ValueType::Bool, origin.clone()),
                    (_, ty) => self.zero(ty, origin.clone())?,
                };
                self.hold_mutable(scope, &mut stmts, "acc", first, span)
            }
        };
        let counter = self.position_local(scope);
        let j = self.read(scope, counter, &origin);
        let mut body = LoopBody::at(span);
        let element = self.element(scope, &prepared, prepared.stages.len(), j, &mut body, &origin)?;
        let own = Place { local: accumulator, path: Vec::new() };
        match consumer {
            Consumer::Sum => {
                // `+=` adds numbers: a type that adds through its own `impl` is summed in a const only (GAPS L114)
                if !matches!(ty, ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 | ValueType::UnsignedInteger(_) | ValueType::Integer(_)) {
                    self.refuse(scope.values.file, span, ValueForm::SumThroughWrittenAdd);
                    return None;
                }
                body.statements.push(self.statement(Statement::Assign { place: own, operator: Some(BinaryOp::Add), value: element }));
            }
            Consumer::Count => {
                let one = self.emit(Expression::Integer(1), ValueType::UnsignedInteger(64), origin.clone());
                body.statements.push(self.statement(Statement::Assign { place: own, operator: Some(BinaryOp::Add), value: one }));
            }
            Consumer::Fold(closure) => {
                let held = self.read(scope, accumulator, &origin);
                let next = self.apply(scope, closure, &[held, element], &mut body)?;
                body.statements.push(self.statement(Statement::Assign { place: own, operator: None, value: next }));
            }
            Consumer::Any(closure) => {
                let found = self.apply(scope, closure, &[element], &mut body)?;
                let settled = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
                self.settle_and_leave(&mut body, found, (accumulator, settled), &origin);
            }
            Consumer::All(closure) => {
                let holds = self.apply(scope, closure, &[element], &mut body)?;
                let fails = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: holds }, ValueType::Bool, origin.clone());
                let settled = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
                self.settle_and_leave(&mut body, fails, (accumulator, settled), &origin);
            }
            Consumer::Contains(sought) => {
                let wanted = self.read(scope, sought.local, &origin);
                let equal = self.equal_values(scope, sought.call, &sought.element, (element, wanted), &origin)?;
                let settled = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
                self.settle_and_leave(&mut body, equal, (accumulator, settled), &origin);
            }
        }
        let guarded = self.guarded(body, &origin);
        stmts.push(self.position_loop(counter, prepared.length, guarded, &origin));
        let result = self.read(scope, accumulator, &origin);
        let result_ty = self.type_of(result);
        Some(self.emit(Expression::Block { statements: stmts, value: Some(result) }, result_ty, origin))
    }

    /// `if decided { local = value; break }`: the rest of the elements are not visited (H.7 rule 10).
    fn settle_and_leave(&mut self, body: &mut LoopBody, decided: LoweredExpr, (local, value): (u32, LoweredExpr), origin: &IrOrigin) {
        let assign = self.statement(Statement::Assign { place: Place { local, path: Vec::new() }, operator: None, value });
        let leave = self.emit_exit(Expression::Break(None), origin.clone());
        let leave = self.statement(Statement::Expression(leave));
        let then = self.emit(Expression::Block { statements: vec![assign, leave], value: None }, ValueType::Unit, origin.clone());
        let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let whole = self.emit(Expression::If { condition: decided, then, otherwise }, ValueType::Unit, origin.clone());
        body.statements.push(self.statement(Statement::Expression(whole)));
    }

    /// `r.contains(x)` of a range (H.6 rule 1): each bound the range has is tested.
    fn lower_range_contains(&mut self, scope: &mut ElaboratorScope, recv: BodyExpressionId, sought: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let Some((lo, hi, inclusive)) = self.range_parts(scope, recv) else { return self.held_range_contains(scope, recv, sought, origin) };
        let mut tests = Vec::new();
        if let Some(lo) = lo {
            let (low, value) = (self.lower_expression(scope, lo)?, self.lower_expression(scope, sought)?);
            tests.push(self.emit(Expression::Binary { operator: BinaryOp::LessEqual, left: low, right: value }, ValueType::Bool, origin.clone()));
        }
        if let Some(hi) = hi {
            let (value, high) = (self.lower_expression(scope, sought)?, self.lower_expression(scope, hi)?);
            let op = if inclusive { BinaryOp::LessEqual } else { BinaryOp::LessThan };
            tests.push(self.emit(Expression::Binary { operator: op, left: value, right: high }, ValueType::Bool, origin.clone()));
        }
        let mut result = match tests.pop() {
            Some(last) => last,
            None => self.emit(Expression::Bool(true), ValueType::Bool, origin.clone()),
        };
        while let Some(earlier) = tests.pop() {
            result = self.emit(Expression::Binary { operator: BinaryOp::And, left: earlier, right: result }, ValueType::Bool, origin.clone());
        }
        Some(result)
    }

    /// `r.is_empty()` of a range (H.6 rule 2): `!(lo < hi)`, `!(lo <= hi)` for `..=`.
    fn lower_range_is_empty(&mut self, scope: &mut ElaboratorScope, recv: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let Some(written) = self.range_parts(scope, recv) else { return self.held_range_is_empty(scope, recv, origin) };
        let (Some(lo), Some(hi), inclusive) = written else {
            self.elaboration.refuse(scope.values.file, self.state.design.expression_node(recv).span, ValueForm::IsEmptyOfRangeWithMissingBound);
            return None;
        };
        let (low, high) = (self.lower_expression(scope, lo)?, self.lower_expression(scope, hi)?);
        let op = if inclusive { BinaryOp::LessEqual } else { BinaryOp::LessThan };
        let ordered = self.emit(Expression::Binary { operator: op, left: low, right: high }, ValueType::Bool, origin.clone());
        Some(self.emit(Expression::Unary { operator: UnaryOp::Not, expression: ordered }, ValueType::Bool, origin))
    }

    /// The bounds and inclusiveness of the range `expr` stands for: a range expression, or a name that stands for one. `None` for
    /// a range that is a value.
    fn range_parts(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<(Option<BodyExpressionId>, Option<BodyExpressionId>, bool)> {
        let expr = self.peel_parentheses(expr);
        match self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Range { low, high, inclusive } => Some((low, high, inclusive)),
            _ => self.written_source(scope, expr).and_then(|source| self.range_parts(scope, source)),
        }
    }

    /// `a.first()`, `a.last()`, `a.get(i)` of an array as the `T?` `ty` (H.5 rules 4 and 5): `None` when the array has no such
    /// element. `None` after a diagnostic.
    pub(super) fn lower_array_option(&mut self, scope: &mut ElaboratorScope, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let usize_ty = ValueType::UnsignedInteger(64);
        let array = self.lower_expression(scope, recv)?;
        let ValueType::Array(element, count) = self.type_of(array) else {
            self.elaboration.refuse(scope.values.file, self.state.design.expression_node(recv).span, ValueForm::ValueThatIsNotArray);
            return None;
        };
        let at = match (method, count, args) {
            (CalleeMethod::ArrayFirst | CalleeMethod::ArrayLast, 0, _) => return self.option_value(&ty, None, origin),
            (CalleeMethod::ArrayFirst, _, _) => self.emit(Expression::Integer(0), usize_ty.clone(), origin.clone()),
            (CalleeMethod::ArrayLast, _, _) => self.emit(Expression::Integer(i128::from(count - 1)), usize_ty.clone(), origin.clone()),
            (CalleeMethod::ArrayGet, _, [index]) => {
                let wanted = self.lower_expression(scope, *index)?;
                let limit = self.emit(Expression::Integer(i128::from(count)), usize_ty.clone(), origin.clone());
                let inside = self.emit(Expression::Binary { operator: BinaryOp::LessThan, left: wanted, right: limit }, ValueType::Bool, origin.clone());
                let index = self.lower_expression(scope, *index)?;
                let read = self.emit(Expression::Index { expression: array, index }, *element, origin.clone());
                return self.option_when(&ty, inside, read, origin);
            }
            _ => return None,
        };
        let read = self.emit(Expression::Index { expression: array, index: at }, *element, origin.clone());
        self.option_value(&ty, Some(read), origin)
    }
}

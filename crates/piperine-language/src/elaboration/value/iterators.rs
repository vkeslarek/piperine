//! Arrays, ranges and iterators of Appendix H (H.5 to H.7).
//!
//! An iterator is a value that does nothing by itself (H.7 rule 4): the chain a `for` or a consumer
//! (`fold`, `sum`, `count`, `any`, `all`, `contains`) reads is written out as one counting loop over
//! the positions of its source, which is an array, a range, or a range or an iterator held as a
//! value (`sequence_values.rs`). The elements of the source (an
//! array's, or `a + j` of a range) are read by position `j`; `map`, `enumerate`, `zip` and `rev`
//! are functions of the position, and `filter` is a guard the rest of the loop body sits under, so
//! the closures run once per element, in the order of the sequence (H.7 rule 4). What needs the number
//! of an element a `filter` let pass, `enumerate` and `zip`, keeps a counter beside the one loop, or
//! takes the elements from where the loop gathered them (`filtered_sequences.rs`). A `for` over an array reads
//! the elements by value (§1.8.9). `first`, `last` and `get` give an `Option` (H.5 rule 4 and 5).
//!
//! A chain is read where it is used: a `let` of a chain written there binds no value, the name
//! stands for the chain, whose closures capture by value (§1.4.6). Any other range or iterator is
//! held as a value.

use super::patterns::PatternSubject;
use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, FunctionId, ExpressionId as LoweredExpr, Local, IrOrigin, Place, Statement, StatementId as LoweredStmt, UnaryOp, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, DeclarationId, PatternId, BodyPatternKind};
use crate::types::{CalleeMethod, CheckedType};
use crate::elaboration::constants::ConstFault;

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
pub(super) enum IteratorBound {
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
    /// The elements that passed a `filter`, gathered once: the function held in this local gives each by its number
    /// (`filtered_sequences.rs`).
    Gathered {
        /// The local holding the function.
        reader: u32,
        /// The type of an element.
        element: ValueType,
    },
}

/// The closure of an adaptor, with what it captured where the sequence was made (§1.5.14).
pub(super) struct StageClosure {
    /// The closure: a literal, or an expression that gives a function value.
    closure: BodyExpressionId,
    /// The local that holds the copy of each name it reads that the loop may assign.
    copies: Vec<(DeclarationId, u32)>,
}

/// One adaptor with what it needs from before the loop.
pub(super) enum IteratorStage {
    /// `map(f)`.
    Map(StageClosure),
    /// `filter(f)`.
    Filter(StageClosure),
    /// `enumerate()`: the counter local when a `filter` came before it (the index counts the
    /// elements that pass), else the position itself.
    Enumerate(Option<u32>),
    /// `zip(other)`, and how the element of `other` that joins an element is found.
    Zip(Box<Prepared>, ZippedReading),
    /// `rev()` over this many positions.
    Rev(LoweredExpr),
}

/// Where the element of the other sequence of a `zip` is read.
#[derive(Clone, Copy)]
pub(super) enum ZippedReading {
    /// At the position itself: every position of both sequences holds an element.
    AtPosition,
    /// At the number of the elements that passed before, counted in this local: a `filter` left out some of the first
    /// sequence.
    AtCount(u32),
    /// From this position on, kept in a local: a `filter` left out some of the other sequence, whose next element is looked for.
    Next(u32),
}

/// A sequence with its source evaluated: ready to be read by position.
pub(super) struct Prepared {
    /// The source.
    pub(super) bound: IteratorBound,
    /// The adaptors, first to last.
    pub(super) stages: Vec<IteratorStage>,
    /// The number of positions, a `usize` that is a constant or a local read.
    pub(super) length: LoweredExpr,
    /// The most positions there can be, when elaboration knows it.
    pub(super) most: Option<u64>,
    /// Whether a `filter` is among the stages: the positions are then not the elements.
    pub(super) filtered: bool,
}

/// The statements of a loop body being built and the guards the later ones sit under.
#[derive(Default)]
pub(super) struct LoopBody {
    /// The statements, in order.
    pub(super) statements: Vec<LoweredStmt>,
    /// Each `filter` condition and the number of statements before it.
    pub(super) guards: Vec<(usize, LoweredExpr)>,
}

/// How the elements of a sequence are read, which decides whether a count can be kept in a local as they are.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SequenceReading {
    /// Each once, from the first position to the last, by one loop.
    InOrder,
    /// Each once and in order, by the loop of a `for`, whose body may assign what the closures of the adaptors read.
    BesideBody,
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

/// The addition of a `sum` of a type that is no number.
struct WrittenSum {
    /// The instance of the written `add`.
    add: FunctionId,
    /// What it returns.
    result: ValueType,
    /// The written `ZERO` the sum starts from.
    zero: LoweredExpr,
}

/// What a consumer does with each element.
enum Consumer {
    /// `sum()`: the call.
    Sum(BodyExpressionId),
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
        let expr = self.state.design.inside_parentheses(expr);
        if matches!(self.typed(expr), Some(CheckedType::Array(..))) {
            return Some(Sequence { source: IteratorSource::Array(expr), adaptors: Vec::new() });
        }
        if let Some(source) = self.written_source(scope, expr) {
            return self.sequence(scope, source);
        }
        if let BodyExpressionKind::Range { low: Some(low), high: Some(high), inclusive } = self.state.design.expression_node(expr).kind {
            return Some(Sequence { source: IteratorSource::Range { low, high, inclusive }, adaptors: Vec::new() });
        }
        // `a.iter()` and an adaptor, written by the dot or by the method's path
        let operands = self.state.design.called_operands(expr);
        if let (Some(row), [receiver, arguments @ ..]) = (self.state.constants.called_row(expr), operands.as_slice()) {
            if row == CalleeMethod::ArrayIter {
                return Some(Sequence { source: IteratorSource::Array(*receiver), adaptors: Vec::new() });
            }
            if let Some(adaptor) = self.adaptor(scope, row, arguments) {
                let mut inner = self.sequence(scope, *receiver)?;
                inner.adaptors.push(adaptor?);
                return Some(inner);
            }
        }
        self.held_sequence(expr)
    }

    /// The adaptor the row `row` with `arguments` is; `None` for a row that is none, `Some(None)` after a diagnostic.
    fn adaptor(&mut self, scope: &ElaboratorScope, row: CalleeMethod, arguments: &[BodyExpressionId]) -> Option<Option<Adaptor>> {
        Some(match (row, arguments) {
            (CalleeMethod::IteratorMap, [function]) => Some(Adaptor::Map(*function)),
            (CalleeMethod::IteratorFilter, [function]) => Some(Adaptor::Filter(*function)),
            (CalleeMethod::IteratorEnumerate, []) => Some(Adaptor::Enumerate),
            (CalleeMethod::IteratorRev, []) => Some(Adaptor::Rev),
            (CalleeMethod::IteratorZip, [other]) => self.sequence(scope, *other).map(|other| Adaptor::Zip(Box::new(other))),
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
    pub(super) fn prepare(&mut self, scope: &mut ElaboratorScope, (sequence, reading): (&Sequence, SequenceReading), prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin) -> Option<Prepared> {
        let mut prepared = self.prepare_source(scope, &sequence.source, prelude, origin)?;
        for adaptor in &sequence.adaptors {
            match adaptor {
                Adaptor::Map(closure) => {
                    let made = self.stage_closure(scope, (*closure, reading), prelude);
                    prepared.stages.push(IteratorStage::Map(made));
                }
                Adaptor::Filter(closure) => {
                    prepared.filtered = true;
                    let made = self.stage_closure(scope, (*closure, reading), prelude);
                    prepared.stages.push(IteratorStage::Filter(made));
                }
                Adaptor::Enumerate => {
                    let counter = self.element_counter(scope, (&mut prepared, reading), prelude, origin)?;
                    prepared.stages.push(IteratorStage::Enumerate(counter));
                }
                Adaptor::Zip(other) => {
                    let other = self.prepare(scope, (other.as_ref(), reading), prelude, origin)?;
                    self.zip_with(scope, (&mut prepared, other, reading), prelude, origin)?;
                }
                // only a sequence that holds an element at every position runs backwards (H.7 rule 3)
                Adaptor::Rev => prepared.stages.push(IteratorStage::Rev(prepared.length)),
            }
        }
        Some(prepared)
    }

    /// The closure `closure` of an adaptor of a sequence read as `reading`. It captures by value where the sequence is made (§1.5.14,
    /// §1.8.15), so for a loop whose body may assign them, the locals it reads are copied into `prelude`.
    fn stage_closure(&mut self, scope: &mut ElaboratorScope, (closure, reading): (BodyExpressionId, SequenceReading), prelude: &mut Vec<LoweredStmt>) -> StageClosure {
        if reading != SequenceReading::BesideBody {
            return StageClosure { closure, copies: Vec::new() };
        }
        let (originals, lets) = self.copy_captured(scope, closure);
        prelude.extend(lets);
        let copies = originals.iter().filter_map(|(name, _)| scope.values.local_index.get(name).map(|copy| (*name, *copy))).collect();
        scope.values.local_index.extend(originals);
        StageClosure { closure, copies }
    }

    /// The source `source` evaluated into `prelude`, with no adaptor yet. `None` after a diagnostic.
    fn prepare_source(&mut self, scope: &mut ElaboratorScope, source: &IteratorSource, prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin) -> Option<Prepared> {
        let (bound, length, most, filtered) = match source {
            IteratorSource::Array(array) => {
                let value = self.lower_expression(scope, *array)?;
                let ValueType::Array(element, count) = self.type_of(value) else {
                    self.elaboration.broken_invariant(scope.values.file, self.state.design.expression_node(*array).span, "an array that is not an array value reached lowering");
                    return None;
                };
                let local = self.hold(scope, prelude, "array", value);
                (IteratorBound::Array { local, element: *element }, self.count_of(count, origin), Some(count), false)
            }
            IteratorSource::Range { low: lo, high: hi, inclusive } => {
                let (low, high) = (self.lower_expression(scope, *lo)?, self.lower_expression(scope, *hi)?);
                let element = self.type_of(low);
                if !element.is_integer() {
                    self.elaboration.broken_invariant(scope.values.file, self.state.design.expression_node(*lo).span, "a range of anything but integers reached lowering");
                    return None;
                }
                let most = self.known_count(low, high, *inclusive);
                let (low_local, high_local) = (self.hold(scope, prelude, "low", low), self.hold(scope, prelude, "high", high));
                let length = self.range_length(scope, prelude, (low_local, high_local), &element, *inclusive, origin);
                (IteratorBound::Range { low: low_local, element }, length, most, false)
            }
            IteratorSource::RangeValue(range) => {
                let range = self.held_range(scope, *range, prelude, origin)?;
                self.require_both_bounds(&range, prelude, origin);
                let (low, high) = (self.hold(scope, prelude, "low", range.low), self.hold(scope, prelude, "high", range.high));
                let element = scope.values.locals[low as usize].value_type.clone();
                let below = self.range_length(scope, prelude, (low, high), &element, false, origin);
                let length = self.closed_length(scope, prelude, ((low, high), range.inclusive, below), origin);
                (IteratorBound::Range { low, element }, length, None, false)
            }
            IteratorSource::IteratorValue(iterator) => {
                let held = self.held_iterator(scope, *iterator, prelude, origin)?;
                // only what H.7 rule 3 lets run backwards is known to hold an element at every position
                let filtered = !matches!(self.typed(*iterator), Some(CheckedType::Iterator { reversible: true, .. }));
                (IteratorBound::Iterator { function: held.function, element: held.element }, held.length, None, filtered)
            }
        };
        Some(Prepared { bound, stages: Vec::new(), length, most, filtered })
    }

    /// The `usize` constant `count`.
    pub(super) fn count_of(&mut self, count: u64, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Integer(i128::from(count)), ValueType::UnsignedInteger(64), origin.clone())
    }

    /// `length`, the number of integers from the first bound held in `bounds` below the second, and one more when `inclusive`
    /// holds and the second is not below the first; held in a local.
    fn closed_length(&mut self, scope: &mut ElaboratorScope, prelude: &mut Vec<LoweredStmt>, (bounds, inclusive, length): ((u32, u32), LoweredExpr, LoweredExpr), origin: &IrOrigin) -> LoweredExpr {
        let (low, high) = (self.read(scope, bounds.0, origin), self.read(scope, bounds.1, origin));
        let ordered = self.emit(Expression::Binary { operator: BinaryOp::LessEqual, left: low, right: high }, ValueType::Bool, origin.clone());
        let closed = self.emit(Expression::Binary { operator: BinaryOp::And, left: inclusive, right: ordered }, ValueType::Bool, origin.clone());
        let (one, zero) = (self.count_of(1, origin), self.count_of(0, origin));
        let last = self.emit(Expression::If { condition: closed, then: one, otherwise: zero }, ValueType::UnsignedInteger(64), origin.clone());
        let whole = self.emit(Expression::Binary { operator: BinaryOp::Add, left: length, right: last }, ValueType::UnsignedInteger(64), origin.clone());
        let local = self.hold(scope, prelude, "len", whole);
        self.read(scope, local, origin)
    }

    /// `value` bound to a fresh immutable local named after `what`, added to `stmts` (`bind_let`).
    pub(super) fn hold(&mut self, scope: &mut ElaboratorScope, stmts: &mut Vec<LoweredStmt>, what: &str, value: LoweredExpr) -> u32 {
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("_it${what}{local}"), value_type: self.type_of(value), mutable: false });
        self.bind_let(stmts, local, value);
        local
    }

    /// `value` bound to a fresh assignable local named after `what`, added to `stmts`.
    pub(super) fn hold_mutable(&mut self, scope: &mut ElaboratorScope, stmts: &mut Vec<LoweredStmt>, what: &str, value: LoweredExpr) -> u32 {
        let local = self.hold(scope, stmts, what, value);
        scope.values.locals[local as usize].mutable = true;
        local
    }

    /// A read of local `local` of `scope`.
    pub(super) fn read(&mut self, scope: &ElaboratorScope, local: u32, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Local(local), scope.values.locals[local as usize].value_type.clone(), origin.clone())
    }

    /// `value` to be read more than once with [`Self::read_again`]: itself when it reads a place or is a constant, else a read of a
    /// local that holds it, bound in `statements`, so it is computed once.
    pub(in crate::elaboration) fn read_once(&mut self, scope: &mut ElaboratorScope, statements: &mut Vec<LoweredStmt>, what: &str, value: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        if self.reads_a_place(value) {
            return value;
        }
        let local = self.digital().store_local(scope, statements, what.to_string(), value);
        self.read(scope, local, origin)
    }

    /// `value` after `statements`: a block when there are any.
    pub(in crate::elaboration) fn after(&mut self, statements: Vec<LoweredStmt>, value: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        if statements.is_empty() {
            return value;
        }
        let value_type = self.type_of(value);
        self.emit(Expression::Block { statements, value: Some(value) }, value_type, origin.clone())
    }

    /// `span`, a length of an integer type wider than 64 bits, or 2^63 when it is more: no loop runs that many times (§1 rule 11), so
    /// either ends one alike, and the cast to `usize` keeps it.
    fn capped_length(&mut self, scope: &mut ElaboratorScope, span: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        let ty = self.type_of(span);
        // held where the range is not empty: the difference of the bounds of an empty one may have no value
        let mut statements = Vec::new();
        let held = self.hold(scope, &mut statements, "span", span);
        let (compared, kept) = (self.read(scope, held, origin), self.read(scope, held, origin));
        let (limit, most) = (self.emit(Expression::Integer(1 << 63), ty.clone(), origin.clone()), self.emit(Expression::Integer(1 << 63), ty.clone(), origin.clone()));
        let past = self.emit(Expression::Binary { operator: BinaryOp::GreaterThan, left: compared, right: limit }, ValueType::Bool, origin.clone());
        let capped = self.emit(Expression::If { condition: past, then: most, otherwise: kept }, ty, origin.clone());
        self.after(statements, capped, origin)
    }

    /// The number of integers of the range of `element` whose bounds are held in `bounds`, a
    /// `usize` held in a local (H.6 rule 3): nothing when the bound is not above the first value.
    fn range_length(&mut self, scope: &mut ElaboratorScope, prelude: &mut Vec<LoweredStmt>, bounds: (u32, u32), element: &ValueType, inclusive: bool, origin: &IrOrigin) -> LoweredExpr {
        let usize_ty = ValueType::UnsignedInteger(64);
        let wide = if element.is_wide_integer() {
            element.clone()
        } else if matches!(element, ValueType::Integer(_)) {
            ValueType::Integer(64)
        } else {
            usize_ty.clone()
        };
        let (low, high) = (self.read(scope, bounds.0, origin), self.read(scope, bounds.1, origin));
        let test = if inclusive { BinaryOp::GreaterEqual } else { BinaryOp::GreaterThan };
        let nonempty = self.emit(Expression::Binary { operator: test, left: high, right: low }, ValueType::Bool, origin.clone());
        let (high, low) = (self.read(scope, bounds.1, origin), self.read(scope, bounds.0, origin));
        let (high, low) = (self.emit(Expression::Cast { expression: high, to: wide.clone() }, wide.clone(), origin.clone()), self.emit(Expression::Cast { expression: low, to: wide.clone() }, wide.clone(), origin.clone()));
        let span = self.emit(Expression::Binary { operator: BinaryOp::Sub, left: high, right: low }, wide.clone(), origin.clone());
        let span = if element.is_wide_integer() { self.capped_length(scope, span, origin) } else { span };
        let mut count = self.emit(Expression::Cast { expression: span, to: usize_ty.clone() }, usize_ty.clone(), origin.clone());
        if inclusive {
            let one = self.emit(Expression::Integer(1), usize_ty.clone(), origin.clone());
            count = self.emit(Expression::Binary { operator: BinaryOp::Add, left: count, right: one }, usize_ty.clone(), origin.clone());
        }
        let zero = self.emit(Expression::Integer(0), usize_ty.clone(), origin.clone());
        let length = self.emit(Expression::If { condition: nonempty, then: count, otherwise: zero }, usize_ty, origin.clone());
        let local = self.hold(scope, prelude, "len", length);
        self.read(scope, local, origin)
    }

    /// The smaller of two position counts, held in a local.
    pub(super) fn shorter(&mut self, scope: &mut ElaboratorScope, prelude: &mut Vec<LoweredStmt>, a: LoweredExpr, b: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        let cond = self.emit(Expression::Binary { operator: BinaryOp::LessThan, left: a, right: b }, ValueType::Bool, origin.clone());
        let (a, b) = (self.read_again(a), self.read_again(b));
        let smaller = self.emit(Expression::If { condition: cond, then: a, otherwise: b }, ValueType::UnsignedInteger(64), origin.clone());
        let local = self.hold(scope, prelude, "len", smaller);
        self.read(scope, local, origin)
    }

    /// The element of `prepared` after its first `upto` stages at position `j`, its statements added
    /// to `body`. The result is a read of a local; what reads it a second time takes [`Self::read_again`] of it.
    pub(super) fn element(&mut self, scope: &mut ElaboratorScope, prepared: &Prepared, upto: usize, j: LoweredExpr, body: &mut LoopBody, origin: &IrOrigin) -> Option<LoweredExpr> {
        let Some(stage) = upto.checked_sub(1).map(|k| &prepared.stages[k]) else {
            return Some(self.source_element(scope, prepared, j, body, origin));
        };
        match stage {
            IteratorStage::Map(closure) => {
                let inner = self.element(scope, prepared, upto - 1, j, body, origin)?;
                let result = self.apply(scope, closure, &[inner], body)?;
                self.bind_element(scope, body, "map", result, origin)
            }
            IteratorStage::Filter(closure) => {
                let inner = self.element(scope, prepared, upto - 1, j, body, origin)?;
                let keep = self.apply(scope, closure, &[inner], body)?;
                body.guards.push((body.statements.len(), keep));
                Some(self.read_again(inner))
            }
            IteratorStage::Enumerate(counter) => {
                let position = self.read_again(j);
                let inner = self.element(scope, prepared, upto - 1, j, body, origin)?;
                let index = match counter {
                    Some(counter) => self.take_number(scope, *counter, body, origin),
                    None => position,
                };
                let pair_ty = ValueType::Tuple(vec![ValueType::UnsignedInteger(64), self.type_of(inner)]);
                let pair = self.emit(Expression::Tuple(vec![index, inner]), pair_ty, origin.clone());
                self.bind_element(scope, body, "pair", pair, origin)
            }
            IteratorStage::Zip(other, zipped) => {
                if let ZippedReading::AtCount(counter) = zipped {
                    self.leave_at_end(scope, *counter, other, body, origin);
                }
                let position = self.read_again(j);
                let first = self.element(scope, prepared, upto - 1, j, body, origin)?;
                let second = match zipped {
                    ZippedReading::AtPosition => self.element(scope, other, other.stages.len(), position, body, origin)?,
                    ZippedReading::AtCount(counter) => {
                        let number = self.take_number(scope, *counter, body, origin);
                        self.element(scope, other, other.stages.len(), number, body, origin)?
                    }
                    ZippedReading::Next(position) => self.next_element(scope, other, *position, body, origin)?,
                };
                let pair_ty = ValueType::Tuple(vec![self.type_of(first), self.type_of(second)]);
                let pair = self.emit(Expression::Tuple(vec![first, second]), pair_ty, origin.clone());
                self.bind_element(scope, body, "pair", pair, origin)
            }
            IteratorStage::Rev(length) => {
                let one = self.emit(Expression::Integer(1), ValueType::UnsignedInteger(64), origin.clone());
                let length = self.read_again(*length);
                let last = self.emit(Expression::Binary { operator: BinaryOp::Sub, left: length, right: one }, ValueType::UnsignedInteger(64), origin.clone());
                let from_end = self.emit(Expression::Binary { operator: BinaryOp::Sub, left: last, right: j }, ValueType::UnsignedInteger(64), origin.clone());
                self.element(scope, prepared, upto - 1, from_end, body, origin)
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
                (self.called_element(scope, (*function, element), j, body, origin), element.clone())
            }
            IteratorBound::Gathered { reader, element } => {
                let callee = self.read(scope, *reader, origin);
                (self.emit(Expression::CallValue { callee, arguments: vec![j] }, element.clone(), origin.clone()), element.clone())
            }
        };
        let local = self.hold(scope, &mut body.statements, "item", read);
        scope.values.locals[local as usize].value_type = ty;
        self.read(scope, local, origin)
    }

    /// `value` held in a local of the loop body.
    fn bind_element(&mut self, scope: &mut ElaboratorScope, body: &mut LoopBody, what: &str, value: LoweredExpr, origin: &IrOrigin) -> Option<LoweredExpr> {
        let local = self.hold(scope, &mut body.statements, what, value);
        Some(self.read(scope, local, origin))
    }

    /// The closure of an adaptor called with `values`, over what it captured ([`Self::call_closure`]).
    fn apply(&mut self, scope: &mut ElaboratorScope, stage: &StageClosure, values: &[LoweredExpr], body: &mut LoopBody) -> Option<LoweredExpr> {
        let live: Vec<(DeclarationId, u32)> = stage.copies.iter().filter_map(|(name, _)| scope.values.local_index.get(name).map(|local| (*name, *local))).collect();
        scope.values.local_index.extend(stage.copies.iter().copied());
        let given = self.call_closure(scope, stage.closure, values, body);
        scope.values.local_index.extend(live);
        given
    }

    /// The closure `closure` called with `values`. A literal is inlined: its parameters bound by statements added to `body`,
    /// then its body lowered; anything else is called as a function value. `None` after a diagnostic.
    fn call_closure(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, values: &[LoweredExpr], body: &mut LoopBody) -> Option<LoweredExpr> {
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
            self.broken_invariant(scope.values.file, node.span, "a closure with another number of parameters than the row gives it reached lowering");
            return None;
        }
        for (param, value) in params.iter().zip(values) {
            self.bind_pattern(scope, param.pattern, *value, &mut body.statements)?;
        }
        self.lower_in_loop(scope, |values, scope| values.lower_expression(scope, closure_body))
    }

    /// The irrefutable pattern `pat` bound to `value` (§1.6.11, checked by `irrefutable_pattern`),
    /// the bindings added to `stmts`. `None` after a diagnostic.
    pub(in crate::elaboration) fn bind_pattern(&mut self, scope: &mut ElaboratorScope, pat: PatternId, value: LoweredExpr, stmts: &mut Vec<LoweredStmt>) -> Option<()> {
        let node = self.state.design.pattern_node(pat).clone();
        match node.kind {
            // a name is a local of the value's type (`bind_names`)
            BodyPatternKind::Identifier { binding, sub: None, .. } => {
                let names = self.bind_names(scope, &[(binding, value)])?;
                let lets = self.binding_lets(&names);
                stmts.extend(lets);
                Some(())
            }
            BodyPatternKind::Wild => Some(()),
            // one pattern per component; with a `..` the positions are those `test_pattern` gives
            BodyPatternKind::Tuple(pats) if !pats.is_empty() && !pats.iter().any(|pat| self.state.design.is_rest_pattern(*pat)) => {
                let ValueType::Tuple(parts) = self.type_of(value) else {
                    self.internal_error("a tuple pattern over a value that is not a tuple reached lowering");
                    return None;
                };
                let origin = self.state.values.expression_origins[value.index()].clone();
                for (k, (sub, part)) in pats.iter().zip(parts).enumerate() {
                    let whole = self.read_again(value);
                    let field = self.emit(Expression::Field { expression: whole, index: k as u32 }, part, origin.clone());
                    self.bind_pattern(scope, *sub, field, stmts)?;
                }
                Some(())
            }
            // any other shape is matched over the value held once, as a `let` matches it
            _ => {
                let ty = self.type_of(value);
                let local = self.hold(scope, stmts, "element", value);
                let matched = self.test_pattern(scope, &PatternSubject::Local(local, ty), pat)?;
                let names = self.bind_names(scope, &matched.bindings)?;
                let lets = self.binding_lets(&names);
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

    /// The counting loop of `counter` from `low` below `high` with `body` (already guarded), as one statement.
    pub(super) fn position_loop(&mut self, counter: u32, (low, high): (LoweredExpr, LoweredExpr), body: Vec<LoweredStmt>, origin: &IrOrigin) -> LoweredStmt {
        let looped = self.emit(Expression::ForRange { local: counter, low, high, inclusive: false, reverse: false, body }, ValueType::Unit, origin.clone());
        self.statement(Statement::Expression(looped))
    }

    /// The loop of `counter` over every position of `prepared` with `body` (already guarded), as one statement.
    pub(super) fn loop_over(&mut self, prepared: &Prepared, counter: u32, body: Vec<LoweredStmt>, origin: &IrOrigin) -> LoweredStmt {
        let first = self.count_of(0, origin);
        self.position_loop(counter, (first, prepared.length), body, origin)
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
        let prepared = self.prepare(scope, (&sequence, SequenceReading::BesideBody), &mut stmts, &origin)?;
        let counter = self.position_local(scope);
        let j = self.read(scope, counter, &origin);
        let mut loop_body = LoopBody::default();
        let element = self.element(scope, &prepared, prepared.stages.len(), j, &mut loop_body, &origin)?;
        self.bind_pattern(scope, pat, element, &mut loop_body.statements)?;
        let user = self.lower_loop_body(scope, body, ValueType::Unit)?;
        loop_body.statements.extend(user);
        let guarded = self.guarded(loop_body, &origin);
        stmts.push(self.loop_over(&prepared, counter, guarded, &origin));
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
                // the receiver, then the value sought (§1.5.18)
                let sequence = Sequence { source: IteratorSource::Array(recv), adaptors: Vec::new() };
                let mut stmts = Vec::new();
                let prepared = self.prepare(scope, (&sequence, SequenceReading::InOrder), &mut stmts, &origin)?;
                let sought = self.lower_expression(scope, args[0])?;
                let local = self.hold(scope, &mut stmts, "sought", sought);
                let element = match self.typed(recv) {
                    Some(CheckedType::Array(element, _)) => *element,
                    _ => self.typed(args[0])?,
                };
                let sought = SearchedElement { local, call: expr, element };
                self.lower_consumer(scope, stmts, prepared, Consumer::Contains(sought), ty, origin)
            }
            CalleeMethod::IteratorSum | CalleeMethod::IteratorCount | CalleeMethod::IteratorFold | CalleeMethod::IteratorAny | CalleeMethod::IteratorAll => {
                let consumer = match (method, args) {
                    (CalleeMethod::IteratorSum, []) => Consumer::Sum(expr),
                    (CalleeMethod::IteratorCount, []) => Consumer::Count,
                    (CalleeMethod::IteratorFold, [_, f]) => Consumer::Fold(*f),
                    (CalleeMethod::IteratorAny, [f]) => Consumer::Any(*f),
                    (CalleeMethod::IteratorAll, [f]) => Consumer::All(*f),
                    _ => {
                        self.broken_invariant(scope.values.file, span, "an iterator consumer with other arguments than the row takes reached lowering");
                        return None;
                    }
                };
                let sequence = self.sequence(scope, recv)?;
                let mut stmts = Vec::new();
                let prepared = self.prepare(scope, (&sequence, SequenceReading::InOrder), &mut stmts, &origin)?;
                if let Consumer::Fold(_) = consumer {
                    // the first value of a `fold` is its argument: computed after the receiver (§1.5.18)
                    let init = self.lower_expression(scope, args[0])?;
                    let local = self.hold_mutable(scope, &mut stmts, "acc", init);
                    return self.lower_consumer_with(scope, stmts, prepared, consumer, Some(local), ty, origin);
                }
                self.lower_consumer(scope, stmts, prepared, consumer, ty, origin)
            }
            // an adaptor gives an iterator, which has no value type: refused before its row is looked at
            other => {
                self.internal_error(&format!("the row `{other:?}` is read as a value"));
                None
            }
        }
    }

    /// A consumer with no accumulator of its own to start from.
    fn lower_consumer(&mut self, scope: &mut ElaboratorScope, prelude: Vec<LoweredStmt>, prepared: Prepared, consumer: Consumer, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        self.lower_consumer_with(scope, prelude, prepared, consumer, None, ty, origin)
    }

    /// The loop of a consumer: the accumulator (`started` when the row gave its first value) is the
    /// block's value. `stmts` holds what was evaluated, the sequence `prepared` first and then the row's argument.
    fn lower_consumer_with(&mut self, scope: &mut ElaboratorScope, mut stmts: Vec<LoweredStmt>, prepared: Prepared, consumer: Consumer, started: Option<u32>, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        // a type that is no number is summed by its written `impl Add`, from the `ZERO` of its written `impl Zero`
        let written = match consumer {
            Consumer::Sum(call) if !matches!(ty, ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 | ValueType::UnsignedInteger(_) | ValueType::Integer(_)) => Some(self.written_sum(scope, call, &ty, &origin)?),
            _ => None,
        };
        let accumulator = match started {
            Some(local) => local,
            None => {
                let first = match (&consumer, &ty) {
                    (Consumer::Any(_) | Consumer::Contains(_), _) => self.emit(Expression::Bool(false), ValueType::Bool, origin.clone()),
                    (Consumer::All(_), _) => self.emit(Expression::Bool(true), ValueType::Bool, origin.clone()),
                    (_, ty) => match &written {
                        Some(written) => written.zero,
                        None => self.zero(ty, origin.clone())?,
                    },
                };
                self.hold_mutable(scope, &mut stmts, "acc", first)
            }
        };
        let counter = self.position_local(scope);
        let j = self.read(scope, counter, &origin);
        let mut body = LoopBody::default();
        let element = self.element(scope, &prepared, prepared.stages.len(), j, &mut body, &origin)?;
        let own = Place { local: accumulator, path: Vec::new() };
        match consumer {
            Consumer::Sum(_) => match written {
                Some(written) => {
                    let held = self.read(scope, accumulator, &origin);
                    let next = self.emit(Expression::Call { function: written.add, arguments: vec![held, element] }, written.result, origin.clone());
                    body.statements.push(self.statement(Statement::Assign { place: own, operator: None, value: next }));
                }
                None => body.statements.push(self.statement(Statement::Assign { place: own, operator: Some(BinaryOp::Add), value: element })),
            },
            Consumer::Count => {
                let one = self.emit(Expression::Integer(1), ValueType::UnsignedInteger(64), origin.clone());
                body.statements.push(self.statement(Statement::Assign { place: own, operator: Some(BinaryOp::Add), value: one }));
            }
            Consumer::Fold(closure) => {
                let held = self.read(scope, accumulator, &origin);
                let next = self.call_closure(scope, closure, &[held, element], &mut body)?;
                body.statements.push(self.statement(Statement::Assign { place: own, operator: None, value: next }));
            }
            Consumer::Any(closure) => {
                let found = self.call_closure(scope, closure, &[element], &mut body)?;
                let settled = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
                self.settle_and_leave(&mut body, found, (accumulator, settled), &origin);
            }
            Consumer::All(closure) => {
                let holds = self.call_closure(scope, closure, &[element], &mut body)?;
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
        stmts.push(self.loop_over(&prepared, counter, guarded, &origin));
        let result = self.read(scope, accumulator, &origin);
        let result_ty = self.type_of(result);
        Some(self.emit(Expression::Block { statements: stmts, value: Some(result) }, result_ty, origin))
    }

    /// What the loop of the `sum` call `call` of values of type `ty` adds with: the instance of the element's written `add`,
    /// and its written `ZERO` lowered. `None` after a diagnostic.
    fn written_sum(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, ty: &ValueType, origin: &IrOrigin) -> Option<WrittenSum> {
        let span = self.state.design.expression_node(call).span;
        let plan = self.typed(call).and_then(|own| self.state.constants.written_sum(&own));
        let Some((add, zero)) = plan else {
            self.const_fault(&ConstFault::internal(call, "a `sum` of a type with no written `Add` and `Zero` the check accepted"), "a `sum`");
            return None;
        };
        let arguments = add.instance_arguments(self.state.design)?;
        let instance = arguments.iter().map(|value| self.functions().concrete_argument(value, scope.values.file, span)).collect::<Option<Vec<_>>>()?;
        let (function, result) = self.functions().request_instance(add.item, instance)?;
        let outer = self.state.constants.set_substitution(zero.substitution);
        let lowered = self.lower_constant(scope, zero.item, call, ty.clone(), origin.clone());
        self.state.constants.set_substitution(outer);
        Some(WrittenSum { add: function, result, zero: lowered? })
    }

    /// `if decided { local = value; break }`: the rest of the elements are not visited (H.7 rule 10).
    fn settle_and_leave(&mut self, body: &mut LoopBody, decided: LoweredExpr, (local, value): (u32, LoweredExpr), origin: &IrOrigin) {
        let assign = self.statement(Statement::Assign { place: Place { local, path: Vec::new() }, operator: None, value });
        self.leave_when(body, decided, vec![assign], origin);
    }

    /// `if decided { first; break }`: the loop `body` is of ends there, after `first`.
    pub(super) fn leave_when(&mut self, body: &mut LoopBody, decided: LoweredExpr, first: Vec<LoweredStmt>, origin: &IrOrigin) {
        let mut statements = first;
        statements.push(self.leave_loop(origin));
        let then = self.emit(Expression::Block { statements, value: None }, ValueType::Unit, origin.clone());
        let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let whole = self.emit(Expression::If { condition: decided, then, otherwise }, ValueType::Unit, origin.clone());
        body.statements.push(self.statement(Statement::Expression(whole)));
    }

    /// `break`, as one statement.
    pub(super) fn leave_loop(&mut self, origin: &IrOrigin) -> LoweredStmt {
        let leave = self.emit_exit(Expression::Break(None), origin.clone());
        self.statement(Statement::Expression(leave))
    }

    /// `r.contains(x)` of a range (H.6 rule 1): each bound the range has is tested.
    fn lower_range_contains(&mut self, scope: &mut ElaboratorScope, recv: BodyExpressionId, sought: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let Some((lo, hi, inclusive)) = self.range_parts(scope, recv) else { return self.held_range_contains(scope, recv, sought, origin) };
        // the bounds and the value sought are evaluated once each, in the order they are written (§1.5.18)
        let (mut statements, mut tests) = (Vec::new(), Vec::new());
        let writes = [lo, hi, Some(sought)].into_iter().flatten().any(|operand| self.assigns(operand) || self.has_effect(operand));
        let low = match lo {
            Some(lo) => Some(self.held_operand(scope, &mut statements, ("low", lo), writes, &origin)?),
            None => None,
        };
        let high = match hi {
            Some(hi) => Some(self.held_operand(scope, &mut statements, ("high", hi), writes, &origin)?),
            None => None,
        };
        let sought = self.reread_operand(scope, &mut statements, ("sought", sought), &origin)?;
        if let Some(low) = low {
            let value = self.read_again(sought);
            tests.push(self.emit(Expression::Binary { operator: BinaryOp::LessEqual, left: low, right: value }, ValueType::Bool, origin.clone()));
        }
        if let Some(high) = high {
            let value = self.read_again(sought);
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
        Some(self.after(statements, result, &origin))
    }

    /// Whether evaluating `operand` assigns a local.
    pub(super) fn assigns(&self, operand: BodyExpressionId) -> bool {
        !self.state.constants.written_in(operand).is_empty()
    }

    /// The operand `operand`, named after `what`, read where the result needs it: held in `statements` when one of the operands
    /// beside it assigns a local or has an effect (`writes`) or it may fail, for it is evaluated in its order whatever the others give. A scope that
    /// holds no locals reads it in place. `None` after a diagnostic.
    fn held_operand(&mut self, scope: &mut ElaboratorScope, statements: &mut Vec<LoweredStmt>, (what, operand): (&str, BodyExpressionId), writes: bool, origin: &IrOrigin) -> Option<LoweredExpr> {
        let value = self.lower_expression(scope, operand)?;
        Some(self.held_value(scope, statements, (what, value), writes, origin))
    }

    /// [`Self::held_operand`] of the operand lowered to `value`.
    fn held_value(&mut self, scope: &mut ElaboratorScope, statements: &mut Vec<LoweredStmt>, (what, value): (&str, LoweredExpr), writes: bool, origin: &IrOrigin) -> LoweredExpr {
        let state = &mut self.elaboration.state;
        if scope.digital.no_locals || !writes && !state.builder.expression_can_fault(&mut state.values.fault_free, value) {
            return value;
        }
        let local = self.hold(scope, statements, what, value);
        self.read(scope, local, origin)
    }

    /// The operand `operand`, named after `what`, for more than one read ([`Self::read_again`]): computed once, in `statements`. A
    /// scope that holds no locals computes it at each read. `None` after a diagnostic.
    fn reread_operand(&mut self, scope: &mut ElaboratorScope, statements: &mut Vec<LoweredStmt>, (what, operand): (&str, BodyExpressionId), origin: &IrOrigin) -> Option<LoweredExpr> {
        let value = self.lower_expression(scope, operand)?;
        Some(if scope.digital.no_locals { value } else { self.read_once(scope, statements, what, value, origin) })
    }

    /// `r.is_empty()` of a range (H.6 rule 2): `!(lo < hi)`, `!(lo <= hi)` for `..=`, `false` for one that lacks a bound.
    fn lower_range_is_empty(&mut self, scope: &mut ElaboratorScope, recv: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let Some(written) = self.range_parts(scope, recv) else { return self.held_range_is_empty(scope, recv, origin) };
        let (Some(lo), Some(hi), inclusive) = written else {
            return Some(self.emit(Expression::Bool(false), ValueType::Bool, origin));
        };
        let (low, high) = (self.lower_expression(scope, lo)?, self.lower_expression(scope, hi)?);
        let op = if inclusive { BinaryOp::LessEqual } else { BinaryOp::LessThan };
        let ordered = self.emit(Expression::Binary { operator: op, left: low, right: high }, ValueType::Bool, origin.clone());
        Some(self.emit(Expression::Unary { operator: UnaryOp::Not, expression: ordered }, ValueType::Bool, origin))
    }

    /// The bounds and inclusiveness of the range `expr` stands for: a range expression, or a name that stands for one. `None` for
    /// a range that is a value.
    fn range_parts(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<(Option<BodyExpressionId>, Option<BodyExpressionId>, bool)> {
        let expr = self.state.design.inside_parentheses(expr);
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
            self.elaboration.broken_invariant(scope.values.file, self.state.design.expression_node(recv).span, "a value that is not an array reached lowering");
            return None;
        };
        let at = match (method, count, args) {
            (CalleeMethod::ArrayFirst | CalleeMethod::ArrayLast, 0, _) => return self.option_value(&ty, None, origin),
            (CalleeMethod::ArrayFirst, _, _) => self.emit(Expression::Integer(0), usize_ty.clone(), origin.clone()),
            (CalleeMethod::ArrayLast, _, _) => self.emit(Expression::Integer(i128::from(count - 1)), usize_ty.clone(), origin.clone()),
            (CalleeMethod::ArrayGet, _, [index]) => {
                // the array and then the index are evaluated once each (§1.5.18)
                let mut statements = Vec::new();
                let writes = [recv, *index].into_iter().any(|operand| self.assigns(operand) || self.has_effect(operand));
                let array = self.held_value(scope, &mut statements, ("array", array), writes, &origin);
                let wanted = self.reread_operand(scope, &mut statements, ("index", *index), &origin)?;
                let limit = self.emit(Expression::Integer(i128::from(count)), usize_ty.clone(), origin.clone());
                let inside = self.emit(Expression::Binary { operator: BinaryOp::LessThan, left: wanted, right: limit }, ValueType::Bool, origin.clone());
                let index = self.read_again(wanted);
                let read = self.emit(Expression::Index { expression: array, index }, *element, origin.clone());
                let element = self.option_when(&ty, inside, read, origin.clone())?;
                return Some(self.after(statements, element, &origin));
            }
            _ => return None,
        };
        let read = self.emit(Expression::Index { expression: array, index: at }, *element, origin.clone());
        self.option_value(&ty, Some(read), origin)
    }
}

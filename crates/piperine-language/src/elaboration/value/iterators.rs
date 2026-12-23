//! Arrays, ranges and iterators of Appendix H (H.5 to H.7).
//!
//! An iterator is a value that does nothing by itself (H.7 rule 4), so it has no IR value: the
//! chain a `for` or a consumer (`fold`, `sum`, `count`, `any`, `all`, `contains`) reads is written
//! out as one counting loop over the positions of its source. The elements of the source (an
//! array's, or `a + j` of a range) are read by position `j`; `map`, `enumerate`, `zip` and `rev`
//! are functions of the position, and `filter` is a guard the rest of the loop body sits under, so
//! the closures run once per element, in the order of the sequence. A `for` over an array reads
//! the elements by value (§1.8.9). `first`, `last` and `get` give an `Option` (H.5 rule 4 and 5).
//!
//! A chain is read where it is used: a `let` of an iterator or a range binds no value, the name
//! stands for the chain written there, whose closures capture by value (§1.4.6).

use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Place, Statement, StatementId as LoweredStmt, UnaryOp, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::ValueForm;
use crate::msl::Span;
use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, PatternId, BodyPatternKind, PomResolution};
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
}

/// One adaptor with what it needs from before the loop.
enum IteratorStage {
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
}

/// A sequence with its source evaluated: ready to be read by position.
pub(super) struct Prepared {
    /// The source.
    bound: IteratorBound,
    /// The adaptors, first to last.
    stages: Vec<IteratorStage>,
    /// The number of positions, a `usize` that is a constant or a local read.
    length: LoweredExpr,
    /// Whether a `filter` is among the stages: the positions are then not the elements.
    filtered: bool,
}

/// The statements of a loop body being built and the guards the later ones sit under.
struct LoopBody {
    /// The statements, in order.
    statements: Vec<LoweredStmt>,
    /// Each `filter` condition and the number of statements before it.
    guards: Vec<(usize, LoweredExpr)>,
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
    /// either, a `let`-bound name standing for what it was bound to. `None` after a diagnostic.
    pub(in crate::elaboration) fn sequence(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Sequence> {
        let expr = self.peel_parentheses(expr);
        let node = self.state.design.expression_node(expr).clone();
        if matches!(self.typed(expr), Some(CheckedType::Array(..))) {
            return Some(Sequence { source: IteratorSource::Array(expr), adaptors: Vec::new() });
        }
        match &node.kind {
            BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive } => Some(Sequence { source: IteratorSource::Range { low: *lo, high: *hi, inclusive: *inclusive }, adaptors: Vec::new() }),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) if let Some(init) = scope.values.let_sources.get(&decl).copied() => self.sequence(scope, init),
                _ => {
                    self.refuse(scope.values.file, node.span, ValueForm::IteratorThatIsNotChainWrittenWhere);
                    None
                }
            },
            BodyExpressionKind::MethodCall { receiver: recv, arguments: args, .. } => {
                let method = self.state.types.method(expr);
                if method == Some(CalleeMethod::ArrayIter) {
                    return Some(Sequence { source: IteratorSource::Array(*recv), adaptors: Vec::new() });
                }
                let adaptor = match (method, args.as_slice()) {
                    (Some(CalleeMethod::IteratorMap), [f]) => Adaptor::Map(f.value),
                    (Some(CalleeMethod::IteratorFilter), [f]) => Adaptor::Filter(f.value),
                    (Some(CalleeMethod::IteratorEnumerate), []) => Adaptor::Enumerate,
                    (Some(CalleeMethod::IteratorRev), []) => Adaptor::Rev,
                    (Some(CalleeMethod::IteratorZip), [other]) => Adaptor::Zip(Box::new(self.sequence(scope, other.value)?)),
                    _ => {
                        self.refuse(scope.values.file, node.span, ValueForm::IteratorMethodOutsideAppendix);
                        return None;
                    }
                };
                let mut inner = self.sequence(scope, *recv)?;
                inner.adaptors.push(adaptor);
                Some(inner)
            }
            _ => {
                self.refuse(scope.values.file, node.span, ValueForm::ForOverAnythingButArrayRangeOr);
                None
            }
        }
    }

    /// `let name = <iterator or range>;` binds no value: the name stands for the chain.
    pub(super) fn is_sequence_binding(&self, binding: crate::pom::DeclarationId) -> bool {
        matches!(self.typed_local(binding), Some(CheckedType::Iterator { .. } | CheckedType::Range { .. }))
    }

    /// Evaluates the source of `sequence` and its adaptors' state into `prelude`: the array and the
    /// range bounds once, the counters, the number of positions. `None` after a diagnostic.
    pub(super) fn prepare(&mut self, scope: &mut ElaboratorScope, sequence: &Sequence, prelude: &mut Vec<LoweredStmt>, origin: &IrOrigin, at: Span) -> Option<Prepared> {
        let usize_ty = ValueType::UnsignedInteger(64);
        let (bound, mut length) = match &sequence.source {
            IteratorSource::Array(array) => {
                let value = self.lower_expression(scope, *array)?;
                let ValueType::Array(element, count) = self.type_of(value) else {
                    self.elaboration.refuse(scope.values.file, self.state.design.expression_node(*array).span, ValueForm::ArrayThatIsNotArrayValue);
                    return None;
                };
                let local = self.hold(scope, prelude, "array", value);
                (IteratorBound::Array { local, element: *element }, self.emit(Expression::Integer(i128::from(count)), usize_ty.clone(), origin.clone()))
            }
            IteratorSource::Range { low: lo, high: hi, inclusive } => {
                let (low, high) = (self.lower_expression(scope, *lo)?, self.lower_expression(scope, *hi)?);
                let element = self.type_of(low);
                if !element.is_integer() {
                    self.elaboration.refuse(scope.values.file, self.state.design.expression_node(*lo).span, ValueForm::RangeOfAnythingButIntegers);
                    return None;
                }
                let (low_local, high_local) = (self.hold(scope, prelude, "low", low), self.hold(scope, prelude, "high", high));
                let length = self.range_length(scope, prelude, (low_local, high_local), &element, *inclusive, origin);
                (IteratorBound::Range { low: low_local, element }, length)
            }
        };
        let mut stages = Vec::new();
        let mut filtered = false;
        for adaptor in &sequence.adaptors {
            match adaptor {
                Adaptor::Map(closure) => stages.push(IteratorStage::Map(*closure)),
                Adaptor::Filter(closure) => {
                    filtered = true;
                    stages.push(IteratorStage::Filter(*closure));
                }
                Adaptor::Enumerate => {
                    let counter = if filtered {
                        let zero = self.emit(Expression::Integer(0), usize_ty.clone(), origin.clone());
                        Some(self.hold_mutable(scope, prelude, "count", zero))
                    } else {
                        None
                    };
                    stages.push(IteratorStage::Enumerate(counter));
                }
                Adaptor::Zip(other) => {
                    let other = self.prepare(scope, other, prelude, origin, at)?;
                    if filtered || other.filtered {
                        self.refuse(scope.values.file, at, ValueForm::ZipOfIteratorThatWasFiltered);
                        return None;
                    }
                    length = self.shorter(scope, prelude, length, other.length, origin);
                    stages.push(IteratorStage::Zip(Box::new(other)));
                }
                Adaptor::Rev => {
                    if filtered {
                        self.refuse(scope.values.file, at, ValueForm::RevOfIteratorThatWasFiltered);
                        return None;
                    }
                    stages.push(IteratorStage::Rev(length));
                }
            }
        }
        Some(Prepared { bound, stages, length, filtered })
    }

    /// `value` bound to a fresh immutable local named after `what`, added to `stmts` (`bind_let`).
    fn hold(&mut self, scope: &mut ElaboratorScope, stmts: &mut Vec<LoweredStmt>, what: &str, value: LoweredExpr) -> u32 {
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("_it${what}{local}"), value_type: self.type_of(value), mutable: false });
        self.bind_let(stmts, local, value);
        local
    }

    /// `value` bound to a fresh assignable local named after `what`, added to `stmts`.
    fn hold_mutable(&mut self, scope: &mut ElaboratorScope, stmts: &mut Vec<LoweredStmt>, what: &str, value: LoweredExpr) -> u32 {
        let local = self.hold(scope, stmts, what, value);
        scope.values.locals[local as usize].mutable = true;
        local
    }

    /// A read of local `local` of `scope`.
    fn read(&mut self, scope: &ElaboratorScope, local: u32, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Local(local), scope.values.locals[local as usize].value_type.clone(), origin.clone())
    }

    /// A second read of `value`, which computes a position or an element from locals, constants and fields: an expression has one
    /// parent, so each reader has its own.
    pub(in crate::elaboration) fn read_again(&mut self, value: LoweredExpr) -> LoweredExpr {
        let Some(form) = self.state.builder.expression_kind(value).cloned() else { return value };
        let operands: Vec<LoweredExpr> = form.operands().into_iter().map(|operand| self.read_again(operand)).collect();
        let origin = self.state.values.expression_origins[value.index()].clone();
        let value_type = self.type_of(value);
        self.emit(form.with_operands(&operands).unwrap_or(form), value_type, origin)
    }

    /// `value` to be read more than once with [`Self::read_again`]: itself when it reads a place or is a constant, else a read of a
    /// local that holds it, bound in `statements`, so it is computed once.
    pub(super) fn read_once(&mut self, scope: &mut ElaboratorScope, statements: &mut Vec<LoweredStmt>, what: &str, value: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        if self.reads_a_place(value) {
            return value;
        }
        let local = self.hold(scope, statements, what, value);
        self.read(scope, local, origin)
    }

    /// Whether `value` is a constant, a param, a local or a field of one: reading it again computes nothing again.
    fn reads_a_place(&self, value: LoweredExpr) -> bool {
        match self.state.builder.expression_kind(value) {
            Some(Expression::Local(_) | Expression::Param(_) | Expression::Integer(_) | Expression::Real(_) | Expression::Bool(_)) => true,
            Some(Expression::Field { expression, .. } | Expression::VariantField { expression, .. }) => self.reads_a_place(*expression),
            _ => false,
        }
    }

    /// `value` after `statements`: a block when there are any.
    pub(super) fn after(&mut self, statements: Vec<LoweredStmt>, value: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        if statements.is_empty() {
            return value;
        }
        let value_type = self.type_of(value);
        self.emit(Expression::Block { statements, value: Some(value) }, value_type, origin.clone())
    }

    /// The number of integers of the range of `element` whose bounds are held in `bounds`, a
    /// `usize` held in a local (H.6 rule 3): nothing when the bound is not above the first value.
    fn range_length(&mut self, scope: &mut ElaboratorScope, prelude: &mut Vec<LoweredStmt>, bounds: (u32, u32), element: &ValueType, inclusive: bool, origin: &IrOrigin) -> LoweredExpr {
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
        let local = self.hold(scope, prelude, "len", length);
        self.read(scope, local, origin)
    }

    /// The smaller of two position counts, held in a local.
    fn shorter(&mut self, scope: &mut ElaboratorScope, prelude: &mut Vec<LoweredStmt>, a: LoweredExpr, b: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        let cond = self.emit(Expression::Binary { operator: BinaryOp::LessThan, left: a, right: b }, ValueType::Bool, origin.clone());
        let (a, b) = (self.read_again(a), self.read_again(b));
        let smaller = self.emit(Expression::If { condition: cond, then: a, otherwise: b }, ValueType::UnsignedInteger(64), origin.clone());
        let local = self.hold(scope, prelude, "len", smaller);
        self.read(scope, local, origin)
    }

    /// The element of `prepared` after its first `upto` stages at position `j`, its statements added
    /// to `body`. The result is a read of a local; what reads it a second time takes [`Self::read_again`] of it.
    fn element(&mut self, scope: &mut ElaboratorScope, prepared: &Prepared, upto: usize, j: LoweredExpr, body: &mut LoopBody, origin: &IrOrigin) -> Option<LoweredExpr> {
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
                Some(self.read_again(inner))
            }
            IteratorStage::Enumerate(counter) => {
                let position = self.read_again(j);
                let inner = self.element(scope, prepared, upto - 1, j, body, origin)?;
                let index = match counter {
                    Some(counter) => {
                        let current = self.read(scope, *counter, origin);
                        let taken = self.hold(scope, &mut body.statements, "index", current);
                        let one = self.emit(Expression::Integer(1), ValueType::UnsignedInteger(64), origin.clone());
                        body.statements.push(self.statement(Statement::Assign { place: Place { local: *counter, path: Vec::new() }, operator: Some(BinaryOp::Add), value: one }));
                        self.read(scope, taken, origin)
                    }
                    None => position,
                };
                let pair_ty = ValueType::Tuple(vec![ValueType::UnsignedInteger(64), self.type_of(inner)]);
                let pair = self.emit(Expression::Tuple(vec![index, inner]), pair_ty, origin.clone());
                self.bind_element(scope, body, "pair", pair, origin)
            }
            IteratorStage::Zip(other) => {
                let position = self.read_again(j);
                let first = self.element(scope, prepared, upto - 1, j, body, origin)?;
                let second = self.element(scope, other, other.stages.len(), position, body, origin)?;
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

    /// The element of the source of `prepared` at position `j`: `a[j]`, or `low + j`.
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

    /// The pattern `pat` bound to `value`: a name, `_` or a tuple of those, the bindings added to
    /// `stmts`. `None` after a diagnostic.
    fn bind_pattern(&mut self, scope: &mut ElaboratorScope, pat: PatternId, value: LoweredExpr, stmts: &mut Vec<LoweredStmt>) -> Option<()> {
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
            BodyPatternKind::Tuple(pats) => {
                let ValueType::Tuple(parts) = self.type_of(value) else {
                    self.refuse(scope.values.file, node.span, ValueForm::TuplePatternOverValueThatIsNot);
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
            _ => {
                self.refuse(scope.values.file, node.span, ValueForm::PatternOtherThanNameOrTupleOf);
                None
            }
        }
    }

    /// The statements of `body` with each guard wrapping what follows it in an `if` of `()`.
    fn guarded(&mut self, body: LoopBody, origin: &IrOrigin) -> Vec<LoweredStmt> {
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

    /// The counting loop over the positions of `prepared` with `body` (already guarded), as one
    /// statement.
    fn position_loop(&mut self, scope: &mut ElaboratorScope, prepared: &Prepared, counter: u32, body: Vec<LoweredStmt>, origin: &IrOrigin) -> LoweredStmt {
        let low = self.emit(Expression::Integer(0), ValueType::UnsignedInteger(64), origin.clone());
        let _ = scope;
        let high = self.read_again(prepared.length);
        let looped = self.emit(Expression::ForRange { local: counter, low, high, inclusive: false, reverse: false, body }, ValueType::Unit, origin.clone());
        self.statement(Statement::Expression(looped))
    }

    /// A fresh loop counter local.
    fn position_local(&mut self, scope: &mut ElaboratorScope) -> u32 {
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
        let prepared = self.prepare(scope, &sequence, &mut stmts, &origin, span)?;
        let counter = self.position_local(scope);
        let j = self.read(scope, counter, &origin);
        let mut loop_body = LoopBody { statements: Vec::new(), guards: Vec::new() };
        let element = self.element(scope, &prepared, prepared.stages.len(), j, &mut loop_body, &origin)?;
        self.bind_pattern(scope, pat, element, &mut loop_body.statements)?;
        let user = self.lower_loop_body(scope, body)?;
        loop_body.statements.extend(user);
        let guarded = self.guarded(loop_body, &origin);
        stmts.push(self.position_loop(scope, &prepared, counter, guarded, &origin));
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
                let local = self.hold(scope, &mut stmts, "sought", sought);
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
                    let local = self.hold_mutable(scope, &mut stmts, "acc", init);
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
        let prepared = self.prepare(scope, &sequence, &mut stmts, &origin, span)?;
        let accumulator = match started {
            Some(local) => local,
            None => {
                let first = match (&consumer, &ty) {
                    (Consumer::Any(_) | Consumer::Contains(_), _) => self.emit(Expression::Bool(false), ValueType::Bool, origin.clone()),
                    (Consumer::All(_), _) => self.emit(Expression::Bool(true), ValueType::Bool, origin.clone()),
                    (_, ty) => self.zero(ty, origin.clone())?,
                };
                self.hold_mutable(scope, &mut stmts, "acc", first)
            }
        };
        let counter = self.position_local(scope);
        let j = self.read(scope, counter, &origin);
        let mut body = LoopBody { statements: Vec::new(), guards: Vec::new() };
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
                self.settle_and_leave(&mut body, found, accumulator, true, &origin);
            }
            Consumer::All(closure) => {
                let holds = self.apply(scope, closure, &[element], &mut body)?;
                let fails = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: holds }, ValueType::Bool, origin.clone());
                self.settle_and_leave(&mut body, fails, accumulator, false, &origin);
            }
            Consumer::Contains(sought) => {
                let wanted = self.read(scope, sought.local, &origin);
                let equal = self.equal_values(scope, sought.call, &sought.element, (element, wanted), &origin)?;
                self.settle_and_leave(&mut body, equal, accumulator, true, &origin);
            }
        }
        let guarded = self.guarded(body, &origin);
        stmts.push(self.position_loop(scope, &prepared, counter, guarded, &origin));
        let result = self.read(scope, accumulator, &origin);
        let result_ty = self.type_of(result);
        Some(self.emit(Expression::Block { statements: stmts, value: Some(result) }, result_ty, origin))
    }

    /// `if decided { acc = value; break }`: the rest of the elements are not visited (H.7 rule 10).
    fn settle_and_leave(&mut self, body: &mut LoopBody, decided: LoweredExpr, accumulator: u32, value: bool, origin: &IrOrigin) {
        let set = self.emit(Expression::Bool(value), ValueType::Bool, origin.clone());
        let assign = self.statement(Statement::Assign { place: Place { local: accumulator, path: Vec::new() }, operator: None, value: set });
        let leave = self.emit_exit(Expression::Break(None), origin.clone());
        let leave = self.statement(Statement::Expression(leave));
        let then = self.emit(Expression::Block { statements: vec![assign, leave], value: None }, ValueType::Unit, origin.clone());
        let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let whole = self.emit(Expression::If { condition: decided, then, otherwise }, ValueType::Unit, origin.clone());
        body.statements.push(self.statement(Statement::Expression(whole)));
    }

    /// `r.contains(x)` of a range (H.6 rule 1): each bound the range has is tested.
    fn lower_range_contains(&mut self, scope: &mut ElaboratorScope, recv: BodyExpressionId, sought: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let (lo, hi, inclusive) = self.range_parts(scope, recv)?;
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
        let (Some(lo), Some(hi), inclusive) = self.range_parts(scope, recv)? else {
            self.elaboration.refuse(scope.values.file, self.state.design.expression_node(recv).span, ValueForm::IsEmptyOfRangeWithMissingBound);
            return None;
        };
        let (low, high) = (self.lower_expression(scope, lo)?, self.lower_expression(scope, hi)?);
        let op = if inclusive { BinaryOp::LessEqual } else { BinaryOp::LessThan };
        let ordered = self.emit(Expression::Binary { operator: op, left: low, right: high }, ValueType::Bool, origin.clone());
        Some(self.emit(Expression::Unary { operator: UnaryOp::Not, expression: ordered }, ValueType::Bool, origin))
    }

    /// The bounds and inclusiveness of the range `expr` stands for: a range expression, or a
    /// name `let`-bound to one.
    fn range_parts(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<(Option<BodyExpressionId>, Option<BodyExpressionId>, bool)> {
        let expr = self.peel_parentheses(expr);
        let node = self.state.design.expression_node(expr).clone();
        match &node.kind {
            BodyExpressionKind::Range { low: lo, high: hi, inclusive } => Some((*lo, *hi, *inclusive)),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) if let Some(init) = scope.values.let_sources.get(&decl).copied() => self.range_parts(scope, init),
                _ => {
                    self.refuse(scope.values.file, node.span, ValueForm::RangeThatIsNotWrittenWhereIt);
                    None
                }
            },
            _ => {
                self.refuse(scope.values.file, node.span, ValueForm::RangeThatIsNotWrittenWhereIt);
                None
            }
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

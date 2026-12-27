//! The tangent statements of code written where it stands, each value a tangent reads twice bound once (§14.2.3).
//!
//! [`Differentiation::flat`] makes an expression one the rules of the differentiator apply to, at its own id: its form
//! changes, its value and its type do not. A *wanted* expression is one whose tangent is asked. Its statements and its
//! control flow are written out before it, a loop, a choice with statements and a call that moves yield the pair of their value and their
//! tangent, bound once (`pair$`), and an operand its rule reads again (both factors of a product, a divisor, the argument
//! of `ln`) is bound to a local (`value$`) with its tangent beside it (`dvalue$`), so that reading it again reads a local.
//! What is built is a tree: every expression has one parent ([`Differentiation::again`]), and its size is that of the code
//! times a constant, whatever the depth of the choices.
//!
//! An expression that is not wanted keeps its control flow where it stands; only what `need` found in it is walked: the
//! `ddx` it holds, and the statements a later `ddx` reads. The order the source evaluates in is kept: when an operand writes
//! statements before the expression, the operands before it that those may change are bound first.

use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{BinaryOp, DispatchArm, Expression, IrOrigin, Place, Projection, Statement, ValueMethod, ValueType};

use super::dispatch::Dispatch;
use super::shape::Tangent;
use super::statements::{ReturnExit, TangentFrame, TangentStatement};
use super::widening::LoopResult;
use super::{Differentiation, NotDifferentiable, Variable};

/// What the walk of an expression says of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Flat {
    /// Whether its tangent may be other than 0. Asked of a wanted expression only.
    pub(crate) moves: bool,
    /// Whether it still holds statements, a loop or an exit where it stands. Never so for a wanted expression, but for one
    /// that leaves (a `break`).
    pub(crate) acts: bool,
}

/// Which values the tangent rule of a form reads beside the tangents of its operands.
pub(super) struct Rereads {
    /// Whether the tangent of the form may be other than 0.
    pub(super) moves: bool,
    /// Whether the rule reads each operand.
    pub(super) operands: Vec<bool>,
    /// Whether the rule reads the value of the form itself.
    pub(super) whole: bool,
}

impl Rereads {
    /// What the rule of `ddx` for `kind` reads, whose operands have the types `types` and move where `moves` says.
    pub(super) fn of(kind: &Expression, types: &[ValueType], moves: &[bool]) -> Self {
        let any = moves.contains(&true);
        let at = |index: usize| moves.get(index).copied().unwrap_or(false);
        let none = vec![false; moves.len()];
        let all = vec![any; moves.len()];
        let reads = |operands: Vec<bool>, whole: bool| Rereads { moves: any, operands, whole };
        match kind {
            Expression::Binary { operator: BinaryOp::Mul, .. } => reads(vec![at(1), at(0)], false),
            Expression::Binary { operator: BinaryOp::Div, .. } => reads(vec![false, any], at(1)),
            Expression::Binary { operator: BinaryOp::Rem, .. } => reads(vec![at(1); 2], false),
            Expression::Table { .. } => reads(all, false),
            Expression::Method { method, .. } => Self::of_method(*method, moves),
            Expression::Index { .. } => reads(vec![false, at(0)], false),
            // a part that does not move is read for its zero tangent, or as itself when it carries none
            Expression::Tuple(_) | Expression::Array(_) | Expression::StructOf { .. } | Expression::VariantOf { .. } => reads(types.iter().zip(moves).map(|(part, moved)| any && !moved && !part.is_float()).collect(), false),
            _ => reads(none, false),
        }
    }

    /// What the rule of `method` reads of its receiver and arguments, which move where `moves` says.
    fn of_method(method: ValueMethod, moves: &[bool]) -> Self {
        let any = moves.contains(&true);
        let at = |index: usize| moves.get(index).copied().unwrap_or(false);
        let none = vec![false; moves.len()];
        let all = vec![any; moves.len()];
        let reads = |operands: Vec<bool>, whole: bool| Rereads { moves: any, operands, whole };
        match method {
            ValueMethod::Floor | ValueMethod::Ceil | ValueMethod::Round | ValueMethod::Trunc | ValueMethod::Signum | ValueMethod::DivEuclid => Rereads { moves: false, operands: none, whole: false },
            ValueMethod::Fract | ValueMethod::ToDegrees | ValueMethod::ToRadians | ValueMethod::FiniteOrZero => reads(none, false),
            ValueMethod::Exp | ValueMethod::Sqrt | ValueMethod::Tan | ValueMethod::Tanh | ValueMethod::Cbrt => reads(none, any),
            ValueMethod::Hypot => reads(moves.to_vec(), any),
            ValueMethod::Powf => reads(vec![any, at(0)], at(1)),
            ValueMethod::Copysign => reads(vec![at(0), false], at(0)),
            ValueMethod::RemEuclid => reads(vec![at(1); 2], false),
            ValueMethod::MulAdd => reads(vec![at(1), at(0), false], false),
            ValueMethod::Clamp | ValueMethod::Min | ValueMethod::Max | ValueMethod::Atan2 => reads(all, false),
            _ => reads(all, false),
        }
    }
}

/// One arm of a choice walked in a statement list of its own.
struct ArmCode {
    /// The value of the arm.
    value: ExpressionId,
    /// The statements it wrote out.
    statements: Vec<StatementId>,
    /// What the walk says of the value.
    flat: Flat,
}

impl Differentiation<'_> {
    /// The frame of the code being written.
    pub(super) fn code(&mut self) -> Result<&mut TangentFrame, NotDifferentiable> {
        self.frame_mut(&Self::no_origin())
    }

    /// Another read of the value of `expression`, which the residual reads too: an expression
    /// of its own: a copy of the read of a local or of a leaf, which is all a rule reads twice (`flat` bound the rest), and the local
    /// that holds the value for the expression being bound.
    pub(crate) fn again(&mut self, expression: ExpressionId) -> ExpressionId {
        let Some(frame) = &self.frame else { return expression };
        let origin = self.origin_of(expression);
        if let Some((_, local)) = frame.root.filter(|(root, _)| *root == expression) {
            let value_type = self.type_of(expression);
            return self.add_expression(Expression::Local(local), value_type, &origin);
        }
        match self.copied(expression) {
            Ok(copy) => copy,
            // no expression of a builder fails to be copied; one that did stops the pass (`written`)
            Err(_) => {
                self.unwritable = Some(origin);
                expression
            }
        }
    }

    /// `statements`, the statements of a block the call of a function value repeats (`dispatch`).
    pub(crate) fn statements_again(&mut self, statements: &[StatementId], origin: &IrOrigin) -> Result<Vec<StatementId>, NotDifferentiable> {
        statements.iter().map(|statement| self.copied_statement(*statement, origin)).collect()
    }

    /// The tangent of a read of `local`, which holds none in a local: 0 for one whose tangent was found 0 or that the code does not
    /// bind; for a tangent local of this walk, whose own tangent the next walk writes, the `ddx` of it.
    pub(crate) fn tangent_not_held(&mut self, local: u32, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let Some(frame) = &self.frame else { return Ok(Tangent::Zero) };
        if frame.deferred.contains(&local) {
            let value_type = frame.locals.get(local as usize).map_or(ValueType::F64, |local| local.value_type.clone());
            let value = self.add_expression(Expression::Local(local), value_type.clone(), origin);
            let variable = self.variable;
            return Ok(Tangent::Of(self.add_expression(Expression::Ddx { value, variable }, value_type, origin)));
        }
        if frame.is_bound(local) && !frame.written_tangents.known.contains(&local) {
            return Err(NotDifferentiable { form: Self::TANGENT_NOT_WRITTEN, origin: origin.clone(), pass: None });
        }
        Ok(Tangent::Zero)
    }

    /// The type of the pair of a value of `value_type` and its tangent.
    fn pair_type(value_type: &ValueType) -> ValueType {
        ValueType::Tuple(vec![value_type.clone(), value_type.clone()])
    }

    /// Whether `value` waits for the next walk: a tangent local of this one, or a `ddx` of one.
    fn is_deferred(&self, value: ExpressionId) -> bool {
        match self.builder.expression_kind(value) {
            Some(Expression::Local(local)) => self.frame.as_ref().is_some_and(|frame| frame.deferred.contains(local)),
            Some(Expression::Field { expression, index }) => match (self.builder.expression_kind(*expression), &self.frame) {
                (Some(Expression::Local(local)), Some(frame)) if frame.pairs.contains_key(local) => frame.deferred_parts.contains(&(*local, *index)),
                _ => self.is_deferred(*expression),
            },
            Some(Expression::Ddx { value, variable }) => *variable == self.variable && self.is_deferred(*value),
            _ => false,
        }
    }

    /// Whether reading `expression` twice costs no more than reading a local twice, and changes nothing: a leaf, a field
    /// of one.
    fn is_atom(&self, expression: ExpressionId) -> bool {
        // the exponent a power rule lowered: bound to a local it would be no constant to the next order
        if self.constant_exponent(expression).is_some() {
            return true;
        }
        match self.builder.expression_kind(expression) {
            Some(Expression::Field { expression, .. }) => self.is_atom(*expression),
            Some(Expression::Block { statements, value: Some(value) }) => statements.is_empty() && self.is_atom(*value),
            Some(Expression::Ddx { value, .. }) => self.is_deferred(*value),
            Some(Expression::Block { .. } | Expression::Loop { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_)) | None => false,
            Some(kind) => kind.operands().is_empty(),
        }
    }

    /// Whether `operand` is the exponent of the power `kind`, read from a name and lowered by the power rules: a difference costs
    /// less than a local, which would make the choice around the power one with statements.
    fn is_lowered_exponent(&self, kind: &Expression, operand: ExpressionId) -> bool {
        let Expression::Method { method: ValueMethod::Powf | ValueMethod::Powi, arguments, .. } = kind else { return false };
        let mut at = operand;
        while let Some(Expression::Binary { operator: BinaryOp::Sub, left, right }) = self.builder.expression_kind(at) {
            if self.constant_exponent(*right) != Some(1.0) {
                return false;
            }
            at = *left;
        }
        arguments.contains(&operand) && self.is_atom(at)
    }

    /// Whether control leaves at the value `expression`, which so yields none.
    fn leaves(&self, expression: ExpressionId) -> bool {
        match self.builder.expression_kind(expression) {
            Some(Expression::Break(_) | Expression::Continue | Expression::Return(_)) => true,
            // a block of a type that has a value and gives none left before its end
            Some(Expression::Block { value, .. }) => value.is_none_or(|value| self.leaves(value)),
            _ => false,
        }
    }

    /// Whether `expression` holds a statement, a loop or an exit, outside the bodies of the closures in it.
    fn acts(&self, expression: ExpressionId) -> bool {
        let mut open = vec![expression];
        while let Some(at) = open.pop() {
            let Some(kind) = self.builder.expression_kind(at) else { continue };
            match kind {
                Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) => return true,
                Expression::Closure { .. } => {}
                _ if !kind.statements().is_empty() => return true,
                _ => open.extend(kind.operands()),
            }
        }
        false
    }

    /// Makes `expression` one the tangent rules apply to, where it is wanted, and resolves the `ddx` it holds.
    pub(crate) fn flat(&mut self, expression: ExpressionId, wanted: bool) -> Result<Flat, NotDifferentiable> {
        let (flat, whole) = self.flat_form(expression, wanted)?;
        if whole {
            self.bind_value(expression, true, flat)?;
        }
        Ok(Flat { acts: flat.acts && !whole, ..flat })
    }

    /// [`Differentiation::flat`], without binding `expression` itself: whether its tangent reads its own value is the second half.
    fn flat_form(&mut self, expression: ExpressionId, wanted: bool) -> Result<(Flat, bool), NotDifferentiable> {
        let kind = self.builder.expression_kind(expression).cloned().unwrap_or(Expression::Unit);
        let (value_type, origin) = (self.type_of(expression), self.origin_of(expression));
        self.note_function_read(expression);
        if matches!(kind, Expression::Break(_) | Expression::Continue | Expression::Return(_)) {
            return Ok((self.flat_exit(expression, &kind, &origin)?, false));
        }
        if !(wanted && self.carries(&value_type)) {
            return Ok((self.flat_unwanted(expression, kind, &origin)?, false));
        }
        if let Some(read) = self.rules().read(self.variable, &kind) {
            return Ok((self.flat_read(&kind, read.is_some())?, false));
        }
        let flat = match kind {
            Expression::Ddx { value, variable } if variable == self.variable && !self.is_deferred(value) => {
                self.resolve(expression, value, &origin)?;
                // what stands there now is read for its own tangent
                return self.flat_form(expression, true);
            }
            Expression::Ddx { variable, .. } if variable == self.variable => Flat { moves: true, acts: false },
            Expression::Probe { plus, minus } => Flat { moves: self.signals.reverses(self.variable, plus, minus).is_some() || self.signal_tangent(plus, minus, &origin)? != Tangent::Zero, acts: false },
            Expression::Flow { branch } => Flat { moves: self.variable == Variable::Flow { branch }, acts: false },
            Expression::Local(local) => Flat { moves: self.local(local, &origin)? != Tangent::Zero, acts: false },
            Expression::History(site) => Flat { moves: self.history_tangent(site, &origin)? != Tangent::Zero, acts: false },
            // the parts of a pair have their tangents one by one (`widening`): the local has none
            Expression::Field { expression: base, index } if let Some(tangent) = self.pair_part_tangent(base, index, &value_type, &origin) => Flat { moves: tangent != Tangent::Zero, acts: false },
            // the body of a closure is copied into its tangent and into its calls, never changed where it is
            Expression::Closure { .. } => Flat { moves: true, acts: false },
            // the limiter and the seed are no part of the value a `ddx` reads (§18 rule 3)
            Expression::Limit { unlimited, limiter, seed, .. } => {
                let operands: Vec<(ExpressionId, bool)> = [(unlimited, true), (limiter, false)].into_iter().chain(seed.map(|seed| (seed, false))).collect();
                Flat { moves: self.flat_operands(&operands, true)?[0].moves, acts: false }
            }
            Expression::Stimulus { .. } | Expression::CarrierElement { .. } | Expression::ElementPrevious { .. } | Expression::Panic { .. } => self.flat_read(&kind, false)?,
            Expression::Block { statements, value } => {
                for statement in statements {
                    self.statement_in_place(statement)?;
                }
                self.builder.replace_expression(expression, Expression::Block { statements: Vec::new(), value });
                match value {
                    Some(value) => self.flat(value, true)?,
                    None => Flat { moves: false, acts: true },
                }
            }
            Expression::If { condition, then, otherwise } => self.flat_choice(expression, condition, [then, otherwise], &value_type, &origin)?,
            Expression::Dispatch { value, arms } => self.flat_dispatch(expression, value, arms, &value_type, &origin)?,
            Expression::Loop { body } => {
                let body = self.loop_in_place(expression, &body, LoopResult::Pair)?;
                let yielded = self.add_expression(Expression::Loop { body }, Self::pair_type(&value_type), &origin);
                self.bind_pair(expression, yielded, None, &value_type, &origin)?
            }
            Expression::Call { function, arguments } => self.flat_call(expression, function, &arguments, &value_type, &origin)?,
            Expression::CallValue { callee, arguments } => self.flat_call_value(expression, callee, &arguments, &value_type, &origin)?,
            kind => return self.flat_operator(&kind),
        };
        Ok((flat, false))
    }

    /// A read of the run, whose tangent is other than 0 where `moves`: what stands under it is evaluated and not
    /// differentiated.
    fn flat_read(&mut self, kind: &Expression, moves: bool) -> Result<Flat, NotDifferentiable> {
        let operands: Vec<(ExpressionId, bool)> = kind.operands().into_iter().map(|operand| (operand, false)).collect();
        self.flat_operands(&operands, true)?;
        Ok(Flat { moves, acts: false })
    }

    /// A form whose operands are all evaluated, in order, the ones its rule reads again bound.
    fn flat_operator(&mut self, kind: &Expression) -> Result<(Flat, bool), NotDifferentiable> {
        let operands = kind.operands();
        let asked: Vec<(ExpressionId, bool)> = operands.iter().map(|operand| (*operand, true)).collect();
        let flats = self.flat_operands(&asked, true)?;
        let moves: Vec<bool> = flats.iter().map(|flat| flat.moves).collect();
        let types: Vec<ValueType> = operands.iter().map(|operand| self.type_of(*operand)).collect();
        let rereads = self.rules().rereads(kind, &types, &moves);
        for ((operand, flat), read) in operands.iter().zip(flats).zip(&rereads.operands) {
            if *read && !self.is_lowered_exponent(kind, *operand) {
                self.hold(*operand, flat)?;
            }
        }
        Ok((Flat { moves: rereads.moves, acts: false }, rereads.whole))
    }

    /// Walks `operands`, evaluated in order, each with whether it is wanted. An operand read before one that writes
    /// statements out is bound first when those would run before it does or change a local it reads. The operands of a
    /// `pure` parent hold no statement where they stand.
    pub(super) fn flat_operands(&mut self, operands: &[(ExpressionId, bool)], pure: bool) -> Result<Vec<Flat>, NotDifferentiable> {
        let mut flats: Vec<Flat> = Vec::with_capacity(operands.len());
        for (at, (operand, wanted)) in operands.iter().enumerate() {
            if at > 0 && self.changes_locals(*operand)? {
                for (earlier, known) in operands[..at].iter().zip(flats.iter_mut()) {
                    if self.reads_held_local(earlier.0) {
                        self.bind_value(earlier.0, earlier.1, *known)?;
                        known.acts = false;
                    }
                }
            }
            let before = std::mem::take(&mut self.code()?.written);
            let mut flat = self.flat(*operand, *wanted)?;
            if pure && flat.acts {
                self.bind_value(*operand, *wanted, flat)?;
                flat.acts = false;
            }
            let own = std::mem::replace(&mut self.code()?.written, before);
            if !own.is_empty() {
                for (earlier, known) in operands[..at].iter().zip(flats.iter_mut()) {
                    if known.acts {
                        self.bind_value(earlier.0, earlier.1, *known)?;
                        known.acts = false;
                    }
                }
            }
            self.code()?.written.extend(own);
            flats.push(flat);
        }
        Ok(flats)
    }

    /// Whether walking `expression`, not walked yet, may write a statement that changes a local another expression reads: it holds one, or
    /// a call of a function value, which binds the params of the closure it runs. Asked once per expression.
    fn changes_locals(&mut self, expression: ExpressionId) -> Result<bool, NotDifferentiable> {
        if let Some(known) = self.code()?.changing.get(&expression) {
            return Ok(*known);
        }
        let changes = match self.builder.expression_kind(expression).cloned() {
            None | Some(Expression::Closure { .. }) => false,
            Some(Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::CallValue { .. }) => true,
            Some(kind) if !kind.statements().is_empty() => true,
            Some(kind) => {
                let mut changes = false;
                for operand in kind.operands() {
                    changes |= self.changes_locals(operand)?;
                }
                changes
            }
        };
        self.code()?.changing.insert(expression, changes);
        Ok(changes)
    }

    /// Binds `expression`, a wanted expression a rule reads again, unless reading it is reading a local.
    pub(super) fn hold(&mut self, expression: ExpressionId, flat: Flat) -> Result<(), NotDifferentiable> {
        if self.is_atom(expression) { Ok(()) } else { self.bind_value(expression, true, flat) }
    }

    /// Binds the value of `expression` to a new local where the walk stands, with its tangent beside it when it is
    /// `wanted` and moves; `expression` becomes the read of the local.
    pub(super) fn bind_value(&mut self, expression: ExpressionId, wanted: bool, flat: Flat) -> Result<(), NotDifferentiable> {
        let kind = self.builder.expression_kind(expression).cloned().unwrap_or(Expression::Unit);
        let (value_type, origin) = (self.type_of(expression), self.origin_of(expression));
        let held = self.add_expression(kind, value_type.clone(), &origin);
        let local = self.fresh_local("value$".into(), value_type.clone(), false, &origin)?;
        let statement = self.write(Statement::Let { local, initial_value: held }, &origin)?;
        self.code()?.values.insert(local, held);
        if wanted && self.carries(&value_type) {
            let function = self.frozen_function(held);
            let tangent = if flat.moves { self.tangent_of_bound(held, local)? } else { Tangent::Zero };
            let slot = match tangent {
                Tangent::Zero => None,
                Tangent::Of(tangent) => {
                    let slot = self.fresh_local("dvalue$".into(), value_type, false, &origin)?;
                    self.write_tangent_let(slot, tangent, &origin)?;
                    Some(slot)
                }
            };
            let frame = self.code()?;
            frame.function_values.extend(function.map(|function| (local, function)));
            frame.note_tangent(local, slot);
            frame.deferred.extend(slot);
            frame.written_tangents.beside.insert(statement, TangentStatement { slot, zero: slot.is_none() });
        }
        self.builder.replace_expression(expression, Expression::Local(local));
        Ok(())
    }

    /// The tangent of `value`, just bound to `local`: where its rule reads the value itself it reads the local.
    fn tangent_of_bound(&mut self, value: ExpressionId, local: u32) -> Result<Tangent, NotDifferentiable> {
        let outer = self.code()?.root.replace((value, local));
        let tangent = self.tangent(value);
        self.code()?.root = outer;
        tangent
    }

    /// Writes `statement`, which binds or assigns a tangent local.
    fn write_tangent(&mut self, statement: Statement, origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        let written = self.write(statement, origin)?;
        let frame = self.code()?;
        frame.tangent_slots.insert(written);
        frame.tangent_statements += 1;
        Ok(())
    }

    /// Writes `let slot = tangent;`, the tangent of a local just bound. The tangent of `y = tanh(u)` reads `y`, so what an earlier walk
    /// bound to write it (`1 - y²`) has a tangent that reads `dy` before `dy` is bound: such a statement waits for the `let` it reads.
    fn write_tangent_let(&mut self, slot: u32, tangent: ExpressionId, origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        if self.reads_pending(tangent) {
            let frame = self.code()?;
            frame.pending.insert(slot);
            frame.waiting.push((slot, tangent));
            return Ok(());
        }
        self.write_tangent(Statement::Let { local: slot, initial_value: tangent }, origin)?;
        self.code()?.pending.remove(&slot);
        self.write_waiting()
    }

    /// Whether `expression` reads a tangent local whose `let` is still to come.
    fn reads_pending(&self, expression: ExpressionId) -> bool {
        self.frame.as_ref().is_some_and(|frame| !frame.pending.is_empty() && self.reads(expression, |local| frame.pending.contains(&local)))
    }

    /// Writes the tangent statements that wait for no `let` any more, in the order they were made.
    fn write_waiting(&mut self) -> Result<(), NotDifferentiable> {
        while let Some(at) = self.code()?.waiting.clone().iter().position(|(_, tangent)| !self.reads_pending(*tangent)) {
            let (slot, tangent) = self.code()?.waiting.remove(at);
            let origin = self.origin_of(tangent);
            self.write_tangent(Statement::Let { local: slot, initial_value: tangent }, &origin)?;
            self.code()?.pending.remove(&slot);
        }
        Ok(())
    }

    /// Binds `yielded`, the pair of the value of `expression` and its tangent; `expression` becomes its first half.
    fn bind_pair(&mut self, expression: ExpressionId, yielded: ExpressionId, called: Option<FunctionId>, value_type: &ValueType, origin: &IrOrigin) -> Result<Flat, NotDifferentiable> {
        let pair = self.bind_pair_local(yielded, called, origin)?;
        self.code()?.deferred.insert(pair);
        let read = self.add_expression(Expression::Local(pair), Self::pair_type(value_type), origin);
        self.builder.replace_expression(expression, Expression::Field { expression: read, index: 0 });
        Ok(Flat { moves: true, acts: false })
    }

    /// The pair of `value`, walked with the result `flat`, and its tangent.
    pub(crate) fn pair_of(&mut self, value: ExpressionId, flat: Flat) -> Result<ExpressionId, NotDifferentiable> {
        let (value_type, origin) = (self.type_of(value), self.origin_of(value));
        if !flat.moves && !value_type.is_float() {
            self.hold(value, flat)?;
        }
        let tangent = if flat.moves { self.tangent(value)? } else { Tangent::Zero };
        let tangent = self.written_tangent(tangent, value, &origin);
        Ok(self.add_expression(Expression::Tuple(vec![value, tangent]), Self::pair_type(&value_type), &origin))
    }

    /// Puts the tangent of `value` in place of `expression`, its `ddx`.
    fn resolve(&mut self, expression: ExpressionId, value: ExpressionId, origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        let flat = self.flat(value, true)?;
        if !flat.moves && !self.type_of(value).is_float() {
            self.hold(value, flat)?;
        }
        let tangent = if flat.moves { self.tangent(value)? } else { Tangent::Zero };
        let tangent = self.written_tangent(tangent, value, origin);
        let kind = self.builder.expression_kind(tangent).cloned().unwrap_or(Expression::Unit);
        self.builder.replace_expression(expression, kind);
        Ok(())
    }

    /// An expression whose tangent is not asked: its control flow stays, and what `need` found in it is walked.
    fn flat_unwanted(&mut self, expression: ExpressionId, kind: Expression, origin: &IrOrigin) -> Result<Flat, NotDifferentiable> {
        if !self.code()?.works(expression) {
            return Ok(Flat { moves: false, acts: self.acts(expression) });
        }
        let still = |acts: bool| Flat { moves: false, acts };
        Ok(match kind {
            Expression::Ddx { value, variable } if variable == self.variable && !self.is_deferred(value) => {
                self.resolve(expression, value, origin)?;
                still(false)
            }
            Expression::Closure { .. } => still(false),
            Expression::Block { statements, value } => {
                let outer = std::mem::take(&mut self.code()?.written);
                for statement in statements {
                    self.statement_in_place(statement)?;
                }
                let acts = match value {
                    Some(value) => self.flat(value, false)?.acts,
                    None => false,
                };
                let statements = std::mem::replace(&mut self.code()?.written, outer);
                let acts = acts || !statements.is_empty();
                self.builder.replace_expression(expression, Expression::Block { statements, value });
                still(acts)
            }
            Expression::If { condition, then, otherwise } => {
                let mut acts = self.flat(condition, false)?.acts;
                for arm in [then, otherwise] {
                    let arm = self.apart(Vec::new(), arm, false)?;
                    acts |= arm.flat.acts || !arm.statements.is_empty();
                    self.enclose(arm);
                }
                still(acts)
            }
            Expression::Dispatch { value, arms } => self.flat_unwanted_dispatch(expression, value, arms, origin)?,
            Expression::Binary { operator: BinaryOp::And | BinaryOp::Or, left, right } => {
                let left = self.flat(left, false)?;
                let right = self.apart(Vec::new(), right, false)?;
                let acts = left.acts || right.flat.acts || !right.statements.is_empty();
                self.enclose(right);
                still(acts)
            }
            Expression::Loop { body } => {
                let body = self.loop_in_place(expression, &body, LoopResult::Plain)?;
                self.builder.replace_expression(expression, Expression::Loop { body });
                still(true)
            }
            Expression::While { condition, body } => {
                let changed = self.locals_written_in(&body);
                self.code()?.point.forget(&changed);
                let test = self.apart(Vec::new(), condition, false)?;
                self.enclose(test);
                let body = self.loop_in_place(expression, &body, LoopResult::Plain)?;
                self.builder.replace_expression(expression, Expression::While { condition, body });
                still(true)
            }
            Expression::ForRange { local, low, high, inclusive, reverse, body } => {
                self.flat_operands(&[(low, false), (high, false)], false)?;
                let body = self.loop_in_place(expression, &body, LoopResult::Plain)?;
                self.builder.replace_expression(expression, Expression::ForRange { local, low, high, inclusive, reverse, body });
                still(true)
            }
            kind => {
                let operands: Vec<(ExpressionId, bool)> = kind.operands().into_iter().map(|operand| (operand, false)).collect();
                still(self.flat_operands(&operands, false)?.iter().any(|flat| flat.acts))
            }
        })
    }

    /// Walks `expression` after `statements` in a statement list of its own: code that may or may not run where it stands.
    fn apart(&mut self, statements: Vec<StatementId>, expression: ExpressionId, wanted: bool) -> Result<ArmCode, NotDifferentiable> {
        let frame = self.code()?;
        let outer = std::mem::replace(&mut frame.written, statements);
        let point = frame.point.enter_arm();
        let flat = self.flat(expression, wanted)?;
        let frame = self.code()?;
        frame.point.leave_arm(point);
        let statements = std::mem::replace(&mut frame.written, outer);
        Ok(ArmCode { value: expression, statements, flat })
    }

    /// Puts the statements of `arm` where it stands: its value becomes the block of them.
    fn enclose(&mut self, arm: ArmCode) {
        self.enclose_statements(arm.value, arm.statements);
    }

    /// Makes `value` the block of `statements` and itself, when there are any.
    pub(super) fn enclose_statements(&mut self, value: ExpressionId, statements: Vec<StatementId>) {
        if statements.is_empty() {
            return;
        }
        let kind = self.builder.expression_kind(value).cloned().unwrap_or(Expression::Unit);
        let (value_type, origin) = (self.type_of(value), self.origin_of(value));
        let last = self.add_expression(kind, value_type, &origin);
        self.builder.replace_expression(value, Expression::Block { statements, value: Some(last) });
    }

    /// The arm `arm` of a choice of `value_type` yielding its value and its tangent.
    fn pair_arm(&mut self, arm: ArmCode, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let pair_type = Self::pair_type(value_type);
        let outer = std::mem::replace(&mut self.code()?.written, arm.statements);
        let value = if self.leaves(arm.value) {
            // control leaves: the arm yields nothing, of the type its place asks for
            let kind = self.builder.expression_kind(arm.value).cloned().unwrap_or(Expression::Unit);
            self.leaving(kind, &pair_type, origin)
        } else {
            self.pair_of(arm.value, arm.flat)?
        };
        let statements = std::mem::replace(&mut self.code()?.written, outer);
        Ok(self.under(statements, value, origin))
    }

    /// The exit `kind` typed as `value_type`, through the blocks around it.
    fn leaving(&mut self, kind: Expression, value_type: &ValueType, origin: &IrOrigin) -> ExpressionId {
        let kind = match kind {
            Expression::Block { statements, value: Some(value) } => {
                let inner = self.builder.expression_kind(value).cloned().unwrap_or(Expression::Unit);
                Expression::Block { statements, value: Some(self.leaving(inner, value_type, origin)) }
            }
            kind => kind,
        };
        self.add_expression(kind, value_type.clone(), origin)
    }

    /// `if condition { then } else { otherwise }`, wanted: the choice itself where its arms write nothing out, else the
    /// choice of the pairs of its arms, bound.
    fn flat_choice(&mut self, expression: ExpressionId, condition: ExpressionId, arms: [ExpressionId; 2], value_type: &ValueType, origin: &IrOrigin) -> Result<Flat, NotDifferentiable> {
        let test = self.flat(condition, false)?;
        // the condition of a choice of functions is read again where the function is called
        if test.acts || (matches!(value_type, ValueType::Fn(..)) && self.reads_held_local(condition)) {
            self.bind_value(condition, false, test)?;
        }
        let [then, otherwise] = arms;
        let mut then = self.apart(Vec::new(), then, true)?;
        let mut otherwise = self.apart(Vec::new(), otherwise, true)?;
        let moves = then.flat.moves || otherwise.flat.moves;
        if moves {
            self.hold_still_arm(&mut then, value_type)?;
            self.hold_still_arm(&mut otherwise, value_type)?;
        }
        if [&then, &otherwise].iter().all(|arm| arm.statements.is_empty() && !self.leaves(arm.value)) {
            if moves && !self.is_atom(condition) && (!matches!(value_type, ValueType::Fn(..)) || self.holds_a_limit(condition)) {
                self.bind_value(condition, false, Flat::default())?;
            }
            return Ok(Flat { moves, acts: false });
        }
        if !moves {
            self.enclose(then);
            self.enclose(otherwise);
            self.bind_value(expression, true, Flat { moves: false, acts: true })?;
            return Ok(Flat::default());
        }
        let then = self.pair_arm(then, value_type, origin)?;
        let otherwise = self.pair_arm(otherwise, value_type, origin)?;
        let yielded = self.add_expression(Expression::If { condition, then, otherwise }, Self::pair_type(value_type), origin);
        self.bind_pair(expression, yielded, None, value_type, origin)
    }

    /// Whether `expression` holds a `limit`, whose site is one expression of the body.
    fn holds_a_limit(&self, expression: ExpressionId) -> bool {
        let mut open = vec![expression];
        while let Some(at) = open.pop() {
            match self.builder.expression_kind(at) {
                Some(Expression::Limit { .. }) => return true,
                Some(kind) => open.extend(kind.operands()),
                None => {}
            }
        }
        false
    }

    /// Binds, among the statements of `arm`, the value of an arm that does not move beside one that does: its zero tangent
    /// reads it.
    fn hold_still_arm(&mut self, arm: &mut ArmCode, value_type: &ValueType) -> Result<(), NotDifferentiable> {
        if arm.flat.moves || value_type.is_float() || self.leaves(arm.value) {
            return Ok(());
        }
        let frame = self.code()?;
        let outer = std::mem::replace(&mut frame.written, std::mem::take(&mut arm.statements));
        self.hold(arm.value, arm.flat)?;
        arm.statements = std::mem::replace(&mut self.code()?.written, outer);
        Ok(())
    }

    /// The arms of a dispatch on `value`, whose tangent is `held`, walked, each after the `let`s of the tangents of what its leaf
    /// captured; a `return` of an arm gives the arm its value (`exit`).
    fn dispatch_arms(&mut self, (value, held): (ExpressionId, Tangent), arms: &[DispatchArm], wanted: bool, origin: &IrOrigin) -> Result<Vec<ArmCode>, NotDifferentiable> {
        self.code()?.closure_exits.push(if wanted { ReturnExit::Pair } else { ReturnExit::Plain });
        let mut walked = Vec::with_capacity(arms.len());
        for (variant, arm) in arms.iter().enumerate() {
            let lets = self.arm_captures((value, held), variant as u32, arm, origin)?;
            walked.push(self.apart(lets, arm.body, wanted)?);
        }
        self.code()?.closure_exits.pop();
        Ok(walked)
    }

    /// The `let`s of the tangents of what the leaf `variant` of a dispatch on `value`, whose tangent is `held`, captured for `arm`; a
    /// function value among them is named where the value says which it is (`given_functions`).
    pub(super) fn arm_captures(&mut self, (value, held): (ExpressionId, Tangent), variant: u32, arm: &DispatchArm, origin: &IrOrigin) -> Result<Vec<StatementId>, NotDifferentiable> {
        for local in &arm.environment {
            self.code()?.note_tangent(*local, None);
        }
        self.name_captured_functions(value, variant, &arm.environment, origin)?;
        let lets = self.capture_tangents(held, variant, &arm.environment, origin)?;
        self.code()?.tangent_statements += lets.len();
        Ok(lets)
    }

    /// The value a dispatch chooses by, walked, and its tangent, bound when it moves and the arms read it.
    pub(super) fn dispatch_value(&mut self, value: ExpressionId, wanted: bool) -> Result<(Tangent, bool), NotDifferentiable> {
        let flat = self.flat(value, wanted)?;
        if !flat.moves {
            return Ok((Tangent::Zero, flat.acts));
        }
        self.hold(value, flat)?;
        Ok((self.tangent(value)?, false))
    }

    /// `dispatch value { arms }`, wanted: the dispatch of the pairs of its arms, bound, when one moves.
    fn flat_dispatch(&mut self, expression: ExpressionId, value: ExpressionId, arms: Vec<DispatchArm>, value_type: &ValueType, origin: &IrOrigin) -> Result<Flat, NotDifferentiable> {
        let (held, acts) = self.dispatch_value(value, true)?;
        if acts {
            self.bind_value(value, false, Flat { moves: false, acts })?;
        }
        let returns = arms.iter().any(|arm| self.returns_from(arm.body));
        let walked = self.dispatch_arms((value, held), &arms, true, origin)?;
        if returns || walked.iter().any(|arm| arm.flat.moves) {
            let mut paired = Vec::with_capacity(arms.len());
            for (arm, code) in arms.into_iter().zip(walked) {
                paired.push(DispatchArm { environment: arm.environment, body: self.pair_arm(code, value_type, origin)? });
            }
            let yielded = self.add_expression(Expression::Dispatch { value, arms: paired }, Self::pair_type(value_type), origin);
            return self.bind_pair(expression, yielded, None, value_type, origin);
        }
        let writes = walked.iter().any(|arm| !arm.statements.is_empty() || arm.flat.acts);
        walked.into_iter().for_each(|arm| self.enclose(arm));
        if writes {
            self.bind_value(expression, true, Flat { moves: false, acts: true })?;
        }
        Ok(Flat::default())
    }

    /// `dispatch value { arms }` whose value's tangent is not asked; an arm may read that of what its leaf captured.
    fn flat_unwanted_dispatch(&mut self, expression: ExpressionId, value: ExpressionId, arms: Vec<DispatchArm>, origin: &IrOrigin) -> Result<Flat, NotDifferentiable> {
        let captures = self.code()?.reads_captures(expression);
        let (held, mut acts) = self.dispatch_value(value, captures)?;
        for arm in self.dispatch_arms((value, held), &arms, false, origin)? {
            acts |= arm.flat.acts || !arm.statements.is_empty();
            self.enclose(arm);
        }
        Ok(Flat { moves: false, acts })
    }

    /// The body of the loop `expression`, walked as a statement list of its own, whose `break`s give what `leaves` says.
    /// A `return` of a closure breaks out of the loop its body runs in (`closure_exit`).
    pub(super) fn loop_in_place(&mut self, expression: ExpressionId, body: &[StatementId], leaves: LoopResult) -> Result<Vec<StatementId>, NotDifferentiable> {
        let changed = self.locals_written_in(body);
        let frame = self.code()?;
        let exits = frame.exit_loops.contains(&expression);
        frame.point.forget(&changed);
        frame.loops.push(leaves);
        if exits {
            let depth = frame.loops.len();
            frame.closure_exits.push(ReturnExit::Break(depth));
        }
        let outer = std::mem::take(&mut frame.written);
        for statement in body {
            self.statement_in_place(*statement)?;
        }
        let frame = self.code()?;
        let statements = std::mem::replace(&mut frame.written, outer);
        if exits {
            frame.closure_exits.pop();
        }
        frame.loops.pop();
        frame.point.forget(&changed);
        Ok(statements)
    }

    /// A `break`, a `continue` or a `return`: it leaves with the value its place gives, or with the pair of it and its tangent.
    fn flat_exit(&mut self, expression: ExpressionId, kind: &Expression, origin: &IrOrigin) -> Result<Flat, NotDifferentiable> {
        let frame = self.code()?;
        let breaks = frame.loops.last().cloned().unwrap_or(LoopResult::Plain);
        let exit = frame.return_exit();
        let (leaves, broken) = match (kind, exit) {
            (Expression::Break(_), _) => (breaks, true),
            (Expression::Return(_), ReturnExit::Break(depth)) if depth == frame.loops.len() => (breaks, true),
            // a closure whose `return` sits in a loop is called as one (`closure_exit`), never written where it is called
            (Expression::Return(_), ReturnExit::Break(_)) => return Err(NotDifferentiable { form: Self::RETURN_FROM_A_LOOP_OF_A_CLOSURE, origin: origin.clone(), pass: None }),
            (Expression::Return(_), ReturnExit::Pair) => (LoopResult::Pair, false),
            (Expression::Return(_), ReturnExit::Widened(widening)) => (LoopResult::Widened(widening), false),
            (Expression::Return(_), ReturnExit::Plain) => (LoopResult::Plain, false),
            _ => return Ok(Flat { moves: false, acts: true }),
        };
        let value = match (kind.operands().first().copied(), leaves) {
            (None, _) => None,
            (Some(value), LoopResult::Widened(widening)) => {
                self.widen(value, &widening)?;
                Some(value)
            }
            (Some(value), leaves) => {
                let carries = leaves == LoopResult::Pair;
                let flat = self.flat(value, carries)?;
                Some(if carries && !self.leaves(value) { self.pair_of(value, flat)? } else { value })
            }
        };
        self.builder.replace_expression(expression, if broken { Expression::Break(value) } else { Expression::Return(value) });
        Ok(Flat { moves: false, acts: true })
    }

    /// `function(arguments)`, wanted: the pair the tangent function of `function` returns, bound, when an argument moves.
    fn flat_call(&mut self, expression: ExpressionId, function: FunctionId, arguments: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin) -> Result<Flat, NotDifferentiable> {
        let differentiated = self.calls_a_tangent_function(function);
        if differentiated && self.is_written_out(function) {
            return self.flat_written_call(expression, function, arguments, value_type, origin);
        }
        let asked: Vec<(ExpressionId, bool)> = arguments.iter().map(|argument| (*argument, differentiated)).collect();
        let flats = self.flat_operands(&asked, true)?;
        if !flats.iter().any(|flat| flat.moves) {
            return Ok(Flat::default());
        }
        if matches!(self.variable, Variable::Read(_)) {
            return Err(NotDifferentiable { form: Self::CALL_IN_A_PARTIAL, origin: origin.clone(), pass: None });
        }
        for (argument, flat) in arguments.iter().zip(flats) {
            let argument_type = self.type_of(*argument);
            if !flat.moves && !argument_type.is_float() && self.carries(&argument_type) {
                self.hold(*argument, flat)?;
            }
        }
        match self.tangent_call(function, arguments, origin)? {
            Some(pair) => self.bind_pair(expression, pair, Some(function), value_type, origin),
            None => Ok(Flat::default()),
        }
    }

    /// `callee(arguments)` through a function value, wanted, written where it stands (`dispatch`): a named function's call
    /// is that call; a closure's binds its params to the arguments and runs a copy of its body; a callee chosen at run time
    /// is the same choice over the calls of its leaves, whose arguments may not move where every leaf is a named function (§14.2.3, the
    /// refusal of a call). A call of a value whose leaves the frame cannot name is read as it is (`value_call`).
    fn flat_call_value(&mut self, expression: ExpressionId, callee: ExpressionId, arguments: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin) -> Result<Flat, NotDifferentiable> {
        if self.code()?.closure_calls.contains(&expression) {
            return self.flat_closure_call(expression, callee, value_type, origin);
        }
        let asked: Vec<(ExpressionId, bool)> = arguments.iter().map(|argument| (*argument, true)).collect();
        match self.dispatch_of(callee) {
            Some(Dispatch::Function(function)) => {
                self.builder.replace_expression(expression, Expression::Call { function, arguments: arguments.to_vec() });
                self.flat_call(expression, function, arguments, value_type, origin)
            }
            Some(Dispatch::Closure { params, body }) if params.len() == arguments.len() => {
                let flats = self.flat_operands(&asked, true)?;
                // an argument may read what an earlier call of the same closure bound its params to
                for (argument, flat) in arguments.iter().zip(&flats) {
                    if self.reads_held_local(*argument) {
                        self.bind_value(*argument, true, *flat)?;
                    }
                }
                for ((param, argument), flat) in params.iter().zip(arguments).zip(flats) {
                    let statement = self.builder.statement(Statement::Let { local: *param, initial_value: *argument });
                    self.let_in_place(statement, *param, *argument, flat)?;
                }
                let body = self.again(body);
                let body = self.closure_exit(body, value_type, origin)?;
                self.flat_in_its_place(expression, body)
            }
            Some(dispatch) if !dispatch.is_leaf() => {
                let flats = self.flat_operands(&asked, true)?;
                for (argument, flat) in arguments.iter().zip(flats) {
                    if !dispatch.reaches_a_closure() && self.tangent_at_point(*argument)? != Tangent::Zero {
                        return Err(NotDifferentiable { form: Self::FN_POINTER_CALL, origin: origin.clone(), pass: None });
                    }
                    // every leaf reads the arguments: each is computed once
                    self.hold(*argument, flat)?;
                }
                let call = self.call_through(&dispatch, arguments, value_type, origin)?;
                self.flat_in_its_place(expression, call)
            }
            Some(_) => Err(NotDifferentiable { form: Self::FN_POINTER_CALL, origin: origin.clone(), pass: None }),
            None => {
                let asked: Vec<(ExpressionId, bool)> = std::iter::once((callee, true)).chain(asked).collect();
                let flats = self.flat_operands(&asked, true)?;
                if self.dispatch_of(callee).is_some() {
                    return self.flat_call_value(expression, callee, arguments, value_type, origin);
                }
                for (argument, flat) in arguments.iter().zip(flats.iter().skip(1)) {
                    self.hold(*argument, *flat)?;
                }
                // an argument that moves is refused where the tangent is read (`value_call`)
                Ok(Flat { moves: flats.iter().any(|flat| flat.moves), acts: false })
            }
        }
    }

    /// `expression` becomes `value`, code the walk made and `need` does not know, walked.
    pub(super) fn flat_in_its_place(&mut self, expression: ExpressionId, value: ExpressionId) -> Result<Flat, NotDifferentiable> {
        self.builder.replace_expression(expression, Expression::Block { statements: Vec::new(), value: Some(value) });
        self.flat_all(value)
    }

    /// Walks `expression`, wanted, with a tangent statement beside every statement in it: code `need` does not know, the body of a
    /// function or the copy of the body of a closure.
    pub(crate) fn flat_all(&mut self, expression: ExpressionId) -> Result<Flat, NotDifferentiable> {
        self.code()?.unread += 1;
        let flat = self.flat(expression, true)?;
        self.code()?.unread -= 1;
        Ok(flat)
    }

    /// The call `(|| body)()` of a closure whose `return` sits inside a loop of its body (`closure_exit`): the closure returns the
    /// pair of its value and its tangent, from its end and from every `return`.
    fn flat_closure_call(&mut self, expression: ExpressionId, callee: ExpressionId, value_type: &ValueType, origin: &IrOrigin) -> Result<Flat, NotDifferentiable> {
        let Some(Expression::Closure { body, .. }) = self.builder.expression_kind(callee).cloned() else {
            return Err(NotDifferentiable { form: Self::RETURN_FROM_A_LOOP_OF_A_CLOSURE, origin: origin.clone(), pass: None });
        };
        // the body runs inside the closure: no loop around the call is one its `break`s reach, and its `return`s are its own
        let frame = self.code()?;
        let loops = std::mem::take(&mut frame.loops);
        frame.closure_exits.push(ReturnExit::Pair);
        let arm = self.apart(Vec::new(), body, true)?;
        let body = self.pair_arm(arm, value_type, origin)?;
        let frame = self.code()?;
        frame.closure_exits.pop();
        frame.loops = loops;
        let pair_type = Self::pair_type(value_type);
        let closure = self.add_expression(Expression::Closure { params: Vec::new(), body }, ValueType::Fn(Vec::new(), Box::new(pair_type.clone())), origin);
        let call = self.add_expression(Expression::CallValue { callee: closure, arguments: Vec::new() }, pair_type, origin);
        self.bind_pair(expression, call, None, value_type, origin)
    }

    /// Writes `statement` with its tangent statement beside it when a `ddx` reads it, and with what `need` found in it walked.
    pub(crate) fn statement_in_place(&mut self, statement: StatementId) -> Result<(), NotDifferentiable> {
        let Some(data) = self.builder.statement_kind(statement).cloned() else { return Ok(()) };
        // a tangent statement of an earlier column is not differentiated again
        if self.code()?.roots.passed_over.contains(&statement) {
            return self.write_given(statement);
        }
        if !matches!(data, Statement::Let { .. } | Statement::Assign { .. }) {
            for operand in data.operands() {
                if self.code()?.roots.roots.contains(&operand) {
                    self.root_tangent(operand)?;
                }
            }
        }
        let frame = self.code()?;
        let beside = frame.written_tangents.beside.get(&statement).copied();
        let needed = beside.is_none() && frame.needs(statement);
        let parts = frame.asked_parts(statement);
        match data {
            Statement::Let { local, initial_value } if let Some(parts) = parts => self.pair_in_place(statement, local, initial_value, &parts),
            Statement::Let { local, initial_value } if needed => {
                let (flat, whole) = self.flat_form(initial_value, true)?;
                // a value that leaves is bound as it is
                self.let_in_place(statement, local, initial_value, Flat { moves: flat.moves || whole, ..flat })
            }
            Statement::Assign { place, operator, value } if needed && self.assigns_a_tangent(&place) => self.assign_in_place(statement, place, operator, value),
            Statement::Assign { ref place, operator: Some(operator), value } if beside.is_none() && self.code()?.works(value) && self.changes_locals(value)? => self.compound_in_place(statement, place, operator, value, &data),
            data => {
                let roots = &self.code()?.roots.found;
                // a root was walked for its tangent
                let operands: Vec<(ExpressionId, bool)> = data.operands().into_iter().filter(|operand| !roots.contains_key(operand)).map(|operand| (operand, false)).collect();
                self.flat_operands(&operands, false)?;
                self.write_given(statement)?;
                self.note_given(statement, &data, beside)
            }
        }
    }

    /// Whether `expression` reads a local `wanted` names, outside the statements in it.
    fn reads(&self, expression: ExpressionId, wanted: impl Fn(u32) -> bool) -> bool {
        let mut open = vec![expression];
        while let Some(at) = open.pop() {
            match self.builder.expression_kind(at) {
                Some(Expression::Local(local)) if wanted(*local) => return true,
                Some(kind) => open.extend(kind.operands()),
                None => {}
            }
        }
        false
    }

    /// Whether an assignment to `place` has a tangent: the local carries one.
    fn assigns_a_tangent(&self, place: &Place) -> bool {
        self.frame.as_ref().is_some_and(|frame| self.carries(&frame.local_type(place.local)))
    }

    /// Appends the statement `statement` of the code given.
    pub(super) fn write_given(&mut self, statement: StatementId) -> Result<(), NotDifferentiable> {
        self.code()?.written.push(statement);
        if let Some(Statement::Let { local, .. }) = self.builder.statement_kind(statement) {
            let local = *local;
            self.code()?.pending.remove(&local);
            // the tangent an earlier walk wrote for it stands further on
            if let Some(TangentStatement { slot: Some(slot), .. }) = self.code()?.written_tangents.beside.get(&statement).copied() {
                self.code()?.pending.insert(slot);
            }
            self.write_waiting()?;
        }
        Ok(())
    }

    /// Notes what the locals hold after `statement`, for which no tangent statement is written here: the one `beside` it was
    /// written by an earlier walk, or no `ddx` reads it.
    fn note_given(&mut self, statement: StatementId, data: &Statement, beside: Option<TangentStatement>) -> Result<(), NotDifferentiable> {
        let (local, value, function) = match data {
            Statement::Let { local, initial_value } => (*local, *initial_value, self.frozen_function(*initial_value)),
            Statement::Assign { place, operator: None, value } => (place.local, *value, self.function_after(place, *value)),
            // an operator works on a number: the functions beside it stay
            Statement::Assign { place, value, .. } => (place.local, *value, self.code()?.point.function_value(place.local)),
            _ => return Ok(()),
        };
        let frame = self.code()?;
        frame.note_written(local, function, beside.is_some_and(|beside| beside.zero));
        if !matches!(data, Statement::Let { .. }) {
            return Ok(());
        }
        if !frame.holds(local) {
            frame.function_values.extend(function.map(|function| (local, function)));
        }
        match beside {
            // the tangent of a local bound more than once is that of the binding the walk stands after
            Some(beside) => frame.note_tangent(local, beside.slot),
            None if frame.declares(statement) => {
                let local_type = frame.local_type(local);
                let origin = self.origin_of(value);
                let read = self.add_expression(Expression::Local(local), local_type, &origin);
                let zero = self.written_tangent(Tangent::Zero, read, &origin);
                let slot = self.tangent_slot(local, &origin)?;
                self.write_tangent_let(slot, zero, &origin)?;
                let frame = self.code()?;
                frame.note_tangent(local, Some(slot));
                frame.written_tangents.beside.insert(statement, TangentStatement { slot: Some(slot), zero: false });
            }
            None => {}
        }
        Ok(())
    }

    /// Writes `let local = value;`, the statement `statement`, and the tangent of `value`, walked with the result `flat`, beside it.
    pub(super) fn let_in_place(&mut self, statement: StatementId, local: u32, value: ExpressionId, flat: Flat) -> Result<(), NotDifferentiable> {
        self.write_given(statement)?;
        let origin = self.origin_of(value);
        let function = self.frozen_function(value);
        let frame = self.code()?;
        if !frame.holds(local) {
            frame.function_values.extend(function.map(|function| (local, function)));
        }
        let local_type = frame.local_type(local);
        let carries = self.carries(&local_type);
        let tangent = if carries && flat.moves { self.tangent_of_bound(value, local)? } else { Tangent::Zero };
        let zero = tangent == Tangent::Zero;
        self.code()?.note_written(local, function, zero);
        let slot = if !carries || (zero && !self.code()?.holds_tangent(local)) {
            None
        } else {
            let read = self.add_expression(Expression::Local(local), local_type, &origin);
            let tangent = self.written_tangent(tangent, read, &origin);
            let slot = self.tangent_slot(local, &origin)?;
            self.write_tangent_let(slot, tangent, &origin)?;
            Some(slot)
        };
        let frame = self.code()?;
        frame.note_tangent(local, slot);
        frame.written_tangents.beside.insert(statement, TangentStatement { slot, zero });
        Ok(())
    }

    /// Writes the assignment `statement`, preceded by that of the tangent of what the place becomes to the same place of the
    /// tangent local. A compound assignment becomes `place = place op value`, a statement of its own: its tangent reads both, and
    /// what the place held is read before the value runs ([`Differentiation::compound_value`]).
    fn assign_in_place(&mut self, statement: StatementId, place: Place, operator: Option<BinaryOp>, value: ExpressionId) -> Result<(), NotDifferentiable> {
        let origin = self.origin_of(value);
        let local_type = self.code()?.local_type(place.local);
        let (becomes, part_type, flat, statement) = match operator {
            None => {
                let operands: Vec<(ExpressionId, bool)> = std::iter::once((value, true)).chain(place.index_operands().map(|index| (index, true))).collect();
                let flats = self.flat_operands(&operands, true)?;
                for ((index, _), flat) in operands.iter().zip(&flats).skip(1) {
                    self.hold(*index, *flat)?;
                }
                let path = self.path_again(&place.path);
                let (_, part_type) = self.place_read(place.local, &local_type, &path, &origin);
                (value, part_type, flats[0], statement)
            }
            Some(operator) => {
                let becomes = self.compound_value(&place, operator, value, true)?;
                let assigned = self.builder.statement(Statement::Assign { place: place.clone(), operator: None, value: becomes });
                (becomes, self.type_of(becomes), self.flat(becomes, true)?, assigned)
            }
        };
        let carries = self.carries(&part_type);
        // a value made from the tangent the local holds (`y = ddx(y) * x`) is read before that tangent is written over
        let slot = self.held_slot(place.local, &local_type, &origin)?;
        if self.reads(becomes, |read| read == slot) {
            self.bind_value(becomes, true, flat)?;
        }
        // the tangent of a part with no float is the part itself, and a zero tangent keeps the parts that carry none
        if !carries || (!flat.moves && !part_type.is_float()) {
            self.hold(becomes, flat)?;
        }
        let tangent = if carries && flat.moves { self.tangent(becomes)? } else { Tangent::Zero };
        let zero = tangent == Tangent::Zero;
        let tangent = if carries { self.written_tangent(tangent, becomes, &origin) } else { self.again(becomes) };
        // the whole local holds what it was given; a part written leaves its tangent 0 only where it was and the part's is
        let whole = place.path.is_empty();
        let function = self.function_after(&place, becomes);
        let path = self.path_again(&place.path);
        self.write_tangent(Statement::Assign { place: Place { local: slot, path }, operator: None, value: tangent }, &origin)?;
        let frame = self.code()?;
        let zero = zero && (whole || frame.point.zero_tangent(place.local));
        frame.note_written(place.local, function, zero);
        frame.note_tangent(place.local, Some(slot));
        frame.written_tangents.beside.insert(statement, TangentStatement { slot: Some(slot), zero });
        self.write_given(statement)
    }

    /// Walks the operands of `place operator= value` in the order §1.5.12 and §1.5.18 evaluate them, each index of the place, what
    /// the place holds and then the value, and gives `place operator value` over what they became. Where the value may change a
    /// local, what the place reads and what it holds are bound before it. The last two are `wanted` or not.
    fn compound_value(&mut self, place: &Place, operator: BinaryOp, value: ExpressionId, wanted: bool) -> Result<ExpressionId, NotDifferentiable> {
        let origin = self.origin_of(value);
        let changes = self.changes_locals(value)?;
        let indexes: Vec<(ExpressionId, bool)> = place.index_operands().map(|index| (index, true)).collect();
        let flats = self.flat_operands(&indexes, true)?;
        for ((index, _), flat) in indexes.iter().zip(flats) {
            if changes && self.reads_held_local(*index) {
                self.bind_value(*index, true, flat)?;
            } else {
                self.hold(*index, flat)?;
            }
        }
        let local_type = self.code()?.local_type(place.local);
        let path = self.path_again(&place.path);
        let (read, part_type) = self.place_read(place.local, &local_type, &path, &origin);
        // an assigned local is a held one, so a value that may change it has the read bound before it
        self.flat_operands(&[(read, wanted), (value, wanted)], true)?;
        Ok(self.add_expression(Expression::Binary { operator, left: read, right: value }, part_type, &origin))
    }

    /// Writes `place operator= value`, whose tangent no `ddx` reads and whose value holds a `ddx`, as a plain assignment: the
    /// statements the `ddx` writes out before it may change what the place held.
    fn compound_in_place(&mut self, statement: StatementId, place: &Place, operator: BinaryOp, value: ExpressionId, given: &Statement) -> Result<(), NotDifferentiable> {
        let becomes = self.compound_value(place, operator, value, false)?;
        let assigned = self.builder.statement(Statement::Assign { place: place.clone(), operator: None, value: becomes });
        self.write_given(assigned)?;
        self.note_given(statement, given, None)
    }

    /// The projections `path` over other reads of its indexes.
    fn path_again(&mut self, path: &[Projection]) -> Vec<Projection> {
        path.iter()
            .map(|step| match step {
                Projection::Index(index) => Projection::Index(self.again(*index)),
                field => *field,
            })
            .collect()
    }
}

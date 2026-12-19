//! The forms of phase A in a const context (part I §1.5.12, §1.7 to §1.8, §3): `let mut`,
//! assignment, `while`, `loop` and `for` over a range, `break`, `continue`, `return`, the patterns
//! of `match`, `if let`, `while let` and `let .. else`, closures, function values and recursion
//! evaluate at elaboration to the value they have at run time.
//!
//! A statement evaluates to a value or to nothing (`exec`): `()` is no [`Constant`]. An exit is an
//! `Err(ConstFault::Leaves)` the loop or function it leaves catches, so every `?` between the exit
//! and its target unwinds as it would in the source; the value a `break` or `return` carries
//! waits in `ConstEval::leaving`. A loop that runs more than 2^24 iterations and a call nested more
//! than 1 024 deep are panics (§1 rule 11, Q5): `E0104` at elaboration.
//!
//! A decision reads a value, and every value is a value (§3.3.1): an `if` takes one arm, a `match`
//! the first arm that matches, a loop runs while its condition holds. A read that has no constant
//! at elaboration is a fault at that read.

use crate::pom::LanguageItem;
use crate::types::{Callee, CheckedType, ConstTerm, GenericValue};
use std::collections::BTreeMap;

use piperine_ir::TypeConstant;

use super::{Bindings, CompositeKind, ConstEval, ConstFault, FaultExit};
use crate::refusal::forms::{ConstantForm, ValueForm};
use crate::pom::{BodyArm, BlockNode, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PatternId, BodyPatternKind, PomResolution, BodyStatementId, BodyStatementKind};

/// The most iterations one loop runs in one evaluation (Q5, §1 rule 11).
const TRIPS: u64 = 1 << 24;

/// A function as a value: a name of a `fn`, or a closure with the locals it captured by value at
/// the place it was written (§3 rule 3).
#[derive(Clone)]
pub(super) enum FnValue {
    /// A `fn` item.
    Named(DeclarationId),
    /// A closure: the patterns of its parameters, its body, and what it captured.
    Closure { params: Vec<PatternId>, body: BodyExpressionId, captured: BTreeMap<DeclarationId, TypeConstant>, functions: BTreeMap<DeclarationId, FnValue> },
}

/// One argument of a call: its value, or the function it stands for.
pub(super) struct ControlArgument {
    /// The value; `None` for a function argument, which has none.
    pub(super) value: Option<TypeConstant>,
    /// The function the argument is, when it is one.
    pub(super) function: Option<FnValue>,
}

/// What a loop's body did: the loop goes on, or it ends with a value.
enum IterationOutcome {
    Next,
    Done(Option<TypeConstant>),
}

impl ConstEval<'_, '_> {
    /// `expr` evaluated as a statement or a value: `Some` value, or `None` for `()`.
    pub(super) fn exec(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let kind = self.design.expression_node(expr).kind.clone();
        match &kind {
            BodyExpressionKind::Block(block) => self.exec_block(expr, &block.statements, bindings),
            BodyExpressionKind::If { condition: cond, then, else_ } => self.exec_if(expr, *cond, then, *else_, bindings),
            BodyExpressionKind::While { condition: cond, body } => self.exec_while(expr, *cond, body, bindings),
            BodyExpressionKind::Loop { body } => self.exec_loop(expr, body, bindings),
            BodyExpressionKind::For { pattern: pat, iter, body } => self.exec_for(expr, *pat, *iter, body, bindings),
            BodyExpressionKind::Assign { op, left: lhs, right: rhs } => self.exec_assign(expr, *op, *lhs, *rhs, bindings).map(|()| None),
            BodyExpressionKind::Match { scrutinee, arms } => self.exec_match(expr, *scrutinee, arms, bindings),
            BodyExpressionKind::Break(value) => self.exit(expr, FaultExit::Break, *value, bindings),
            BodyExpressionKind::Continue => self.exit(expr, FaultExit::Continue, None, bindings),
            BodyExpressionKind::Return(value) => self.exit(expr, FaultExit::Return, *value, bindings),
            // `?` the checker resolved to the `impl` function of `Try` for a model's own type
            BodyExpressionKind::Try(operand) if let Some(Callee::Method(function)) = self.types.callee(expr) => self.exec_try(expr, function, *operand, bindings).map(Some),
            // `?` of an `Option`: its payload, or the innermost function or closure returns `None`
            BodyExpressionKind::Try(operand) if self.typed(*operand).is_some_and(|ty| ty.is_optional(self.design)) => self.exec_option_try(expr, *operand, bindings).map(Some),
            _ => self.fold(expr, bindings).map(Some),
        }
    }

    /// `operand?` of the `impl` function `function` of `Try`: the payload of the `Continue` its `branch` gives, or the function returns
    /// the payload of the `Break` (H.10). The variants of `ControlFlow` are `Continue` then `Break`.
    fn exec_try(&mut self, expr: BodyExpressionId, function: DeclarationId, operand: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let receiver = ControlArgument { value: Some(self.fold(operand, bindings)?), function: None };
        let flow = self.apply_function(expr, function, vec![receiver])?;
        let (kind, parts) = self.parts_of(expr, flow, "the result of `Try::branch`")?;
        let payload = parts.first().copied().ok_or(ConstFault::refused(expr, ConstantForm::FormWithNoValueWhereValueIs))?;
        // `Continue` is read from the declaration of the enum `branch` returns, not assumed to come first
        let continues_at = self.continue_position(function).ok_or(ConstFault::refused(expr, ConstantForm::FormWithNoValueWhereValueIs))?;
        match kind {
            CompositeKind::Variant(at) if at == continues_at => Ok(payload),
            _ => {
                self.leaving = Some(payload);
                Err(ConstFault::Leaves { expression: expr, exit: FaultExit::Return })
            }
        }
    }

    /// The position of `Continue` among the variants of the enum the `Try` function `branch` returns.
    fn continue_position(&self, branch: DeclarationId) -> Option<u32> {
        let DeclarationKind::Fn(signature) = &self.design.declaration_data(branch).kind else { return None };
        let CheckedType::Enum(flow) = self.typed_written(signature.return_type?)? else { return None };
        self.design.variant_position(flow.declaration, "Continue")
    }

    /// `expr` as a value, for the forms of `exec` that may have none.
    pub(super) fn exec_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        self.exec(expr, bindings)?.ok_or(ConstFault::refused(expr, ConstantForm::FormWithNoValueWhereValueIs))
    }

    /// `break`, `continue` or `return`, with its value evaluated: the fault the loop or function it
    /// leaves catches.
    fn exit(&mut self, expr: BodyExpressionId, exit: FaultExit, value: Option<BodyExpressionId>, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        self.leaving = match value {
            Some(value) => Some(self.fold(value, bindings)?),
            None => None,
        };
        Err(ConstFault::Leaves { expression: expr, exit })
    }

    /// The statements of a block: the value of the last one when it is an expression without `;`,
    /// else `None`. A `let` binds into the locals, a function value into the function values.
    pub(super) fn exec_block(&mut self, expr: BodyExpressionId, stmts: &[BodyStatementId], bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let mut value = None;
        for stmt in stmts {
            value = None;
            match self.design.statement_node(*stmt).kind.clone() {
                BodyStatementKind::Let { pattern: pat, initial_value: Some(init), else_, .. } => self.exec_let(expr, pat, init, else_.as_ref(), bindings)?,
                // `let x;` (§1.7.5): the checker proves it is assigned before it is read
                BodyStatementKind::Let { initial_value: None, .. } => {}
                BodyStatementKind::Expression { expression: inner, semi } => {
                    let inner_value = self.exec(inner, bindings)?;
                    if !semi {
                        value = inner_value;
                    }
                }
                BodyStatementKind::Empty => {}
                _ => return Err(ConstFault::refused(expr, ConstantForm::StatementInConstExpression)),
            }
        }
        Ok(value)
    }

    /// The value `local` holds after the statements `stmts` run at elaboration over `bindings` (a node chosen by a `let` its body
    /// assigns, §1.4.7). A statement that does not fold (a contribution, a `let` of a probe) runs no further: its `let` binds
    /// nothing and every local it assigns is forgotten, so a later read of one does not fold either. `None` when `local` has no scalar value
    /// then.
    pub(in crate::elaboration) fn local_after(&mut self, at: BodyExpressionId, stmts: &[BodyStatementId], local: DeclarationId, bindings: &Bindings) -> Option<TypeConstant> {
        let outer = std::mem::take(&mut self.locals);
        let outer_functions = self.fn_values.clone();
        for stmt in stmts {
            if self.exec_block(at, &[*stmt], bindings).is_err() {
                self.leaving = None;
                for written in self.written_by(*stmt) {
                    self.locals.remove(&written);
                }
            }
        }
        let value = self.locals.get(&local).copied().filter(|value| self.composite_of(*value).is_none());
        self.locals = outer;
        self.fn_values = outer_functions;
        value
    }

    /// The value of `expr` over `bindings` with locals of its own: what it assigns (`{ s = !s; s }`) is gone once it is folded.
    pub(in crate::elaboration) fn value_in_a_scope_of_its_own(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let outer = std::mem::take(&mut self.locals);
        let value = self.value(expr, bindings);
        self.locals = outer;
        value
    }

    /// The locals the statement `stmt` assigns, anywhere in it.
    fn written_by(&self, stmt: BodyStatementId) -> Vec<DeclarationId> {
        let mut exprs = Vec::new();
        for child in crate::pom::BodyWalk::new(self.design).statement_children(stmt) {
            crate::pom::BodyWalk::new(self.design).descendants_depth_first(child, &mut exprs);
        }
        exprs
            .into_iter()
            .filter_map(|expr| match &self.design.expression_node(expr).kind {
                BodyExpressionKind::Assign { left: lhs, .. } => self.root_local(*lhs),
                _ => None,
            })
            .collect()
    }

    /// The local a place is rooted in: `x` of `x`, `x.f` and `x[i]`.
    fn root_local(&self, place: BodyExpressionId) -> Option<DeclarationId> {
        match &self.design.expression_node(self.peel(place)).kind {
            BodyExpressionKind::Field { expression: expr, .. } | BodyExpressionKind::Index { expression: expr, .. } => self.root_local(*expr),
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(local)) => Some(local),
                _ => None,
            },
            _ => None,
        }
    }

    /// `let pat = init;`, with `else { .. }` when the pattern may not match (§1.7.5, `let .. else`).
    fn exec_let(&mut self, expr: BodyExpressionId, pat: PatternId, init: BodyExpressionId, otherwise: Option<&BlockNode>, bindings: &Bindings) -> Result<(), ConstFault> {
        if let BodyPatternKind::Identifier { binding, sub: None, .. } = self.design.pattern_node(pat).kind
            && let Some(function) = self.function_value(init, bindings)?
        {
            self.fn_values.insert(binding, function);
            return Ok(());
        }
        let value = self.fold(init, bindings)?;
        if self.matches(pat, value, init, bindings)? {
            return Ok(());
        }
        match otherwise {
            Some(block) => {
                // the `else` diverges: its exit is the fault that leaves the enclosing form
                self.exec_block(expr, &block.statements, bindings)?;
                Err(ConstFault::refused(expr, ConstantForm::LetElseWhoseElseDoesNotLeave))
            }
            None => Err(ConstFault::refused(expr, ConstantForm::RefutablePatternInLetWithoutElse)),
        }
    }

    // ---- decisions ---------------------------------------------------------------------------

    /// A condition: a `bool`, or `let pat = e` (which binds when it matches).
    pub(super) fn condition(&mut self, cond: BodyExpressionId, bindings: &Bindings) -> Result<bool, ConstFault> {
        if let BodyExpressionKind::Let { pattern: pat, expression: expr } = self.design.expression_node(cond).kind.clone() {
            let value = self.fold(expr, bindings)?;
            return self.matches(pat, value, expr, bindings);
        }
        let value = self.fold(cond, bindings)?;
        Self::boolean(cond, value)
    }

    /// `if cond { then } else { else_ }`: the arm the condition takes.
    fn exec_if(&mut self, expr: BodyExpressionId, cond: BodyExpressionId, then: &BlockNode, else_: Option<BodyExpressionId>, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        if self.condition(cond, bindings)? {
            return self.exec_block(expr, &then.statements, bindings);
        }
        match else_ {
            Some(otherwise) => self.exec(otherwise, bindings),
            None => Ok(None),
        }
    }

    /// `match scrutinee { arms }`: the first arm whose pattern matches and whose guard holds.
    fn exec_match(&mut self, expr: BodyExpressionId, scrutinee: BodyExpressionId, arms: &[BodyArm], bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let subject = self.fold(scrutinee, bindings)?;
        for arm in arms {
            if !self.matches(arm.pattern, subject, scrutinee, bindings)? {
                continue;
            }
            if let Some(guard) = arm.guard {
                let held = self.fold(guard, bindings)?;
                if !Self::boolean(guard, held)? {
                    continue;
                }
            }
            return self.exec(arm.body, bindings);
        }
        Err(ConstFault::refused(expr, ConstantForm::MatchNoArmOfWhichMatches))
    }

    // ---- loops -------------------------------------------------------------------------------

    /// One run of a loop body: it goes on (also after a `continue`) or it ends with the value of
    /// its `break`.
    fn iterate(&mut self, expr: BodyExpressionId, body: &BlockNode, trips: &mut u64, bindings: &Bindings) -> Result<IterationOutcome, ConstFault> {
        *trips += 1;
        if *trips > TRIPS {
            return Err(ConstFault::Panic { expression: expr, what: "a loop that runs more than 2^24 iterations (§1 rule 11)".to_string() });
        }
        match self.exec_block(expr, &body.statements, bindings) {
            Ok(_) | Err(ConstFault::Leaves { exit: FaultExit::Continue, .. }) => Ok(IterationOutcome::Next),
            Err(ConstFault::Leaves { exit: FaultExit::Break, .. }) => Ok(IterationOutcome::Done(self.leaving.take())),
            Err(fault) => Err(fault),
        }
    }

    /// `while cond { body }` and `while let pat = e { body }`: of no value.
    fn exec_while(&mut self, expr: BodyExpressionId, cond: BodyExpressionId, body: &BlockNode, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let mut trips = 0;
        loop {
            if !self.condition(cond, bindings)? {
                return Ok(None);
            }
            if let IterationOutcome::Done(value) = self.iterate(expr, body, &mut trips, bindings)? {
                return Ok(value);
            }
        }
    }

    /// `loop { body }`: its value is what its `break` carries.
    fn exec_loop(&mut self, expr: BodyExpressionId, body: &BlockNode, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let mut trips = 0;
        loop {
            if let IterationOutcome::Done(value) = self.iterate(expr, body, &mut trips, bindings)? {
                return Ok(value);
            }
        }
    }

    /// `for k in low..high { body }` and `..=`: the variable is the counter of each iteration; of no
    /// value. A `for` over anything but a range of integers is refused by name.
    fn exec_for(&mut self, expr: BodyExpressionId, pat: PatternId, iter: BodyExpressionId, body: &BlockNode, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let iter = self.peel(iter);
        let BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive } = self.design.expression_node(iter).kind else {
            // an array, a named range or an iterator chain: its elements in order (`composite.rs`)
            let sequence = self.fold(iter, bindings)?;
            let elements = self.elements_of(iter, sequence)?;
            let mut trips = 0;
            for element in elements {
                self.matches(pat, element, iter, bindings)?;
                if let IterationOutcome::Done(value) = self.iterate(expr, body, &mut trips, bindings)? {
                    return Ok(value);
                }
            }
            return Ok(None);
        };
        let (TypeConstant::Integer(first), TypeConstant::Integer(last)) = (self.fold(lo, bindings)?, self.fold(hi, bindings)?) else {
            return Err(ConstFault::refused(iter, ConstantForm::ForRangeWhoseBoundsAreNotIntegers));
        };
        let end = if inclusive { last + 1 } else { last };
        let mut trips = 0;
        for value in first..end {
            self.matches(pat, TypeConstant::Integer(value), iter, bindings)?;
            if let IterationOutcome::Done(value) = self.iterate(expr, body, &mut trips, bindings)? {
                return Ok(value);
            }
        }
        Ok(None)
    }

    /// `place = value;` and `place op= value;` over a local: the local takes the value (§1.5.12). A
    /// compound operator reads the local and wraps as the type of the local does.
    fn exec_assign(&mut self, expr: BodyExpressionId, op: Option<crate::pom::BinaryOperator>, lhs: BodyExpressionId, rhs: BodyExpressionId, bindings: &Bindings) -> Result<(), ConstFault> {
        let target = self.peel(lhs);
        if let Some(result) = self.assign_into(expr, target, op, rhs, bindings) {
            return result;
        }
        let BodyExpressionKind::Path(path) = &self.design.expression_node(target).kind else {
            return Err(ConstFault::refused(expr, ConstantForm::AssignmentToSomethingThatIsNotLocal));
        };
        let Some(PomResolution::Declaration(local)) = self.design.path_node(*path).segments.last().map(|s| s.resolution) else {
            return Err(ConstFault::refused(expr, ValueForm::AssignmentToNameThatIsNotLocal));
        };
        let assigned = self.assigned_value(expr, op, target, rhs, bindings)?;
        self.locals.insert(local, assigned);
        Ok(())
    }

    // ---- patterns ----------------------------------------------------------------------------

    /// Whether `value`, the value of `at`, matches `pat`; a match binds the names of the pattern
    /// into the locals.
    pub(super) fn matches(&mut self, pat: PatternId, value: TypeConstant, at: BodyExpressionId, bindings: &Bindings) -> Result<bool, ConstFault> {
        if let Some(result) = self.matches_composite(pat, value, at, bindings) {
            return result;
        }
        let kind = self.design.pattern_node(pat).kind.clone();
        match &kind {
            BodyPatternKind::Wild => Ok(true),
            BodyPatternKind::Identifier { resolution: res, sub, binding, .. } => match self.named_constant(*res) {
                Some((named, own)) => self.scalar_equal(own.as_ref(), value, named).ok_or_else(|| ConstFault::internal(at, "a pattern compared with no type that reads it")),
                None => {
                    if let Some(sub) = sub
                        && !self.matches(*sub, value, at, bindings)?
                    {
                        return Ok(false);
                    }
                    self.locals.insert(*binding, value);
                    Ok(true)
                }
            },
            BodyPatternKind::Literal(lit) => {
                let named = self.fold(*lit, bindings)?;
                self.scalar_equal(self.typed(*lit).as_ref(), value, named).ok_or_else(|| ConstFault::internal(at, "a pattern compared with no type that reads it"))
            }
            BodyPatternKind::Path(path) => match self.named_constant(self.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution)) {
                Some((named, own)) => self.scalar_equal(own.as_ref(), value, named).ok_or_else(|| ConstFault::internal(at, "a pattern compared with no type that reads it")),
                None => Err(ConstFault::refused(at, ConstantForm::PathPatternThatIsNotConstantOr)),
            },
            BodyPatternKind::Or(alternatives) => {
                for alternative in alternatives {
                    if self.matches(*alternative, value, at, bindings)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            BodyPatternKind::Range { low: lo, high: hi, inclusive } => {
                let own = lo.or(*hi).and_then(|bound| self.typed(bound));
                let low = lo.map(|bound| self.fold(bound, bindings)).transpose()?;
                let high = hi.map(|bound| self.fold(bound, bindings)).transpose()?;
                self.in_pattern_range(own.as_ref(), value, (low, high), *inclusive).ok_or_else(|| ConstFault::refused(at, ConstantForm::RangePatternOverValuesThatAreNot))
            }
            _ => Err(ConstFault::refused(at, ConstantForm::PatternInConstExpression)),
        }
    }

    /// The value of a `const` or a unit variant (its tag) a name resolves to, with the `const`'s type; `None` for any other.
    pub(in crate::elaboration) fn named_constant(&mut self, res: PomResolution) -> Option<(TypeConstant, Option<CheckedType>)> {
        let PomResolution::Declaration(decl) = res else { return None };
        match &self.design.declaration_data(decl).kind {
            DeclarationKind::Const(data) => {
                let own = data.value.and_then(|value| self.typed(value));
                Some((self.constant(decl).ok()?, own))
            }
            DeclarationKind::Variant(_) => super::EnumLayout::variant_tag(self.design, decl).map(|tag| (TypeConstant::Integer(tag), None)),
            _ => None,
        }
    }

    /// `expr` without the parentheses around it.
    pub(super) fn peel(&self, mut expr: BodyExpressionId) -> BodyExpressionId {
        while let BodyExpressionKind::Parenthesized(inner) = &self.design.expression_node(expr).kind {
            expr = *inner;
        }
        expr
    }

    // ---- function values ---------------------------------------------------------------------

    /// The function `expr` is when it is one: a closure (capturing the locals as they are now), the
    /// name of a `fn`, or a local that holds a function.
    pub(super) fn fn_value_of(&mut self, expr: BodyExpressionId) -> Option<FnValue> {
        let expr = self.peel(expr);
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Closure { params, body, .. } => Some(FnValue::Closure { params: params.iter().map(|p| p.pattern).collect(), body: *body, captured: self.locals.clone(), functions: self.fn_values.clone() }),
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) => match self.design.declaration_data(decl).kind {
                    DeclarationKind::Fn(_) => Some(FnValue::Named(decl)),
                    DeclarationKind::Binding(_) | DeclarationKind::FnParam(_) => self.fn_values.get(&decl).cloned(),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    /// A call of the function value `function` with `arguments`: a `fn` as any call of it, a
    /// closure with its captured locals and its parameters bound. `return` in a closure returns from
    /// it.
    pub(super) fn apply_value(&mut self, expr: BodyExpressionId, function: FnValue, arguments: Vec<ControlArgument>, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        match function {
            FnValue::Named(decl) => self.apply_function(expr, decl, arguments),
            FnValue::Closure { params, body, captured, functions } => {
                self.enter(expr)?;
                let outer = std::mem::replace(&mut self.locals, captured);
                let outer_functions = std::mem::replace(&mut self.fn_values, functions);
                let bound = self.bind_parameters(expr, &params, arguments, bindings);
                let result = match bound {
                    Ok(()) => crate::stack::Stack::deep(|| self.exec(body, bindings)),
                    Err(fault) => Err(fault),
                };
                self.depth -= 1;
                self.locals = outer;
                self.fn_values = outer_functions;
                self.returned(expr, result)
            }
        }
    }

    /// The parameters of a closure bound to its arguments, a function argument as a function value.
    pub(super) fn bind_parameters(&mut self, expr: BodyExpressionId, params: &[PatternId], arguments: Vec<ControlArgument>, bindings: &Bindings) -> Result<(), ConstFault> {
        for (pat, argument) in params.iter().zip(arguments) {
            match (argument.function, self.design.pattern_node(*pat).kind.clone()) {
                (Some(function), BodyPatternKind::Identifier { binding, sub: None, .. }) => {
                    self.fn_values.insert(binding, function);
                }
                (Some(_), _) => return Err(ConstFault::refused(expr, ConstantForm::FunctionBoundByPatternThatIsNot)),
                (None, _) => {
                    let Some(value) = argument.value else { return Err(ConstFault::refused(expr, ConstantForm::ArgumentWithNeitherValueNorFunction)) };
                    if !self.matches(*pat, value, expr, bindings)? {
                        return Err(ConstFault::refused(expr, ConstantForm::ClosureParameterPatternThatDoesNotMatch));
                    }
                }
            }
        }
        Ok(())
    }

    /// Opens one more nested call: a panic past 1 024 (§1 rule 11).
    pub(super) fn enter(&mut self, expr: BodyExpressionId) -> Result<(), ConstFault> {
        if self.depth >= super::CALL_DEPTH {
            return Err(ConstFault::Panic { expression: expr, what: "a call nested deeper than 1 024 (§1 rule 11)".to_string() });
        }
        self.depth += 1;
        Ok(())
    }

    /// The value a function or closure body gave: what it evaluated to, or what its `return`
    /// carried.
    pub(super) fn returned(&mut self, expr: BodyExpressionId, result: Result<Option<TypeConstant>, ConstFault>) -> Result<TypeConstant, ConstFault> {
        let value = match result {
            Ok(value) => value,
            Err(ConstFault::Leaves { exit: FaultExit::Return, .. }) => self.leaving.take(),
            Err(fault) => return Err(fault),
        };
        value.ok_or(ConstFault::refused(expr, ConstantForm::FunctionBodyWithNoValue))
    }

    /// A call of a function of the reachable set, or of a function a local holds: its body
    /// evaluated over its arguments. Every other callee needs a run.
    pub(super) fn call(&mut self, expr: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        match self.text_reader(expr) {
            Some(parser @ (LanguageItem::ParseTable | LanguageItem::ParseHex)) => return self.parse_array(expr, parser, args, bindings),
            Some(LanguageItem::LogicFunction) => return self.logic_literal(expr, args),
            Some(LanguageItem::TableModel) => return self.table_model_value(expr, args, bindings),
            _ => {}
        }
        // a probe, a probe function's call included, has its value from the run (§14.1)
        if self.design.call_is_probe(expr) {
            return Err(ConstFault::Dynamic { expression: expr, what: "a probe".to_string() });
        }
        // `S::default()`, `T::default()`, `Default::default()` where a type is expected: the default of that type in this instance,
        // its written `impl` first, else built from its parts (`dispatch.rs`)
        if let Some(own) = self.default_read(expr) {
            return self.default_of_type(expr, &own, bindings);
        }
        // `W::f(..)`, `Self::f(..)`, `S::f(..)`: the function of the `impl` the instance chooses, or the trait's default for that
        // `impl`, run under what the dispatch binds, as a trait's constant is read (§3.7.1, §3.7.8)
        if let BodyExpressionKind::Call { callee, .. } = &self.design.expression_node(expr).kind
            && let Some(dispatched) = self.associated_item(*callee)?
        {
            let arguments = self.bound_arguments(expr, args, bindings)?;
            let outer = self.set_substitution(dispatched.substitution);
            let result = self.apply_function(expr, dispatched.item, arguments);
            self.set_substitution(outer);
            return result;
        }
        // `Tr::f(x, ..)` by path: the checker chose the `impl` function for the first argument, the receiver, which runs as the
        // method call `x.f(..)` does, as a body lowers it (§3.7.8)
        if let (Some(Callee::Method(_) | Callee::Bound { .. }), Some((receiver, rest))) = (self.types.callee(expr), args.split_first()) {
            return self.method(expr, *receiver, rest, bindings);
        }
        let function = self.called_function(expr, bindings)?;
        let arguments = self.bound_arguments(expr, args, bindings)?;
        let outer = self.enter_instance(expr);
        let result = self.apply_value(expr, function, arguments, bindings);
        self.leave_instance(outer);
        result
    }

    /// The function the call `expr` calls: a `fn` the checker named, else the function value its callee is (a local, a
    /// closure, a call whose result is a function). A core function and an instance have their value from the run.
    pub(super) fn called_function(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<FnValue, ConstFault> {
        match self.types.callee(expr) {
            Some(Callee::Function(function)) => return Ok(FnValue::Named(function)),
            // a core function of `std/core.msl` has its value from the run (§14)
            Some(Callee::CoreFunction(_)) => return Err(ConstFault::Dynamic { expression: expr, what: "a call that is not a function".to_string() }),
            _ => {}
        }
        let callee = match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Call { callee, .. } => Some(*callee),
            _ => None,
        };
        if let Some(function) = match callee {
            Some(callee) => self.function_value(callee, bindings)?,
            None => None,
        } {
            return Ok(function);
        }
        let what = match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Call { class: crate::pom::CallClass::Instance { .. }, .. } => "the result of an instance",
            _ => "a call that is not a function",
        };
        Err(ConstFault::Dynamic { expression: expr, what: what.to_string() })
    }

    /// Enters the instance the call `expr` of a generic function is: its body is evaluated for the arguments the checker
    /// recorded, read under the instance being evaluated, so its const parameters are values in the body. The
    /// substitution it replaces, for `leave_instance`; `None` for a call of no generic function.
    pub(super) fn enter_instance(&mut self, expr: BodyExpressionId) -> Option<crate::types::Substitution> {
        let instantiation = self.types.instantiation(expr).cloned()?;
        // a type argument can nest as deep as the instantiation chain does (D7): the walk over it has its own stack
        let substitution = crate::stack::Stack::wide(|| self.instantiation_substitution(&instantiation));
        Some(self.set_substitution(substitution))
    }

    /// Leaves the instance `enter_instance` entered, back to the substitution `outer` it replaced.
    pub(super) fn leave_instance(&mut self, outer: Option<crate::types::Substitution>) {
        if let Some(outer) = outer {
            // the substitution of the instance nests as deep as its walk did: it is dropped on a stack of its own too
            let inner = self.set_substitution(outer);
            crate::stack::Stack::wide(move || drop(inner));
        }
    }

    /// The arguments of the call `expr`, one per parameter of its callee in order, from the slots the checker's one binder
    /// recorded (§3.2), or from `written` in their order for a call it bound by position: a function value is
    /// itself, any other argument its value, `Some` of it where the checker read a plain value for an `Option` (§3.2.3), and
    /// a parameter left out is `Omittable::omitted()` of its type (§3.2.2).
    pub(super) fn bound_arguments(&mut self, expr: BodyExpressionId, written: &[BodyExpressionId], bindings: &Bindings) -> Result<Vec<ControlArgument>, ConstFault> {
        let slots: Vec<Option<BodyExpressionId>> = match self.types.binding(expr) {
            Some(slots) => slots.to_vec(),
            None => written.iter().copied().map(Some).collect(),
        };
        let mut arguments = Vec::with_capacity(slots.len());
        for (index, slot) in slots.into_iter().enumerate() {
            arguments.push(match slot {
                // a parameter left out is `Omittable::omitted()` of its type, which the checker named (§3.2.2)
                None => match self.types.omitted(expr, index).map(|omission| omission.item) {
                    Some(omitted) => ControlArgument { value: Some(self.apply_function(expr, omitted, Vec::new())?), function: None },
                    None => return Err(ConstFault::refused(expr, ValueForm::CallWhoseArgumentsTypeCheckerDidNot)),
                },
                Some(arg) => match self.function_value(arg, bindings)? {
                    Some(function) => ControlArgument { value: None, function: Some(function) },
                    None => match self.fold(arg, bindings) {
                        Ok(value) => {
                            let value = if self.types.implicit_some(arg) { self.make(CompositeKind::Option, vec![value]) } else { value };
                            ControlArgument { value: Some(value), function: None }
                        }
                        // a composite that holds a function value (`Y { g: |a| a * 2.0 }`) has no constant: the parameter has no
                        // value, and a read of it is refused where the body reads it. Its other parts still run, so a panic or a
                        // refusal of one of them is the argument's own and passes through
                        Err(fault) if self.is_function_without_constant(&fault) && self.typed(arg).is_some_and(|ty| self.holds_function_value(&ty)) => {
                            self.run_function_holding_argument(arg, bindings)?;
                            ControlArgument { value: None, function: None }
                        }
                        Err(fault) => return Err(fault),
                    },
                },
            });
        }
        Ok(arguments)
    }

    /// Runs the argument `arg`, which holds a function value, for the faults of its parts: each function value it holds stands in
    /// for itself, so only a fault of another part, or of the function's own run up to its value, is left.
    fn run_function_holding_argument(&mut self, arg: BodyExpressionId, bindings: &Bindings) -> Result<(), ConstFault> {
        let outer = std::mem::replace(&mut self.function_parts_standing_in, true);
        let weighed = self.fold(arg, bindings);
        self.function_parts_standing_in = outer;
        weighed.map(|_| ())
    }

    /// Whether `fault` is the refusal of a function value itself, which has no constant: a refusal whose expression has a
    /// function type. A panic, or a refusal of any other expression, is not.
    fn is_function_without_constant(&self, fault: &ConstFault) -> bool {
        match fault {
            ConstFault::Refused { expression, .. } => matches!(self.types.value_type(*expression), Some(CheckedType::Fn(..))),
            _ => false,
        }
    }

    /// Whether a value of `ty` holds a function value: a function type, or a struct, an enum, a tuple or an array with one in a
    /// part.
    fn holds_function_value(&self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Fn(..) => true,
            CheckedType::Tuple(items) => items.iter().any(|item| self.holds_function_value(item)),
            CheckedType::Array(element, _) => self.holds_function_value(element),
            CheckedType::Struct(nominal) => self.types.instance_fields(nominal.declaration, nominal).iter().any(|field| self.holds_function_value(&field.value_type)),
            CheckedType::Enum(nominal) => self.variants_of(nominal.declaration).into_iter().any(|variant| self.types.instance_fields(variant, nominal).iter().any(|field| self.holds_function_value(&field.value_type))),
            _ => false,
        }
    }

    /// The body of the function `function` evaluated for `arguments`; a function reads no param of
    /// the caller.
    pub(super) fn apply_function(&mut self, expr: BodyExpressionId, function: DeclarationId, arguments: Vec<ControlArgument>) -> Result<TypeConstant, ConstFault> {
        let data = self.design.declaration_data(function);
        let DeclarationKind::Fn(f) = &data.kind else {
            return Err(ConstFault::refused(expr, ConstantForm::CallOfNameThatIsNotFunction));
        };
        let Some(body) = &f.body else {
            // the `encode` and the `decode` of a derived or a built-in layout move levels (§2 rule 8, `levels.rs`)
            if let Some(levels) = self.engine_repr_call(expr, function, &arguments) {
                return levels;
            }
            return Err(ConstFault::refused(expr, ValueForm::LoweredFunctionWithoutBody));
        };
        self.enter(expr)?;
        let (frame, functions) = self.function_frame(function, arguments);
        let outer = std::mem::replace(&mut self.locals, frame);
        let outer_functions = std::mem::replace(&mut self.fn_values, functions);
        let result = crate::stack::Stack::deep(|| self.exec_block(expr, &body.statements, &Bindings::new()));
        self.depth -= 1;
        self.locals = outer;
        self.fn_values = outer_functions;
        self.returned(expr, result)
    }

    /// The locals a call of the function `function` starts with: each parameter bound to its argument, a value or a function.
    pub(super) fn function_frame(&self, function: DeclarationId, arguments: Vec<ControlArgument>) -> (BTreeMap<DeclarationId, TypeConstant>, BTreeMap<DeclarationId, FnValue>) {
        let data = self.design.declaration_data(function);
        let params = data.children.iter().copied().filter(|c| matches!(self.design.declaration_data(*c).kind, DeclarationKind::FnParam(_)));
        let (mut frame, mut functions) = (BTreeMap::new(), BTreeMap::new());
        for (param, argument) in params.zip(arguments) {
            if let Some(value) = argument.value {
                frame.insert(param, value);
            }
            if let Some(function) = argument.function {
                functions.insert(param, function);
            }
        }
        (frame, functions)
    }

    /// What the parameters of the item of `instantiation` are replaced by: each argument under the substitution of the
    /// instance being evaluated, a const expression folded to its value.
    pub(super) fn instantiation_substitution(&self, instantiation: &crate::types::Instantiation) -> crate::types::Substitution {
        let arguments: Vec<GenericValue> = instantiation
            .arguments
            .iter()
            .map(|argument| match self.substitution.apply_value(argument) {
                GenericValue::Const(ConstTerm::Expression(expr)) => self.integer(expr).and_then(|count| i128::try_from(count).ok()).map_or(GenericValue::Const(ConstTerm::Expression(expr)), |count| GenericValue::Const(ConstTerm::Value(count))),
                other => other,
            })
            .collect();
        crate::types::Substitution::of(&crate::types::GenericSignature::of(self.design, instantiation.item), &arguments)
    }
}

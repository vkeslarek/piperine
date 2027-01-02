//! [`RootReads`]: the block of a body narrowed to what the roots of one function read, by part, before its tangents
//! are written (the writer of the derivatives, step 2). It is the rule the printer has for the generic block
//! (`piperine-transpile`, `print/analog/unread_parts.rs`, design 6.7) as a pass over statements:
//!
//! * a `let` whose local nothing reads, that does nothing but bind and cannot fault, leaves, with what only it read;
//! * so does an assignment to such a local that cannot fault and whose value only computes (it writes no other local
//!   and makes no record): a local that only its own assignments read is read by nothing;
//! * a tuple `let` whose parts past the first nothing reads binds its first part, when the other parts cannot fault: an
//!   `if` of pairs is an `if` of values, and a call of a tangent function whose tangent nothing reads is the call of the
//!   function it is the tangent of, which faults as it did.
//!
//! What stays is the statement of the block, so no value moves. A `ddx` that no root reads is left out here, and no
//! tangent of its tangent is written. An assignment that stays for the fault it can raise, to a local no value of the
//! block reads, is noted: its value is written and no tangent of it.
//!
//! Only what depends on a read a partial is taken against is touched: a value that does not has no tangent to leave out, and
//! the values the params alone give are read by their expression from the block of prepared values.

use std::collections::{BTreeMap, BTreeSet};

use crate::FaultFree;
use crate::build::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{BinaryOp, DispatchArm, Expression, Local, Place, Statement, ValueType};

/// What the code reads of one local.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct PartsRead {
    /// Whether it is read whole.
    whole: bool,
    /// Whether a part past the first is read.
    past_first: bool,
}

/// The narrowing of one block: what [`RootReads::find`] found the roots to read, then the block written without the
/// rest ([`RootReads::statements`], [`RootReads::expression`]).
pub(super) struct RootReads {
    /// The locals of the block; a narrowed one holds the type of its first part.
    pub(super) locals: Vec<Local>,
    /// Whether the function reads the contributions: not the function of the readouts.
    contributions: bool,
    /// The locals a statement assigns, or bound more than once: none narrows.
    fixed: BTreeSet<u32>,
    /// What is read of each local read at all.
    read: BTreeMap<u32, PartsRead>,
    /// The locals a value reads by name, apart from those only a kept assignment needs bound.
    named_by_a_value: BTreeSet<u32>,
    /// The assignments that stay for their value alone, as written in the narrowed block.
    values_only: BTreeSet<StatementId>,
    /// The statements left out.
    left_out: BTreeSet<StatementId>,
    /// The locals bound to the first part of their tuple.
    narrowed: BTreeSet<u32>,
    /// The locals that hold a value that depends on a read a partial is taken against.
    moving: BTreeSet<u32>,
    /// Whether each expression met depends on such a read.
    moves: BTreeMap<ExpressionId, bool>,
    /// The expressions already searched for reads.
    searched: BTreeSet<ExpressionId>,
    /// What was found to raise no fault.
    free: FaultFree,
    /// What stands for each expression already written.
    written: BTreeMap<ExpressionId, ExpressionId>,
}

impl RootReads {
    /// Finds what the block `statements`, over `locals`, then `observation`, reads for `roots`; `contributions` says
    /// whether the function reads the contributions of the block.
    pub(super) fn find(builder: &IrBuilder, locals: Vec<Local>, statements: &[StatementId], observation: &[StatementId], roots: &[ExpressionId], contributions: bool) -> Self {
        let fixed = Self::fixed_locals(builder, statements.iter().chain(observation).copied().collect());
        let mut narrowing = RootReads { locals, contributions, fixed, read: BTreeMap::new(), named_by_a_value: BTreeSet::new(), values_only: BTreeSet::new(), left_out: BTreeSet::new(), narrowed: BTreeSet::new(), moving: BTreeSet::new(), moves: BTreeMap::new(), searched: BTreeSet::new(), free: FaultFree::default(), written: BTreeMap::new() };
        narrowing.find_moving(builder, statements.iter().chain(observation).copied().collect());
        narrowing.find_read(builder, statements, observation, roots);
        narrowing
    }

    /// Finds what is read, and what leaves: walks the block until a walk finds no local read that the walk before did not.
    /// What is read only grows, so a local an assignment inside a loop, or before an earlier one, reads is found, and a
    /// local that only its own assignments read never is.
    fn find_read(&mut self, builder: &IrBuilder, statements: &[StatementId], observation: &[StatementId], roots: &[ExpressionId]) {
        loop {
            let before = (self.read.clone(), self.named_by_a_value.len());
            self.searched.clear();
            self.left_out.clear();
            self.narrowed.clear();
            // the roots first: what one read after the block reads is read whatever the statements do
            for root in roots {
                self.search(builder, *root);
            }
            // backwards: each `let` is met after every statement that reads its local, but for those a loop reads again
            for statement in observation.iter().rev().chain(statements.iter().rev()) {
                self.search_statement(builder, *statement);
            }
            if (&self.read, self.named_by_a_value.len()) == (&before.0, before.1) {
                return;
            }
        }
    }

    /// The locals assigned in `statements` or bound by more than one `let`.
    fn fixed_locals(builder: &IrBuilder, mut statements: Vec<StatementId>) -> BTreeSet<u32> {
        let mut fixed = BTreeSet::new();
        let mut bound = BTreeSet::new();
        let mut expressions: Vec<ExpressionId> = Vec::new();
        let mut met = BTreeSet::new();
        loop {
            if let Some(statement) = statements.pop().and_then(|id| builder.statement_kind(id)) {
                match statement {
                    Statement::Let { local, .. } => {
                        if !bound.insert(*local) {
                            fixed.insert(*local);
                        }
                    }
                    Statement::Assign { place, .. } => {
                        fixed.insert(place.local);
                    }
                    _ => {}
                }
                expressions.extend(statement.operands());
            } else if let Some(at) = expressions.pop() {
                if !met.insert(at) {
                    continue;
                }
                let Some(kind) = builder.expression_kind(at) else { continue };
                statements.extend_from_slice(kind.statements());
                expressions.extend(kind.operands());
            } else {
                return fixed;
            }
        }
    }

    /// Finds the locals of `statements` that hold a value that depends on a read, one round for each step a dependence takes
    /// against the order of the statements.
    fn find_moving(&mut self, builder: &IrBuilder, statements: Vec<StatementId>) {
        let mut writes: Vec<(u32, ExpressionId)> = Vec::new();
        let mut open = statements;
        let mut expressions: Vec<ExpressionId> = Vec::new();
        let mut met = BTreeSet::new();
        loop {
            if let Some(statement) = open.pop().and_then(|id| builder.statement_kind(id)) {
                match statement {
                    Statement::Let { local, initial_value } => writes.push((*local, *initial_value)),
                    Statement::Assign { place, value, .. } => writes.push((place.local, *value)),
                    _ => {}
                }
                expressions.extend(statement.operands());
            } else if let Some(at) = expressions.pop() {
                if !met.insert(at) {
                    continue;
                }
                let Some(kind) = builder.expression_kind(at) else { continue };
                open.extend_from_slice(kind.statements());
                expressions.extend(kind.operands());
            } else {
                break;
            }
        }
        loop {
            let before = self.moving.len();
            self.moves.clear();
            for (local, value) in &writes {
                if self.depends(builder, *value) {
                    self.moving.insert(*local);
                }
            }
            if self.moving.len() == before {
                break;
            }
        }
        self.moves.clear();
    }

    /// Whether `expression`, or what runs under it, depends on a read a partial is taken against.
    fn depends(&mut self, builder: &IrBuilder, expression: ExpressionId) -> bool {
        if let Some(found) = self.moves.get(&expression) {
            return *found;
        }
        let found = match builder.expression_kind(expression) {
            None => false,
            Some(Expression::Probe { .. } | Expression::Flow { .. } | Expression::History(_) | Expression::Limit { .. } | Expression::Stimulus { .. } | Expression::Noise(_)) => true,
            Some(Expression::Local(local)) => self.moving.contains(local),
            Some(kind) => {
                let mut operands = kind.operands();
                for statement in kind.statements() {
                    if let Some(statement) = builder.statement_kind(*statement) {
                        operands.extend(statement.operands());
                    }
                }
                // every operand is visited, so that each has its entry
                operands.into_iter().fold(false, |found, operand| self.depends(builder, operand) || found)
            }
        };
        self.moves.insert(expression, found);
        found
    }

    /// Notes what `statement` reads, or that it is left out.
    fn search_statement(&mut self, builder: &IrBuilder, statement: StatementId) {
        let Some(data) = builder.statement_kind(statement) else { return };
        match data {
            Statement::Contribute { addends, .. } if !self.contributions && addends.iter().any(|addend| self.depends(builder, addend.value)) => {
                self.left_out.insert(statement);
                return;
            }
            Statement::Let { local, initial_value } => {
                let (local, value) = (*local, *initial_value);
                if self.may_leave(builder, local, value) {
                    self.left_out.insert(statement);
                } else if !self.depends(builder, value) {
                    self.search(builder, value);
                } else if self.may_narrow(builder, local, value) {
                    self.narrowed.insert(local);
                    self.search_first_part(builder, value);
                } else {
                    self.search(builder, value);
                }
                return;
            }
            Statement::Assign { place, operator, value } => {
                if self.unread(place.local) && self.only_writes(builder, place, *operator, *value) {
                    self.left_out.insert(statement);
                    return;
                }
                // a write that stays needs the local bound, and may read what it held
                let held = self.read.entry(place.local).or_default();
                held.whole = true;
            }
            _ => {}
        }
        for operand in data.operands().into_iter().rev() {
            self.search(builder, operand);
        }
    }

    /// Notes the reads of `expression`.
    fn search(&mut self, builder: &IrBuilder, expression: ExpressionId) {
        if !self.searched.insert(expression) {
            return;
        }
        let Some(kind) = builder.expression_kind(expression) else { return };
        match kind {
            Expression::Local(local) => {
                self.named_by_a_value.insert(*local);
                self.read.entry(*local).or_default().whole = true;
            }
            Expression::Field { expression: of, index } if matches!(builder.expression_kind(*of), Some(Expression::Local(_))) => {
                if let Some(Expression::Local(local)) = builder.expression_kind(*of) {
                    self.named_by_a_value.insert(*local);
                    self.read.entry(*local).or_default().past_first |= *index > 0;
                }
            }
            _ => {
                for operand in kind.operands().into_iter().rev() {
                    self.search(builder, operand);
                }
                for statement in kind.statements().iter().rev() {
                    self.search_statement(builder, *statement);
                }
            }
        }
    }

    /// Notes the reads of the first part of the tuple `value`, one [`RootReads::has_a_first_part`] accepts.
    fn search_first_part(&mut self, builder: &IrBuilder, value: ExpressionId) {
        // a value that depends on no read is computed whole and its first part taken
        if !self.depends(builder, value) {
            return self.search(builder, value);
        }
        let Some(kind) = builder.expression_kind(value) else { return };
        match kind {
            Expression::Tuple(parts) => {
                if let Some(first) = parts.first() {
                    self.search(builder, *first);
                }
            }
            Expression::Call { function, arguments } => {
                let count = Self::parameters_of_the_original(builder, *function).unwrap_or(arguments.len());
                for argument in arguments.iter().take(count).rev() {
                    self.search(builder, *argument);
                }
            }
            Expression::If { condition, then, otherwise } => {
                self.search_first_part(builder, *otherwise);
                self.search_first_part(builder, *then);
                self.search(builder, *condition);
            }
            Expression::Dispatch { value, arms } => {
                for arm in arms.iter().rev() {
                    self.search_first_part(builder, arm.body);
                }
                self.search(builder, *value);
            }
            Expression::Block { statements, value } => {
                if let Some(value) = value {
                    self.search_first_part(builder, *value);
                }
                for statement in statements.iter().rev() {
                    self.search_statement(builder, *statement);
                }
            }
            _ => self.search(builder, value),
        }
    }

    /// The count of parameters of the function `function` is the tangent of, `None` for one that is no tangent.
    fn parameters_of_the_original(builder: &IrBuilder, function: crate::ids::FunctionId) -> Option<usize> {
        let original = builder.function_data(function)?.tangent_of?;
        Some(builder.function_data(original)?.params.len())
    }

    /// Whether the assignment of `value` to `place` by `operator` does nothing but compute and write: its value only
    /// computes, and the write itself cannot fault, which one of an element chosen at run time, or a compound one, may.
    fn only_writes(&mut self, builder: &IrBuilder, place: &Place, operator: Option<BinaryOp>, value: ExpressionId) -> bool {
        place.index_operands().next().is_none()
            && operator.is_none_or(|operator| builder.expression_type(value).is_some_and(|left| !Expression::operator_can_fault(operator, left)))
            && self.only_computes(builder, value)
    }

    /// Whether the `let` of `local` to `value` may leave when nothing reads it.
    fn may_leave(&mut self, builder: &IrBuilder, local: u32, value: ExpressionId) -> bool {
        self.unread(local) && self.only_computes(builder, value)
    }

    /// Whether `local` holds a value a partial could move with and nothing reads it.
    fn unread(&self, local: u32) -> bool {
        self.moving.contains(&local) && !self.read.contains_key(&local)
    }

    /// Whether `value` does nothing but compute: it binds with `let`s alone, leaves no loop or function, holds no
    /// limiting site, whose value before the limit is a root of the block, and cannot fault.
    fn only_computes(&mut self, builder: &IrBuilder, value: ExpressionId) -> bool {
        let mut open = vec![value];
        let mut met = BTreeSet::new();
        while let Some(at) = open.pop() {
            if !met.insert(at) {
                continue;
            }
            let Some(kind) = builder.expression_kind(at) else { return false };
            if matches!(kind, Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::Limit { .. }) {
                return false;
            }
            open.extend(kind.operands());
            for statement in kind.statements() {
                let Some(Statement::Let { initial_value, .. }) = builder.statement_kind(*statement) else { return false };
                open.push(*initial_value);
            }
        }
        !builder.whole_value_can_fault(&mut self.free, value)
    }

    /// Whether the `let` of `local` to `value` may bind the first part of its tuple alone.
    fn may_narrow(&mut self, builder: &IrBuilder, local: u32, value: ExpressionId) -> bool {
        let read = self.read.get(&local).copied().unwrap_or_default();
        !read.whole
            && !read.past_first
            && !self.fixed.contains(&local)
            && matches!(self.locals.get(local as usize).map(|local| &local.value_type), Some(ValueType::Tuple(_)))
            && self.has_a_first_part(builder, value)
    }

    /// Whether the first part of the tuple `value` can be computed without the others: they cannot fault, and every end
    /// of `value` is written out.
    fn has_a_first_part(&mut self, builder: &IrBuilder, value: ExpressionId) -> bool {
        if !self.depends(builder, value) {
            return true;
        }
        let Some(kind) = builder.expression_kind(value) else { return false };
        match kind {
            Expression::Tuple(parts) => parts.iter().skip(1).all(|part| self.only_computes(builder, *part)),
            Expression::Call { function, arguments } => {
                Self::parameters_of_the_original(builder, *function).is_some_and(|count| arguments.iter().skip(count).all(|argument| self.only_computes(builder, *argument)))
            }
            Expression::If { then, otherwise, .. } => self.has_a_first_part(builder, *then) && self.has_a_first_part(builder, *otherwise),
            Expression::Dispatch { arms, .. } => arms.iter().all(|arm| self.has_a_first_part(builder, arm.body)),
            Expression::Block { value: Some(value), .. } => self.has_a_first_part(builder, *value),
            Expression::Block { value: None, .. } | Expression::Panic { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) => true,
            _ => false,
        }
    }

    /// The type of the first part of `value_type`, `value_type` itself when it is no tuple.
    fn first_part(value_type: &ValueType) -> ValueType {
        match value_type {
            ValueType::Tuple(parts) => parts.first().cloned().unwrap_or_else(|| value_type.clone()),
            other => other.clone(),
        }
    }

    /// The block `statements` without what the roots do not read.
    pub(super) fn statements(&mut self, builder: &mut IrBuilder, statements: &[StatementId]) -> Vec<StatementId> {
        statements.iter().filter_map(|statement| self.statement(builder, *statement)).collect()
    }

    /// The statement that stands for `statement`, `None` when it leaves.
    fn statement(&mut self, builder: &mut IrBuilder, statement: StatementId) -> Option<StatementId> {
        if self.left_out.contains(&statement) {
            return None;
        }
        let Some(mut data) = builder.statement_kind(statement).cloned() else { return Some(statement) };
        if let Statement::Let { local, initial_value } = &data
            && self.narrowed.contains(local)
        {
            let (local, value) = (*local, *initial_value);
            let initial_value = self.first_part_of(builder, value);
            if let Some(held) = self.locals.get_mut(local as usize) {
                held.value_type = Self::first_part(&held.value_type);
            }
            return Some(builder.statement(Statement::Let { local, initial_value }));
        }
        let mut changed = false;
        for operand in data.operands_mut() {
            let written = self.expression(builder, *operand);
            changed |= written != *operand;
            *operand = written;
        }
        let written = if changed { builder.statement(data) } else { statement };
        if let Some(Statement::Assign { place, .. }) = builder.statement_kind(written)
            && self.moving.contains(&place.local)
            && !self.named_by_a_value.contains(&place.local)
        {
            self.values_only.insert(written);
        }
        Some(written)
    }

    /// The assignments of the narrowed block that no tangent follows, once [`RootReads::statements`] wrote it.
    pub(super) fn values_only(&self) -> &BTreeSet<StatementId> {
        &self.values_only
    }

    /// The expression that stands for `expression` in the narrowed block: itself where nothing under it changes.
    pub(super) fn expression(&mut self, builder: &mut IrBuilder, expression: ExpressionId) -> ExpressionId {
        if let Some(written) = self.written.get(&expression) {
            return *written;
        }
        let written = self.rewrite(builder, expression).unwrap_or(expression);
        self.written.insert(expression, written);
        written
    }

    /// The expression written for `expression`, `None` where it stands as it is.
    fn rewrite(&mut self, builder: &mut IrBuilder, expression: ExpressionId) -> Option<ExpressionId> {
        let data = builder.expression_data(expression)?;
        let (kind, value_type, origin) = (data.kind.clone(), data.value_type.clone(), data.origin.clone());
        // a read of the first part of a narrowed local reads the local
        if let Expression::Field { expression: of, index: 0 } = &kind
            && let Some(Expression::Local(local)) = builder.expression_kind(*of)
            && self.narrowed.contains(local)
        {
            let local = *local;
            return Some(builder.expression(Expression::Local(local), value_type, origin));
        }
        let before = kind.operands();
        let operands: Vec<ExpressionId> = before.iter().map(|operand| self.expression(builder, *operand)).collect();
        let held = kind.statements().to_vec();
        let statements = self.statements(builder, &held);
        if operands == before && statements == held {
            return None;
        }
        let kind = kind.with_operands(&operands)?.with_statements(statements);
        Some(builder.expression(kind, value_type, origin))
    }

    /// The first part of the tuple `value`.
    fn first_part_of(&mut self, builder: &mut IrBuilder, value: ExpressionId) -> ExpressionId {
        let Some(data) = builder.expression_data(value) else { return value };
        let (kind, value_type, origin) = (data.kind.clone(), Self::first_part(&data.value_type), data.origin.clone());
        // it keeps its expression, by which the values the params alone give are read
        if !self.depends(builder, value) {
            return builder.expression(Expression::Field { expression: value, index: 0 }, value_type, origin);
        }
        let kind = match kind {
            Expression::Tuple(parts) => return parts.first().map_or(value, |first| self.expression(builder, *first)),
            Expression::Call { function, arguments } => {
                let Some(original) = builder.function_data(function).and_then(|data| data.tangent_of) else { return self.expression(builder, value) };
                let count = Self::parameters_of_the_original(builder, function).unwrap_or(arguments.len());
                let arguments = arguments.iter().take(count).map(|argument| self.expression(builder, *argument)).collect();
                Expression::Call { function: original, arguments }
            }
            Expression::If { condition, then, otherwise } => {
                let condition = self.expression(builder, condition);
                let then = self.first_part_of(builder, then);
                let otherwise = self.first_part_of(builder, otherwise);
                Expression::If { condition, then, otherwise }
            }
            Expression::Dispatch { value, arms } => {
                let value = self.expression(builder, value);
                let arms = arms.iter().map(|arm| DispatchArm { environment: arm.environment.clone(), body: self.first_part_of(builder, arm.body) }).collect();
                Expression::Dispatch { value, arms }
            }
            Expression::Block { statements, value } => {
                let statements = self.statements(builder, &statements);
                let value = value.map(|value| self.first_part_of(builder, value));
                Expression::Block { statements, value }
            }
            // a form that leaves: it gives no value of either type
            other => {
                let operands: Vec<ExpressionId> = other.operands().iter().map(|operand| self.expression(builder, *operand)).collect();
                other.with_operands(&operands).unwrap_or(other)
            }
        };
        builder.expression(kind, value_type, origin)
    }
}

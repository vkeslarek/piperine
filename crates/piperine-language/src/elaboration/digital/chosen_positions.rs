//! A commit of one element of an array inside a value whose index the run chooses, `v[k] <- x` for `v: Bit<[u8; 3]>`
//! (part IV §12.1.7). A commit writes a fixed range of its carrier, so the statement is a commit of each position under the
//! test of the index: only the level the run names is written, so commits to other levels compose with it (§12.1.2), and each
//! level keeps a statement of its own for the transport of its delays (§12.1.4).

use piperine_ir::{BinaryOp, CarrierRole, CommitTarget, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Projection, Statement, StatementId as LoweredStmt, ValueType};

use super::DigitalLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};

/// An index of a path that the run chooses.
struct ChosenIndex {
    /// Its place in the path.
    step: usize,
    /// The index.
    index: LoweredExpr,
    /// The elements of the array it is an index into.
    length: u64,
}

impl DigitalLowering<'_, '_, '_> {
    /// The most commits one written commit may stand for: the product of the lengths its run-time indexes choose among.
    const MOST_CHOSEN_POSITIONS: u64 = 4096;

    /// `false` after the `P0001` at `span` for a commit of `target` of the carrier `carrier` whose run-time indexes choose
    /// among more positions than [`Self::MOST_CHOSEN_POSITIONS`].
    pub(super) fn positions_within_limit(&mut self, scope: &ElaboratorScope, carrier: u32, target: Option<&CommitTarget>, span: Span) -> bool {
        let chosen = target.map(|target| self.chosen_indexes(carrier, &target.path)).unwrap_or_default();
        let positions = chosen.iter().fold(1u64, |positions, chosen| positions.saturating_mul(chosen.length));
        if positions <= Self::MOST_CHOSEN_POSITIONS {
            return true;
        }
        let message = format!("a commit at a run-time index that chooses among {positions} elements of a value: at most {} are supported", Self::MOST_CHOSEN_POSITIONS);
        self.report(scope.values.file, Diagnostic::new("P0001", message, span, "too many elements to choose among").with_help("declare the signal as an array of carriers, `[Bit<T>; N]`"));
        false
    }

    /// The statement of `commit`: itself, or, when the run chooses an index of its path, a block that evaluates the value, the
    /// delay, the element and each such index once and commits the position they name. An index past its array panics (`E0105`).
    pub(super) fn commit_at_positions(&mut self, scope: &mut ElaboratorScope, (carrier, value, after): (u32, LoweredExpr, Option<LoweredExpr>), target: Option<CommitTarget>, origin: &IrOrigin) -> LoweredStmt {
        let chosen = target.as_ref().map(|target| self.chosen_indexes(carrier, &target.path)).unwrap_or_default();
        let Some(mut target) = target.clone().filter(|_| !chosen.is_empty()) else {
            return self.statement(Statement::Commit { carrier, value, after, target });
        };
        let mut statements = Vec::new();
        target.element = target.element.map(|element| match self.is_constant_index(element) {
            true => element,
            false => self.held(scope, &mut statements, "commit.element", element, origin),
        });
        let positions: Vec<ChosenIndex> = chosen
            .into_iter()
            .map(|chosen| {
                let checked = self.checked_position(chosen.index, chosen.length, origin);
                ChosenIndex { index: self.held(scope, &mut statements, "commit.position", checked, origin), ..chosen }
            })
            .collect();
        let value = self.held(scope, &mut statements, "commit.value", value, origin);
        let after = after.map(|after| self.held(scope, &mut statements, "commit.delay", after, origin));
        statements.extend(self.commits_of_positions((carrier, value, after), &target, &positions, origin));
        let block = self.emit(Expression::Block { statements, value: None }, ValueType::Unit, origin.clone());
        self.statement(Statement::Expression(block))
    }

    /// One `if` for each position of the first index of `chosen`, around the commits of the others; the commit of `target`
    /// when none is left. The `if`s follow one another: at most one holds.
    fn commits_of_positions(&mut self, operands: (u32, LoweredExpr, Option<LoweredExpr>), target: &CommitTarget, chosen: &[ChosenIndex], origin: &IrOrigin) -> Vec<LoweredStmt> {
        let Some((first, rest)) = chosen.split_first() else {
            let (carrier, value, after) = operands;
            return vec![self.statement(Statement::Commit { carrier, value, after, target: Some(target.clone()) })];
        };
        (0..first.length)
            .map(|at| {
                let mut named = target.clone();
                named.path[first.step] = Projection::Index(self.wide_integer(at, origin));
                let statements = self.commits_of_positions(operands, &named, rest, origin);
                let condition = self.is_position(first.index, at, origin);
                let then = self.emit(Expression::Block { statements, value: None }, ValueType::Unit, origin.clone());
                let otherwise = self.emit(Expression::Block { statements: Vec::new(), value: None }, ValueType::Unit, origin.clone());
                let branch = self.emit(Expression::If { condition, then, otherwise }, ValueType::Unit, origin.clone());
                self.statement(Statement::Expression(branch))
            })
            .collect()
    }

    /// A new local named `name` holding `value`, its `let` appended to `out`: the read of it.
    fn held(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, name: &str, value: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        let local = scope.values.locals.len() as u32;
        let ty = self.type_of(value);
        scope.values.locals.push(Local { name: name.to_string(), value_type: ty.clone(), mutable: false });
        out.push(self.statement(Statement::Let { local, initial_value: value }));
        self.emit(Expression::Local(local), ty, origin.clone())
    }

    /// `value` as an unsigned integer of 64 bits.
    fn wide_integer(&mut self, value: u64, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Integer(i128::from(value)), ValueType::UnsignedInteger(64), origin.clone())
    }

    /// `index` as one of the positions `0..count`: an index past them panics as a read of an array does (`E0105`).
    fn checked_position(&mut self, index: LoweredExpr, count: u64, origin: &IrOrigin) -> LoweredExpr {
        let wide = ValueType::UnsignedInteger(64);
        let positions: Vec<LoweredExpr> = (0..count).map(|at| self.wide_integer(at, origin)).collect();
        let array = self.emit(Expression::Array(positions), ValueType::Array(Box::new(wide.clone()), count), origin.clone());
        self.emit(Expression::Index { expression: array, index }, wide, origin.clone())
    }

    /// Whether the position `index` is `at`.
    fn is_position(&mut self, index: LoweredExpr, at: u64, origin: &IrOrigin) -> LoweredExpr {
        let at = self.wide_integer(at, origin);
        self.emit(Expression::Binary { operator: BinaryOp::Eq, left: index, right: at }, ValueType::Bool, origin.clone())
    }

    /// Whether `index` is written as a number.
    fn is_constant_index(&self, index: LoweredExpr) -> bool {
        matches!(self.state.builder.expression_kind(index), Some(Expression::Integer(_)))
    }

    /// The indexes of `path` into the value of the carrier `carrier` that are not numbers, each with the length of its array.
    fn chosen_indexes(&self, carrier: u32, path: &[Projection]) -> Vec<ChosenIndex> {
        let carried = &self.state.digital.structure.carriers[carrier as usize];
        let mut ty = match &carried.role {
            CarrierRole::Resolved { driven: Some(driven), .. } => driven.clone(),
            _ => carried.value_type.clone(),
        };
        let mut chosen = Vec::new();
        for (step, projection) in path.iter().enumerate() {
            let below = match (projection, ty) {
                (Projection::Index(index), ValueType::Array(element, length)) => {
                    if !self.is_constant_index(*index) {
                        chosen.push(ChosenIndex { step, index: *index, length });
                    }
                    Some(*element)
                }
                (Projection::Field(field), ValueType::Tuple(parts)) => parts.get(*field as usize).cloned(),
                (Projection::Field(field), ValueType::Struct(id)) => self.state.values.type_arena.field_types(id).get(*field as usize).cloned(),
                _ => None,
            };
            // a path that does not fit its carrier is `path_into`'s to report
            let Some(below) = below else { break };
            ty = below;
        }
        chosen
    }
}

//! [`NamedValues`]: a module-body `let` read more than once by the function being lowered is bound once in that
//! function (spec A14 of `front-end-scaling`, design §12.2). §8.2: wherever the name is read, the expression is
//! evaluated there; within one evaluation of a function every read sees the same params, probes and carriers, so one
//! evaluation gives every read its value. The expression is lowered once, at its first read, into a local of the
//! function, bound by a `let` at the top of the function immediately before the statement that holds the first read;
//! every later read reads the local. A `let` the function reads once is lowered in place, as before. An expression
//! that can fault, holds a site (`ddt`, `delay`, `limit`, a noise source, a stimulus), reads a continuous value or
//! needs a statement of its own is lowered at each read, as before, so it is evaluated exactly where a read is
//! (FS-P7 AC 10). The POM is read, never written: the table is the elaborator's, for the function being lowered.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Statement, StatementId as LoweredStmt, ValueMethod, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::ValueLowering;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, DeclarationId, DeclarationKind, PomResolution};

/// The body `let`s of the function being lowered and the locals that hold the ones it binds.
#[derive(Default)]
pub(in crate::elaboration) struct NamedValues {
    /// Whether the function being lowered binds: its block is the one [`NamedValues::of_function`] counted.
    active: bool,
    /// How many times the function reads each body `let`, counted on the source before lowering: a read under a loop
    /// or in a closure counts twice, a `let` read by a `let` it lowers counts once for that `let`.
    reads: BTreeMap<DeclarationId, u32>,
    /// How deep the blocks being lowered nest; the function's own block is depth 1.
    depth: u32,
    /// The local that holds each bound `let`.
    bound: BTreeMap<DeclarationId, u32>,
    /// The `let`s lowered at each read for good: their expression could not be bound.
    in_place: BTreeSet<DeclarationId>,
    /// The `let` statements of the bindings made while the current top-level statement was lowered, placed before it.
    pending: Vec<LoweredStmt>,
}

impl NamedValues {
    /// The table of a function whose block reads each body `let` as often as `reads` says.
    pub(in crate::elaboration) fn of_function(reads: BTreeMap<DeclarationId, u32>) -> NamedValues {
        NamedValues { active: true, reads, ..NamedValues::default() }
    }

    /// Enters a block; gives whether it is the function's own block.
    pub(in crate::elaboration) fn enter(&mut self) -> bool {
        self.depth += 1;
        self.active && self.depth == 1
    }

    /// Leaves a block.
    pub(in crate::elaboration) fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// The `let` statements to place before the top-level statement just lowered.
    pub(in crate::elaboration) fn take_pending(&mut self) -> Vec<LoweredStmt> {
        std::mem::take(&mut self.pending)
    }

    /// Every body `let` bound so far, with the local that holds it.
    pub(in crate::elaboration) fn bound_lets(&self) -> &BTreeMap<DeclarationId, u32> {
        &self.bound
    }

    /// The local that holds `binding`, when it was bound.
    fn bound(&self, binding: DeclarationId) -> Option<u32> {
        self.bound.get(&binding).copied()
    }

    /// Whether a first read of `binding` should bind it: the function binds, reads it twice or more, and has not given
    /// up on it.
    fn binds(&self, binding: DeclarationId) -> bool {
        self.active && self.depth >= 1 && self.reads.get(&binding).is_some_and(|count| *count >= 2) && !self.in_place.contains(&binding)
    }
}

/// The count of the reads of the body `let`s in a function's block, on the source.
struct ReadCount<'v, 'e, 'd, 't> {
    /// The lowering that asks: its design and its body `let`s.
    lowering: &'v ValueLowering<'e, 'd, 't>,
    /// The reads counted so far.
    reads: BTreeMap<DeclarationId, u32>,
}

impl ReadCount<'_, '_, '_, '_> {
    /// Counts the reads of `expr` and below it, each `weight` times.
    fn expression(&mut self, expr: BodyExpressionId, weight: u32) {
        crate::stack::Stack::deep(|| {
            let kind = &self.lowering.state.design.expression_node(expr).kind;
            if let BodyExpressionKind::Path(path) = kind
                && let Some(PomResolution::Declaration(decl)) = self.lowering.state.design.path_node(*path).segments.last().map(|s| s.resolution)
                && let Some(value) = self.lowering.plain_let_value(decl)
            {
                let count = self.reads.entry(decl).or_insert(0);
                let first = *count == 0;
                *count += weight;
                // the value is lowered once however often it is read: at its binding or at its one read
                if first {
                    self.expression(value, 1);
                }
                return;
            }
            // a loop or a closure lowers its body more than once, or elsewhere: a read there counts as two
            let inner = match kind {
                BodyExpressionKind::Loop { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::For { .. } | BodyExpressionKind::Closure { .. } => 2,
                _ => weight,
            };
            for child in crate::pom::BodyWalk::new(self.lowering.state.design).expression_children(kind) {
                self.expression(child, inner);
            }
        })
    }
}

impl ValueLowering<'_, '_, '_> {
    /// The reads of each body `let` in the block `stmts` of a function, counted on the source.
    pub(in crate::elaboration) fn count_named_reads(&self, stmts: &[BodyStatementId]) -> BTreeMap<DeclarationId, u32> {
        let mut count = ReadCount { lowering: self, reads: BTreeMap::new() };
        let walk = crate::pom::BodyWalk::new(self.state.design);
        for stmt in stmts {
            for expr in walk.statement_children(*stmt) {
                count.expression(expr, 1);
            }
        }
        count.reads
    }

    /// The value of `binding` when it is a module-body `let` that holds a value: not one written in generation, not the
    /// result of a placement.
    fn plain_let_value(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        let value = self.body_let_value(binding)?;
        let parent = self.state.design.declaration_data(binding).parent;
        if parent.is_some_and(|item| self.state.structure.generated.of(item).is_some()) {
            return None;
        }
        let peeled = self.peel_parentheses(value);
        let placement = matches!(self.state.design.expression_node(peeled).kind, BodyExpressionKind::Call { .. })
            && self.placed_module(peeled, self.state.constants.frame_params()).is_some_and(|module| matches!(&self.state.design.declaration_data(module).kind, DeclarationKind::Module(data) if data.return_type.is_some()));
        (!placement).then_some(value)
    }

    /// A read of the module-body `let` `binding`, whose expression is `value`: the local that holds it when the function
    /// bound it, else the expression lowered here, bound when this is the first of two reads or more.
    pub(in crate::elaboration) fn lower_named_value(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, value: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        // a standalone scope (a `ddt` state, a drive) and a closure read no local of the function: in place, as before
        let in_function = !scope.digital.no_locals && scope.analog.nesting == 0 && scope.values.frame == 0;
        if in_function && let Some(local) = scope.values.named.bound(binding) {
            let ty = scope.values.locals[local as usize].value_type.clone();
            return Some(self.emit(Expression::Local(local), ty, origin));
        }
        if !in_function && scope.values.shared_lets.is_some() {
            return self.shared_body_let(scope, binding, value);
        }
        if !in_function || !scope.values.named.binds(binding) {
            return self.lowered_body_let(scope, value);
        }
        let outer = std::mem::take(&mut scope.values.pending);
        let lowered = self.lowered_body_let(scope, value);
        let temporaries = std::mem::replace(&mut scope.values.pending, outer);
        let lowered = lowered?;
        let bound: BTreeSet<u32> = scope.values.named.bound.values().copied().collect();
        if !temporaries.is_empty() || self.continuous(lowered) || !self.evaluates_anywhere(lowered, &bound) {
            scope.values.pending.extend(temporaries);
            scope.values.named.in_place.insert(binding);
            return Some(lowered);
        }
        let ty = self.type_of(lowered);
        let name = self.state.design.declaration_data(binding).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name, value_type: ty.clone(), mutable: false });
        scope.values.local_initializers.insert(local, lowered);
        let statement = self.statement(Statement::Let { local, initial_value: lowered });
        let named = &mut scope.values.named;
        named.pending.push(statement);
        named.bound.insert(binding, local);
        Some(self.emit(Expression::Local(local), ty, origin))
    }

    /// A read of the body `let` `binding` while the operating-point variables of a body are lowered: the expression an
    /// earlier variable lowered for it, else the value lowered here and kept for the next, when it needed no statement and
    /// no local of its own (one that did is lowered again at each read, as before).
    fn shared_body_let(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, value: BodyExpressionId) -> Option<LoweredExpr> {
        if let Some(lowered) = scope.values.shared_lets.as_ref().and_then(|shared| shared.get(&binding).copied()) {
            return Some(lowered);
        }
        let (pending, locals) = (scope.values.pending.len(), scope.values.locals.len());
        let lowered = self.lowered_body_let(scope, value)?;
        if scope.values.pending.len() == pending && scope.values.locals.len() == locals
            && let Some(shared) = scope.values.shared_lets.as_mut()
        {
            shared.insert(binding, lowered);
        }
        Some(lowered)
    }

    /// The value of a body `let` lowered where it is read. A `let` read by a `let` lowers one inside the other, as deep as
    /// the chain is long: each step runs on a stack that grows.
    fn lowered_body_let(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId) -> Option<LoweredExpr> {
        crate::stack::Stack::wide(|| self.structure().lower_body_let(scope, value))
    }

    /// Whether the lowered `expr` may be evaluated where none of its reads is: it raises no fault, holds no site and no
    /// statement, and reads no local but the bound ones (`bound`). A form not named here is taken to fault.
    fn evaluates_anywhere(&self, expr: LoweredExpr, bound: &BTreeSet<u32>) -> bool {
        crate::stack::Stack::deep(|| {
            let Some(kind) = self.state.builder.expression_kind(expr) else { return false };
            let own = match kind {
                Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Param(_) | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) => true,
                Expression::Probe { .. } | Expression::Environment(_) | Expression::Carrier(_) | Expression::Flow { .. } | Expression::Default(_) => true,
                Expression::Local(local) => bound.contains(local),
                Expression::Unary { .. } | Expression::If { .. } | Expression::Math { .. } | Expression::Same { .. } | Expression::Tuple(_) | Expression::Array(_) => true,
                Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::IsVariant { .. } | Expression::OptionPack { .. } | Expression::OptionPart { .. } | Expression::Length(_) => true,
                Expression::Block { statements, .. } => statements.is_empty(),
                Expression::Cast { .. } => self.type_of(expr) == ValueType::F64,
                Expression::Binary { operator, left, .. } => !matches!(operator, BinaryOp::Div | BinaryOp::Rem | BinaryOp::Shl | BinaryOp::Shr) || self.type_of(*left) == ValueType::F64,
                Expression::Method { method, .. } => Self::method_evaluates_anywhere(*method),
                _ => false,
            };
            own && kind.operands().into_iter().all(|operand| self.evaluates_anywhere(operand, bound))
        })
    }

    /// Whether a method raises no fault for any receiver: a real's or an integer's that wraps or saturates. `clamp`
    /// (crossed bounds), `rem_euclid` and `div_euclid` (by zero), `pow` and an integer's `abs` are taken to fault, as is any other.
    fn method_evaluates_anywhere(method: ValueMethod) -> bool {
        matches!(
            method,
            ValueMethod::Min | ValueMethod::Max | ValueMethod::Floor | ValueMethod::Ceil | ValueMethod::Round | ValueMethod::Trunc | ValueMethod::Fract | ValueMethod::Signum | ValueMethod::Sin | ValueMethod::Cos | ValueMethod::Tan | ValueMethod::Asin | ValueMethod::Acos | ValueMethod::Atan | ValueMethod::Sinh | ValueMethod::Cosh | ValueMethod::Tanh | ValueMethod::Powf | ValueMethod::Powi | ValueMethod::Hypot | ValueMethod::IsNan | ValueMethod::IsFinite | ValueMethod::IsInfinite | ValueMethod::SaturatingAdd | ValueMethod::SaturatingSub | ValueMethod::SaturatingMul | ValueMethod::AddOverflows | ValueMethod::SubOverflows | ValueMethod::MulOverflows | ValueMethod::AbsDiff | ValueMethod::WrappingAdd | ValueMethod::WrappingSub | ValueMethod::WrappingMul | ValueMethod::LeadingZeros | ValueMethod::TrailingZeros | ValueMethod::CountOnes | ValueMethod::RotateLeft | ValueMethod::RotateRight | ValueMethod::Copysign | ValueMethod::MulAdd | ValueMethod::ToDegrees | ValueMethod::ToRadians | ValueMethod::Cbrt | ValueMethod::ExpM1 | ValueMethod::Ln1p
        )
    }
}

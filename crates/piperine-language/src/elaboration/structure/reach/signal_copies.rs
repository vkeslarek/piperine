//! The value a module contributes to a signal, computed again (part IV §14.2.3): what a derivative through the signal reads where the
//! contribution itself cannot be read (`analog/signal_values.rs`).
//!
//! The copy is the part of the module's `analog` block the contribution depends on (`analog_slice.rs`), lowered in the frame of the
//! module: that of the body, of an operator it places, or of a child it reaches into. The contribution assigns a local of the copy
//! instead, under the control flow it is written under, so a contribution not reached gives 0, as it does in the solve. A read of a
//! copy is a read of its tangent: the potential of the signal is the unknown's. So a copy holds no site that has an effect of its own: a
//! `noise` and an `ac_stim` are 0 in it, as in every solve, and a `bound_step` caps nothing twice.
//!
//! The value of a `let` its module publishes (`published_lets.rs`) is computed again in the same way, from the part of the block that binds it.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrReal, Local, Place, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::analog::state::{SignalCopy, UndifferentiatedCall};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::StructureLowering;
use crate::msl::Diagnostic;
use crate::pom::{BodyStatementId, DeclarationId, DeclarationKind};

use super::analog_reads::InstanceForm;
use super::analog_slice::AnalogSlice;

/// The value contributed to a signal, computed again.
pub(in crate::elaboration) struct SignalCopyCode {
    /// The statements that compute it.
    pub(in crate::elaboration) statements: Vec<LoweredStmt>,
    /// The last of them, which binds `local`.
    pub(in crate::elaboration) bound: LoweredStmt,
    /// The value `bound` gives the local.
    pub(in crate::elaboration) value: LoweredExpr,
    /// The local that holds the value.
    pub(in crate::elaboration) local: u32,
}

/// The code a copy computes a value by.
struct CopiedSignalCode {
    /// The contributions that give the value, by the block they stand in; none for a block that binds a published `let`.
    blocks: BTreeMap<DeclarationId, BTreeSet<BodyStatementId>>,
    /// The published `let` the value is a part of, and the part.
    part: Option<(DeclarationId, usize)>,
}

impl StructureLowering<'_, '_, '_> {
    /// The value contributed to the node `node` of the signal or of the published `let` `signal` of the frame `frame`, computed again over
    /// the locals of `scope` for the `ddx` calls `calls`; `in_block` for code of the `analog` blocks. `Some(None)` for a node that has not
    /// one potential contribution to it alone, an unknown of its own; `None` after a diagnostic.
    pub(in crate::elaboration) fn copy_signal(&mut self, scope: &mut ElaboratorScope, (frame, signal, node): (usize, DeclarationId, u32), (calls, in_block): (&[UndifferentiatedCall], bool)) -> Option<Option<SignalCopyCode>> {
        let module = self.state.structure.frames[frame].module;
        let part = self.published_part(node);
        // a published `let` of the body reads what its module alone has
        if part.is_some_and(|(binding, _)| self.state.design.analog_let_block(binding).is_none()) {
            if self.state.structure.frames[frame].is_reached() {
                self.refuse_through_an_instance(calls);
                return None;
            }
            return Some(None);
        }
        let copied = match part {
            Some((binding, _)) => CopiedSignalCode { blocks: self.state.design.analog_let_block(binding).map(|block| (block, BTreeSet::new())).into_iter().collect(), part },
            None => {
                let mut blocks: BTreeMap<DeclarationId, BTreeSet<BodyStatementId>> = BTreeMap::new();
                for source in self.analog().contributed_signals(module).sources.get(&signal).into_iter().flatten() {
                    blocks.entry(source.block).or_default().insert(source.statement);
                }
                CopiedSignalCode { blocks, part }
            }
        };
        let origin = self.state.locator.declaration(signal);
        let slot = self.add_signal_local(scope, true);
        let zero = self.emit(Expression::Real(IrReal::new(0.0)), ValueType::F64, origin.clone());
        let mut statements = vec![self.statement(Statement::Let { local: slot, initial_value: zero })];
        let mut copy = SignalCopy { node, local: slot, contributions: 0, is_whole_potential: true };
        // what a copy records of its code is recorded where the code stands
        let outer = std::mem::take(&mut self.state.analog.undifferentiated);
        let records = (self.state.digital.structure.partial_derivatives.len(), self.state.digital.structure.whole_derivatives.len());
        let nested = std::mem::replace(&mut self.state.analog.copies_a_signal, true);
        let entry = self.enter_frame(scope, frame);
        let lowered = self.copy_blocks(scope, frame, (copied, &mut copy), (calls, in_block));
        self.leave_frame(scope, entry);
        self.state.analog.copies_a_signal = nested;
        self.state.digital.structure.partial_derivatives.truncate(records.0);
        self.state.digital.structure.whole_derivatives.truncate(records.1);
        self.state.analog.undifferentiated = outer;
        statements.extend(lowered?);
        if copy.contributions != 1 || !copy.is_whole_potential {
            return Some(None);
        }
        let local = self.add_signal_local(scope, false);
        let value = self.emit(Expression::Local(slot), ValueType::F64, origin);
        let bound = self.statement(Statement::Let { local, initial_value: value });
        statements.push(bound);
        Some(Some(SignalCopyCode { statements, bound, value, local }))
    }

    /// A new local of `scope` for the value of a signal.
    fn add_signal_local(&mut self, scope: &mut ElaboratorScope, mutable: bool) -> u32 {
        scope.values.locals.push(Local { name: "signal".to_string(), value_type: ValueType::F64, mutable });
        scope.values.locals.len() as u32 - 1
    }

    /// The statements of `code`, of the module of the frame `frame`, which `scope` stands in, and of what they depend on, block by block;
    /// `copy` takes the value. `None` after a diagnostic.
    fn copy_blocks(&mut self, scope: &mut ElaboratorScope, frame: usize, (code, copy): (CopiedSignalCode, &mut SignalCopy), (calls, in_block): (&[UndifferentiatedCall], bool)) -> Option<Vec<LoweredStmt>> {
        let bound = code.part.map(|(binding, _)| binding).into_iter().collect();
        let mut copied = Vec::new();
        for (block, contributions) in code.blocks {
            let slice = self.slice_to_copy(frame, block, &bound, contributions);
            // a flow and a placed module of a child are the child's alone
            if self.state.structure.frames[frame].is_reached() && self.instance_forms(&slice).into_iter().any(|form| form != InstanceForm::Source) {
                self.refuse_through_an_instance(calls);
                return None;
            }
            if self.state.structure.frames[frame].is_reached() {
                self.record_params_read_by(frame, slice.kept_expressions());
            }
            let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(block).kind else { continue };
            let statements = behavior.body.clone();
            let mut child = self.child_block_scope(scope, frame, block);
            child.lend_block_tables(scope);
            child.analog.slice = Some(slice);
            child.analog.in_analog_block = in_block;
            child.analog.copy = Some(*copy);
            child.values.named.open_root(child.values.locals.len());
            let lowered = self.values().lower_statements(&mut child, &statements);
            let mut bound = child.values.named.close();
            child.lend_block_tables(scope);
            *copy = child.analog.copy.unwrap_or(*copy);
            copied.append(&mut child.analog.prelude);
            copied.append(&mut bound);
            copied.extend(lowered?.0);
            if let Some((binding, part)) = code.part
                && let Some(local) = child.values.local_index.get(&binding).copied()
            {
                let (ty, origin) = (scope.values.locals[local as usize].value_type.clone(), self.state.locator.declaration(binding));
                let value = self.parts_of_local(local, &ty, &origin).into_iter().nth(part)?;
                copied.push(self.statement(Statement::Assign { place: Place { local: copy.local, path: Vec::new() }, operator: None, value }));
                copy.contributions += 1;
            }
        }
        Some(copied)
    }

    /// The slice of the block `block` of the frame `frame` that computes the `let`s `bound` and the values of `contributions`, with the
    /// contributions that define the explicit nodes it reads as `let`s of the block (`analog/explicit_nodes.rs`).
    fn slice_to_copy(&mut self, frame: usize, block: DeclarationId, bound: &BTreeSet<DeclarationId>, mut contributions: BTreeSet<BodyStatementId>) -> Rc<AnalogSlice> {
        let module = self.state.structure.frames[frame].module;
        let written = self.analog().contributed_signals(module);
        loop {
            let design = self.state.design;
            let slice = self.state.structure.blocks.slice_with(design, block, bound, &contributions);
            let read = self.signals_read_by(slice.kept_expressions());
            let defined = self.state.digital.structure.explicit_nodes.held_by_a_block(frame).filter(|(signal, _)| read.contains(signal));
            let sources = defined.filter_map(|(_, target)| written.written.get(&target)).filter(|source| source.block == block);
            let more: Vec<BodyStatementId> = sources.map(|source| source.statement).filter(|statement| !contributions.contains(statement)).collect();
            if more.is_empty() {
                return slice;
            }
            contributions.extend(more);
        }
    }

    /// `E0459` at the first of `calls`: the derivative reads, through a signal or a `let` of a child, a value the child alone computes.
    fn refuse_through_an_instance(&mut self, calls: &[UndifferentiatedCall]) {
        let Some(call) = calls.first() else { return };
        let message = "the first argument of `ddx` depends on the probe through a value of an instance that reads a branch flow or places a module, which that instance alone computes (§14.2.3)".to_string();
        self.report(call.file, Diagnostic::new("E0459", message, call.span, "a value of another instance"));
    }
}

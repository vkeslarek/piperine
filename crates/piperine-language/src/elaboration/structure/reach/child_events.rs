//! The event a `let` of a placed child names (part III §8.2.8, part IV §13 rules 3 and 22, §11 rule 6): `inst.name` of its body and
//! `inst.analog.name` of an `analog` block, read by a parent as an event or as whether it fired.
//!
//! The reader's body holds an event of its own, over the child's nodes and params, as a value read of a child is computed where it is
//! read (`fields.rs`, `analog_reads.rs`). A `let` of an `analog` block is reached through the part of the block it depends on
//! (`analog_slice.rs`), run at elaboration up to it: a time an earlier `let` holds, or one assigned on the way, is the one that stands
//! where the event is placed.

use crate::elaboration::analog::symbolic::{SymbolicStep, SymbolicTarget};
use crate::elaboration::digital::events::Disjunct;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::StructureLowering;
use crate::pom::{BodyExpressionId, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind};
use crate::types::CheckedType;

impl StructureLowering<'_, '_, '_> {
    /// Whether the field read `expr` of `receiver`, which stands as an event, names a `let` of a placed child, not a part of an
    /// aggregate: an item of a child read through a template, `c.pair` of `c.pair.0`, is an aggregate the check knows by its type.
    pub(in crate::elaboration) fn names_child_event(&self, expr: BodyExpressionId, receiver: BodyExpressionId) -> bool {
        !matches!(self.typed(receiver), Some(CheckedType::Struct(_) | CheckedType::Tuple(_))) && self.names_child_item(expr)
    }

    /// The disjuncts of the event the `let` `expr` names of a placed child, or of the part asked for of the aggregate it names.
    /// `None` after a diagnostic.
    pub(in crate::elaboration) fn child_event_disjuncts(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<Vec<Disjunct>> {
        let (frame, item) = self.reached_item(scope, expr)?;
        let (module, substitution) = (self.state.structure.frames[frame].module, self.state.structure.frames[frame].substitution.clone());
        self.read_has_its_type(scope, expr, module, item, &substitution)?;
        if let Some(block) = self.state.design.analog_let_block(item) {
            return self.analog_event_disjuncts(scope, frame, block, item);
        }
        let span = self.state.design.expression_node(expr).span;
        self.in_child(scope, frame, |this, scope| this.digital().body_let_disjuncts(scope, item, span))
    }

    /// The disjuncts of the event the `let` `binding` of the `analog` block `block` places, in the child whose frame is `frame`.
    fn analog_event_disjuncts(&mut self, scope: &mut ElaboratorScope, frame: usize, block: DeclarationId, binding: DeclarationId) -> Option<Vec<Disjunct>> {
        let Some(placed) = self.state.design.analog_let_initializer(binding) else {
            self.internal_error("an `analog` `let` with no value was read as an event");
            return None;
        };
        let ahead = self.statements_ahead_of(block, placed);
        let design = self.state.design;
        let slice = self.state.structure.blocks.slice_of_let(design, block, binding);
        let entry = self.enter_frame(scope, frame);
        let mut child = self.child_block_scope(scope, frame, block);
        child.analog.slice = Some(slice);
        // the event is the reader's: only its names are the block's
        child.analog.in_analog_code = scope.analog.in_analog_code;
        child.values.position = scope.values.position;
        child.values.inline_lets = scope.values.inline_lets;
        child.digital.no_locals = scope.digital.no_locals;
        child.digital.in_reaction = scope.digital.in_reaction;
        child.digital.event_parts = std::mem::take(&mut scope.digital.event_parts);
        child.lend_block_tables(scope);
        let mut steps = vec![SymbolicStep::Expression { expression: placed, target: SymbolicTarget::Result }];
        self.analog().push_block(&child, &mut steps, &ahead, SymbolicTarget::Statement);
        let disjuncts = self.functions().event_of_steps(&mut child, steps);
        child.lend_block_tables(scope);
        scope.digital.event_parts = child.digital.event_parts;
        scope.values.pending.append(&mut child.values.pending);
        self.leave_frame(scope, entry);
        disjuncts
    }

    /// The statements of the behavior block `block` before the `let` whose value is `placed`.
    fn statements_ahead_of(&self, block: DeclarationId, placed: BodyExpressionId) -> Vec<BodyStatementId> {
        let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(block).kind else { return Vec::new() };
        let places = |statement: &BodyStatementId| matches!(self.state.design.statement_node(*statement).kind, BodyStatementKind::Let { initial_value: Some(value), .. } if value == placed);
        behavior.body.iter().copied().take_while(|statement| !places(statement)).collect()
    }
}

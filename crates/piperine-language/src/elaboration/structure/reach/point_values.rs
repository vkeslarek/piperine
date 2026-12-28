//! The value an assigned `let` of an `analog` block holds at a point of it, written as code of its own (§8.1.13): an operand that
//! reads one is evaluated by code outside the block, a reaction or a value bound ahead of the statements, where the block's
//! local does not exist. The code is the statements of the block that give the name its value, lowered up to the statement that
//! reads it, as they are written: assignments in order, loops and arms with their control flow.

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin};

use crate::elaboration::structure::StructureLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyStatementId, BodyWalk, DeclarationId, DeclarationKind, Design};


/// The point of an `analog` block its lowering ends at: a statement, in one iteration of the loops unrolled around it.
#[derive(Debug, Clone)]
pub(in crate::elaboration) struct BlockPoint {
    /// The statement nothing is lowered from.
    statement: BodyStatementId,
    /// The iteration of each unrolled loop around the point, outermost first.
    iterations: Vec<u64>,
    /// Whether the lowering got there.
    reached: bool,
}

impl BlockPoint {
    /// The point before `statement` in the iteration `iterations`.
    fn before(statement: BodyStatementId, iterations: Vec<u64>) -> Self {
        BlockPoint { statement, iterations, reached: false }
    }

    /// Whether the lowering ends before `statement`, met in the iteration `iterations`: at the point and at everything after it.
    pub(in crate::elaboration) fn ends_at(&mut self, statement: BodyStatementId, iterations: &[u64]) -> bool {
        self.reached |= self.statement == statement && self.iterations == iterations;
        self.reached
    }
}

impl Design {
    /// The innermost statement of the `analog` block `block` the expression `written` stands in.
    fn statement_holding(&self, block: DeclarationId, written: BodyExpressionId) -> Option<BodyStatementId> {
        let DeclarationKind::Behavior(behavior) = &self.declaration_data(block).kind else { return None };
        let walk = BodyWalk::new(self);
        // a walk meets a statement before those inside it
        walk.nested_statements(&behavior.body).into_iter().rfind(|statement| {
            let mut inside = Vec::new();
            walk.statement_children(*statement).into_iter().for_each(|root| walk.descendants_depth_first(root, &mut inside));
            inside.contains(&written)
        })
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The value the assigned `let` `binding` holds where the name is written at `read`. `None` after a diagnostic.
    pub(in crate::elaboration) fn value_at_read(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, read: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let design = self.state.design;
        let span = design.expression_node(read).span;
        let block = design.analog_let_block(binding)?;
        let Some(point) = design.statement_holding(block, read) else {
            self.broken_invariant(scope.values.file, span, "a read of an assigned `let` outside its block reached lowering");
            return None;
        };
        let DeclarationKind::Behavior(behavior) = &design.declaration_data(block).kind else { return None };
        let slice = self.state.structure.blocks.slice_up_to(design, block, binding, point);
        let frame = scope.values.frame;
        // the unrolling of a loop places its operators anew each iteration: the frame keeps the ones the block made
        let held = &self.state.structure.frames[frame];
        let placed = (held.placements.clone(), held.failed.clone(), held.block_placements.clone());
        let mut child = self.child_block_scope(scope, frame, block);
        child.analog.slice = Some(slice);
        child.analog.point = Some(BlockPoint::before(point, scope.values.loop_ordinals.clone()));
        child.analog.in_analog_code = scope.analog.in_analog_code;
        child.values.loop_ordinals = self.state.structure.frames[frame].loop_ordinals.clone();
        child.values.locals = std::mem::take(&mut scope.values.locals);
        let lowered = self.values().lower_statements(&mut child, &behavior.body);
        scope.values.locals = std::mem::take(&mut child.values.locals);
        let held = &mut self.state.structure.frames[frame];
        (held.placements, held.failed, held.block_placements) = placed;
        let (statements, _) = lowered?;
        let Some(local) = child.values.local_index.get(&binding).copied() else {
            if self.state.diagnostics.is_empty() {
                self.broken_invariant(scope.values.file, span, "an assigned `let` with no local at its read reached lowering");
            }
            return None;
        };
        let value = self.emit(Expression::Local(local), scope.values.locals[local as usize].value_type.clone(), origin);
        Some(self.values().after_statements(statements, value))
    }
}

//! The operands of an operator (§8.3.1): a value-typed parameter of a module with a result (`x: f64`), at each instance the expression
//! its placer wrote there.
//!
//! An operand is a connection, not a value handed over: the instance reads the placer's expression where it reads the operand, so
//! the expression is lowered in the placer's frame, over the placer's names, its params settable as anywhere in the placer, and
//! differentiated as written; an instance placed inside it is an instance of the placer. What an operator keeps of the past of an
//! operand (an `idt` of it, a signal that carries it) is of the operator's own frame, one per instance (§8.3.13).
//! A module with no result has no operand (`E0324`): what a device is given is a carrier or a param.

use super::StructureLowering;
use piperine_ir::ExpressionId as LoweredExpr;

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind};

impl StructureLowering<'_, '_, '_> {
    /// A read of the operand `decl` of the frame `scope.frame`: the caller's expression,
    /// lowered in the caller's frame. `None` when the frame has no such operand (the read is not one).
    pub(in crate::elaboration) fn input_of(&self, scope: &ElaboratorScope, decl: DeclarationId) -> Option<Option<BodyExpressionId>> {
        self.state.structure.frames.get(scope.values.frame).and_then(|f| f.inputs.get(&decl)).copied()
    }

    /// A read of the operand `decl` of the frame `scope.frame` that its placement leaves out: `Omittable::omitted()` of
    /// its type (§3.2.2), lowered in the caller's frame. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_omitted_input(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId) -> Option<LoweredExpr> {
        let frame = &self.state.structure.frames[scope.values.frame];
        let (call, module) = (frame.call.or(frame.connection)?, frame.module);
        let slot = self.state.design.declaration_data(module).children.iter().filter(|c| matches!(self.state.design.declaration_data(**c).kind, DeclarationKind::Port(_))).position(|port| *port == decl)?;
        self.in_caller(scope, |this, scope| this.values().lower_omitted(scope, call, slot))
    }

    /// Lower `expr`, the caller's expression of an operand of the frame `scope.frame`, in the
    /// caller's frame, with `lower`.
    pub(in crate::elaboration) fn in_caller<T>(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<T>) -> Option<T> {
        let parent = self.state.structure.frames[scope.values.frame].parent?;
        // the caller's expression reads the loop variables it was written under (`unroll.rs`)
        let seen = self.state.structure.frames[scope.values.frame].unrolled.clone();
        let iteration = self.state.structure.frames[scope.values.frame].ordinals.clone();
        let loop_ordinals = self.state.structure.frames[scope.values.frame].loop_ordinals.clone();
        let entry = self.enter_frame(scope, parent);
        scope.values.loop_ordinals = loop_ordinals;
        // the caller's expression is read in the caller's file
        let caller_file = self.state.design.declaration_data(self.state.structure.frames[parent].module).file;
        let (callee_file, callee_site) = (scope.values.file, scope.values.called_from);
        scope.values.file = caller_file;
        scope.values.called_from = None;
        let outer_unrolled = std::mem::replace(&mut scope.values.unrolled, seen);
        let outer_ordinals = std::mem::replace(&mut scope.digital.ordinals, iteration);
        let lowered = lower(self, scope);
        self.leave_frame(scope, entry);
        scope.values.file = callee_file;
        scope.values.called_from = callee_site;
        scope.values.unrolled = outer_unrolled;
        scope.digital.ordinals = outer_ordinals;
        lowered
    }
}

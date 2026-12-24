//! Where the inputs of a site are lowered (§14 rule 9).
//!
//! In an `analog` block an input is lowered where the call stands, over the locals of the block; the call is marked and
//! `site_shadow.rs` moves the input to the top of the block. Anywhere else, a site is met through a body `let` that a drive, an
//! event argument or a reaction is the first to read: its inputs are expressions of their own over the body's table of locals,
//! read at the accepted solution, where a `limit` is its operand (§14.7.4), an `ac_stim` is 0 (§14.3.1) and a `bound_step` caps
//! nothing.

use super::AnalogLowering;
use super::site_shadow::MarkedSite;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::elaborator::{Elaboration, ElaboratorScope};
use crate::pom::BodyExpressionId;

impl Elaboration<'_, '_> {
    /// Sets the locals of the body, which `scope` holds, apart while code with a table of its own is lowered: a site that code is
    /// the first to read keeps its inputs over the body's locals ([`AnalogLowering::lower_site_inputs`]), whichever scope reads it.
    /// `false` when they are apart already, for code inside such code; the answer is given to [`Self::unpark_body_locals`].
    pub(in crate::elaboration) fn park_body_locals(&mut self, scope: &mut ElaboratorScope) -> bool {
        let parked = &mut self.state.digital.structure.parked_locals;
        if parked.is_some() {
            return false;
        }
        *parked = Some(std::mem::take(&mut scope.values.locals));
        true
    }

    /// Gives `scope` the locals of the body back, when `parked` says that it is where they were.
    pub(in crate::elaboration) fn unpark_body_locals(&mut self, scope: &mut ElaboratorScope, parked: bool) {
        if parked {
            scope.values.locals = self.state.digital.structure.parked_locals.take().unwrap_or_default();
        }
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// The inputs of a site as `lower` lowers them: in the scope of the `analog` block the call stands in, or in one over the
    /// body's locals when it stands outside every block. `None` after a diagnostic.
    pub(super) fn lower_site_inputs<T>(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<T>) -> Option<T> {
        if scope.analog.in_analog_block {
            return lower(self, scope);
        }
        let mut solution = Self::solution_scope(scope);
        let parked = self.state.digital.structure.parked_locals.take();
        let apart = parked.is_some();
        solution.values.locals = parked.unwrap_or_else(|| std::mem::take(&mut scope.values.locals));
        let lowered = lower(self, &mut solution);
        let locals = std::mem::take(&mut solution.values.locals);
        if apart {
            self.state.digital.structure.parked_locals = Some(locals);
        } else {
            scope.values.locals = locals;
        }
        lowered
    }

    /// The input `value` of a site: lowered where it stands in an `analog` block, a value of its own outside one.
    pub(super) fn lower_site_value(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId) -> Option<LoweredExpr> {
        if scope.analog.in_analog_block {
            return self.values().lower_expression(scope, value);
        }
        self.lower_differentiated_root(scope, |values, scope| values.lower_expression(scope, value))
    }

    /// The call `written` of `site`, whose table holds `inputs` already: `read`, and in an `analog` block the mark that says where its
    /// inputs stand.
    pub(super) fn site_call(&mut self, scope: &ElaboratorScope, (written, site): (BodyExpressionId, MarkedSite), inputs: Vec<LoweredExpr>, read: Expression, origin: IrOrigin) -> LoweredExpr {
        if scope.analog.in_analog_block {
            let call = self.site_called_at(scope, site, written);
            return self.marked_call(call, inputs, Some(read), origin);
        }
        self.emit(read, ValueType::F64, origin)
    }

    /// The scope of a value of the body read at the accepted solution, outside every `analog` block: the names of `scope`, with
    /// no local of its code.
    pub(super) fn solution_scope(scope: &ElaboratorScope) -> ElaboratorScope {
        let mut solution = ElaboratorScope::sub_scope(scope);
        solution.analog.in_analog_code = true;
        solution.analog.values = scope.analog.values.clone();
        solution.analog.branches = scope.analog.branches.clone();
        solution.analog.flow_sums = scope.analog.flow_sums.clone();
        solution.analog.expanding = scope.analog.expanding.clone();
        solution.values.let_sources = scope.values.let_sources.clone();
        solution.digital.texts = scope.digital.texts.clone();
        solution.digital.handles = scope.digital.handles.clone();
        solution.digital.element_nodes = scope.digital.element_nodes.clone();
        solution.digital.references = scope.digital.references.clone();
        solution.digital.array_indexes = scope.digital.array_indexes.clone();
        solution
    }
}

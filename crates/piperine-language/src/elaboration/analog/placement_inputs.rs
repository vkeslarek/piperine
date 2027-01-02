//! The value inputs of a hoisted module placed in an `analog` block that read a local of the block (§8.3.16, §14 rule 9).
//!
//! The code of the module runs after the block, where a local of an arm is gone and an assigned one holds another value. So such an
//! input is lowered where the placement stands, and `site_shadow.rs` binds it at the top of the block to a local the module reads.
//! Any other input is lowered where the module reads it.

use super::AnalogLowering;
use super::site_shadow::MarkedSite;
use piperine_ir::{Local, Statement};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, DeclarationId};

impl AnalogLowering<'_, '_, '_> {
    /// Binds the value inputs of the frame `frame`, placed where `scope` is, that read a local of the block, the first time its
    /// result is read. `None` after a diagnostic.
    pub(in crate::elaboration) fn bind_placed_inputs(&mut self, scope: &mut ElaboratorScope, frame: usize) -> Option<()> {
        if !scope.analog.in_analog_block || !self.state.structure.frames[frame].placed_inputs.is_empty() {
            return Some(());
        }
        let given: Vec<(DeclarationId, BodyExpressionId)> = self.state.structure.frames[frame].inputs.iter().filter_map(|(port, given)| given.map(|given| (*port, given))).collect();
        let (mut inputs, mut placed, mut written) = (Vec::new(), Vec::new(), None);
        for (port, given) in given {
            if !self.reads_a_passing_local(scope, given) || self.values().writes_out(scope, given) {
                continue;
            }
            let value = self.values().lower_expression(scope, given)?;
            let name = self.state.design.declaration_data(port).name.as_ref().map_or_else(|| "input".to_string(), |name| name.text.clone());
            scope.values.locals.push(Local { name: format!("{}{name}", self.state.structure.frames[frame].prefix), value_type: self.type_of(value), mutable: false });
            placed.push((port, scope.values.locals.len() as u32 - 1));
            inputs.push(value);
            written.get_or_insert(given);
        }
        if let (Some(first), Some(written)) = (inputs.first(), written) {
            let origin = self.state.values.expression_origins[first.index()].clone();
            let marked = self.marked_call(self.site_called_at(scope, MarkedSite::Placement(frame as u32), written), inputs, None, origin);
            let statement = self.statement(Statement::Expression(marked));
            scope.values.pending.push(statement);
            self.state.structure.frames[frame].placed_inputs.extend(placed);
        }
        Some(())
    }

    /// The local that holds the value input `decl` of the frame `scope.frame`, where the code being lowered runs over the locals of
    /// the block.
    pub(in crate::elaboration) fn placed_input(&self, scope: &ElaboratorScope, decl: DeclarationId) -> Option<u32> {
        let over_the_block = scope.analog.in_analog_block || scope.analog.in_analog_code;
        self.state.structure.frames.get(scope.values.frame).filter(|_| over_the_block)?.placed_inputs.get(&decl).copied()
    }

    /// Whether `given` names a local whose value at the end of the block is not what it is here: one declared below the top of the
    /// block, or one that is assigned.
    fn reads_a_passing_local(&self, scope: &ElaboratorScope, given: BodyExpressionId) -> bool {
        self.state.design.bindings_read_in(given).iter().filter_map(|name| scope.values.local_index.get(name)).any(|local| scope.values.locals[*local as usize].mutable || scope.values.named.is_below_the_top(*local))
    }
}

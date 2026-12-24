//! The `AnalogLowering` methods of `elaboration::structure::reach::published_lets`.

use piperine_ir::{StatementId as LoweredStmt, Terminal};
use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::DeclarationId;

impl AnalogLowering<'_, '_, '_> {
    /// The contributions that give the published `let`s of the block `block`, just lowered in `scope`, to their nodes.
    pub(in crate::elaboration) fn contribute_published_lets(&mut self, scope: &mut ElaboratorScope, block: DeclarationId) -> Vec<LoweredStmt> {
        let frame = scope.values.frame;
        let published: Vec<(DeclarationId, Vec<Terminal>)> = self.state.structure.frames[frame].published.iter().filter(|(binding, _)| self.state.design.analog_let_block(**binding) == Some(block)).map(|(binding, nodes)| (*binding, nodes.clone())).collect();
        let mut statements = Vec::new();
        for (binding, nodes) in published {
            // one bound nowhere follows a diagnostic
            let Some(local) = scope.values.local_index.get(&binding).copied() else {
                if self.state.diagnostics.is_empty() {
                    self.internal_error("an `analog` `let` its readers read from a node is held by no local of its block");
                }
                continue;
            };
            let origin = self.state.locator.declaration(binding);
            let ty = scope.values.locals[local as usize].value_type.clone();
            let parts = self.structure().parts_of_local(local, &ty, &origin);
            for (node, value) in nodes.into_iter().zip(parts) {
                statements.push(self.contribute_potential(scope, binding, node, value));
            }
        }
        statements
    }

    /// The contributions that give the published `let`s of the body of the module `scope` stands in to their nodes, each value computed as
    /// one of its `analog` blocks reads it.
    pub(in crate::elaboration) fn contribute_published_body_lets(&mut self, scope: &mut ElaboratorScope) -> Vec<LoweredStmt> {
        let design = self.state.design;
        let published: Vec<(DeclarationId, Vec<Terminal>)> = self.state.structure.frames[scope.values.frame].published.iter().filter(|(binding, _)| design.analog_let_block(**binding).is_none()).map(|(binding, nodes)| (*binding, nodes.clone())).collect();
        let outer = (std::mem::replace(&mut scope.analog.in_analog_code, true), std::mem::replace(&mut scope.analog.in_analog_block, true));
        let position = std::mem::replace(&mut scope.values.position, crate::types::PositionRow::numbered(23));
        let mut statements = Vec::new();
        for (binding, nodes) in published {
            let parts = nodes.len() / self.structure().iterations_of_let(scope.values.frame, binding).max(1);
            for (iteration, nodes) in nodes.chunks(parts.max(1)).enumerate() {
                self.contribute_body_let(scope, &mut statements, (binding, iteration), nodes);
            }
        }
        scope.values.position = position;
        (scope.analog.in_analog_code, scope.analog.in_analog_block) = outer;
        statements
    }

    /// Appends to `out` the contributions of the value of the body `let` `binding` at the place `iteration` to `nodes`.
    pub(in crate::elaboration) fn contribute_body_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (binding, iteration): (DeclarationId, usize), nodes: &[Terminal]) {
        let origin = self.state.locator.declaration(binding);
        // one with no value has said why
        let Some(value) = self.structure().own_let_value(scope, (binding, iteration), &origin) else { return };
        // the body `let`s the value reads stand ahead of it (`bound_lets.rs`)
        out.append(&mut scope.values.named.take_statements());
        let ty = self.type_of(value);
        let local = self.digital().store_local(scope, out, "published".to_string(), value);
        let parts = self.structure().parts_of_local(local, &ty, &origin);
        for (node, part) in nodes.iter().zip(parts) {
            out.push(self.contribute_potential(scope, binding, *node, part));
        }
    }
}

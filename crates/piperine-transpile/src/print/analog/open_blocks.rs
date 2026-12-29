//! [`OpenBlocks`]: the blocks a walk over an expression is inside of, each with the locals it binds. A local a block binds with a
//! `let` is the block's own there alone: a `ddx` written as a block binds the locals its value reads again, by the names the code
//! around it reads too.

use std::collections::BTreeSet;

use piperine_ir::{Ir, Statement, StatementId};

/// The blocks a walk has entered.
#[derive(Debug, Default)]
pub(super) struct OpenBlocks {
    /// Each block entered: the one around it, and the locals it binds.
    entered: Vec<(Option<usize>, BTreeSet<u32>)>,
}

impl OpenBlocks {
    /// Enters the block of `statements` inside `around`; gives its index.
    pub(super) fn enter(&mut self, around: Option<usize>, ir: &Ir, statements: &[StatementId]) -> usize {
        let bound = statements
            .iter()
            .filter_map(|statement| match ir.statement(*statement) {
                Statement::Let { local, .. } => Some(*local),
                _ => None,
            })
            .collect();
        self.entered.push((around, bound));
        self.entered.len() - 1
    }

    /// Whether `block` or a block around it binds `local`.
    pub(super) fn binds(&self, block: Option<usize>, local: u32) -> bool {
        let mut at = block;
        while let Some(index) = at {
            let (around, bound) = &self.entered[index];
            if bound.contains(&local) {
                return true;
            }
            at = *around;
        }
        false
    }
}

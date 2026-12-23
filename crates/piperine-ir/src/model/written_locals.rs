//! The locals a piece of code writes (`Ir::written_locals`): the effect of a statement or a closure
//! body is each local it assigns, which the analog printer reads to keep a statement a later read needs.

use std::collections::BTreeSet;

use crate::ids::ExpressionId;
use crate::model::{Ir, Statement};

impl Ir {
    /// The locals `statement` assigns that it does not declare itself: the place of an assignment, and every local a loop, an `if` or
    /// a block in what it evaluates writes.
    pub fn locals_written_by(&self, statement: &Statement) -> Vec<u32> {
        let mut written: Vec<u32> = statement.operands().into_iter().flat_map(|operand| self.written_locals(operand)).collect();
        if let Statement::Assign { place, .. } = statement {
            written.push(place.local);
        }
        written
    }

    /// The locals declared outside `e` that `e` assigns, in index order: every `Statement::Assign`
    /// target in `e` (a closure body, a loop body and a nested block included) except a local a
    /// `Statement::Let` inside `e` declares, which no code after `e` can see.
    pub fn written_locals(&self, e: ExpressionId) -> Vec<u32> {
        let (mut written, mut declared, mut seen) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut stack = vec![e];
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            let kind = self.expression(id);
            stack.extend(kind.operands());
            for statement in kind.statements() {
                match self.statement(*statement) {
                    Statement::Assign { place, .. } => {
                        written.insert(place.local);
                    }
                    Statement::Let { local, .. } => {
                        declared.insert(*local);
                    }
                    _ => {}
                }
                stack.extend(self.statement(*statement).operands());
            }
        }
        written.difference(&declared).copied().collect()
    }
}

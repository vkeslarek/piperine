//! Which statements may end the run in a `panic`: a statement runs for that effect even when nothing reads what it
//! computes, so whoever keeps statements by what reads them (the plan's reads, the back end's slice) keeps these too.

use std::collections::BTreeSet;

use super::Body;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{Expression, Ir};

impl Ir {
    /// Whether `statement` holds a `panic`, in itself, in a statement under it or in a function it calls or names.
    pub fn holds_panic(&self, statement: StatementId) -> bool {
        let mut open: Vec<ExpressionId> = self.statement(statement).operands();
        let mut seen: BTreeSet<ExpressionId> = BTreeSet::new();
        while let Some(at) = open.pop() {
            if !seen.insert(at) {
                continue;
            }
            let kind = self.expression(at);
            match kind {
                Expression::Panic { .. } => return true,
                Expression::Call { function, .. } | Expression::FunctionRef(function) => open.push(self.function(*function).body()),
                _ => {}
            }
            open.extend(kind.operands());
            open.extend(kind.statements().iter().flat_map(|under| self.statement(*under).operands()));
        }
        false
    }
}

impl Body<'_> {
    /// Whether a statement of the `analog` block holds a `panic`.
    pub fn holds_panic(&self) -> bool {
        self.analog().unwrap_or(&[]).iter().any(|statement| self.ir().holds_panic(*statement))
    }
}

//! Whether code of a design still being built can fault: the search of `model/reading/fault_reach.rs` over the nodes the builder holds,
//! which remembers what it found to raise none.

use std::collections::BTreeSet;

use super::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::reading::fault_reach::FaultSearch;

/// The expressions of a design being built that were found to raise no fault: a later search over the same nodes reads each
/// of them once.
#[derive(Debug, Default)]
pub struct FaultFree {
    /// The expressions, the bodies of the functions they call among them.
    known: BTreeSet<ExpressionId>,
}

impl IrBuilder {
    /// Whether computing `expression` can fault, in itself, under it or in a function it calls. A function the builder does not
    /// hold yet is taken to fault. What is found to raise none is added to `free`.
    pub fn expression_can_fault(&self, free: &mut FaultFree, expression: ExpressionId) -> bool {
        self.fault_from(free, Vec::new(), vec![expression])
    }

    /// [`IrBuilder::expression_can_fault`] for `value`, a value that holds the test of every variant it reads a field of (the
    /// whole value of a body `let`): computing it ahead of where it is read takes no read away from its test. `free` holds
    /// what searches of this kind found, and is no other search's.
    pub fn whole_value_can_fault(&self, free: &mut FaultFree, value: ExpressionId) -> bool {
        let Some(clean) = FaultSearch::of_whole_value(self, &free.known, value).clean() else { return true };
        free.known.extend(clean);
        false
    }

    /// [`IrBuilder::expression_can_fault`] for the statement `statement`.
    pub fn statement_can_fault(&self, free: &mut FaultFree, statement: StatementId) -> bool {
        self.fault_from(free, vec![statement], Vec::new())
    }

    /// Whether the search that starts from `statements` and `expressions` finds a fault.
    fn fault_from(&self, free: &mut FaultFree, statements: Vec<StatementId>, expressions: Vec<ExpressionId>) -> bool {
        let Some(clean) = FaultSearch::of_moved_code(self, &free.known, statements, expressions).clean() else { return true };
        free.known.extend(clean);
        false
    }
}

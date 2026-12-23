//! What a position of the specification asks of a value that no row of T1 holds, judged once every declaration is typed, by
//! the stage inference's answer: the purity of the `resolve` of an `impl Resolve` (§4 rule 8, `E0203`). A continuous result read in
//! a const context is the fault of the position it is read at (rows 1, 7 and 9 of T1), said there once.

use crate::pom::{BodyExpressionId, BodyWalk, DeclarationId, DeclarationKind, Design};

use super::inference::StageTable;

/// A function that MUST be pure (§4 rule 8): the `resolve` of an `impl Resolve<X, V>`, with the words of the `impl` a message names.
#[derive(Debug, Clone)]
pub(in crate::types) struct PureFunction {
    /// The function.
    pub(in crate::types) function: DeclarationId,
    /// The `impl` in the words of a message (`impl Resolve<X, V> for N`).
    pub(in crate::types) head: String,
}

impl PureFunction {
    /// The expressions of the body of the function, whose stages and effects are the function's.
    pub(in crate::types) fn roots(&self, design: &Design) -> Vec<BodyExpressionId> {
        match &design.declaration_data(self.function).kind {
            DeclarationKind::Fn(function) => function.body.as_ref().map_or_else(Vec::new, |body| BodyWalk::new(design).block_expressions(body)),
            _ => Vec::new(),
        }
    }

    /// What makes the function impure, in the words of the message: the stage `solve` or later it reads (the latest of its
    /// body), or that it emits; `None` when it is pure.
    pub(in crate::types) fn reason_to_refuse(&self, design: &Design, table: &StageTable) -> Option<String> {
        let roots = self.roots(design);
        let latest = roots.iter().filter_map(|root| table.stage(*root)).max().filter(|stage| stage.reads_the_solve());
        match latest {
            Some(stage) => Some(format!("reads the solve (stage `{}`)", stage.spelling())),
            None => roots.iter().any(|root| table.emission(*root).is_some()).then(|| "emits".to_string()),
        }
    }
}

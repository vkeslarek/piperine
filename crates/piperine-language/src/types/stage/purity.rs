//! What a position of the specification asks of a value that no row of T1 holds, judged once every declaration is typed, by
//! the stage inference's answer: the purity of the `resolve` of an `impl Resolve` (§4 rule 8, `E0203`) and the stage of the `count`
//! of an `impl InstanceMultiplicity` (§8.5.6, `E0321`). A continuous result read in
//! a const context is the fault of the position it is read at (rows 1, 7 and 9 of T1), said there once.

use crate::pom::{BodyExpressionId, BodyWalk, DeclarationId, DeclarationKind, Design};

use super::inference::StageTable;

/// What asks a function to read nothing of the solve and to emit nothing.
#[derive(Debug, Clone, Copy)]
pub(in crate::types) enum PurityRule {
    /// The `resolve` of an `impl Resolve<X, V>` (§4 rule 8): it runs wherever drives combine.
    DrivesCombine,
    /// The `count` of an `impl InstanceMultiplicity` (§8.5.6): the number of copies is constant during an analysis.
    CopiesCounted,
}

impl PurityRule {
    /// The code of the rule.
    pub(in crate::types) fn code(self) -> &'static str {
        match self {
            PurityRule::DrivesCombine => "E0203",
            PurityRule::CopiesCounted => "E0321",
        }
    }

    /// The message for the function of the `impl` written `head`, refused for `reason`.
    pub(in crate::types) fn message(self, head: &str, reason: &str) -> String {
        match self {
            PurityRule::DrivesCombine => format!("{head}: `resolve` {reason}, and it MUST be pure (§4 rule 8)"),
            PurityRule::CopiesCounted => format!("{head}: `count` {reason}, and the number of copies is constant during an analysis (§8.5.6)"),
        }
    }

    /// The label of the diagnostic.
    pub(in crate::types) fn label(self) -> &'static str {
        match self {
            PurityRule::DrivesCombine => "not an `impl Resolve<X, V>`",
            PurityRule::CopiesCounted => "later than stage `analysis`",
        }
    }
}

/// A function that MUST be pure, with the words of the `impl` a message names.
#[derive(Debug, Clone)]
pub(in crate::types) struct PureFunction {
    /// The function.
    pub(in crate::types) function: DeclarationId,
    /// The `impl` in the words of a message (`impl Resolve<X, V> for N`).
    pub(in crate::types) head: String,
    /// What asks it to be pure.
    pub(in crate::types) rule: PurityRule,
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

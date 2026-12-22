//! A use that makes structure needs one leaf (ELAB-03, P2.4): what a chosen node is used for, so the refusal of a choice the
//! run makes names the use beside the value that chooses (`types/module/handles.rs`).

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, DeclarationKind, Design, PomResolution, StructClass};

/// What a chosen node stands for where it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StructureUse {
    /// An end of the quantity a contribution writes to.
    ContributionTarget,
    /// An argument of a placement.
    Connection,
    /// Anywhere else: a probe's argument, a `let`.
    Other,
}

impl StructureUse {
    /// The use of the choice `choice` as `design` writes it.
    pub(crate) fn of(design: &Design, choice: BodyExpressionId) -> StructureUse {
        let holds = |call: BodyExpressionId| match &design.expression_node(Self::peeled(design, call)).kind {
            BodyExpressionKind::Call { arguments, .. } => arguments.iter().any(|argument| Self::peeled(design, argument.value) == choice),
            _ => false,
        };
        let written = (0..design.statement_count() as u32).any(|index| matches!(&design.statement_node(BodyStatementId(index)).kind, BodyStatementKind::Contribution { left, .. } if holds(*left)));
        if written {
            return StructureUse::ContributionTarget;
        }
        let connected = (0..design.expression_count() as u32).map(BodyExpressionId).any(|call| holds(call) && Self::places(design, call));
        if connected { StructureUse::Connection } else { StructureUse::Other }
    }

    /// The use as a message names it, written after the value that chooses.
    pub(crate) fn described(self) -> &'static str {
        match self {
            StructureUse::ContributionTarget => ", in the target of a contribution",
            StructureUse::Connection => ", in a connection",
            StructureUse::Other => "",
        }
    }

    /// Whether the call `call` places a module: its head names one, an alias of one, or a template written in place.
    fn places(design: &Design, call: BodyExpressionId) -> bool {
        let BodyExpressionKind::Call { callee, .. } = &design.expression_node(call).kind else { return false };
        match &design.expression_node(Self::peeled(design, *callee)).kind {
            BodyExpressionKind::Struct { class: StructClass::Template(_), .. } => true,
            BodyExpressionKind::Path(path) => matches!(design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Declaration(named)) if matches!(design.declaration_data(named).kind, DeclarationKind::Module(_) | DeclarationKind::Alias(_))),
            _ => false,
        }
    }

    /// `expression` with the parentheses around it removed.
    fn peeled(design: &Design, expression: BodyExpressionId) -> BodyExpressionId {
        match &design.expression_node(expression).kind {
            BodyExpressionKind::Parenthesized(inner) => Self::peeled(design, *inner),
            _ => expression,
        }
    }
}

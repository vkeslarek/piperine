//! What a lowering asks of the whole design again and again, read once: the design does not change during a run.

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{BodyExpressionId, BodyPatternKind, BodyStatementId, BodyStatementKind, DeclarationId, Design};

/// The arenas of a design grouped by what is asked of them.
pub(in crate::elaboration) struct DesignIndex {
    /// The expressions each declaration owns, in the order of their ids.
    expressions: BTreeMap<DeclarationId, Vec<BodyExpressionId>>,
    /// The `let` statement that binds each name a `let` binds alone.
    lets: BTreeMap<DeclarationId, BodyStatementId>,
    /// The left side of every contribution.
    contribution_targets: BTreeSet<BodyExpressionId>,
}

impl DesignIndex {
    /// The index of `design`.
    pub(in crate::elaboration) fn new(design: &Design) -> DesignIndex {
        let mut expressions: BTreeMap<DeclarationId, Vec<BodyExpressionId>> = BTreeMap::new();
        for expression in (0..design.expression_count() as u32).map(BodyExpressionId) {
            expressions.entry(design.expression_node(expression).owner).or_default().push(expression);
        }
        let (mut lets, mut contribution_targets) = (BTreeMap::new(), BTreeSet::new());
        for statement in (0..design.statement_count() as u32).map(BodyStatementId) {
            match &design.statement_node(statement).kind {
                BodyStatementKind::Contribution { left, .. } => {
                    contribution_targets.insert(*left);
                }
                BodyStatementKind::Let { pattern, .. } => {
                    if let BodyPatternKind::Identifier { binding, sub: None, .. } = design.pattern_node(*pattern).kind {
                        lets.entry(binding).or_insert(statement);
                    }
                }
                _ => {}
            }
        }
        DesignIndex { expressions, lets, contribution_targets }
    }

    /// The expressions `owner` owns, in the order of their ids.
    pub(in crate::elaboration) fn owned_by(&self, owner: DeclarationId) -> &[BodyExpressionId] {
        self.expressions.get(&owner).map_or(&[], Vec::as_slice)
    }

    /// The expressions of every owner `keep` holds, in the order of their ids.
    pub(in crate::elaboration) fn owned_where(&self, keep: impl Fn(DeclarationId) -> bool) -> Vec<BodyExpressionId> {
        let mut found: Vec<BodyExpressionId> = self.expressions.iter().filter(|(owner, _)| keep(**owner)).flat_map(|(_, owned)| owned.iter().copied()).collect();
        found.sort_unstable_by_key(|expression| expression.0);
        found
    }

    /// The `let` statement that binds `local` with a name.
    pub(in crate::elaboration) fn let_of(&self, local: DeclarationId) -> Option<BodyStatementId> {
        self.lets.get(&local).copied()
    }

    /// Whether `expression` is the left side of a contribution.
    pub(in crate::elaboration) fn is_contribution_target(&self, expression: BodyExpressionId) -> bool {
        self.contribution_targets.contains(&expression)
    }
}

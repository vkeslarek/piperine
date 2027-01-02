//! What a lowering asks of the whole design again and again, read once: the design does not change during a run.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind, Design};

/// The arenas of a design grouped by what is asked of them.
pub(in crate::elaboration) struct DesignIndex {
    /// The expressions each declaration owns, in the order of their ids.
    expressions: BTreeMap<DeclarationId, Vec<BodyExpressionId>>,
    /// The left side of every contribution.
    contribution_targets: BTreeSet<BodyExpressionId>,
    /// For each owner asked of, the block each of its statements stands in, found once.
    blocks: RefCell<BTreeMap<DeclarationId, Rc<OwnerBlocks>>>,
}

/// The block each statement of one owner stands in.
type OwnerBlocks = BTreeMap<BodyStatementId, Rc<[BodyStatementId]>>;

impl DesignIndex {
    /// The index of `design`.
    pub(in crate::elaboration) fn new(design: &Design) -> DesignIndex {
        let mut expressions: BTreeMap<DeclarationId, Vec<BodyExpressionId>> = BTreeMap::new();
        for expression in (0..design.expression_count() as u32).map(BodyExpressionId) {
            expressions.entry(design.expression_node(expression).owner).or_default().push(expression);
        }
        let mut contribution_targets = BTreeSet::new();
        for statement in (0..design.statement_count() as u32).map(BodyStatementId) {
            if let BodyStatementKind::Contribution { left, .. } = &design.statement_node(statement).kind {
                contribution_targets.insert(*left);
            }
        }
        DesignIndex { expressions, contribution_targets, blocks: RefCell::default() }
    }

    /// The statements of the block `statement` stands in: the body of its function, `analog` block or reaction, or a block
    /// of an expression of the same owner.
    pub(in crate::elaboration) fn block_of(&self, design: &Design, statement: BodyStatementId) -> Option<Rc<[BodyStatementId]>> {
        let owner = design.statement_node(statement).owner;
        let known = self.blocks.borrow().get(&owner).cloned();
        let blocks = known.unwrap_or_else(|| {
            let found = Rc::new(self.blocks_of(design, owner));
            self.blocks.borrow_mut().insert(owner, Rc::clone(&found));
            found
        });
        blocks.get(&statement).cloned()
    }

    /// The block of each statement of `owner`.
    fn blocks_of(&self, design: &Design, owner: DeclarationId) -> OwnerBlocks {
        let body: Option<&[BodyStatementId]> = match &design.declaration_data(owner).kind {
            DeclarationKind::Fn(data) => data.body.as_ref().map(|body| body.statements.as_slice()),
            DeclarationKind::Behavior(data) => Some(&data.body),
            DeclarationKind::Reaction(data) => Some(&data.body.statements),
            _ => None,
        };
        let nested = self.owned_by(owner).iter().filter_map(|expression| match &design.expression_node(*expression).kind {
            BodyExpressionKind::Block(block) | BodyExpressionKind::If { then: block, .. } | BodyExpressionKind::While { body: block, .. } | BodyExpressionKind::Loop { body: block } | BodyExpressionKind::For { body: block, .. } => Some(block.statements.as_slice()),
            _ => None,
        });
        let mut found = OwnerBlocks::new();
        for statements in body.into_iter().chain(nested) {
            let block: Rc<[BodyStatementId]> = statements.into();
            for statement in statements {
                found.entry(*statement).or_insert_with(|| Rc::clone(&block));
            }
        }
        found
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

    /// Whether `expression` is the left side of a contribution.
    pub(in crate::elaboration) fn is_contribution_target(&self, expression: BodyExpressionId) -> bool {
        self.contribution_targets.contains(&expression)
    }
}

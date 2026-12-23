//! Conditional positions (EVAL-03 AC 2, §8.3.14, §8.4.6): the condition of an `if` or the scrutinee of a `match` whose arm
//! makes structure (places a module or a core site, or contributes). Such a condition that reads only constants and params
//! already known is reduced before structure is built: the arms it does not take place nothing. A later condition reduces
//! nothing and every arm exists. An `if` or a `match` whose arms make no structure is left as written, every arm checked.
//!
//! This file is the classification over the source; `elaboration/structure/conditional_arms.rs` reduces the condition.

use crate::elaboration::CoreSite;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, BodyWalk, Design};
use crate::types::{Callee, Types};

/// The arms of one `if` or `match`, and what each of them places.
pub(crate) struct ConditionalPosition<'a, 'd> {
    design: &'d Design,
    types: &'a Types<'d>,
}

/// One arm: the statements of the block an `if` runs, or the expression of an `else` or of a `match` arm.
pub(crate) enum ConditionalArm {
    /// The block of the `if` itself.
    Block(Vec<BodyStatementId>),
    /// An `else`, or the body of a `match` arm.
    Expression(BodyExpressionId),
}

impl<'a, 'd> ConditionalPosition<'a, 'd> {
    /// The classification over `design`, as checked in `types`.
    pub(crate) fn new(design: &'d Design, types: &'a Types<'d>) -> Self {
        ConditionalPosition { design, types }
    }

    /// The arms of `choice` in source order, the `if` block before its `else`; none for any other expression.
    pub(crate) fn arms(&self, choice: BodyExpressionId) -> Vec<ConditionalArm> {
        match &self.design.expression_node(choice).kind {
            BodyExpressionKind::If { then, else_, .. } => std::iter::once(ConditionalArm::Block(then.statements.clone())).chain(else_.map(ConditionalArm::Expression)).collect(),
            BodyExpressionKind::Match { arms, .. } => arms.iter().map(|arm| ConditionalArm::Expression(arm.body)).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether `choice` is an `if` or a `match` with an arm that makes structure.
    pub(crate) fn makes_structure(&self, choice: BodyExpressionId) -> bool {
        self.arms(choice).iter().any(|arm| {
            let (statements, expressions) = self.contents(arm);
            statements.iter().any(|statement| matches!(self.design.statement_node(*statement).kind, BodyStatementKind::Contribution { .. }))
                || expressions.iter().any(|expression| self.places(*expression))
        })
    }

    /// The calls of `arm` that place a module.
    pub(crate) fn placements(&self, arm: &ConditionalArm) -> Vec<BodyExpressionId> {
        let (_, expressions) = self.contents(arm);
        expressions.into_iter().filter(|expression| matches!(self.design.expression_node(*expression).kind, BodyExpressionKind::Call { .. })).collect()
    }

    /// Whether `expression` calls a module or a core site.
    fn places(&self, expression: BodyExpressionId) -> bool {
        match self.types.callee(expression) {
            Some(Callee::Module(_)) => true,
            Some(Callee::Core(item)) => CoreSite::of(Some(item)).is_some(),
            _ => false,
        }
    }

    /// Every statement of `arm`, nested ones included, and every expression.
    fn contents(&self, arm: &ConditionalArm) -> (Vec<BodyStatementId>, Vec<BodyExpressionId>) {
        let walk = BodyWalk::new(self.design);
        let mut expressions = Vec::new();
        let mut statements = match arm {
            ConditionalArm::Block(block) => walk.nested_statements(block),
            ConditionalArm::Expression(expression) => {
                walk.descendants_depth_first(*expression, &mut expressions);
                Vec::new()
            }
        };
        for statement in statements.clone() {
            for own in walk.statement_own_expressions(statement) {
                walk.descendants_depth_first(own, &mut expressions);
            }
        }
        // the blocks an arm's expression opens hold statements of their own
        let mut opened = Vec::new();
        for expression in &expressions {
            match &self.design.expression_node(*expression).kind {
                BodyExpressionKind::Block(block) | BodyExpressionKind::If { then: block, .. } | BodyExpressionKind::While { body: block, .. } | BodyExpressionKind::Loop { body: block } | BodyExpressionKind::For { body: block, .. } => opened.extend(block.statements.iter().copied()),
                _ => {}
            }
        }
        statements.extend(walk.nested_statements(&opened));
        (statements, expressions)
    }
}

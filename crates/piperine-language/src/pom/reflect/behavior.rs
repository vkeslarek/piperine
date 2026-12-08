//! Handles over behavior blocks and reactions.

use crate::pom::BodyWalk;
use super::{ReflectedBlock, ReflectedCommit, ReflectedContribution, Declaration, ReflectedExpression, Generation, ReflectedModule, ReflectedPath, Reflect};
use crate::pom::body::{BehaviorKind, BodyStatementKind};
use crate::pom::declaration::{
    BehaviorData, DeclarationKind, ReactionData,
};



/// `analog<N> for Target { .. }` or `digital for Target { .. }`
#[derive(Clone, Copy)]
pub struct Behavior<'d> {
    declaration: Declaration<'d>,
}


impl<'d> Behavior<'d> {
    /// Returns the behavior data underlying this handle.
    fn data(self) -> &'d BehaviorData {
        match self.declaration.kind() {
            DeclarationKind::Behavior(b) => b,
            _ => unreachable!("Behavior handle over a non-behavior declaration"),
        }
    }

    /// Returns whether this is an analog or digital behavior block.
    pub fn kind(self) -> BehaviorKind {
        self.data().kind
    }

    /// The generic names of `analog<N, M>`, in order.
    pub fn names(self) -> Vec<&'d str> {
        self.data().names.iter().map(|n| n.text.as_str()).collect()
    }

    /// The module this block belongs to: the one its target names, when that
    /// module is declared in the same file and is not `extern`.
    pub fn module(self) -> Option<ReflectedModule<'d>> {
        self.data().module.and_then(|m| Declaration::new(self.declaration.design(), m).as_module())
    }

    /// The target path as written, generic arguments included.
    pub fn target(self) -> ReflectedPath<'d> {
        self.declaration.design().path(self.data().target)
    }

    /// The statements of an `analog` block; none for `digital`.
    pub fn statements(self) -> Vec<super::ReflectedStatement<'d>> {
        self.data().body.iter().map(|s| self.declaration.design().statement(*s)).collect()
    }

    /// Every contribution of an `analog` block at any depth, in source order.
    pub fn contributions(self) -> Vec<ReflectedContribution<'d>> {
        let design = self.declaration.design();
        BodyWalk::new(design).nested_statements(&self.data().body)
            .into_iter()
            .filter(|s| matches!(design.statement_node(*s).kind, BodyStatementKind::Contribution { .. }))
            .map(|s| ReflectedContribution::new(design, s))
            .collect()
    }

    /// The reactions of a `digital` block in source order, including those
    /// inside generation.
    pub fn reactions(self) -> Vec<ReflectedReaction<'d>> {
        let mut out = Vec::new();
        self.declaration.deep_items(&mut out);
        out.into_iter().filter_map(|d| d.as_reaction()).collect()
    }

    /// The generation items written directly in a `digital` block.
    pub fn generations(self) -> Vec<Generation<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generation()).collect()
    }
}


/// `on event { .. }`
#[derive(Clone, Copy)]
pub struct ReflectedReaction<'d> {
    declaration: Declaration<'d>,
}


impl<'d> ReflectedReaction<'d> {
    /// Returns the reaction data underlying this handle.
    fn data(self) -> &'d ReactionData {
        match self.declaration.kind() {
            DeclarationKind::Reaction(r) => r,
            _ => unreachable!("Reaction handle over a non-reaction declaration"),
        }
    }

    /// Returns the authored event expression that triggers the reaction.
    pub fn event(self) -> ReflectedExpression<'d> {
        self.declaration.design().expression(self.data().event)
    }

    /// The body block; the raw block is [`ReflectedBlock::node`].
    pub fn body(self) -> ReflectedBlock<'d> {
        ReflectedBlock::new(self.declaration.design(), &self.data().body)
    }

    /// Every commit of the body at any depth, in source order.
    pub fn commits(self) -> Vec<ReflectedCommit<'d>> {
        let design = self.declaration.design();
        BodyWalk::new(design).nested_statements(&self.data().body.statements)
            .into_iter()
            .filter(|s| matches!(design.statement_node(*s).kind, BodyStatementKind::Commit { .. }))
            .map(|s| ReflectedCommit::new(design, s))
            .collect()
    }
}


impl<'d> Reflect<'d> for Behavior<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for Behavior<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for Behavior<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Behavior({:?})", self.declaration.id())
    }
}


impl<'d> Reflect<'d> for ReflectedReaction<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for ReflectedReaction<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for ReflectedReaction<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Reaction({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    /// Returns a behavior handle if this declaration is a behavior block.
    pub fn as_behavior(self) -> Option<Behavior<'d>> {
        matches!(self.kind(), DeclarationKind::Behavior(_)).then_some(Behavior { declaration: self })
    }

    /// Returns a reaction handle if this declaration is a reaction.
    pub fn as_reaction(self) -> Option<ReflectedReaction<'d>> {
        matches!(self.kind(), DeclarationKind::Reaction(_)).then_some(ReflectedReaction { declaration: self })
    }
}

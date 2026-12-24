//! The `Elaboration` methods of `elaboration::analog::contributed_signals`.

use crate::elaboration::analog::contributed_signals::ContributedEnd;
use std::collections::{BTreeMap, BTreeSet};
use crate::elaboration::elaborator::Elaboration;
use crate::types::CheckedType;
use crate::pom::{BehaviorKind, BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, ProbeRole};
use crate::elaboration::analog::contributed_signals::*;

impl Elaboration<'_, '_> {
    /// The potential contributions `module` writes, at any depth of its `analog` blocks, by their left sides.
    pub(in crate::elaboration) fn written_potentials(&self, module: DeclarationId) -> BTreeMap<BodyExpressionId, SignalSource> {
        let design = self.state.design;
        let DeclarationKind::Module(data) = &design.declaration_data(module).kind else { return BTreeMap::new() };
        let mut written = BTreeMap::new();
        for block in &data.behaviors {
            let DeclarationKind::Behavior(behavior) = &design.declaration_data(*block).kind else { continue };
            if behavior.kind != BehaviorKind::Analog {
                continue;
            }
            for statement in BodyWalk::new(design).nested_statements(&behavior.body) {
                let BodyStatementKind::Contribution { left, .. } = &design.statement_node(statement).kind else { continue };
                let BodyExpressionKind::Call { callee, .. } = &design.expression_node(*left).kind else { continue };
                if self.quantity_role(*callee) == Some(ProbeRole::Potential) {
                    written.insert(*left, SignalSource { block: *block, statement });
                }
            }
        }
        written
    }

    /// Whether `name` is bound in a block or a body to a node, an array of them, an optional node or a bundle, which the name stands
    /// for (§1.4.7).
    pub(in crate::elaboration) fn is_bound_to_a_node(&self, name: DeclarationId) -> bool {
        let is_binding = matches!(self.state.design.declaration_data(name).kind, DeclarationKind::Binding(_));
        let Some(ty) = is_binding.then(|| self.typed_local(name)).flatten() else { return false };
        let held = ty.innermost();
        matches!(held, CheckedType::Node(_) | CheckedType::AnyNode) || self.is_bundle(Some(held)) || self.holds_optional_node(Some(&ty))
    }

    /// The signals the node argument `argument` may stand for: those it names, itself or through a `let` of a node, at any number of
    /// `let`s. A name a pattern binds may stand for any signal of `module`.
    pub(in crate::elaboration) fn signals_named(&self, module: DeclarationId, argument: BodyExpressionId) -> BTreeSet<DeclarationId> {
        let mut found = BTreeSet::new();
        let mut followed = BTreeSet::new();
        let mut open = vec![argument];
        while let Some(expression) = open.pop() {
            for name in self.expressions_in(expression).into_iter().filter_map(|inside| self.state.design.path_declaration(inside)) {
                if matches!(self.state.design.declaration_data(name).kind, DeclarationKind::Signal(_)) {
                    found.insert(name);
                } else if self.is_bound_to_a_node(name) && followed.insert(name) {
                    match self.let_initializer(name) {
                        Some(value) => open.push(value),
                        None => found.extend(self.signals_of(module)),
                    }
                    if self.state.types.is_assigned(name) {
                        open.extend(self.state.design.assignment_reads(name));
                    }
                }
            }
        }
        found
    }

    /// The signals `module` declares, those of its generation included.
    pub(in crate::elaboration) fn signals_of(&self, module: DeclarationId) -> Vec<DeclarationId> {
        let (mut found, mut open) = (Vec::new(), self.state.design.declaration_data(module).children.clone());
        while let Some(item) = open.pop() {
            let data = self.state.design.declaration_data(item);
            match &data.kind {
                DeclarationKind::Generation(_) => open.extend(&data.children),
                DeclarationKind::Signal(_) => found.push(item),
                _ => {}
            }
        }
        found
    }

    /// The end the node argument `argument` of a contribution is, a `let` of a node followed to what it was given.
    pub(in crate::elaboration) fn contributed_end(&self, argument: BodyExpressionId) -> ContributedEnd {
        let mut at = self.state.design.inside_parentheses(argument);
        let mut followed = BTreeSet::new();
        while let Some(name) = self.state.design.named_by(at)
            && self.is_bound_to_a_node(name)
            && !self.state.types.is_assigned(name)
            && followed.insert(name)
            && let Some(value) = self.let_initializer(name)
        {
            at = self.state.design.inside_parentheses(value);
        }
        if self.is_reference(at) || self.state.design.names_none(at) {
            return ContributedEnd::Reference;
        }
        match self.state.design.named_by(at) {
            Some(name) if matches!(self.state.design.declaration_data(name).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) => ContributedEnd::Node(name),
            _ => ContributedEnd::Open,
        }
    }

    /// The signals `module` contributes, found in its source.
    pub(in crate::elaboration) fn find_contributed_signals(&self, module: DeclarationId) -> ContributedSignals {
        let written = self.written_potentials(module);
        let mut sources: BTreeMap<DeclarationId, Vec<SignalSource>> = BTreeMap::new();
        let mut alone: BTreeSet<DeclarationId> = BTreeSet::new();
        let mut apart = BTreeSet::new();
        for (target, source) in &written {
            let arguments = self.call_arguments(*target);
            for signal in arguments.iter().flat_map(|argument| self.signals_named(module, *argument)).collect::<BTreeSet<_>>() {
                sources.entry(signal).or_default().push(*source);
            }
            match arguments.iter().map(|argument| self.contributed_end(*argument)).collect::<Vec<_>>()[..] {
                [ContributedEnd::Node(signal)] | [ContributedEnd::Node(signal), ContributedEnd::Reference] => {
                    if !alone.insert(signal) {
                        apart.insert(signal);
                    }
                }
                [ContributedEnd::Node(plus), ContributedEnd::Node(minus)] => apart.extend([plus, minus]),
                [ContributedEnd::Reference, ContributedEnd::Node(signal)] => {
                    apart.insert(signal);
                }
                _ => {}
            }
        }
        // of a node an elaboration chooses, of the elements of an array and of the fields of a bundle, the values computed again tell which
        // have one contribution
        let is_one_node = |signal: &DeclarationId| self.state.types.node_array(*signal).is_none() && !self.state.design.is_bundle_owner(*signal);
        sources.retain(|signal, _| !is_one_node(signal) || !apart.contains(signal));
        ContributedSignals { sources, written }
    }
}

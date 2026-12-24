//! The signals of a module whose potential is what the module contributes, read off its source: the explicit signals of Part II §6
//! rule 19, those that keep an unknown among them (Appendix C.1.2, note 7). A derivative through one is that of its one contribution
//! (`signal_values.rs`): code that cannot name the value contributed computes it again from the statements found here
//! (`reach/signal_copies.rs`), which also tells whether the signal has one contribution and whether it depends on itself.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use piperine_ir::Terminal;

use super::AnalogLowering;
use crate::elaboration::elaborator::Elaboration;
use crate::types::CheckedType;
use crate::pom::{BehaviorKind, BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, NatureKind, ProbeRole};

/// Where a value is contributed to a signal: a statement of an `analog` block, at any depth.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) struct SignalSource {
    /// The `analog` block.
    pub(in crate::elaboration) block: DeclarationId,
    /// The contribution.
    pub(in crate::elaboration) statement: BodyStatementId,
}

/// The potential contributions of a module, by the signal they name. An array of signals and a signal of a bundle type stand here whole,
/// with the contributions to every element and field.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct ContributedSignals {
    /// The contributions that may be to each signal, for a signal that may have one contribution alone. The value computed again counts
    /// those that are to its node.
    pub(in crate::elaboration) sources: BTreeMap<DeclarationId, Vec<SignalSource>>,
    /// Every potential contribution of the module, by its left side.
    pub(in crate::elaboration) written: BTreeMap<BodyExpressionId, SignalSource>,
}

/// What the source says an end of a contribution is.
enum ContributedEnd {
    /// The reference.
    Reference,
    /// The port or the signal of this name.
    Node(DeclarationId),
    /// A node the elaboration tells: one it chooses, an element of an array, a field of a bundle, a node of a child.
    Open,
}

impl Elaboration<'_, '_> {
    /// The potential contributions `module` writes, at any depth of its `analog` blocks, by their left sides.
    fn written_potentials(&self, module: DeclarationId) -> BTreeMap<BodyExpressionId, SignalSource> {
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
    fn is_bound_to_a_node(&self, name: DeclarationId) -> bool {
        let is_binding = matches!(self.state.design.declaration_data(name).kind, DeclarationKind::Binding(_));
        let Some(ty) = is_binding.then(|| self.typed_local(name)).flatten() else { return false };
        let held = ty.innermost();
        matches!(held, CheckedType::Node(_) | CheckedType::AnyNode) || self.is_bundle(Some(held)) || self.holds_optional_node(Some(&ty))
    }

    /// The signals the node argument `argument` may stand for: those it names, itself or through a `let` of a node, at any number of
    /// `let`s. A name a pattern binds may stand for any signal of `module`.
    fn signals_named(&self, module: DeclarationId, argument: BodyExpressionId) -> BTreeSet<DeclarationId> {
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
    fn signals_of(&self, module: DeclarationId) -> Vec<DeclarationId> {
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
    fn contributed_end(&self, argument: BodyExpressionId) -> ContributedEnd {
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
    pub(super) fn find_contributed_signals(&self, module: DeclarationId) -> ContributedSignals {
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

impl AnalogLowering<'_, '_, '_> {
    /// The signals `module` contributes, found once for a run.
    pub(in crate::elaboration) fn contributed_signals(&mut self, module: DeclarationId) -> Rc<ContributedSignals> {
        if let Some(found) = self.state.structure.contributed_signals.get(&module) {
            return Rc::clone(found);
        }
        let found = Rc::new(self.find_contributed_signals(module));
        self.state.structure.contributed_signals.insert(module, Rc::clone(&found));
        found
    }

    /// The nodes of the body whose potentials are values a module contributes: the parts of its published `let`s and its signals of a
    /// signal-flow nature (§6 rule 19), the module being the one lowered, an operator it places or a child it reaches into. The potential of
    /// a conservative node is a result of the solve, whatever contributes to it. Each comes with the frame of that module and the `let` or
    /// the signal: an array or a bundle for a node of one.
    pub(super) fn contributed_nodes(&mut self) -> BTreeMap<u32, (usize, DeclarationId)> {
        let mut found = BTreeMap::new();
        for frame in 0..self.state.structure.frames.len() {
            for (binding, nodes) in &self.state.structure.frames[frame].published {
                found.extend(nodes.iter().filter_map(|node| match node {
                    Terminal::Node(node) => Some((*node, (frame, *binding))),
                    _ => None,
                }));
            }
            let signals = self.contributed_signals(self.state.structure.frames[frame].module);
            if !signals.sources.is_empty() {
                let nodes = self.nodes_of_contributed(frame, &signals);
                found.extend(nodes.into_iter().filter(|(node, _)| self.is_signal_flow_node(*node)).map(|(node, signal)| (node, (frame, signal))));
            }
        }
        found
    }

    /// The nodes the signals `signals` of the module of the frame `frame` have, each with its signal. A signal nothing of the body reads
    /// has none.
    fn nodes_of_contributed(&self, frame: usize, signals: &ContributedSignals) -> Vec<(u32, DeclarationId)> {
        let design = self.state.design;
        let contributed = |declaration: DeclarationId| [Some(declaration), design.leaf_owner(declaration)].into_iter().flatten().find(|named| signals.sources.contains_key(named));
        let frame = &self.state.structure.frames[frame];
        let mut nodes = Vec::new();
        for (declaration, terminal) in &frame.nodes {
            if let (Terminal::Node(first), Some(signal)) = (terminal, contributed(*declaration)) {
                let count = frame.node_shapes.get(declaration).map_or(1, |shape| shape.count());
                nodes.extend((0..count).map(|element| (first + element as u32, signal)));
            }
        }
        for (declaration, elements) in &frame.node_elements {
            let Some(signal) = contributed(*declaration) else { continue };
            nodes.extend(elements.iter().filter_map(|element| match element {
                Terminal::Node(node) => Some((*node, signal)),
                _ => None,
            }));
        }
        nodes
    }

    /// Whether the node `node` of the body is of a signal-flow nature.
    pub(super) fn is_signal_flow_node(&self, node: u32) -> bool {
        let Some((node, _)) = self.state.digital.structure.nodes.get(node as usize) else { return false };
        let declared = self.state.analog.natures.iter().find(|(_, nature)| **nature == node.nature);
        declared.is_some_and(|(declaration, _)| self.state.design.nature_kind(*declaration) == NatureKind::SignalFlow)
    }
}

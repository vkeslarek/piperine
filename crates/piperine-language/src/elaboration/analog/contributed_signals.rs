//! The signals of a module whose potential is what the module contributes, read off its source: the explicit signals of Part II §6
//! rule 19, those that keep an unknown among them (Appendix C.1.2, note 7). A derivative through one is that of its one contribution
//! (`signal_values.rs`): code that cannot name the value contributed computes it again from the statements found here
//! (`reach/signal_copies.rs`), which also tells whether the signal has one contribution and whether it depends on itself.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use piperine_ir::Terminal;

use super::AnalogLowering;
use crate::elaboration::elaborator::Elaboration;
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
    /// The contributions to each signal that may have one contribution alone: a signal that is one node has one here.
    pub(in crate::elaboration) sources: BTreeMap<DeclarationId, Vec<SignalSource>>,
    /// Every potential contribution of the module, by its left side.
    pub(in crate::elaboration) written: BTreeMap<BodyExpressionId, SignalSource>,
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

    /// The signals the expression `within` names.
    fn signals_named(&self, within: BodyExpressionId) -> BTreeSet<DeclarationId> {
        let mut inside = Vec::new();
        BodyWalk::new(self.state.design).descendants_depth_first(within, &mut inside);
        let named = inside.into_iter().filter_map(|expression| self.declaration_of_path(expression));
        named.filter(|named| matches!(self.state.design.declaration_data(*named).kind, DeclarationKind::Signal(_))).collect()
    }

    /// The signals `module` contributes, found in its source.
    pub(super) fn find_contributed_signals(&self, module: DeclarationId) -> ContributedSignals {
        let written = self.written_potentials(module);
        let mut sources: BTreeMap<DeclarationId, Vec<SignalSource>> = BTreeMap::new();
        let mut apart = BTreeSet::new();
        for (target, source) in &written {
            for signal in self.signals_named(*target) {
                sources.entry(signal).or_default().push(*source);
                if !self.contributes_a_potential_alone(*target) {
                    apart.insert(signal);
                }
            }
        }
        // of the elements of an array and of the fields of a bundle, the values computed again tell which have one contribution
        let is_one_node = |signal: &DeclarationId| self.state.types.node_array(*signal).is_none() && !self.state.design.is_bundle_owner(*signal);
        sources.retain(|signal, made| !is_one_node(signal) || (made.len() == 1 && !apart.contains(signal)));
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

    /// The nodes of the body whose potentials are values a module contributes: the parts of its published `let`s and its signals, the module
    /// being the one lowered, an operator it places or a child it reaches into. Each comes with the frame of that module and the `let` or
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
                found.extend(self.nodes_of_contributed(frame, &signals).into_iter().map(|(node, signal)| (node, (frame, signal))));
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

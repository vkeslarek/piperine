//! The signals of a module whose potential is what the module contributes, read off its source: the explicit signals of Part II §6
//! rule 19, those that keep an unknown among them (Appendix C.1.2, note 7). A derivative through one is that of its one contribution
//! (`signal_values.rs`): code that cannot name the value contributed computes it again from the statements found here
//! (`reach/signal_copies.rs`), which also tells whether the signal has one contribution and whether it depends on itself.

use std::collections::BTreeMap;
use std::rc::Rc;

use piperine_ir::Terminal;

use super::AnalogLowering;
use crate::pom::{BodyExpressionId, BodyStatementId, DeclarationId, NatureKind};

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
pub(in crate::elaboration) enum ContributedEnd {
    /// The reference.
    Reference,
    /// The port or the signal of this name.
    Node(DeclarationId),
    /// A node the elaboration tells: one it chooses, an element of an array, a field of a bundle, a node of a child.
    Open,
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
    pub(in crate::elaboration) fn contributed_nodes(&mut self) -> BTreeMap<u32, (usize, DeclarationId)> {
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
    pub(in crate::elaboration) fn is_signal_flow_node(&self, node: u32) -> bool {
        let Some(node) = self.state.digital.structure.nodes.get(node as usize) else { return false };
        let declared = self.state.analog.natures.iter().find(|(_, nature)| **nature == node.nature);
        declared.is_some_and(|(declaration, _)| self.state.design.nature_kind(*declaration) == NatureKind::SignalFlow)
    }
}

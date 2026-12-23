//! The signals of a module whose potential is what the module contributes, read off its source: the explicit signals of Part II §6
//! rule 19, those that keep an unknown among them (Appendix C.1.2, note 7). A derivative through one is that of its one contribution
//! (`signal_values.rs`), so code that reads such a signal and cannot name the value contributed is told apart here.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use piperine_ir::Terminal;

use super::AnalogLowering;
use super::explicit_nodes::ExplicitSearch;
use crate::elaboration::elaborator::Elaboration;
use crate::pom::{BehaviorKind, BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, LanguageItem, NatureKind, ProbeRole};

/// Where the value of a signal is contributed: a statement at the top level of an `analog` block, to the signal alone.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) struct SignalSource {
    /// The `analog` block.
    pub(in crate::elaboration) block: DeclarationId,
    /// The contribution.
    pub(in crate::elaboration) statement: BodyStatementId,
}

/// The signals of a module that one potential contribution of the module defines without reading them. An array of signals and a
/// signal of a bundle type stand here whole when the module contributes to an element or a field of them.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct ContributedSignals {
    /// Each signal, with its contribution where code that reads the signal may read the value there instead: `None` for one
    /// contributed below the top level, for the node of a `ddx`, for an array and for a bundle.
    pub(in crate::elaboration) sources: BTreeMap<DeclarationId, Option<SignalSource>>,
}

/// One potential contribution of a module.
#[derive(Clone, Copy)]
struct WrittenPotential {
    /// The left side.
    target: BodyExpressionId,
    /// The right side.
    value: BodyExpressionId,
    /// Where it stands, when that is the top level of its block.
    source: Option<SignalSource>,
}

impl Elaboration<'_, '_> {
    /// The potential contributions `module` writes, at any depth of its `analog` blocks.
    fn written_potentials(&self, module: DeclarationId) -> Vec<WrittenPotential> {
        let design = self.state.design;
        let DeclarationKind::Module(data) = &design.declaration_data(module).kind else { return Vec::new() };
        let mut written = Vec::new();
        for block in &data.behaviors {
            let DeclarationKind::Behavior(behavior) = &design.declaration_data(*block).kind else { continue };
            if behavior.kind != BehaviorKind::Analog {
                continue;
            }
            for statement in BodyWalk::new(design).nested_statements(&behavior.body) {
                let BodyStatementKind::Contribution { left, right } = &design.statement_node(statement).kind else { continue };
                let BodyExpressionKind::Call { callee, .. } = &design.expression_node(*left).kind else { continue };
                if self.quantity_role(*callee) == Some(ProbeRole::Potential) {
                    let source = behavior.body.contains(&statement).then_some(SignalSource { block: *block, statement });
                    written.push(WrittenPotential { target: *left, value: *right, source });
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
    fn find_contributed_signals(&self, module: DeclarationId) -> ContributedSignals {
        let mut written: BTreeMap<DeclarationId, Vec<WrittenPotential>> = BTreeMap::new();
        for potential in self.written_potentials(module) {
            for signal in self.signals_named(potential.target) {
                written.entry(signal).or_default().push(potential);
            }
        }
        if written.is_empty() {
            return ContributedSignals::default();
        }
        let design = self.state.design;
        let is_ddx = |expression: &BodyExpressionId| self.state.types.core_item(*expression) == Some(LanguageItem::Ddx);
        let against: BTreeSet<DeclarationId> = self.module_expressions(module).into_iter().filter(is_ddx).filter_map(|ddx| self.call_arguments(ddx).get(1).copied()).flat_map(|probe| self.signals_named(probe)).collect();
        let is_one_node = |signal: DeclarationId| self.state.types.node_array(signal).is_none() && !design.is_bundle_owner(signal);
        let alone: BTreeMap<DeclarationId, BodyExpressionId> = written.iter().filter(|(signal, made)| made.len() == 1 && is_one_node(**signal)).map(|(signal, made)| (*signal, made[0].value)).collect();
        let search = ExplicitSearch::of_values(self, module, &alone);
        let mut found = ContributedSignals::default();
        for (signal, made) in &written {
            if !is_one_node(*signal) {
                found.sources.insert(*signal, None);
            } else if let [potential] = &made[..]
                && !search.reads_itself(*signal, potential.value)
            {
                let follows = !against.contains(signal) && self.contributes_a_potential_alone(potential.target);
                found.sources.insert(*signal, potential.source.filter(|_| follows));
            }
        }
        found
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

    /// Whether the code of `module` reaches a `ddx`, answered once for a run.
    pub(in crate::elaboration) fn module_differentiates(&mut self, module: DeclarationId) -> bool {
        if let Some(known) = self.state.structure.differentiating.get(&module) {
            return *known;
        }
        let differentiates = self.code_reach(&self.module_expressions(module)).differentiates;
        self.state.structure.differentiating.insert(module, differentiates);
        differentiates
    }

    /// The nodes of the body the signals `module_signals` of the module of the frame `frame` have, those of the elements of an array and
    /// of the fields of a bundle included. A signal nothing of the body reads has none.
    pub(in crate::elaboration) fn nodes_of_contributed(&self, frame: usize, module_signals: &ContributedSignals) -> BTreeSet<u32> {
        let design = self.state.design;
        let is_contributed = |declaration: DeclarationId| module_signals.sources.contains_key(&declaration) || design.leaf_owner(declaration).is_some_and(|owner| module_signals.sources.contains_key(&owner));
        let frame = &self.state.structure.frames[frame];
        let mut nodes = BTreeSet::new();
        for (declaration, terminal) in &frame.nodes {
            if let Terminal::Node(first) = terminal
                && is_contributed(*declaration)
            {
                let count = frame.node_shapes.get(declaration).map_or(1, |shape| shape.count());
                nodes.extend((0..count).map(|element| first + element as u32));
            }
        }
        for (declaration, elements) in &frame.node_elements {
            if is_contributed(*declaration) {
                nodes.extend(elements.iter().filter_map(|element| match element {
                    Terminal::Node(node) => Some(*node),
                    _ => None,
                }));
            }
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

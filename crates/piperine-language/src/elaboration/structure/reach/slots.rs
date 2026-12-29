//! What a reached node or carrier of a body is bound to in the body of the child it reaches into (§8.2.8).
//!
//! A body that reads `c.x` gains a slot of its own, `c.x`, for the child's `x` (`fields.rs`). The child's body lists its nodes and
//! carriers in an order that is its own (its ports, its signals, those its generation makes, those of its operators, those it reaches
//! into its own children), and it may be built after its reader. So a slot keeps the **name** the child's body gives the item, and
//! [`StructureLowering::resolve_reaches`] turns names into indices once the bodies are built: every item of a body is found by one
//! rule, whatever made it.
//!
//! The name below the child is the path the reader writes: `x`, `q[3]` for a node of a generated array, `h.n` for a node of an
//! operator the child places, `c0.sn` for a node the child's body reaches into a child of its own. The port of an operator is no node
//! or carrier of the body but the one its placement connects, so a body also lists what each of those names is (`operator_ports`).

use std::collections::{BTreeMap, HashMap};

use piperine_ir::{BodyId, Merge, Reach, ReachedItem, Terminal};

use super::demands::ReachedKind;
use crate::elaboration::structure::StructureLowering;
use crate::elaboration::structure::body::ModulePlan;
use crate::elaboration::structure::structural::BodyKey;
use crate::pom::DeclarationKind;

/// A node or a carrier of a body that stands for one of a child's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::elaboration) struct ReachedSlot {
    /// The index of the child among the body's children.
    pub(in crate::elaboration) child: u32,
    /// Whether the slot is a node or a carrier.
    pub(in crate::elaboration) kind: ReachedKind,
    /// The index of the slot among the body's nodes or its carriers.
    pub(in crate::elaboration) slot: u32,
    /// The name the child's body gives the item.
    pub(in crate::elaboration) name: String,
}

/// What a name of a body is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum OwnItem {
    /// A node of the body, or ground.
    Node(Terminal),
    /// A carrier of the body.
    Carrier(u32),
}

/// The names of one body, as its readers look them up.
struct OwnNames<'p> {
    /// The nodes, by name.
    nodes: HashMap<&'p str, OwnItem>,
    /// The carriers, by name.
    carriers: HashMap<&'p str, OwnItem>,
}

impl<'p> OwnNames<'p> {
    /// The names of the body `plan` is of.
    fn of(plan: &'p ModulePlan) -> OwnNames<'p> {
        let mut nodes = HashMap::with_capacity(plan.nodes.len());
        let mut carriers = HashMap::with_capacity(plan.carriers.len());
        for (index, node) in plan.nodes.iter().enumerate() {
            nodes.entry(node.name.as_str()).or_insert(OwnItem::Node(Terminal::Node(index as u32)));
        }
        for (index, carrier) in plan.carriers.iter().enumerate() {
            carriers.entry(carrier.name.as_str()).or_insert(OwnItem::Carrier(index as u32));
        }
        for (name, item) in &plan.operator_ports {
            match item {
                OwnItem::Node(_) => nodes.entry(name.as_str()).or_insert(*item),
                OwnItem::Carrier(_) => carriers.entry(name.as_str()).or_insert(*item),
            };
        }
        OwnNames { nodes, carriers }
    }

    /// What `slot` names of the body.
    fn item(&self, slot: &ReachedSlot) -> Option<OwnItem> {
        match slot.kind {
            ReachedKind::Node => self.nodes.get(slot.name.as_str()).copied(),
            ReachedKind::Carrier => self.carriers.get(slot.name.as_str()).copied(),
        }
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The names of the ports of the operators of the body being lowered that are a node or a carrier of the body: the terminal or
    /// the carrier each placement connects.
    pub(in crate::elaboration) fn operator_ports(&self) -> Vec<(String, OwnItem)> {
        let mut names = Vec::new();
        for frame in self.state.structure.frames.iter().skip(1).filter(|frame| !frame.is_reached()) {
            // a bundle port is each of its fields
            for port in &self.state.design.module_items(&self.state.design.declaration_data(frame.module).children) {
                let data = self.state.design.declaration_data(*port);
                if !matches!(data.kind, DeclarationKind::Port(_)) {
                    continue;
                }
                let name = format!("{}{}", frame.prefix, data.name.as_ref().map_or("", |name| name.text.as_str()));
                if let (Some(shape), Some(elements)) = (frame.node_shapes.get(port), frame.node_elements.get(port)) {
                    names.extend(elements.iter().enumerate().map(|(stored, terminal)| (format!("{name}{}", shape.subscripts(stored as u64)), OwnItem::Node(*terminal))));
                } else if let Some((first, shape)) = frame.resolved_arrays.get(port) {
                    names.extend((0..shape.count()).map(|at| (format!("{name}{}", shape.subscripts(at)), OwnItem::Carrier(first + at as u32))));
                } else if let Some(terminal) = frame.nodes.get(port) {
                    names.push((name, OwnItem::Node(*terminal)));
                } else if let Some(carrier) = frame.carriers.get(port) {
                    names.push((name, OwnItem::Carrier(*carrier)));
                }
            }
        }
        names
    }

    /// Binds every reached slot of the bodies built since the last call to the node or the carrier of the child's body it names. A
    /// slot whose name the child's body lacks waits for the run that has the demand it asked for (`demands.rs`), or follows a
    /// diagnostic.
    pub(in crate::elaboration) fn resolve_reaches(&mut self) {
        let found = self.reached_items();
        let mut unbound = None;
        for (key, slots) in found {
            let Some(body) = self.state.structure.plans.get(&key).map(|plan| plan.body) else { continue };
            for (slot, item) in slots {
                let reach = match (slot.kind, item) {
                    (ReachedKind::Node, Some(OwnItem::Node(Terminal::Node(child_node)))) => Reach { child: slot.child, item: ReachedItem::Node { node: slot.slot, child_node } },
                    // the port of an operator the child connects to ground: the reached node is ground
                    (ReachedKind::Node, Some(OwnItem::Node(Terminal::Ground))) => {
                        let (plus, minus) = (Terminal::Ground, Terminal::Node(slot.slot));
                        if let Some(plan) = self.state.structure.plans.get_mut(&key) {
                            plan.merges.push((plus, minus));
                        }
                        let built = self.state.builder.merge(body, Merge { plus, minus });
                        self.built(built);
                        continue;
                    }
                    (ReachedKind::Carrier, Some(OwnItem::Carrier(child_carrier))) => Reach { child: slot.child, item: ReachedItem::Carrier { carrier: slot.slot, child_carrier } },
                    _ => {
                        unbound.get_or_insert(slot.name);
                        continue;
                    }
                };
                if let Some(plan) = self.state.structure.plans.get_mut(&key) {
                    plan.reaches.push(reach);
                }
                let built = self.state.builder.reach(body, reach);
                self.built(built);
            }
        }
        if let Some(name) = unbound
            && self.state.diagnostics.is_empty()
            && !self.state.structure.nested_demands.has_wanted()
        {
            self.internal_error(&format!("the body of a child holds no `{name}`, which its reader reaches"));
        }
    }

    /// The slots of every body not bound yet, taken from its plan, each with what the child's body calls by its name.
    fn reached_items(&mut self) -> Vec<(BodyKey, Vec<(ReachedSlot, Option<OwnItem>)>)> {
        let waiting: Vec<(BodyKey, Vec<ReachedSlot>)> = self.state.structure.plans.iter_mut().filter(|(_, plan)| !plan.reached.is_empty()).map(|(key, plan)| (key.clone(), std::mem::take(&mut plan.reached))).collect();
        if waiting.is_empty() {
            return Vec::new();
        }
        let plans = &self.state.structure.plans;
        let bodies: BTreeMap<BodyId, &ModulePlan> = plans.values().map(|plan| (plan.body, plan)).collect();
        let mut names: BTreeMap<BodyId, OwnNames<'_>> = BTreeMap::new();
        let mut found = Vec::with_capacity(waiting.len());
        for (key, slots) in waiting {
            let children = plans.get(&key).map_or(&[][..], |plan| plan.children.as_slice());
            let items = slots
                .into_iter()
                .map(|slot| {
                    let child = children.get(slot.child as usize).and_then(|child| bodies.get(&child.body));
                    let item = child.and_then(|callee| names.entry(callee.body).or_insert_with(|| OwnNames::of(callee)).item(&slot));
                    (slot, item)
                })
                .collect();
            found.push((key, items));
        }
        found
    }
}

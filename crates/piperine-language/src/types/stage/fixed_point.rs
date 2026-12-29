//! What it takes to close a cycle of the stage inference. The stage is a join over a finite order, so the values of a
//! strongly connected component (locals that reassign each other, functions that call each other) have one least fixed
//! point: the inference decides each part once, reading a value still being decided as `const`, and when the component
//! closes it decides again only what read a value that has since risen. A decision rises at most as far as the order is
//! high, so the work is linear in the component.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::pom::{BodyExpressionId, DeclarationId};

use super::environments::EnvironmentId;

/// One decision of the inference, read by others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum StageNode {
    /// The stage of an expression in an instance environment.
    Expression(EnvironmentId, BodyExpressionId),
    /// The stage of the value of a declaration in an instance environment.
    Value(EnvironmentId, DeclarationId),
}

/// The values the roots of a value are read from.
#[derive(Debug, Clone)]
pub(super) struct ValueDefinition {
    /// What the value's stage is the latest of.
    pub(super) roots: Vec<BodyExpressionId>,
    /// What the value is, whose function values it holds.
    pub(super) yields: Vec<BodyExpressionId>,
}

/// Who read each decision, and what is to be decided again.
#[derive(Debug, Default)]
pub(super) struct Propagation {
    /// The decisions that read each decision.
    readers: BTreeMap<StageNode, BTreeSet<StageNode>>,
    /// The decisions that read each value while it was being decided, as `const`.
    cycle_breaks: BTreeMap<(EnvironmentId, DeclarationId), BTreeSet<StageNode>>,
    /// The values decided whose component is still open, in the order they were decided.
    unsettled: Vec<(EnvironmentId, DeclarationId)>,
    /// The decisions to take again, first in first out.
    queue: VecDeque<StageNode>,
    /// The decisions in `queue`.
    queued: BTreeSet<StageNode>,
}

impl Propagation {
    /// Records that `reader` read `node`.
    pub(super) fn read(&mut self, node: StageNode, reader: Option<StageNode>) {
        if let Some(reader) = reader {
            self.readers.entry(node).or_default().insert(reader);
        }
    }

    /// Records that `reader` read the value `key`, still being decided, as `const`.
    pub(super) fn cut(&mut self, key: (EnvironmentId, DeclarationId), reader: Option<StageNode>) {
        self.read(StageNode::Value(key.0, key.1), reader);
        if let Some(reader) = reader {
            self.cycle_breaks.entry(key).or_default().insert(reader);
        }
    }

    /// Where the values a component opened now starts.
    pub(super) fn mark(&self) -> usize {
        self.unsettled.len()
    }

    /// Records that the value `key` is decided.
    pub(super) fn decided(&mut self, key: (EnvironmentId, DeclarationId)) {
        self.unsettled.push(key);
    }

    /// Closes the component whose values start at `mark`: what read one of them as `const` is to be decided again.
    pub(super) fn close(&mut self, mark: usize) {
        for key in self.unsettled.split_off(mark) {
            for reader in self.cycle_breaks.remove(&key).unwrap_or_default() {
                self.schedule(reader);
            }
        }
    }

    /// Schedules every reader of `node`, which has risen.
    pub(super) fn raised(&mut self, node: StageNode) {
        for reader in self.readers.get(&node).cloned().unwrap_or_default() {
            self.schedule(reader);
        }
    }

    /// The next decision to take again.
    pub(super) fn next(&mut self) -> Option<StageNode> {
        let node = self.queue.pop_front()?;
        self.queued.remove(&node);
        Some(node)
    }

    /// Queues `node` once.
    fn schedule(&mut self, node: StageNode) {
        if self.queued.insert(node) {
            self.queue.push_back(node);
        }
    }
}

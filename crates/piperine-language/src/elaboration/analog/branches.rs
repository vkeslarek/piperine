//! The branches of the body being lowered, each with the instance that owns it (§8.3): a branch between two nodes belongs to the
//! module whose code contributes to it or reads its flow, so an operator placed in a body and the body itself, or two operators,
//! that contribute between the same two nodes have a branch each. The flows of the two add at the nodes as they always did; what
//! `i(a, b)` reads is the flow of the branch of the module that writes it, and what `i(<instance>)` reads is the instance's own.

use piperine_ir::{Branch, BranchKind, Terminal};

/// A branch and the frame of the instance that owns it.
#[derive(Debug, Clone)]
struct OwnedBranch {
    /// The index of the frame (`StructureTables::frames`): 0 is the body's own module.
    frame: usize,
    /// The branch as the body holds it.
    branch: Branch,
}

/// A branch found between two nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) struct FoundBranch {
    /// Its index among the branches of the body.
    pub(in crate::elaboration) index: u32,
    /// Whether the body holds it the other way round than it was asked for.
    pub(in crate::elaboration) reversed: bool,
}

/// The branches of a body, in order of first contribution or read, each with its owner.
#[derive(Debug, Clone, Default)]
pub(in crate::elaboration) struct BranchTable {
    /// The branches, by index.
    entries: Vec<OwnedBranch>,
}

impl BranchTable {
    /// Adds `branch`, owned by the instance of `frame`; its index.
    pub(in crate::elaboration) fn add(&mut self, frame: usize, branch: Branch) -> u32 {
        self.entries.push(OwnedBranch { frame, branch });
        self.entries.len() as u32 - 1
    }

    /// The branch between `plus` and `minus` that the instance of `frame` owns, named either way round.
    pub(in crate::elaboration) fn between(&self, frame: usize, plus: Terminal, minus: Terminal) -> Option<FoundBranch> {
        let same = |entry: &OwnedBranch| entry.frame == frame && Self::joins(&entry.branch, plus, minus);
        self.entries.iter().position(same).map(|at| FoundBranch { index: at as u32, reversed: self.entries[at].branch.plus != plus })
    }

    /// Whether `branch` joins `plus` and `minus`, named either way round.
    fn joins(branch: &Branch, plus: Terminal, minus: Terminal) -> bool {
        (branch.plus, branch.minus) == (plus, minus) || (branch.plus, branch.minus) == (minus, plus)
    }

    /// The branch `index`.
    pub(in crate::elaboration) fn get(&self, index: u32) -> Option<&Branch> {
        self.entries.get(index as usize).map(|entry| &entry.branch)
    }

    /// The frame of the instance that owns the branch `index`.
    pub(in crate::elaboration) fn owner(&self, index: u32) -> Option<usize> {
        self.entries.get(index as usize).map(|entry| entry.frame)
    }

    /// Fixes the kind of the branch `index`.
    pub(in crate::elaboration) fn set_kind(&mut self, index: u32, kind: BranchKind) {
        if let Some(entry) = self.entries.get_mut(index as usize) {
            entry.branch.kind = kind;
        }
    }

    /// How many branches the body has so far.
    pub(in crate::elaboration) fn count(&self) -> u32 {
        self.entries.len() as u32
    }

    /// The indices of the branches the instance of `frame` owns, in order.
    pub(in crate::elaboration) fn owned_by(&self, frame: usize) -> Vec<u32> {
        self.entries.iter().enumerate().filter(|(_, entry)| entry.frame == frame).map(|(index, _)| index as u32).collect()
    }

    /// The branches as the body holds them, by index.
    pub(in crate::elaboration) fn into_branches(self) -> Vec<Branch> {
        self.entries.into_iter().map(|entry| entry.branch).collect()
    }
}

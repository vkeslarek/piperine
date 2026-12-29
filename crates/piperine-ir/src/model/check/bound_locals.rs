//! The locals bound where the code walk stands: [`BoundLocals`].
//!
//! The walk visits an expression once for each set of locals bound around it, so it needs a name for the set, and each `let` makes a
//! set of its own. The set is a binary tree over the local's number in which equal parts are one part, so equal sets are one number,
//! whatever the order their locals were bound in: a `let` costs the depth of the tree, not the number of locals.

use std::collections::HashMap;

/// The number of a set of locals; equal sets have one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct BoundSet(u32);

/// The locals bound in the scope being walked (a `let` after its init until its block ends, closure parameters in the closure's body,
/// function parameters throughout), and every set the walk has met.
pub(super) struct BoundLocals {
    /// The number of locals the owner has.
    count: usize,
    /// The depth of the tree: `2^levels` is at least `count`.
    levels: u32,
    /// The halves of each part, the low one first; the part `n` is at `n - 2`.
    parts: Vec<[u32; 2]>,
    /// The part of each pair of halves.
    known: HashMap<[u32; 2], u32>,
    /// The set where the walk stands.
    current: BoundSet,
}

impl BoundLocals {
    /// The part, of any size, with no local bound.
    const NONE: u32 = 0;

    /// The one local of a part of size one, bound.
    const BOUND: u32 = 1;

    /// The locals `slots` stands for, those marked bound.
    pub(super) fn new(slots: &[bool]) -> BoundLocals {
        let size = slots.len().next_power_of_two();
        let mut bound = BoundLocals { count: slots.len(), levels: size.ilog2(), parts: Vec::new(), known: HashMap::new(), current: BoundSet(Self::NONE) };
        let mut row: Vec<u32> = slots.iter().map(|slot| if *slot { Self::BOUND } else { Self::NONE }).chain(std::iter::repeat_n(Self::NONE, size - slots.len())).collect();
        while row.len() > 1 {
            row = row.chunks_exact(2).map(|halves| bound.part([halves[0], halves[1]])).collect();
        }
        bound.current = BoundSet(row[0]);
        bound
    }

    /// The first `bound` of `count` locals, bound.
    pub(super) fn first(count: usize, bound: usize) -> BoundLocals {
        let mut locals = BoundLocals { count, levels: count.next_power_of_two().ilog2(), parts: Vec::new(), known: HashMap::new(), current: BoundSet(Self::NONE) };
        for local in 0..bound.min(count) {
            locals.bind(local as u32);
        }
        locals
    }

    /// The set where the walk stands.
    pub(super) fn current(&self) -> BoundSet {
        self.current
    }

    /// The walk stands where `set`, one this tree gave, is bound.
    pub(super) fn restore(&mut self, set: BoundSet) {
        self.current = set;
    }

    /// Whether `local` is bound; one the owner does not have is not.
    pub(super) fn holds(&self, local: u32) -> bool {
        let mut at = self.current.0;
        for level in (0..self.levels).rev() {
            at = self.halves(at)[Self::side(local, level)];
        }
        (local as usize) < self.count && at == Self::BOUND
    }

    /// Binds `local`; `false` when the owner has no such local, which binds nothing.
    pub(super) fn bind(&mut self, local: u32) -> bool {
        if local as usize >= self.count {
            return false;
        }
        let mut path = Vec::with_capacity(self.levels as usize);
        let mut at = self.current.0;
        for level in (0..self.levels).rev() {
            let halves = self.halves(at);
            path.push((halves, Self::side(local, level)));
            at = halves[Self::side(local, level)];
        }
        let mut changed = Self::BOUND;
        for (mut halves, side) in path.into_iter().rev() {
            halves[side] = changed;
            changed = self.part(halves);
        }
        self.current = BoundSet(changed);
        true
    }

    /// Whether each local of the owner is bound, by its number.
    pub(super) fn slots(&self) -> Vec<bool> {
        (0..self.count as u32).map(|local| self.holds(local)).collect()
    }

    /// The half of a part of `level + 1` levels that `local` is in.
    fn side(local: u32, level: u32) -> usize {
        ((local >> level) & 1) as usize
    }

    /// The halves of the part `part`.
    fn halves(&self, part: u32) -> [u32; 2] {
        match part {
            Self::NONE => [Self::NONE; 2],
            part => self.parts[part as usize - 2],
        }
    }

    /// The part with the halves `halves`: the one there is, or a new one.
    fn part(&mut self, halves: [u32; 2]) -> u32 {
        if halves == [Self::NONE; 2] {
            return Self::NONE;
        }
        if let Some(part) = self.known.get(&halves) {
            return *part;
        }
        let part = self.parts.len() as u32 + 2;
        self.parts.push(halves);
        self.known.insert(halves, part);
        part
    }
}

#[cfg(test)]
mod tests {
    use super::{BoundLocals, BoundSet};

    impl BoundLocals {
        /// The set after `locals`, bound one after the other from none.
        fn after(&mut self, locals: &[u32]) -> BoundSet {
            self.restore(BoundSet(Self::NONE));
            for local in locals {
                assert!(self.bind(*local));
            }
            self.current()
        }
    }

    /// Two sets with the same locals are one number whatever the order they were bound in and whatever set was met between, two with
    /// different locals are two, and a set is read back as it was bound.
    #[test]
    fn equal_sets_of_locals_have_one_number() {
        for count in [1, 2, 3, 5, 8, 9] {
            let mut tree = BoundLocals::new(&vec![false; count]);
            let sets = 1u32 << count;
            let mut numbers = std::collections::BTreeMap::new();
            for set in 0..sets {
                let forward: Vec<u32> = (0..count as u32).filter(|local| set >> local & 1 == 1).collect();
                let backward: Vec<u32> = forward.iter().rev().copied().collect();
                let number = tree.after(&forward);
                assert_eq!(number, tree.after(&backward), "{count} locals, {forward:?}");
                let slots: Vec<bool> = (0..count as u32).map(|local| forward.contains(&local)).collect();
                assert_eq!(tree.slots(), slots);
                assert_eq!(numbers.insert(number.0, set), None, "{count} locals, {forward:?}");
                assert_eq!(BoundLocals::new(&slots).slots(), slots);
            }
        }
    }

    /// A local the owner does not have is not bound and binds nothing, in a tree with room for it and in one of no locals.
    #[test]
    fn a_local_out_of_range_binds_nothing() {
        for (count, local) in [(5, 5), (5, 7), (5, 8), (0, 0), (1, 1)] {
            let mut tree = BoundLocals::new(&vec![true; count]);
            let before = tree.current();
            assert!(!tree.bind(local), "local {local} of {count}");
            assert!(!tree.holds(local), "local {local} of {count}");
            assert_eq!(tree.current(), before);
            assert_eq!(tree.slots(), vec![true; count]);
        }
    }

    /// Ten thousand `let`s one after the other keep, for each, the parts on the path to its local and not a set of ten thousand.
    #[test]
    fn a_chain_of_lets_keeps_the_depth_of_the_tree_for_each() {
        let count = 10_000;
        let mut tree = BoundLocals::new(&vec![false; count]);
        for local in 0..count as u32 {
            tree.bind(local);
        }
        assert!(tree.parts.len() <= count * tree.levels as usize, "{} parts", tree.parts.len());
        assert_eq!(tree.slots(), vec![true; count]);
    }
}

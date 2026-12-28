//! The part of an `analog` block that computes some of its `let`s: what a parent's read of `inst.analog.name` lowers (part III
//! §8.2.8), and the part that computes the value of a contribution a derivative follows (`signal_copies.rs`). Any other contribution, a call
//! for its effect and a `let` nothing wanted reads are left out, so the reader places no site the value does not need; what is kept is
//! lowered as written, under its own control flow.
//!
//! A slice is a work list run backwards over the block's [`BlockDependencies`]: a wanted binding wakes the statements that bind
//! or assign it, a statement is kept once it is reached and the statement that holds it is kept, and what a kept statement reads is
//! wanted in turn. It costs the statements it keeps, not the block. A slice may grow `let` by `let` ([`GrowingSlice`]): the slice of
//! several `let`s is the statements of the slices of each, so a reader that meets them one at a time pays for each statement once.

use std::collections::BTreeSet;
use std::rc::Rc;

use crate::pom::{BodyExpressionId, BodyStatementId, DeclarationId};

use super::block_dependencies::BlockDependencies;

/// The statements of an `analog` block left out when it is lowered for some of its `let`s.
#[derive(Debug)]
pub(in crate::elaboration) struct AnalogSlice {
    /// The def-use table of the block sliced.
    table: Rc<BlockDependencies>,
    /// The statements kept, by their place in the table.
    kept: BTreeSet<usize>,
    /// The expressions of the statements kept, with those of every block inside them, in the order the block writes them.
    kept_expressions: Vec<BodyExpressionId>,
}

impl AnalogSlice {
    /// The slice of the block `table` describes that computes the `let`s `targets` bind and the values the contributions
    /// `contributions`, at any depth of the block, give: the reader takes each value and contributes nothing.
    pub(in crate::elaboration) fn of(table: Rc<BlockDependencies>, targets: &BTreeSet<DeclarationId>, contributions: &BTreeSet<BodyStatementId>) -> Self {
        let mut slice = GrowingSlice::over(Rc::clone(&table));
        slice.contributions = contributions.iter().filter_map(|statement| table.place(*statement)).collect();
        slice.keep_contributions();
        for target in targets {
            slice.want(*target);
        }
        slice.wake();
        slice.finished()
    }

    /// The slice of the block `table` describes that computes `binding` for a lowering that ends at the statement `point`: the
    /// statements `point` stands in are kept, with what they read, whether they give `binding` a value or not.
    pub(in crate::elaboration) fn up_to(table: Rc<BlockDependencies>, binding: DeclarationId, point: BodyStatementId) -> Self {
        let mut slice = GrowingSlice::over(Rc::clone(&table));
        slice.want(binding);
        if let Some(place) = table.place(point) {
            slice.keep_around(place);
        }
        slice.wake();
        slice.finished()
    }

    /// Whether `statement` is left out: a statement the table places, under no statement that is itself left out.
    pub(in crate::elaboration) fn drops(&self, statement: BodyStatementId) -> bool {
        self.table.place(statement).is_some_and(|place| !self.kept.contains(&place) && self.table.statement(place).parent.is_none_or(|parent| self.kept.contains(&parent)))
    }

    /// The expressions the kept statements write, at any depth of a control statement.
    pub(in crate::elaboration) fn kept_expressions(&self) -> &[BodyExpressionId] {
        &self.kept_expressions
    }

    /// How many statements the slice keeps: the steps its work list took.
    pub(in crate::elaboration) fn steps(&self) -> usize {
        self.kept.len()
    }
}

/// A slice being made: its backward work list, and what it keeps so far.
pub(in crate::elaboration) struct GrowingSlice {
    /// The def-use table of the block.
    table: Rc<BlockDependencies>,
    /// The contributions whose values are wanted.
    contributions: BTreeSet<usize>,
    /// The bindings the targets depend on, the targets included.
    wanted: BTreeSet<DeclarationId>,
    /// The wanted bindings whose statements are not woken yet.
    pending: Vec<DeclarationId>,
    /// The statements that bind or assign a wanted binding, or leave a loop.
    reached: BTreeSet<usize>,
    /// The reached statements whose holding statement is kept too.
    kept: BTreeSet<usize>,
    /// Those of `kept` the reader was not given yet ([`GrowingSlice::extend`]).
    fresh: Vec<usize>,
}

impl GrowingSlice {
    /// The slice of the block `table` describes that keeps nothing yet.
    pub(in crate::elaboration) fn over(table: Rc<BlockDependencies>) -> Self {
        GrowingSlice { table, contributions: BTreeSet::new(), wanted: BTreeSet::new(), pending: Vec::new(), reached: BTreeSet::new(), kept: BTreeSet::new(), fresh: Vec::new() }
    }

    /// The slice of what is kept.
    fn finished(self) -> AnalogSlice {
        let GrowingSlice { table, kept, .. } = self;
        // the places are in the order of a walk of the block, so is this list
        let kept_expressions = kept.iter().flat_map(|place| table.statement(*place).expressions.iter().copied()).collect();
        AnalogSlice { table, kept, kept_expressions }
    }

    /// Keeps the statements the one at `place` stands in, from the outermost one down, not itself.
    fn keep_around(&mut self, place: usize) {
        let table = Rc::clone(&self.table);
        let mut around: Vec<usize> = std::iter::successors(table.statement(place).parent, |at| table.statement(*at).parent).collect();
        while let Some(at) = around.pop() {
            self.reached.insert(at);
            self.keep(at);
        }
    }

    /// Adds what computes the `let` `binding`: the expressions of the statements the slice did not keep before.
    pub(in crate::elaboration) fn extend(&mut self, binding: DeclarationId) -> Vec<BodyExpressionId> {
        self.want(binding);
        self.wake();
        let table = &self.table;
        self.fresh.drain(..).flat_map(|place| table.statement(place).expressions.iter().copied()).collect()
    }

    /// Wants `binding`, whose statements [`wake`](Self::wake) keeps.
    fn want(&mut self, binding: DeclarationId) {
        if self.wanted.insert(binding) {
            self.pending.push(binding);
        }
    }

    /// Keeps the contributions, each under the statements it stands in.
    fn keep_contributions(&mut self) {
        let table = Rc::clone(&self.table);
        for place in self.contributions.clone() {
            // the statements a contribution stands in, from the outermost one down, then itself
            let mut around: Vec<usize> = std::iter::successors(Some(place), |at| table.statement(*at).parent).collect();
            while let Some(at) = around.pop() {
                self.reached.insert(at);
                self.keep(at);
            }
        }
    }

    /// Wakes statements until no wanted binding is left.
    fn wake(&mut self) {
        let table = Rc::clone(&self.table);
        while let Some(binding) = self.pending.pop() {
            for place in table.defining_places(binding) {
                if self.reached.insert(*place) && table.statement(*place).parent.is_none_or(|parent| self.kept.contains(&parent)) {
                    self.keep(*place);
                }
            }
        }
    }

    /// Keeps the statement at `place`, wants what it reads, and keeps the statements inside it that were reached and waiting for it.
    fn keep(&mut self, place: usize) {
        let table = Rc::clone(&self.table);
        let statement = table.statement(place);
        if (statement.effect && !self.contributions.contains(&place)) || !self.kept.insert(place) {
            return;
        }
        self.fresh.push(place);
        for binding in &statement.reads {
            self.want(*binding);
        }
        for child in &statement.children {
            let inside = table.statement(*child);
            // a `break`, a `continue` or a `return` of a kept loop is kept whatever is wanted
            if inside.leaves_loop {
                self.reached.insert(*child);
            }
            if self.reached.contains(child) {
                self.keep(*child);
            }
        }
    }
}

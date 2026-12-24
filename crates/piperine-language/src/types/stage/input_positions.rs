//! The positions a value input leads to (Part I §3 rule 0, Appendix B.2.1): what a limited position of a module reads
//! through one of its value inputs is judged at each caller's argument. A position is limited when its row admits less than
//! `continuous`, the stage the argument of a value input admits (row 20); a value input that such a position of the callee
//! reads, written there or through a `let`, a function's argument or a closure, makes each argument a caller gives it a
//! position of that row, with that row's code. One rule for every row: the argument of `at` (row 14), a definition (row 12),
//! the `td` or `max` of `delay` (row 15), the tolerances of `cross` (row 17), the kernel inputs of `convolve` (row 19), an
//! argument of an `in` port (row 13), and any other row that reads a value input.
//!
//! The callee may be typed after its caller, and an argument that is itself a value input of the caller leads on to the
//! caller's callers, so the positions are matched once every declaration is typed, until no argument takes a new one.

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, Design, PomResolution};

use super::judge::{JudgedInput, PositionJudge, PositionSite, PositionSites};
use super::{BindingValues, OptionalValue, OptionalValues, Stage};

/// The reads of the value inputs of a design: which inputs the expression at a position reads.
pub(super) struct InputPositions<'s> {
    /// The design the positions are written in.
    design: &'s Design,
    /// The value a `let` stands for, to read through it.
    bindings: &'s BindingValues,
    /// The type the check gave each expression.
    types: &'s [Option<crate::types::CheckedType>],
    /// What each call resolved to.
    calls: &'s BTreeMap<BodyExpressionId, crate::types::Callee>,
}

impl<'s> InputPositions<'s> {
    /// The reads over `design`, a `let` read through by `bindings`.
    pub(super) fn new(design: &'s Design, bindings: &'s BindingValues, types: &'s [Option<crate::types::CheckedType>], calls: &'s BTreeMap<BodyExpressionId, crate::types::Callee>) -> Self {
        InputPositions { design, bindings, types, calls }
    }

    /// Make each argument given to a value input that a limited position reads a position of that position's row, the
    /// earliest-limited one when several read it, until no argument takes a new position. A position that holds only where
    /// the caller gives some other input `None` (the `td` of a `delay` whose `max` is that input) is taken by the arguments of
    /// the calls that do, and passed on, still conditional, by a call that forwards an input of its own caller.
    pub(super) fn note_arguments(&self, positions: &mut PositionSites, given: &[JudgedInput]) {
        let inputs: BTreeSet<DeclarationId> = given.iter().map(|entry| entry.input).collect();
        loop {
            let read = self.limited_reads(positions, &inputs);
            let mut changed = false;
            for entry in given {
                let Some(argument) = entry.argument else { continue };
                for (_, position) in read.iter().filter(|(input, _)| *input == entry.input) {
                    changed |= self.note_argument(positions, given, entry, argument, position);
                }
            }
            if !changed {
                return;
            }
        }
    }

    /// Make `argument` of the call `entry` stand at `position`, the position its callee reads the input at; whether it took it.
    /// A conditional position is taken as it is where the call leaves its condition out or gives it `None`, and as a conditional
    /// one where the call gives it an input of its own caller.
    fn note_argument(&self, positions: &mut PositionSites, given: &[JudgedInput], entry: &JudgedInput, argument: BodyExpressionId, position: &PositionSite) -> bool {
        let Some(condition) = position.when_none else { return positions.note_input_argument(argument, entry.input, position) };
        let Some(given_condition) = given.iter().find(|other| other.call == entry.call && other.input == condition) else { return false };
        // a refused default is said once, at the default: only a call that leaves the input out stands on it
        if given_condition.argument.is_none() && positions.is_refused_input(condition) {
            return false;
        }
        let Some(value) = given_condition.argument else { return positions.note_input_argument(argument, entry.input, position) };
        match OptionalValues::new(self.design, self.bindings, self.types, self.calls).of(value) {
            // a `max` the check cannot settle is decided per instance, where elaboration folds it (§14.6.2)
            OptionalValue::Present | OptionalValue::Either => false,
            OptionalValue::Input(forwarded) => positions.note_conditional_argument(argument, entry.input, position, forwarded),
            OptionalValue::Absent => positions.note_input_argument(argument, entry.input, position),
        }
    }

    /// Each of `inputs` that a limited position reads, with that position, the position whose row admits least first (the lower
    /// row on a tie).
    fn limited_reads(&self, positions: &PositionSites, inputs: &BTreeSet<DeclarationId>) -> Vec<(DeclarationId, PositionSite)> {
        let mut read: Vec<(DeclarationId, PositionSite)> = Vec::new();
        for site in positions.readable_sites() {
            if PositionJudge::limit(site.row).is_none_or(|limit| limit >= Stage::Continuous) {
                continue;
            }
            for input in self.inputs_read(site.expression, inputs) {
                read.push((input, *site));
            }
        }
        read.sort_by_key(|(_, site)| (PositionJudge::limit(site.row), site.row.number));
        read
    }

    /// The members of `inputs` that `root` reads, written in it or through the value of a `let` it reads.
    fn inputs_read(&self, root: BodyExpressionId, inputs: &BTreeSet<DeclarationId>) -> BTreeSet<DeclarationId> {
        let mut found = BTreeSet::new();
        let mut pending = vec![root];
        let mut visited = BTreeSet::new();
        while let Some(at) = pending.pop() {
            if !visited.insert(at) {
                continue;
            }
            let kind = &self.design.expression_node(at).kind;
            if let BodyExpressionKind::Path(path) = kind
                && let Some(PomResolution::Declaration(declaration)) = self.design.path_node(*path).segments.last().map(|segment| segment.resolution)
            {
                if inputs.contains(&declaration) {
                    found.insert(declaration);
                }
                pending.extend(self.bindings.value_of(declaration));
            }
            pending.extend(BodyWalk::new(self.design).expression_children(kind));
        }
        found
    }
}

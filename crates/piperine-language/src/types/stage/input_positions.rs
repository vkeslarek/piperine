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

use super::judge::{PositionJudge, PositionSite, PositionSites};
use super::{BindingValues, Stage};

/// The reads of the value inputs of a design: which inputs the expression at a position reads.
pub(super) struct InputPositions<'s> {
    /// The design the positions are written in.
    design: &'s Design,
    /// The value a `let` stands for, to read through it.
    bindings: &'s BindingValues,
}

impl<'s> InputPositions<'s> {
    /// The reads over `design`, a `let` read through by `bindings`.
    pub(super) fn new(design: &'s Design, bindings: &'s BindingValues) -> Self {
        InputPositions { design, bindings }
    }

    /// Make each argument given to a value input that a limited position reads a position of that position's row, the
    /// earliest-limited one when several read it, until no argument takes a new position.
    pub(super) fn note_arguments(&self, positions: &mut PositionSites, given: &[(DeclarationId, BodyExpressionId)]) {
        let inputs: BTreeSet<DeclarationId> = given.iter().map(|(input, _)| *input).collect();
        loop {
            let read = self.limited_reads(positions, &inputs);
            let mut changed = false;
            for (input, argument) in given {
                let Some(position) = read.get(input) else { continue };
                changed |= positions.note_input_argument(*argument, *input, position);
            }
            if !changed {
                return;
            }
        }
    }

    /// For each of `inputs` that a limited position reads, the position whose row admits least (the lower row on a tie).
    fn limited_reads(&self, positions: &PositionSites, inputs: &BTreeSet<DeclarationId>) -> BTreeMap<DeclarationId, PositionSite> {
        let mut read: BTreeMap<DeclarationId, PositionSite> = BTreeMap::new();
        for site in positions.sites() {
            let Some(limit) = PositionJudge::limit(site.row).filter(|limit| *limit < Stage::Continuous) else { continue };
            for input in self.inputs_read(site.expression, inputs) {
                let earlier = match read.get(&input) {
                    Some(known) => PositionJudge::limit(known.row).is_none_or(|known_limit| (limit, site.row.number) < (known_limit, known.row.number)),
                    None => true,
                };
                if earlier {
                    read.insert(input, *site);
                }
            }
        }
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

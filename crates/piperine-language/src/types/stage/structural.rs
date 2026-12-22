//! Structural params by the position table (Part III §8.1.2): a param is structural when it is read at a position of
//! Appendix B.2.1 marked †, and no other read makes one. The checker reads each expression recorded at such a row (the sites
//! of the judge and the template at the head of a placement), follows the names it reads through the `let`s that hold a value,
//! and keeps the params it meets. A param that alone selects the kind of a branch (§11 rule 3) is the one reader that is not a
//! position of this table, and elaboration marks it (`elaboration/structure/structural.rs`).

use std::collections::BTreeSet;

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, Design, PomResolution};

use super::inference::StageTable;

/// The params the † rows of T1 make structural.
pub(in crate::types) struct StructuralParams<'a, 'd> {
    /// The design the expressions are read in.
    design: &'d Design,
    /// The stage table, which knows the value a `let` stands for.
    table: &'a StageTable,
}

impl<'a, 'd> StructuralParams<'a, 'd> {
    /// A reader over `table`.
    pub(in crate::types) fn new(design: &'d Design, table: &'a StageTable) -> Self {
        StructuralParams { design, table }
    }

    /// The params read by `roots`, each an expression standing at a † row.
    pub(in crate::types) fn of_every(&self, roots: &[BodyExpressionId]) -> BTreeSet<DeclarationId> {
        let mut found = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut pending: Vec<BodyExpressionId> = roots.to_vec();
        while let Some(at) = pending.pop() {
            if !visited.insert(at) {
                continue;
            }
            let kind = &self.design.expression_node(at).kind;
            if let Some(declaration) = self.read_declaration(kind) {
                self.take(declaration, &mut found, &mut pending);
            }
            // the block of a template literal (`M { g: gain }`) is row 8, which carries no †: a param it reads is not structural
            if !matches!(kind, BodyExpressionKind::Struct { class: crate::pom::StructClass::Template(_), .. }) {
                pending.extend(BodyWalk::new(self.design).expression_children(kind));
            }
        }
        found
    }

    /// The declaration a path expression names.
    fn read_declaration(&self, kind: &BodyExpressionKind) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = kind else { return None };
        match self.design.path_node(*path).segments.last()?.resolution {
            PomResolution::Declaration(declaration) => Some(declaration),
            _ => None,
        }
    }

    /// Record `declaration` when it is a param, or follow the value it stands for when it is a `let`.
    fn take(&self, declaration: DeclarationId, found: &mut BTreeSet<DeclarationId>, pending: &mut Vec<BodyExpressionId>) {
        if matches!(self.design.declaration_data(declaration).kind, DeclarationKind::Param(_)) {
            found.insert(declaration);
        } else if let Some(value) = self.table.value_root(declaration) {
            pending.push(value);
        }
    }
}

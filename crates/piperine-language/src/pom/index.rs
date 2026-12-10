//! Stage 9: the reverse tables. Everything here is derived from the resolved
//! design: where a declaration is named, who writes it, who instantiates it.
//! The tables are computed once at the end of the build and only read after.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::body::{BodyExpressionKind, BodyPatternKind, BodyStatementKind};
use super::declaration::DeclarationKind;
use super::Design;
use super::ids::{DeclarationId, BodyExpressionId, PatternId, PathId, BodyStatementId};
use super::resolution::{CallClass, PomResolution};

/// A node that names a declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReferenceId {
    /// A path with a segment that resolved to the declaration.
    Path(PathId),
    /// A `.name` or `.method()` expression that resolved to it.
    Member(BodyExpressionId),
    /// An identifier pattern that names it (a constant, a unit variant, a unit struct).
    Pattern(PatternId),
}

/// A statement or item that writes a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WriterId {
    /// `place = value;` in a module body.
    Definition(DeclarationId),
    /// `place <- value;` in a reaction.
    Commit(BodyStatementId),
}

/// The three tables, each indexed by `DeclarationId`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PomIndex {
    references: Vec<Vec<ReferenceId>>,
    writers: Vec<Vec<WriterId>>,
    instantiated_by: Vec<Vec<BodyExpressionId>>,
}

impl PomIndex {
    /// Every id a table holds names a node of `design`; one message per id that does not.
    pub(crate) fn check(&self, design: &Design, problems: &mut Vec<String>) {
        let (decls, exprs, stmts) = (design.declaration_count(), design.expression_count(), design.statement_count());
        let (pats, paths) = (design.pattern_count(), design.path_count());
        for (d, list) in self.references.iter().enumerate() {
            for r in list {
                let (kind, id, len) = match r {
                    ReferenceId::Path(p) => ("path", p.0, paths),
                    ReferenceId::Member(e) => ("expression", e.0, exprs),
                    ReferenceId::Pattern(p) => ("pattern", p.0, pats),
                };
                if id as usize >= len {
                    problems.push(format!("index: declaration {d} is referenced by {kind} {id}, which does not exist"));
                }
            }
        }
        for (d, list) in self.writers.iter().enumerate() {
            for w in list {
                let (kind, id, len) = match w {
                    WriterId::Definition(x) => ("declaration", x.0, decls),
                    WriterId::Commit(s) => ("statement", s.0, stmts),
                };
                if id as usize >= len {
                    problems.push(format!("index: declaration {d} is written by {kind} {id}, which does not exist"));
                }
            }
        }
        for (d, list) in self.instantiated_by.iter().enumerate() {
            for e in list.iter().filter(|e| e.index() >= exprs) {
                problems.push(format!("index: declaration {d} is instantiated by expression {}, which does not exist", e.0));
            }
        }
        for (name, len) in [("references", self.references.len()), ("writers", self.writers.len()), ("instantiated_by", self.instantiated_by.len())] {
            if len > decls {
                problems.push(format!("index: the {name} table has {len} rows for {decls} declarations"));
            }
        }
    }

    /// Returns the indexed references to a declaration, or an empty slice if none are indexed.
    pub fn references(&self, decl: DeclarationId) -> &[ReferenceId] {
        self.references.get(decl.index()).map_or(&[], Vec::as_slice)
    }

    /// Returns the indexed definitions and commits writing a declaration.
    pub fn writers(&self, decl: DeclarationId) -> &[WriterId] {
        self.writers.get(decl.index()).map_or(&[], Vec::as_slice)
    }

    /// Returns the indexed instance expressions targeting a module declaration.
    pub fn instantiated_by(&self, decl: DeclarationId) -> &[BodyExpressionId] {
        self.instantiated_by.get(decl.index()).map_or(&[], Vec::as_slice)
    }
}

/// Computes the reference, writer and instantiation tables of one resolved design.
pub(super) struct IndexBuilder<'design> {
    design: &'design Design,
}

impl<'design> IndexBuilder<'design> {
    /// A builder over `design`.
    pub(super) fn new(design: &'design Design) -> Self {
        Self { design }
    }

    /// The declaration at the root of a place: `Field`, `Index` and `Paren` are
    /// stripped down to a path, whose last segment names it.
    fn place_root(&self, mut at: BodyExpressionId) -> Option<DeclarationId> {
        loop {
            match &self.design.expression_node(at).kind {
                BodyExpressionKind::Field { expression: expr, .. } | BodyExpressionKind::Index { expression: expr, .. } | BodyExpressionKind::Parenthesized(expr) => at = *expr,
                BodyExpressionKind::Path(p) => {
                    return match self.design.path_node(*p).segments.last()?.resolution {
                        PomResolution::Declaration(d) => Some(d),
                        _ => None,
                    };
                }
                _ => return None,
            }
        }
    }


    /// The declarations a place writes. A place ending in a resolved member of an
    /// instance (`c.w`, `c.w[i]`) writes that member and not the instance's name; a
    /// bundle field (`bus.valid`) writes the field's carrier root as well as the
    /// field; anything else writes its root.
    fn place_targets(&self, place: BodyExpressionId) -> Vec<DeclarationId> {
        let mut at = place;
        loop {
            match &self.design.expression_node(at).kind {
                BodyExpressionKind::Index { expression: expr, .. } | BodyExpressionKind::Parenthesized(expr) => at = *expr,
                BodyExpressionKind::Field { expression: expr, resolution: PomResolution::Declaration(member), .. } => {
                    let item = matches!(self.design.declaration_data(*member).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_) | DeclarationKind::Param(_) | DeclarationKind::Binding(_));
                    let mut targets = vec![*member];
                    if !item {
                        targets.extend(self.place_root(*expr));
                    }
                    return targets;
                }
                _ => return self.place_root(place).into_iter().collect(),
            }
        }
    }


    /// Compute the tables of a resolved self.design.
    pub(super) fn build(&self) -> PomIndex {
        let n = self.design.declaration_count();
        let mut references: Vec<Vec<(usize, usize, ReferenceId)>> = vec![Vec::new(); n];
        let mut writers: Vec<Vec<(usize, usize, WriterId)>> = vec![Vec::new(); n];
        let mut instantiated_by: Vec<Vec<BodyExpressionId>> = vec![Vec::new(); n];
        let file_of = |owner: DeclarationId| self.design.declaration_data(owner).file.index();

        for i in 0..self.design.path_count() {
            let id = PathId(i as u32);
            let node = self.design.path_node(id);
            let mut seen: Vec<DeclarationId> = Vec::new();
            for segment in &node.segments {
                if let PomResolution::Declaration(d) = segment.resolution {
                    if !seen.contains(&d) {
                        seen.push(d);
                        references[d.index()].push((file_of(node.owner), node.span.start, ReferenceId::Path(id)));
                    }
                }
            }
        }
        for i in 0..self.design.expression_count() {
            let id = BodyExpressionId(i as u32);
            let node = self.design.expression_node(id);
            if let BodyExpressionKind::Field { resolution: PomResolution::Declaration(d), .. } | BodyExpressionKind::MethodCall { resolution: PomResolution::Declaration(d), .. } = &node.kind {
                references[d.index()].push((file_of(node.owner), node.span.start, ReferenceId::Member(id)));
            }
        }
        for i in 0..self.design.pattern_count() {
            let id = PatternId(i as u32);
            let node = self.design.pattern_node(id);
            if let BodyPatternKind::Identifier { resolution: PomResolution::Declaration(d), .. } = &node.kind {
                references[d.index()].push((file_of(node.owner), node.span.start, ReferenceId::Pattern(id)));
            }
        }
        for i in 0..n {
            let id = DeclarationId(i as u32);
            let data = self.design.declaration_data(id);
            match &data.kind {
                DeclarationKind::Definition(def) => {
                    for target in self.place_targets(def.place) {
                        writers[target.index()].push((data.file.index(), data.span.start, WriterId::Definition(id)));
                    }
                }
                DeclarationKind::Module(m) => {
                    for e in &m.instances {
                        if let BodyExpressionKind::Call { class: CallClass::Instance { module: Some(target), .. }, .. } = &self.design.expression_node(*e).kind {
                            instantiated_by[target.index()].push(*e);
                        }
                    }
                }
                _ => {}
            }
        }
        for i in 0..self.design.statement_count() {
            let id = BodyStatementId(i as u32);
            let node = self.design.statement_node(id);
            if let BodyStatementKind::Commit { place, .. } = &node.kind {
                for target in self.place_targets(*place) {
                    writers[target.index()].push((file_of(node.owner), node.span.start, WriterId::Commit(id)));
                }
            }
        }

        PomIndex {
            references: references.into_iter().map(Self::ordered).collect(),
            writers: writers.into_iter().map(Self::ordered).collect(),
            instantiated_by,
        }
    }


    /// Sorts what a table collected by file and position, and drops the keys.
    fn ordered<T: Copy>(mut v: Vec<(usize, usize, T)>) -> Vec<T> {
        v.sort_by_key(|(file, start, _)| (*file, *start));
        v.into_iter().map(|(_, _, t)| t).collect()
    }
}


/// The `impl` blocks of each type, under the declaration their self type resolved to, in declaration order: a side table
/// of a resolved design, built by one pass over its declarations, never part of the authored tree.
#[derive(Debug, Default)]
pub struct ImplementationIndex {
    /// The impls of each type that has one, in declaration order.
    by_target: BTreeMap<DeclarationId, Vec<DeclarationId>>,
    /// The declarations the one pass visited.
    declarations_visited: usize,
}

impl ImplementationIndex {
    /// The index of `design`, which resolution has finished: each `impl` block filed under what the path of its self
    /// type resolved to (under arrays and `flip`), as a scan of the declarations compares it.
    pub(super) fn of_design(design: &Design) -> Self {
        let mut index = ImplementationIndex::default();
        for at in 0..design.declaration_count() {
            let id = DeclarationId(at as u32);
            index.declarations_visited += 1;
            let DeclarationKind::Impl(data) = &design.declaration_data(id).kind else { continue };
            if let PomResolution::Declaration(target) = design.type_resolution(data.self_value_type) {
                index.by_target.entry(target).or_default().push(id);
            }
        }
        index
    }

    /// The `impl` blocks whose self type names `target`, in declaration order; empty for a type without one.
    pub fn of(&self, target: DeclarationId) -> &[DeclarationId] {
        self.by_target.get(&target).map_or(&[], Vec::as_slice)
    }

    /// The count of declarations visited to build this index: the design's declaration count, whatever the count of
    /// questions asked of it since.
    pub fn declarations_visited(&self) -> usize {
        self.declarations_visited
    }
}

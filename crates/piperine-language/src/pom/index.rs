//! Stage 9: the reverse tables. Everything here is derived from the resolved
//! design: where a declaration is named, who writes it, who instantiates it.
//! The tables are computed once at the end of the build and only read after.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::body::{BlockNode, BodyExpressionKind, BodyPatternKind, BodyStatementKind};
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
    /// `place <- value;` in a reaction, its place the carrier or a reference that may name it.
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

/// How many references a reference is followed through: a function that returns itself stops here.
const DEEPEST_REFERENCE: usize = 32;

/// Where a walk of the places a reference may name stands.
struct ReferenceWalk<'lets> {
    /// The initializer of each `let` statement.
    lets: &'lets BTreeMap<DeclarationId, BodyExpressionId>,
    /// The argument each parameter of the functions followed stands for.
    arguments: BTreeMap<DeclarationId, BodyExpressionId>,
    /// How many expressions the walk has entered.
    depth: usize,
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


    /// The initializer of each `let` statement that binds one name.
    fn statement_lets(&self) -> BTreeMap<DeclarationId, BodyExpressionId> {
        (0..self.design.statement_count())
            .filter_map(|index| match &self.design.statement_node(BodyStatementId(index as u32)).kind {
                BodyStatementKind::Let { pattern, initial_value: Some(value), .. } => match &self.design.pattern_node(*pattern).kind {
                    BodyPatternKind::Identifier { binding, sub: None, .. } => Some((*binding, *value)),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    /// The initializer of the `let` that binds `name`, in a statement or in a module's body.
    fn initializer(&self, name: DeclarationId, lets: &BTreeMap<DeclarationId, BodyExpressionId>) -> Option<BodyExpressionId> {
        if let Some(value) = lets.get(&name) {
            return Some(*value);
        }
        let parent = self.design.declaration_data(name).parent?;
        let DeclarationKind::Let(written) = &self.design.declaration_data(parent).kind else { return None };
        matches!(&self.design.pattern_node(written.pattern).kind, BodyPatternKind::Identifier { binding, sub: None, .. } if *binding == name).then_some(written.value)
    }

    /// The declaration a path expression names.
    fn named(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(expr).kind else { return None };
        match self.design.path_node(*path).segments.last()?.resolution {
            PomResolution::Declaration(found) => Some(found),
            _ => None,
        }
    }

    /// Adds to `out` the declarations a commit through `walk.root` writes besides the name itself: where the name is a `let`,
    /// a commit through it is a commit through a reference (§3.1.6), so the places its initializer may name are written.
    fn referred(&self, expr: BodyExpressionId, walk: &mut ReferenceWalk<'_>, out: &mut Vec<DeclarationId>) {
        if walk.depth == DEEPEST_REFERENCE {
            return;
        }
        walk.depth += 1;
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.referred(*inner, walk, out),
            BodyExpressionKind::Path(_) => match self.named(expr) {
                Some(name) => match walk.arguments.get(&name).copied().or_else(|| self.initializer(name, walk.lets)) {
                    Some(value) => self.referred(value, walk, out),
                    None => out.push(name),
                },
                None => {}
            },
            BodyExpressionKind::Index { .. } | BodyExpressionKind::Field { .. } => out.extend(self.place_targets(expr)),
            BodyExpressionKind::If { then, else_, .. } => {
                self.referred_by_block(then, walk, out);
                if let Some(else_) = else_ {
                    self.referred(*else_, walk, out);
                }
            }
            BodyExpressionKind::Match { arms, .. } => arms.iter().for_each(|arm| self.referred(arm.body, walk, out)),
            BodyExpressionKind::Block(block) => self.referred_by_block(block, walk, out),
            BodyExpressionKind::Call { callee, arguments, .. } => {
                let Some(function) = self.named(*callee) else { return };
                let data = self.design.declaration_data(function);
                let DeclarationKind::Fn(written) = &data.kind else { return };
                let Some(body) = &written.body else { return };
                let parameters = data.children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::FnParam(_)));
                // an argument is read where the call is written: a parameter of the caller stands for its own argument
                for (parameter, argument) in parameters.zip(arguments) {
                    let written = self.named(argument.value).and_then(|name| walk.arguments.get(&name).copied()).unwrap_or(argument.value);
                    walk.arguments.insert(parameter, written);
                }
                self.referred_by_block(body, walk, out);
            }
            _ => {}
        }
        walk.depth -= 1;
    }

    /// [`Self::referred`] of the final expression of `block`.
    fn referred_by_block(&self, block: &BlockNode, walk: &mut ReferenceWalk<'_>, out: &mut Vec<DeclarationId>) {
        if let Some(BodyStatementKind::Expression { expression, semi: false }) = block.statements.last().map(|last| &self.design.statement_node(*last).kind) {
            self.referred(*expression, walk, out);
        }
    }

    /// The declarations the commit to `place` writes: those of the place and, through a reference, those it may name.
    fn commit_targets(&self, place: BodyExpressionId, lets: &BTreeMap<DeclarationId, BodyExpressionId>) -> Vec<DeclarationId> {
        let mut targets = self.place_targets(place);
        if let Some(value) = self.place_root(place).and_then(|root| self.initializer(root, lets)) {
            let mut referred = Vec::new();
            self.referred(value, &mut ReferenceWalk { lets, arguments: BTreeMap::new(), depth: 0 }, &mut referred);
            for target in referred {
                if !targets.contains(&target) {
                    targets.push(target);
                }
            }
        }
        targets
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
        let lets = self.statement_lets();
        for i in 0..self.design.statement_count() {
            let id = BodyStatementId(i as u32);
            let node = self.design.statement_node(id);
            if let BodyStatementKind::Commit { place, .. } = &node.kind {
                for target in self.commit_targets(*place, &lets) {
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

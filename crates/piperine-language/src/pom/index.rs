//! Stage 9: the reverse tables. Everything here is derived from the resolved
//! design: where a declaration is named, who writes it, who instantiates it.
//! The tables are computed the first time a resolved design is asked for them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::body::{BodyArgument, BodyExpressionKind, BodyPatternKind, BodyStatementKind};
use super::declaration::DeclarationKind;
use super::{BodyWalk, Design};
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
    /// The `let` statement whose pattern binds each name.
    let_statements: BTreeMap<DeclarationId, BodyStatementId>,
}

impl PomIndex {
    /// The `let` statement whose pattern binds the name `binding`; `None` for any other name.
    pub(super) fn let_statement(&self, binding: DeclarationId) -> Option<BodyStatementId> {
        self.let_statements.get(&binding).copied()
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


    /// The `let` statement of each name one binds.
    fn let_statements(&self) -> BTreeMap<DeclarationId, BodyStatementId> {
        let statements = (0..self.design.statement_count() as u32).map(BodyStatementId);
        statements
            .flat_map(|statement| match &self.design.statement_node(statement).kind {
                BodyStatementKind::Let { pattern, .. } => self.design.pattern_bindings(*pattern).into_iter().map(|binding| (binding, statement)).collect(),
                _ => Vec::new(),
            })
            .collect()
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

    /// Adds to `out` the declarations a commit through `walk.root` writes besides the name itself: where the name is a `let`,
    /// a commit through it is a commit through a reference (§3.1.6), so the places its initializer may name are written.
    fn referred(&self, expr: BodyExpressionId, walk: &mut ReferenceWalk<'_>, out: &mut Vec<DeclarationId>) {
        if walk.depth > Design::DEEPEST_REFERENCE {
            return;
        }
        walk.depth += 1;
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Path(_) => match self.design.path_declaration(expr) {
                Some(name) => match walk.arguments.get(&name).copied().or_else(|| self.initializer(name, walk.lets)) {
                    Some(value) => self.referred(value, walk, out),
                    None => out.push(name),
                },
                None => {}
            },
            BodyExpressionKind::Index { .. } | BodyExpressionKind::Field { .. } => out.extend(self.place_targets(expr)),
            BodyExpressionKind::Call { callee, arguments, .. } => self.referred_by_call(*callee, arguments, walk, out),
            _ => BodyWalk::new(self.design).value_sources(expr).into_iter().for_each(|source| self.referred(source, walk, out)),
        }
        walk.depth -= 1;
    }

    /// [`Self::referred`] of the final expression of the function `callee` names, called with `arguments`.
    fn referred_by_call(&self, callee: BodyExpressionId, arguments: &[BodyArgument], walk: &mut ReferenceWalk<'_>, out: &mut Vec<DeclarationId>) {
        let Some(function) = self.design.named_by(callee) else { return };
        let data = self.design.declaration_data(function);
        let DeclarationKind::Fn(written) = &data.kind else { return };
        let Some(body) = &written.body else { return };
        let parameters = data.children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::FnParam(_)));
        // an argument is read where the call is written: a parameter of the caller stands for its own argument
        for (parameter, argument) in parameters.zip(arguments) {
            let written = self.design.named_by(argument.value).and_then(|name| walk.arguments.get(&name).copied()).unwrap_or(argument.value);
            walk.arguments.insert(parameter, written);
        }
        if let Some(value) = self.design.block_tail(body) {
            self.referred(value, walk, out);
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
            let_statements: self.let_statements(),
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

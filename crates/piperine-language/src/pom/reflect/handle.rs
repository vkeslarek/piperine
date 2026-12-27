//! The generic declaration handle's methods, and the [`Reflect`] trait every declaration handle shares.

use super::{ReflectedAttribute, ReflectedCommit, Crate, Declaration, ReflectedExpression, Impl, ReflectedModule, ReflectedReference, SourceFile, ReflectedWriter};
use crate::msl::Span;
use crate::pom::declaration::{DeclarationData, DeclarationKind};
use crate::pom::Design;
use crate::pom::ids::{DeclarationId, BodyExpressionId};
use crate::pom::index::{ReferenceId, WriterId};
use crate::pom::meta::PomDoc;

impl<'d> Declaration<'d> {
    /// Creates a declaration handle tied to its containing design.
    pub(crate) fn new(design: &'d Design, id: DeclarationId) -> Self {
        Declaration { design, id }
    }

    /// The declaration's identifier within its design.
    pub fn id(self) -> DeclarationId {
        self.id
    }

    /// The design that owns the declaration.
    pub fn design(self) -> &'d Design {
        self.design
    }

    /// The raw storage of this declaration.
    pub fn data(self) -> &'d DeclarationData {
        self.design.declaration_data(self.id)
    }

    /// The declaration's kind and its stored payload.
    pub fn kind(self) -> &'d DeclarationKind {
        &self.data().kind
    }

    /// The declarations lexically inside this one, at the first level, in
    /// source order.
    pub fn children(self) -> Vec<Declaration<'d>> {
        self.data().children.iter().map(|c| Declaration::new(self.design, *c)).collect()
    }

    /// The root expressions of one declaration's own body, in source order (see
    /// [`Reflect::expressions`]): each is walked pre-order by the caller.
    fn body_roots(self) -> Vec<BodyExpressionId> {
        let (design, id) = (self.design, self.id);
        use crate::pom::BodyWalk;
        use crate::pom::declaration::GenerationData;
        let data = design.declaration_data(id);
        let body_items = |roots: &mut Vec<BodyExpressionId>| {
            for c in &data.children {
                if matches!(design.declaration_data(*c).kind, DeclarationKind::Let(_) | DeclarationKind::Signal(_) | DeclarationKind::Definition(_) | DeclarationKind::Generation(_)) {
                    roots.extend(Declaration::new(design, *c).body_roots());
                }
            }
        };
        let mut roots = Vec::new();
        match &data.kind {
            DeclarationKind::Fn(f) => roots.extend(f.body.iter().flat_map(|b| BodyWalk::new(design).block_expressions(b))),
            DeclarationKind::Reaction(r) => {
                roots.push(r.event);
                roots.extend(BodyWalk::new(design).block_expressions(&r.body));
            }
            DeclarationKind::Behavior(b) => {
                roots.extend(b.body.iter().flat_map(|s| BodyWalk::new(design).statement_children(*s)));
                body_items(&mut roots);
            }
            DeclarationKind::Module(m) => {
                body_items(&mut roots);
                roots.extend(m.result);
            }
            DeclarationKind::Generation(g) => {
                roots.push(match g {
                    GenerationData::For { iter, .. } => *iter,
                    GenerationData::If { condition: cond, .. } => *cond,
                });
                body_items(&mut roots);
            }
            DeclarationKind::Const(c) => roots.extend(c.value),
            DeclarationKind::Signal(s) => roots.extend(s.initial_value.into_iter().chain(s.where_)),
            DeclarationKind::Let(l) => roots.push(l.value),
            DeclarationKind::Definition(d) => {
                roots.extend([d.place, d.value]);
                roots.extend(d.after);
            }
            _ => {}
        }
        roots
    }

    /// What one declaration adds to a qualified name, if anything.
    fn qualified_segment(self) -> Option<String> {
        let (d, design) = (self, self.design);
        match d.kind() {
            DeclarationKind::Generation(_) => None,
            DeclarationKind::Impl(i) => {
                let self_ty = design.value_type(i.self_value_type).text();
                Some(match i.trait_ {
                    Some(t) => format!("impl {} for {self_ty}", design.path(t).text()),
                    None => format!("impl {self_ty}"),
                })
            }
            DeclarationKind::Behavior(b) => {
                let kind = match b.kind {
                    crate::msl::ast::BehaviorKind::Analog => "analog",
                    crate::msl::ast::BehaviorKind::Digital => "digital",
                };
                Some(format!("{kind} for {}", design.path(b.target).text()))
            }
            _ => d.name().map(str::to_string),
        }
    }

    /// Whether [`Reflect::qualified_name`] prints this declaration as `path`, the name printed only for one that can answer: a
    /// printed name ends with the segment of the declaration itself, after a `::` or a `.`; an `impl` and a behavior block write
    /// their header; a declaration with no segment of its own prints the name of the one around it, which is declared before
    /// it and so answers first.
    pub(super) fn is_printed_as(self, path: &str) -> bool {
        let can_end = match self.kind() {
            DeclarationKind::Impl(_) => path.contains("impl "),
            DeclarationKind::Behavior(_) => path.contains(" for "),
            DeclarationKind::Generation(_) => false,
            _ => self.name().is_some_and(|name| path.strip_suffix(name).is_some_and(|before| before.is_empty() || before.ends_with("::") || before.ends_with('.'))),
        };
        #[cfg(test)]
        if can_end {
            NamesPrinted::add();
        }
        can_end && self.qualified_name() == path
    }

    /// The declarations of a module-body or digital-block item list, in source
    /// order, with the items of every generation in place of the generation.
    pub(super) fn deep_items(self, out: &mut Vec<Declaration<'d>>) {
        for child in self.children() {
            if matches!(child.kind(), DeclarationKind::Generation(_)) {
                child.deep_items(out);
            } else {
                out.push(child);
            }
        }
    }

    /// The authored text of `span` in the file of this declaration.
    pub(super) fn text_of(self, span: Span) -> &'d str {
        self.file().text().get(span.range()).unwrap_or("")
    }

    /// Every definition and commit whose place is rooted at this declaration, in source order.
    pub(super) fn writers_of(self) -> Vec<ReflectedWriter<'d>> {
        self.design
            .index()
            .writers(self.id)
            .iter()
            .filter_map(|w| match *w {
                WriterId::Definition(d) => Declaration::new(self.design, d).as_definition().map(ReflectedWriter::Definition),
                WriterId::Commit(st) => Some(ReflectedWriter::Commit(ReflectedCommit::new(self.design, st))),
            })
            .collect()
    }

    /// The `impl` blocks whose self type names this declaration, in source order.
    pub(super) fn impl_blocks(self) -> Vec<Impl<'d>> {
        self.design.impls_of(self.id).into_iter().filter_map(|i| Declaration::new(self.design, i).as_impl()).collect()
    }
}

impl PartialEq for Declaration<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && self.id == other.id
    }
}

impl std::fmt::Debug for Declaration<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Declaration({:?}, {})", self.id, self.kind().label())
    }
}

impl<'d> Reflect<'d> for Declaration<'d> {
    fn declaration(self) -> Declaration<'d> {
        self
    }
}


/// What every declaration handle answers. Implementors give [`Reflect::declaration`];
/// the rest are plain provided methods.
pub trait Reflect<'d>: Copy {
    /// The generic declaration handle underlying this typed view.
    fn declaration(self) -> Declaration<'d>;

    /// The declared name; none for an `impl`, a `use`, a behavior block, an
    /// error item or a file's root namespace.
    fn name(self) -> Option<&'d str> {
        self.declaration().data().name.as_ref().map(|n| n.text.as_str())
    }

    /// The range of the whole declaration (an item's span includes its
    /// attributes and docs).
    fn span(self) -> Span {
        self.declaration().data().span
    }

    /// The source file containing this declaration.
    fn file(self) -> SourceFile<'d> {
        let d = self.declaration();
        SourceFile::new(d.design, d.data().file)
    }

    /// The crate the declaration is written in.
    fn owning_crate(self) -> Crate<'d> {
        self.file().owning_crate()
    }

    /// The authored text of the declaration.
    fn text(self) -> &'d str {
        self.file().text().get(self.span().range()).unwrap_or("")
    }

    /// The doc comments in order, one per comment. On a file's root
    /// namespace these are the file's `//!` comments.
    fn docs(self) -> &'d [PomDoc] {
        &self.declaration().data().meta.docs
    }

    /// The attributes in order.
    fn attributes(self) -> Vec<ReflectedAttribute<'d>> {
        let d = self.declaration();
        d.data().meta.attributes.iter().map(|node| ReflectedAttribute::new(d, node)).collect()
    }

    /// The first attribute whose path is written `name`.
    fn attribute(self, name: &str) -> Option<ReflectedAttribute<'d>> {
        self.attributes().into_iter().find(|a| a.name() == name)
    }

    /// Whether the declaration is written with public visibility.
    fn is_pub(self) -> bool {
        self.declaration().data().public
    }

    /// The module this declaration belongs to: itself for a module, else the
    /// nearest enclosing module (through generation). None outside any
    /// module. A `signal` written outside a module body (the parser reported
    /// it) belongs to no module.
    fn module(self) -> Option<ReflectedModule<'d>> {
        let decl = self.declaration();
        if decl.as_signal().is_some() && !decl.declared_in().is_some_and(|p| matches!(p.kind(), DeclarationKind::Module(_) | DeclarationKind::Generation(_))) {
            return None;
        }
        let mut at = Some(self.declaration());
        while let Some(d) = at {
            if let Some(m) = d.as_module() {
                return Some(m);
            }
            // A behavior block is a file item: its module is the one it names.
            if let Some(b) = d.as_behavior() {
                return b.module();
            }
            at = d.declared_in();
        }
        None
    }

    /// The declaration that lexically contains this one; none for a file's
    /// root namespace.
    fn declared_in(self) -> Option<Declaration<'d>> {
        let d = self.declaration();
        d.data().parent.map(|p| Declaration::new(d.design, p))
    }

    /// Every path with a segment, and every member expression, that resolved
    /// to this declaration, in source order.
    fn references(self) -> Vec<ReflectedReference<'d>> {
        let d = self.declaration();
        d.design()
            .index()
            .references(d.id())
            .iter()
            .map(|r| match *r {
                ReferenceId::Path(p) => ReflectedReference::Path(d.design().path(p)),
                ReferenceId::Member(e) => ReflectedReference::Member(d.design().expression(e)),
                ReferenceId::Pattern(p) => ReflectedReference::Pattern(d.design().pattern(p)),
            })
            .collect()
    }

    /// Every expression of this declaration's own body in pre-order source
    /// order, each followed by its descendants; none that belongs to a nested
    /// item (a `fn`, a `const`, a reaction written inside a block). A function
    /// lists its body, a module its lets, signal initializers, definitions,
    /// generation conditions and result, a behavior block its statements, a
    /// reaction its event and body; a `const`, `signal`, `let` or definition
    /// its value. Every other kind lists nothing.
    fn expressions(self) -> Vec<ReflectedExpression<'d>> {
        let d = self.declaration();
        let design = d.design();
        let mut ids = Vec::new();
        for root in d.body_roots() {
            crate::pom::BodyWalk::new(design).descendants_depth_first(root, &mut ids);
        }
        ids.into_iter().map(|e| design.expression(e)).collect()
    }

    /// The namespace path joined by `::`, then the member chain joined by
    /// `.`: signal `w` of module `M` in `mod a` is `a::M.w`. An `impl` adds
    /// its header (`impl S`, `impl Tr for S`) and a behavior block its own
    /// (`analog for M`), so their items do not share a name with another
    /// impl's or with the module's; `Design::find` accepts every name this
    /// prints. A generation, a `use` and a file's root namespace add no
    /// segment.
    fn qualified_name(self) -> String {
        let mut chain = Vec::new();
        let mut at = Some(self.declaration());
        while let Some(d) = at {
            chain.push(d);
            at = d.declared_in();
        }
        chain.reverse();
        let mut out = String::new();
        let mut in_members = false;
        for d in chain {
            let Some(segment) = d.qualified_segment() else { continue };
            if !out.is_empty() {
                out.push_str(if in_members { "." } else { "::" });
            }
            out.push_str(&segment);
            if !matches!(d.kind(), DeclarationKind::Namespace(_)) {
                in_members = true;
            }
        }
        out
    }
}

/// The names the lookups of this thread printed to compare them, which the tests of the lookups count.
#[cfg(test)]
pub(super) struct NamesPrinted;

#[cfg(test)]
impl NamesPrinted {
    thread_local!(static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

    /// One more name is printed.
    fn add() {
        Self::COUNT.with(|count| count.set(count.get() + 1));
    }

    /// The names printed so far.
    pub(super) fn count() -> usize {
        Self::COUNT.with(std::cell::Cell::get)
    }
}

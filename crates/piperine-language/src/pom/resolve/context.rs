//! The read-only state every resolution stage shares.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use super::super::body::{BodyPatternKind, PathNode, PathSegment, BodyTypeKind};
use super::super::declaration::{DeclarationKind, DeclaredFieldsForm, GenerationData, GenericParamData, NamespaceOrigin};
use super::super::Design;
use super::super::ids::{DeclarationId, PathId};
use super::super::language_items::LanguageItem;
use super::super::resolution::{DeferReason, PomResolution};
use super::imports::{ImportEntry, Prefer, Visit, WalkError, Walked};
use super::Output;
use super::suggestion::Suggestion;
use super::prelude_family::PreludeFamilyAnswer;
use crate::msl::Diagnostic;
use crate::msl::words::PathWord;

/// The read-only state every stage shares.
pub(super) struct ResolveContext<'a> {
    pub(super) design: &'a Design,
    pub(super) scopes: super::scopes::Scopes,
    pub(super) imports: super::imports::Imports,
    /// The namespace `prelude` of the standard library's root: its `pub` items are implicit.
    pub(super) prelude: Option<DeclarationId>,
    /// The dependency names of each crate (by `CrateId`) and the root namespace each names:
    /// the declared dependencies, and `std`.
    pub(super) dependencies: Vec<BTreeMap<String, DeclarationId>>,
    /// The module each behavior block is bound to (stage 4).
    pub(super) links: BTreeMap<DeclarationId, DeclarationId>,
    /// The `impl` blocks of each declaration, by the declaration their self
    /// type names (stage 5 reads associated items through them).
    pub(super) impls: BTreeMap<DeclarationId, Vec<DeclarationId>>,
    /// Set by a lookup that found a name through two glob imports of
    /// different declarations: the walk reports it as `E0162`, not `E0161`.
    pub(super) ambiguous: Cell<bool>,
    /// How many unresolved names have had what they may have meant looked for: [`Suggestion::LIMIT`] bounds it, so a source
    /// with a name unknown in every line costs no more than its size.
    suggested: Cell<usize>,
}

impl<'a> ResolveContext<'a> {
    /// The context over a lowered `design`: its scopes, imports, prelude and dependency names.
    pub(super) fn new(design: &'a Design) -> Self {
        let mut context = ResolveContext {
            design,
            scopes: super::scopes::Scopes::build(design),
            imports: super::imports::Imports::build(design),
            prelude: Self::std_prelude(design),
            dependencies: Self::dependency_names(design),
            links: BTreeMap::new(),
            impls: BTreeMap::new(),
            ambiguous: Cell::new(false),
            suggested: Cell::new(0),
        };
        context.release_path_patterns();
        context
    }

    /// Takes out of the member table of each module the identifiers its `let` patterns write that are paths to an item, which
    /// bind nothing (§1 rule 14).
    fn release_path_patterns(&mut self) {
        let mut found = Vec::new();
        for (module, members) in &self.scopes.members {
            let released: BTreeSet<DeclarationId> = members.iter().filter(|(name, member)| self.is_path_pattern(*module, name, *member)).map(|(_, member)| *member).collect();
            if !released.is_empty() {
                found.push((*module, members.without(&released)));
            }
        }
        self.scopes.members.extend(found);
    }

    /// Whether the member `member` of `module`, named `name`, is an identifier of a `let` pattern that is a path: the name seen from
    /// where the pattern is written, no other member, generic parameter or variable of a generation `for` hiding it, is an item a
    /// pattern tests.
    fn is_path_pattern(&self, module: DeclarationId, name: &str, member: DeclarationId) -> bool {
        if !self.is_plain_identifier(member) {
            return false;
        }
        let Some(namespace) = self.parent_namespace(module) else { return false };
        let found = self.scope_lookup(namespace, name, Prefer::Values, &mut Vec::new());
        self.ambiguous.set(false);
        found.is_some_and(|item| self.is_tested_by_a_pattern(item)) && !self.is_hidden_by_a_local(module, name, member)
    }

    /// Whether `member` is bound by an identifier pattern with no `@`.
    fn is_plain_identifier(&self, member: DeclarationId) -> bool {
        let DeclarationKind::Binding(bound) = &self.design.declaration_data(member).kind else { return false };
        matches!(self.design.pattern_node(bound.pattern).kind, BodyPatternKind::Identifier { sub: None, .. })
    }

    /// Whether `name`, read where the `let` of `member` is written, is another local of `module`: a member no plain identifier
    /// pattern binds, a generic parameter, or a variable of a generation `for` around the `let`.
    fn is_hidden_by_a_local(&self, module: DeclarationId, name: &str, member: DeclarationId) -> bool {
        let is_member = self.scopes.members.get(&module).is_some_and(|members| members.iter().any(|(other, declared)| other == name && !self.is_plain_identifier(*declared)));
        let is_generic = self.scopes.generics.get(&module).is_some_and(|generics| generics.get(name).is_some());
        let mut around = std::iter::successors(self.design.declaration_data(member).parent, |at| self.design.declaration_data(*at).parent);
        is_member
            || is_generic
            || around.any(|at| match &self.design.declaration_data(at).kind {
                DeclarationKind::Generation(GenerationData::For { pattern, .. }) => self.design.names_defined_by(*pattern).iter().any(|(bound, _)| bound == name),
                _ => false,
            })
    }

    /// Whether `item` is what an identifier pattern names rather than binds (§1 rule 14): a constant, a unit variant or a unit
    /// struct.
    pub(super) fn is_tested_by_a_pattern(&self, item: PomResolution) -> bool {
        let PomResolution::Declaration(declaration) = item else { return false };
        match &self.design.declaration_data(declaration).kind {
            DeclarationKind::Const(_) => true,
            DeclarationKind::Variant(variant) => variant.form == DeclaredFieldsForm::Unit,
            DeclarationKind::Struct(unit) => unit.form == DeclaredFieldsForm::Unit,
            _ => false,
        }
    }

    /// The `pub` namespace `prelude` declared at the root of the standard library (its first file).
    fn std_prelude(design: &Design) -> Option<DeclarationId> {
        design.language_items().declaration(LanguageItem::Prelude).filter(|prelude| design.declaration_data(*prelude).public)
    }

    /// The dependency names of every crate, each mapped to the root namespace of the crate it names.
    fn dependency_names(design: &Design) -> Vec<BTreeMap<String, DeclarationId>> {
        let std_root = design.crate_data(design.std_crate).root;
        (0..design.crates.len())
            .map(|i| {
                let data = design.crate_data(super::super::ids::CrateId(i as u32));
                let mut names: BTreeMap<String, DeclarationId> = data.dependencies.iter().map(|d| (d.name.clone(), design.crate_data(d.crate_id).root)).collect();
                names.insert("std".to_string(), std_root);
                names
            })
            .collect()
    }
}

impl ResolveContext<'_> {
    /// The nearest namespace strictly above `decl`.
    pub(super) fn parent_namespace(&self, decl: DeclarationId) -> Option<DeclarationId> {
        let mut at = self.design.declaration_data(decl).parent;
        while let Some(d) = at {
            if matches!(self.design.declaration_data(d).kind, DeclarationKind::Namespace(_)) {
                return Some(d);
            }
            at = self.design.declaration_data(d).parent;
        }
        None
    }

    /// Is the trait `tr` in scope for code owned by `from` (Rust's "trait in scope"): some name
    /// in scope at the call resolves to its declaration, whatever the name — an item of the
    /// enclosing namespace, an import (by name, under an `as` alias, or through a glob) or a
    /// prelude item. A model item that takes the trait's name hides the name, not the trait.
    pub(super) fn trait_in_scope(&self, from: DeclarationId, tr: DeclarationId) -> bool {
        let ns = if matches!(self.design.declaration_data(from).kind, DeclarationKind::Namespace(_)) { Some(from) } else { self.parent_namespace(from) };
        let (Some(ns), Some(name)) = (ns, self.design.declaration_data(tr).name.as_ref()) else { return false };
        let name = name.text.as_str();
        if self.parent_namespace(tr) == Some(ns) {
            return true;
        }
        if let Some(imports) = self.imports.by_namespace.get(&ns) {
            let named = imports.named.iter().enumerate().any(|(index, entry)| self.import_target(entry, false, ns, &mut vec![Visit { namespace: ns, glob: false, index }]) == Some(tr));
            let globbed = imports.globs.iter().enumerate().any(|(index, entry)| {
                let mut visiting = vec![Visit { namespace: ns, glob: true, index }];
                self.import_target(entry, true, ns, &mut visiting).is_some_and(|target| self.glob_member(target, name, Prefer::Types, ns, &mut visiting) == Some(tr))
            });
            if named || globbed {
                return true;
            }
        }
        self.prelude.is_some_and(|prelude| self.namespace_item(prelude, name, Prefer::Types, None, &mut Vec::new()) == Some((tr, true)))
    }

    /// The crate that holds the namespace `ns`.
    pub(super) fn crate_of(&self, ns: DeclarationId) -> usize {
        self.design.file_data(self.design.declaration_data(ns).file).crate_id.index()
    }

    /// The root namespace of the crate that holds `ns`: what `crate` names there.
    pub(super) fn crate_root(&self, ns: DeclarationId) -> DeclarationId {
        self.design.crate_data(self.design.file_data(self.design.declaration_data(ns).file).crate_id).root
    }

    /// Does the first segment of a `use` path in `ns` name both a dependency of its crate and an
    /// item or import of the namespace (§3.5 rule 5)? `visiting` holds the import being read, so
    /// it does not clash with itself.
    pub(super) fn use_clash(&self, ns: DeclarationId, segments: &[PathSegment], visiting: &mut Vec<Visit>) -> bool {
        self.clashing_item(ns, segments, visiting).is_some()
    }

    /// The item or import of `ns` that the first segment of a `use` path names besides a dependency
    /// of its crate (§3.5 rule 5): the other half of an `E0163`, `None` when there is no clash.
    pub(super) fn clashing_item(&self, ns: DeclarationId, segments: &[PathSegment], visiting: &mut Vec<Visit>) -> Option<DeclarationId> {
        let name = segments.first()?.name.text.as_str();
        if crate::msl::words::PathWord::is_relative_head(name) || !self.dependencies[self.crate_of(ns)].contains_key(name) {
            return None;
        }
        self.namespace_item(ns, name, Prefer::Head, Some(ns), visiting).map(|(item, _visible)| item)
    }

    /// The `E0163` of a `use` path in `ns` whose first segment clashes with `local`: when `local` is
    /// an item the namespace itself declares under that name, in the same file, a secondary label
    /// points at it (an import that renames another item is not the item: no label).
    pub(super) fn clash_diagnostic(&self, ns: DeclarationId, local: DeclarationId, node: &PathNode) -> Diagnostic {
        let diagnostic = WalkError::CrateClash { at: 0 }.diagnostic(self.design, &node.segments, node.span);
        let item = self.design.declaration_data(local);
        let same_file = item.file == self.design.declaration_data(ns).file;
        match &item.name {
            Some(name) if same_file && item.parent == Some(ns) && node.segments.first().is_some_and(|head| head.name.text == name.text) => diagnostic.with_label(item.span, format!("the local item `{}`", name.text)),
            _ => diagnostic,
        }
    }

    /// Is `name` bound in `ns` by an explicit `use` that reported `E0163`? Such a name is an
    /// errored binding: a later read of it reports nothing further (as rustc reports once).
    pub(super) fn errored_import(&self, ns: DeclarationId, name: &str) -> bool {
        let Some(table) = self.imports.by_namespace.get(&ns) else { return false };
        table.named.iter().enumerate().any(|(index, entry)| {
            entry.name == name && self.use_clash(ns, &self.design.path_node(entry.path).segments, &mut vec![Visit { namespace: ns, glob: false, index }])
        })
    }

    /// Is `name` a dependency name of the crate that holds `ns`?
    pub(super) fn is_dependency_name(&self, ns: DeclarationId, name: &str) -> bool {
        self.dependencies[self.crate_of(ns)].contains_key(name)
    }

    /// Does the namespace `ns` have an item or an import called `name`?
    pub(super) fn has_namespace_item(&self, ns: DeclarationId, name: &str) -> bool {
        self.namespace_item(ns, name, Prefer::Head, Some(ns), &mut Vec::new()).is_some()
    }

    /// Is `from` the namespace `ns` or one nested inside it?
    fn within(&self, from: Option<DeclarationId>, ns: DeclarationId) -> bool {
        let mut at = from;
        while let Some(d) = at {
            if d == ns {
                return true;
            }
            at = self.design.declaration_data(d).parent;
        }
        false
    }

    /// Find a declaration by name in one namespace table.
    fn find_entry(table: &super::scopes::Named, name: &str) -> Option<DeclarationId> {
        table.get(name)
    }

    /// A name in namespace `ns`: its own items, then its `use` names, then its
    /// globs. The flag says whether it is visible from `from`.
    pub(super) fn namespace_item(&self, ns: DeclarationId, name: &str, prefer: Prefer, from: Option<DeclarationId>, visiting: &mut Vec<Visit>) -> Option<(DeclarationId, bool)> {
        let inside = self.within(from, ns);
        if let Some(table) = self.scopes.namespaces.get(&ns) {
            let (first, second) = match prefer {
                Prefer::Types => (&table.types, Some(&table.values)),
                Prefer::Values => (&table.values, Some(&table.types)),
                Prefer::Head => (&table.types, None),
            };
            if let Some(found) = Self::find_entry(first, name).or_else(|| second.and_then(|t| Self::find_entry(t, name))) {
                return Some((found, inside || self.design.declaration_data(found).public));
            }
        }
        let imports = self.imports.by_namespace.get(&ns)?;
        for (index, entry) in imports.named.iter().enumerate() {
            let visit = Visit { namespace: ns, glob: false, index };
            if entry.name != name || visiting.contains(&visit) {
                continue;
            }
            visiting.push(visit);
            let target = self.import_target(entry, false, ns, visiting);
            visiting.pop();
            if let Some(target) = target.filter(|t| prefer != Prefer::Head || self.design.declaration_data(*t).kind.occupies().0) {
                return Some((target, inside || entry.public));
            }
        }
        let mut found: Option<(DeclarationId, bool)> = None;
        for (index, entry) in imports.globs.iter().enumerate() {
            let visit = Visit { namespace: ns, glob: true, index };
            if visiting.contains(&visit) {
                continue;
            }
            visiting.push(visit);
            let hit = self.glob_item(entry, ns, name, prefer, visiting);
            visiting.pop();
            match (hit, found) {
                (Some(hit), None) => found = Some((hit, inside || entry.public)),
                // Two globs, two declarations: the name is ambiguous (§3.4.9).
                (Some(hit), Some((first, _))) if hit != first => {
                    self.ambiguous.set(true);
                    return None;
                }
                _ => {}
            }
        }
        found
    }

    /// What a glob brings under `name`: a public item of the namespace it
    /// names, or a variant of the enum it names.
    fn glob_item(&self, entry: &ImportEntry, ns: DeclarationId, name: &str, prefer: Prefer, visiting: &mut Vec<Visit>) -> Option<DeclarationId> {
        let target = self.import_target(entry, true, ns, visiting)?;
        self.glob_member(target, name, prefer, ns, visiting)
    }

    /// What a glob of `target` brings under `name`, seen from namespace `from`.
    pub(super) fn glob_member(&self, target: DeclarationId, name: &str, prefer: Prefer, from: DeclarationId, visiting: &mut Vec<Visit>) -> Option<DeclarationId> {
        match &self.design.declaration_data(target).kind {
            DeclarationKind::Namespace(_) => {
                let (found, visible) = self.namespace_item(target, name, prefer, Some(from), visiting)?;
                visible.then_some(found)
            }
            DeclarationKind::Enum(_) => self.variant(target, name).filter(|v| prefer != Prefer::Head || self.design.declaration_data(*v).kind.occupies().0),
            _ => None,
        }
    }

    /// The variant `name` of enum `e`.
    pub(super) fn variant(&self, e: DeclarationId, name: &str) -> Option<DeclarationId> {
        self.design
            .declaration_data(e)
            .children
            .iter()
            .copied()
            .find(|c| matches!(self.design.declaration_data(*c).kind, DeclarationKind::Variant(_)) && self.design.declaration_data(*c).name.as_ref().is_some_and(|n| n.text == name))
    }

    /// The declaration an import names, wherever it is visible from.
    fn import_target(&self, entry: &ImportEntry, glob: bool, ns: DeclarationId, visiting: &mut Vec<Visit>) -> Option<DeclarationId> {
        let segments = &self.design.path_node(entry.path).segments;
        if self.use_clash(ns, segments, visiting) {
            return None;
        }
        let walked = self.walk_in(segments, ns, Prefer::of_import(glob), visiting);
        match walked.resolution.last() {
            Some(PomResolution::Declaration(d)) => Some(*d),
            _ => None,
        }
    }

    /// A single name seen from inside namespace `ns`: its items and imports, then the `pub` items of `std::prelude`,
    /// then the prelude names of the number families (`u8`, `usize`; exception 7).
    pub(super) fn scope_lookup(&self, ns: DeclarationId, name: &str, prefer: Prefer, visiting: &mut Vec<Visit>) -> Option<PomResolution> {
        if let Some((found, _)) = self.namespace_item(ns, name, prefer, Some(ns), visiting) {
            return Some(PomResolution::Declaration(found));
        }
        if self.ambiguous.get() {
            return None;
        }
        if let Some(root) = self.dependencies[self.crate_of(ns)].get(name) {
            return Some(PomResolution::Declaration(*root));
        }
        if let Some(prelude) = self.prelude {
            if let Some((found, true)) = self.namespace_item(prelude, name, prefer, None, visiting) {
                return Some(PomResolution::Declaration(found));
            }
        }
        PreludeFamilyAnswer::new(self.design).of(name)
    }

    /// Whether the members of `declaration` are left for inference: it is a type the checker holds as its own (`bool`,
    /// `UInt`, ..), whose associated items (`u8::MAX`) need the type the path names.
    fn defers_members(&self, declaration: DeclarationId) -> bool {
        self.design.language_items().item(declaration).and_then(LanguageItem::primitive_type).is_some()
    }

    /// [`ResolveContext::walk`] with the head looked up in the scope of the namespace `ns`, the one the path is written in.
    pub(super) fn walk_in(&self, segments: &[PathSegment], ns: DeclarationId, last: Prefer, visiting: &mut Vec<Visit>) -> Walked {
        self.walk(segments, ns, last, visiting, &mut |this, name, prefer, visiting| this.scope_lookup(ns, name, prefer, visiting))
    }

    /// Resolve `segments` one by one. The first segment is `crate`, `self`,
    /// `super` or whatever `first` makes of its name; each later one is looked
    /// up in what the previous one named.
    pub(super) fn walk(
        &self,
        segments: &[PathSegment],
        ns: DeclarationId,
        last: Prefer,
        visiting: &mut Vec<Visit>,
        first: &mut dyn FnMut(&Self, &str, Prefer, &mut Vec<Visit>) -> Option<PomResolution>,
    ) -> Walked {
        let mut walked = Walked { resolution: vec![PomResolution::Unresolved; segments.len()], error: None };
        self.ambiguous.set(false);
        let Some(head) = segments.first() else { return walked };
        let head_name = head.name.text.as_str();
        let start = match head_name {
            // `gnd` written bare is the keyword, the reference node; `r#gnd` is a name like any other.
            PomResolution::GROUND_KEYWORD if !head.name.raw && segments.len() == 1 => Some(PomResolution::Ground),
            PathWord::CRATE => Some(PomResolution::Declaration(self.crate_root(ns))),
            PathWord::SELF_VALUE if segments.len() > 1 => Some(PomResolution::Declaration(ns)),
            PathWord::SUPER => self.parent_namespace(ns).map(PomResolution::Declaration),
            // A head that starts a longer path names a namespace, an enum or a type: only the
            // type namespace can (rustc looks `util::` up there, so a local `fn util` is no clash).
            _ => first(self, head_name, if segments.len() > 1 { Prefer::Head } else { last }, visiting),
        };
        let Some(mut current) = start else {
            walked.error = Some(self.missing(0));
            return walked;
        };
        walked.resolution[0] = current;
        for (i, segment) in segments.iter().enumerate().skip(1) {
            let name = segment.name.text.as_str();
            let next = match current {
                PomResolution::Declaration(d) if !self.defers_members(d) => self.member(d, name, if i + 1 == segments.len() { last } else { Prefer::Types }, ns, visiting),
                // An associated item of a type the checker holds as its own needs its type: left for inference.
                PomResolution::Declaration(_) | PomResolution::PreludeFamily { .. } | PomResolution::Deferred(_) => {
                    for later in &mut walked.resolution[i..] {
                        *later = PomResolution::Deferred(DeferReason::ReceiverTypeUnknown);
                    }
                    return walked;
                }
                PomResolution::Unresolved | PomResolution::Ground => None,
            };
            match next {
                Some((found, visible)) => {
                    if !visible && walked.error.is_none() {
                        walked.error = Some(WalkError::Private { at: i });
                    }
                    current = found;
                    walked.resolution[i] = current;
                }
                None => {
                    walked.error = Some(self.missing(i));
                    return walked;
                }
            }
        }
        walked
    }

    /// Segment `at` found nothing: ambiguous when a glob lookup said so.
    fn missing(&self, at: usize) -> WalkError {
        if self.ambiguous.replace(false) { WalkError::Ambiguous { at } } else { WalkError::Missing { at } }
    }

    /// `name` after a segment that named `owner`: an item of a namespace, a
    /// variant of an enum, or `super` again.
    fn member(&self, owner: DeclarationId, name: &str, prefer: Prefer, from: DeclarationId, visiting: &mut Vec<Visit>) -> Option<(PomResolution, bool)> {
        match &self.design.declaration_data(owner).kind {
            DeclarationKind::Namespace(_) if name == PathWord::SUPER => self.parent_namespace(owner).map(|p| (PomResolution::Declaration(p), true)),
            DeclarationKind::Namespace(_) => {
                let (found, visible) = self.namespace_item(owner, name, prefer, Some(from), visiting)?;
                Some((PomResolution::Declaration(found), visible))
            }
            // `Mode::WIDTH` reads a member of `Repr` through the enum (§2); a variant or an item of
            // the enum's own named alike wins, and a carrier of an enum without `Repr` is `E0112`.
            DeclarationKind::Enum(_) => self
                .variant(owner, name)
                .or_else(|| self.associated(owner, name))
                .map(|v| (PomResolution::Declaration(v), true))
                .or_else(|| self.derivable_member(name)),
            // `Self::NAME` in a trait: its own items, then each supertrait in the order written.
            DeclarationKind::Trait(t) => match self.associated(owner, name) {
                Some(item) => Some((PomResolution::Declaration(item), true)),
                None => self.through_bounds(&t.supertraits, name, self.parent_namespace(owner).unwrap_or(from), visiting),
            },
            DeclarationKind::Struct(_) => self.associated(owner, name).map(|v| (PomResolution::Declaration(v), true)).or_else(|| self.derivable_member(name)),
            DeclarationKind::Nature(_) | DeclarationKind::Module(_) => self.associated(owner, name).map(|v| (PomResolution::Declaration(v), true)),
            DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) => self.through_bounds(bounds, name, from, visiting),
            _ => None,
        }
    }

    /// `name` after a generic: an item of a trait it is bounded by (the items of `Repr` among them), or - through a
    /// library trait whose items the core gives each type (`Default`, `From`, the operator traits) or a bound of the
    /// language (`Nature`, `Fn`) - left for inference.
    fn through_bounds(&self, bounds: &[PathId], name: &str, from: DeclarationId, visiting: &mut Vec<Visit>) -> Option<(PomResolution, bool)> {
        let mut deferred = false;
        for bound in bounds {
            let node = self.design.path_node(*bound);
            let walked = self.walk_in(&node.segments, from, Prefer::Types, visiting);
            match walked.resolution.last() {
                Some(PomResolution::Declaration(t)) if matches!(self.design.declaration_data(*t).kind, DeclarationKind::Trait(_)) => match self.design.language_items().item(*t) {
                    // a library trait gives the items `std` declares in it as any trait does; a name it does not declare (`Nature`, `Fn`)
                    // is left for inference
                    Some(item) => match self.through_supertraits(*t, name, &mut Vec::new()) {
                        Some(found) => return Some((PomResolution::Declaration(found), true)),
                        None => deferred = deferred || item != LanguageItem::Repr,
                    },
                    None => {
                        if let Some(item) = self.through_supertraits(*t, name, &mut Vec::new()) {
                            return Some((PomResolution::Declaration(item), true));
                        }
                    }
                },
                _ => {}
            }
        }
        deferred.then_some((PomResolution::Deferred(DeferReason::BuiltinTraitMember), true))
    }

    /// The item `name` of the trait `trait_declaration`, else of the traits it requires, nearest first (§3.7.3: a bound by a trait
    /// gives the items of its supertraits): `W::GIVEN` of `W: B` with `trait B: A<3, u8>` reads `A`'s `GIVEN`. `seen` stops a cycle.
    pub(super) fn through_supertraits(&self, trait_declaration: DeclarationId, name: &str, seen: &mut Vec<DeclarationId>) -> Option<DeclarationId> {
        if seen.contains(&trait_declaration) {
            return None;
        }
        seen.push(trait_declaration);
        if let Some(item) = self.associated(trait_declaration, name) {
            return Some(item);
        }
        let DeclarationKind::Trait(data) = &self.design.declaration_data(trait_declaration).kind else { return None };
        // a supertrait is read where its trait is declared, as a bound is read where it is written
        let Some(namespace) = self.parent_namespace(trait_declaration) else { return None };
        let required: Vec<DeclarationId> = data.supertraits.iter().filter_map(|path| {
            let node = self.design.path_node(*path);
            let walked = self.walk_in(&node.segments, namespace, Prefer::Types, &mut Vec::new());
            match walked.resolution.last() {
                Some(PomResolution::Declaration(required)) if matches!(self.design.declaration_data(*required).kind, DeclarationKind::Trait(_)) => Some(*required),
                _ => None,
            }
        }).collect();
        required.into_iter().find_map(|required| self.through_supertraits(required, name, seen))
    }

    /// The item `name` of a library trait a derive gives a struct or an enum with no `impl` to name it by, read through the type's
    /// name: `Mode::WIDTH` and `encode` of `Repr` (§2), `Point::eq` and `lt` of `Point` of the comparison traits (H.8). The check
    /// refuses a type that does not have the trait. A function with no value to read its type from (`Point::default()`) is left
    /// for the checker, which has the type the path names. `None` for any other name.
    fn derivable_member(&self, name: &str) -> Option<(PomResolution, bool)> {
        if self.design.is_library_name(name, LanguageItem::DefaultFunction) {
            return Some((PomResolution::Deferred(DeferReason::BuiltinTraitMember), true));
        }
        let mut declared = LanguageItem::DERIVABLE_TRAITS.into_iter().filter_map(|item| self.design.language_items().declaration(item));
        declared.find_map(|declared| self.associated(declared, name)).map(|item| (PomResolution::Declaration(item), true))
    }

    /// The associated constant or function `name` of `owner`: an item of the trait itself, or of one of its `impl` blocks, the
    /// inherent ones before those of a trait (§3.7.8); else the item of a trait one of its `impl`s implements, its default
    /// (§3.7.1). The link names a declaration of that name; which `impl` gives the item is the check's to judge.
    fn associated(&self, owner: DeclarationId, name: &str) -> Option<DeclarationId> {
        let design = self.design;
        let named = |item: &DeclarationId| {
            let d = design.declaration_data(*item);
            matches!(d.kind, DeclarationKind::Fn(_) | DeclarationKind::Const(_)) && d.name.as_ref().is_some_and(|n| n.text == name)
        };
        let own = matches!(design.declaration_data(owner).kind, DeclarationKind::Trait(_)).then_some(owner);
        let impls = self.impls.get(&owner).map_or(&[][..], Vec::as_slice);
        // the ranks of §3.7.8: the inherent `impl`s of the type before the `impl`s of its traits, whatever their order
        let inherent = |holder: &&DeclarationId| matches!(&design.declaration_data(**holder).kind, DeclarationKind::Impl(data) if data.trait_.is_none());
        let ranked = impls.iter().filter(inherent).chain(impls.iter().filter(|holder| !inherent(holder)));
        own.iter().chain(ranked).find_map(|holder| design.declaration_data(*holder).children.iter().copied().find(named))
            .or_else(|| impls.iter().filter_map(|holder| self.implemented_trait(*holder)).find_map(|implemented| self.through_supertraits(implemented, name, &mut Vec::new())))
    }

    /// The trait the `impl` `holder` implements, its path read where the `impl` is written; `None` for an inherent `impl`.
    fn implemented_trait(&self, holder: DeclarationId) -> Option<DeclarationId> {
        let DeclarationKind::Impl(data) = &self.design.declaration_data(holder).kind else { return None };
        let namespace = self.parent_namespace(holder)?;
        let node = self.design.path_node(data.trait_?);
        let walked = self.walk_in(&node.segments, namespace, Prefer::Types, &mut Vec::new());
        match walked.resolution.last() {
            Some(PomResolution::Declaration(found)) if matches!(self.design.declaration_data(*found).kind, DeclarationKind::Trait(_)) => Some(*found),
            _ => None,
        }
    }

    /// Every `impl` by the declaration its self type names.
    pub(super) fn collect_impls(&self) -> BTreeMap<DeclarationId, Vec<DeclarationId>> {
        let design = self.design;
        let mut impls: BTreeMap<DeclarationId, Vec<DeclarationId>> = BTreeMap::new();
        for i in 0..design.declaration_count() {
            let id = DeclarationId(i as u32);
            let DeclarationKind::Impl(imp) = &design.declaration_data(id).kind else { continue };
            let BodyTypeKind::Path(path) = &design.type_node(imp.self_value_type).kind else { continue };
            let Some(ns) = self.parent_namespace(id) else { continue };
            let node = design.path_node(*path);
            let walked = self.walk_in(&node.segments, ns, Prefer::Types, &mut Vec::new());
            if let (None, Some(PomResolution::Declaration(target))) = (walked.error, walked.resolution.last()) {
                impls.entry(self.module_behind(*target)).or_default().push(id);
            }
        }
        impls
    }

    /// `named`, or the module at the end of its chain when it is an alias: an `impl` for an alias is one for its module
    /// (§8.6.11). The targets are walked where each alias is written; a chain that depends on itself ends at the alias met
    /// twice.
    pub(super) fn module_behind(&self, named: DeclarationId) -> DeclarationId {
        let mut met = Vec::new();
        let mut at = named;
        while let DeclarationKind::Alias(data) = &self.design.declaration_data(at).kind {
            if met.contains(&at) {
                break;
            }
            met.push(at);
            let Some(namespace) = self.parent_namespace(at) else { break };
            let node = self.design.path_node(data.target);
            let walked = self.walk_in(&node.segments, namespace, Prefer::Types, &mut Vec::new());
            match (walked.error, walked.resolution.last()) {
                (None, Some(PomResolution::Declaration(target))) => at = *target,
                _ => break,
            }
        }
        at
    }

    /// Write the resolution of every import path and report the ones that do
    /// not resolve or name a private item.
    pub(super) fn resolve_imports(&self, out: &mut Output) {
        for (ns, table) in &self.imports.by_namespace {
            let mut named_targets = Vec::new();
            let entries = table.named.iter().enumerate().map(|(i, e)| (e, Visit { namespace: *ns, glob: false, index: i }));
            let entries = entries.chain(table.globs.iter().enumerate().map(|(i, e)| (e, Visit { namespace: *ns, glob: true, index: i })));
            for (entry, own) in entries {
                let node = self.design.path_node(entry.path);
                if let Some(local) = self.clashing_item(*ns, &node.segments, &mut vec![own]) {
                    let file = self.design.declaration_data(entry.use_declaration).file;
                    out.diagnostics.push((file, self.clash_diagnostic(*ns, local, node)));
                    continue;
                }
                let walked = self.walk_in(&node.segments, *ns, Prefer::of_import(own.glob), &mut Vec::new());
                for (i, res) in walked.resolution.iter().enumerate() {
                    out.segments.push((entry.path, i, *res));
                }
                if !entry.name.is_empty() {
                    named_targets.push((entry, walked.resolution.last().copied().unwrap_or(PomResolution::Unresolved)));
                }
                let file = self.design.declaration_data(entry.use_declaration).file;
                if let Some(error) = walked.error
                    && !self.enters_unread_namespace(&walked.resolution)
                {
                    let in_scope = || self.names_seen_in(*ns, *ns);
                    out.diagnostics.push((file, self.unresolved(error, &walked.resolution, node, &in_scope)));
                }
            }
            self.import_collisions(*ns, &named_targets, out);
        }
    }

    /// The diagnostic of a path that stopped at `error`, resolved as far as `resolution` says: an unresolved name has what it
    /// may have meant, `in_scope` being the names that could have been written where a first segment is.
    pub(super) fn unresolved(&self, error: WalkError, resolution: &[PomResolution], node: &PathNode, in_scope: &dyn Fn() -> BTreeSet<String>) -> Diagnostic {
        let diagnostic = error.diagnostic(self.design, &node.segments, node.span);
        let WalkError::Missing { at } = error else { return diagnostic };
        if diagnostic.help.is_some() {
            return diagnostic;
        }
        let before = self.suggested.replace(self.suggested.get() + 1);
        if before == Suggestion::LIMIT {
            return diagnostic.with_help(format!("only the first {} unresolved names of a design are given a suggestion: this one and the ones after it have none", Suggestion::LIMIT));
        }
        if before > Suggestion::LIMIT {
            return diagnostic;
        }
        let candidates = match at.checked_sub(1).map(|owner| resolution[owner]) {
            None => in_scope().into_iter().chain(self.implicit_names()).collect(),
            Some(PomResolution::Declaration(owner)) => self.names_seen_in(owner, node.owner),
            Some(_) => BTreeSet::new(),
        };
        match Suggestion::new(self, node.owner).help(&node.segments[at].name.text, &candidates) {
            Some(help) => diagnostic.with_help(help),
            None => diagnostic,
        }
    }

    /// The names every place has with no `use`: those of `std::prelude` and `gnd`.
    pub(super) fn implicit_names(&self) -> BTreeSet<String> {
        let mut names = self.prelude.map(|prelude| self.names_seen_in(prelude, prelude)).unwrap_or_default();
        names.insert(PomResolution::GROUND_KEYWORD.to_string());
        names
    }

    /// The names of `owner`, a namespace or an enum, that a path written in `reader` may name: the private ones only from
    /// inside it.
    pub(super) fn names_seen_in(&self, owner: DeclarationId, reader: DeclarationId) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        self.gather_names(owner, reader, &mut BTreeSet::new(), &mut names);
        names
    }

    /// Adds the names of `owner` that `reader` may name to `names`, through its globs, each namespace once.
    fn gather_names(&self, owner: DeclarationId, reader: DeclarationId, seen: &mut BTreeSet<DeclarationId>, names: &mut BTreeSet<String>) {
        if !seen.insert(owner) {
            return;
        }
        let data = self.design.declaration_data(owner);
        if matches!(data.kind, DeclarationKind::Enum(_)) {
            let variants = data.children.iter().map(|child| self.design.declaration_data(*child)).filter(|child| matches!(child.kind, DeclarationKind::Variant(_)));
            names.extend(variants.filter_map(|variant| variant.name.as_ref()).map(|name| name.text.clone()));
            return;
        }
        let inside = self.within(Some(reader), owner);
        if let Some(table) = self.scopes.namespaces.get(&owner) {
            let declared = table.types.iter().chain(&table.values).filter(|(_, declaration)| inside || self.design.declaration_data(*declaration).public);
            names.extend(declared.map(|(name, _)| name.clone()));
        }
        let Some(imports) = self.imports.by_namespace.get(&owner) else { return };
        names.extend(imports.named.iter().filter(|entry| inside || entry.public).map(|entry| entry.name.clone()));
        for glob in imports.globs.iter().filter(|entry| inside || entry.public) {
            if let Some(target) = self.import_target(glob, true, owner, &mut Vec::new()) {
                self.gather_names(target, reader, seen, names);
            }
        }
    }

    /// The names of the modules the namespace `ns` declares.
    pub(super) fn modules_of(&self, ns: DeclarationId) -> BTreeSet<String> {
        let declared = self.scopes.namespaces.get(&ns).into_iter().flat_map(|table| &table.values);
        declared.filter(|(_, declaration)| matches!(self.design.declaration_data(*declaration).kind, DeclarationKind::Module(_))).map(|(name, _)| name.clone()).collect()
    }

    /// Whether a path resolved as `resolution` goes into a namespace whose file was not read (§3.6.2): the re-export
    /// of an item no file names, which nothing can look up.
    fn enters_unread_namespace(&self, resolution: &[PomResolution]) -> bool {
        resolution.iter().any(|step| {
            let PomResolution::Declaration(namespace) = step else { return false };
            let data = self.design.declaration_data(*namespace);
            matches!(&data.kind, DeclarationKind::Namespace(n) if matches!(n.origin, NamespaceOrigin::External { file: None }))
                && self.design.is_declared_in_std(*namespace)
        })
    }

    /// `E0162` at the later of an explicit `use` and an item, or of two
    /// explicit `use`s, that bring one name into one table (§3.4.8). An import of
    /// the very item it meets (`use a::{self}` beside `mod a`) is no second name.
    fn import_collisions(&self, ns: DeclarationId, named: &[(&ImportEntry, PomResolution)], out: &mut Output) {
        let design = self.design;
        let mut entries: Vec<Taken> = Vec::new();
        if let Some(items) = self.scopes.namespaces.get(&ns) {
            let in_types: BTreeSet<DeclarationId> = items.types.iter().map(|(_, d)| *d).collect();
            let in_values: BTreeSet<DeclarationId> = items.values.iter().map(|(_, d)| *d).collect();
            let mut spans = BTreeSet::new();
            for (name, decl) in items.types.iter().chain(&items.values) {
                let data = design.declaration_data(*decl);
                let span = data.name.as_ref().map_or(data.span, |n| n.span);
                if spans.insert((span.start, span.end)) {
                    let (in_types, in_values) = (in_types.contains(decl), in_values.contains(decl));
                    entries.push(Taken { name: name.clone(), types: in_types, values: in_values, span, import: false, declaration: *decl });
                }
            }
        }
        for (entry, target) in named {
            let node = design.path_node(entry.path);
            let PomResolution::Declaration(target) = *target else { continue };
            let (types, values) = design.declaration_data(target).kind.occupies();
            entries.push(Taken { name: entry.name.clone(), types, values, span: node.span, import: true, declaration: target });
        }
        entries.sort_by_key(|e| e.span.start);
        let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, later) in entries.iter().enumerate() {
            let earlier = by_name.entry(later.name.as_str()).or_default();
            let first = earlier.iter().map(|j| &entries[*j]).find(|e| e.name == later.name && ((e.types && later.types) || (e.values && later.values)) && (e.import || later.import) && !(e.declaration == later.declaration && e.import != later.import));
            earlier.push(i);
            if let Some(first) = first {
                let message = format!("`{}` is defined more than once in this namespace", later.name);
                let diagnostic = Diagnostic::new("E0162", message, later.span, "defined again here").with_label(first.span, "first defined here");
                out.diagnostics.push((design.declaration_data(ns).file, diagnostic));
            }
        }
    }
}


/// A name an item or an explicit `use` brings into a namespace, and the tables it takes.
struct Taken {
    name: String,
    types: bool,
    values: bool,
    span: crate::msl::Span,
    import: bool,
    /// The declaration it is, or for an import the one it names.
    declaration: DeclarationId,
}

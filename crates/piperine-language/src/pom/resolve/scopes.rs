//! Stage 2: per-namespace type and value tables and per-module member tables.
//! A table keeps every entry in source order; a lookup of a repeated name
//! returns the first declaration.

use std::collections::{BTreeMap, BTreeSet};

use super::super::declaration::{DeclarationKind, DeclaredFieldsForm};
use super::super::Design;
use super::super::ids::{DeclarationId, FileId};
use crate::msl::Diagnostic;

/// Named entries in source order, with a sorted map from each name to its
/// first entry: the vector keeps what diagnostics need, the map answers a
/// lookup without a scan.
#[derive(Debug, Default)]
pub(super) struct Named {
    pub entries: Vec<(String, DeclarationId)>,
    first: BTreeMap<String, DeclarationId>,
}

impl Named {
    /// Appends a declaration while preserving the first declaration for name lookup.
    pub fn push(&mut self, entry: (String, DeclarationId)) {
        self.first.entry(entry.0.clone()).or_insert(entry.1);
        self.entries.push(entry);
    }

    /// The first declaration named `name`.
    pub fn get(&self, name: &str) -> Option<DeclarationId> {
        self.first.get(name).copied()
    }

    /// Iterates over all named declarations in source order, including duplicates.
    pub fn iter(&self) -> std::slice::Iter<'_, (String, DeclarationId)> {
        self.entries.iter()
    }
}

impl<'a> IntoIterator for &'a Named {
    type Item = &'a (String, DeclarationId);
    type IntoIter = std::slice::Iter<'a, (String, DeclarationId)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter()
    }
}

/// The named items of one namespace, split by what they are used as. A
/// hardware module is in both (§3.4.5).
#[derive(Debug, Default)]
pub(super) struct NamespaceTable {
    pub types: Named,
    pub values: Named,
}

/// Name tables used to resolve declarations within namespaces and modules.
pub(super) struct Scopes {
    /// By namespace declaration.
    pub namespaces: BTreeMap<DeclarationId, NamespaceTable>,
    /// Ports, params, signals and body `let` names of each module, in source
    /// order, through generation.
    pub members: BTreeMap<DeclarationId, Named>,
    /// The generic parameters of each declaration that has any, by name.
    pub generics: BTreeMap<DeclarationId, Named>,
}

/// The names the language provides with no declaration, which no model redefines (§14 rule 1, `E0457`): the node `gnd`, the
/// bound `Nature` and the type `str`. The core functions and modules of `std::core` are library items and shadow like any.
const CORE_NAMES: [&str; 3] = ["gnd", "Nature", "str"];

impl Scopes {
    /// Collects namespace, module member and generic parameter names from the design.
    pub fn build(design: &Design) -> Scopes {
        let mut scopes = Scopes { namespaces: BTreeMap::new(), members: BTreeMap::new(), generics: BTreeMap::new() };
        for i in 0..design.declaration_count() {
            let id = DeclarationId(i as u32);
            match &design.declaration_data(id).kind {
                DeclarationKind::Namespace(_) => {
                    scopes.namespaces.insert(id, ScopeCollector::new(design).namespace_table(id));
                }
                DeclarationKind::Module(_) => {
                    let mut entries = Named::default();
                    ScopeCollector::new(design).collect_members(id, &mut entries);
                    scopes.members.insert(id, entries);
                }
                DeclarationKind::GenericParam(_) => {
                    let data = design.declaration_data(id);
                    if let (Some(owner), Some(name)) = (data.parent, &data.name) {
                        scopes.generics.entry(owner).or_default().push((name.text.clone(), id));
                    }
                }
                _ => {}
            }
        }
        scopes
    }

    /// `E0457` for a namespace item named like a core name (`CORE_NAMES`), `E0330` for a
    /// repeated member name. Every other name a model declares shadows the library's like any import (§3.4).
    pub fn diagnostics(&self, design: &Design) -> Vec<(FileId, Diagnostic)> {
        let mut out = Vec::new();
        for (ns, table) in &self.namespaces {
            let mut seen: BTreeSet<DeclarationId> = BTreeSet::new();
            for (name, decl) in table.types.iter().chain(&table.values) {
                if CORE_NAMES.contains(&name.as_str()) && seen.insert(*decl) {
                    let data = design.declaration_data(*decl);
                    let span = data.name.as_ref().map_or(data.span, |n| n.span);
                    let message = format!("`{name}` is a core primitive and cannot be redefined (§14 rule 1)");
                    out.push((design.declaration_data(*ns).file, Diagnostic::new("E0457", message, span, "core name")));
                }
                // the object model holds an alias, the names and the elaboration do not yet (`GAPS.md` L99)
                if matches!(design.declaration_data(*decl).kind, DeclarationKind::Alias(_)) && seen.insert(*decl) {
                    let data = design.declaration_data(*decl);
                    let span = data.name.as_ref().map_or(data.span, |n| n.span);
                    out.push((data.file, crate::refusal::Refusal::of(crate::refusal::ItemForm::AliasItem).diagnostic(span)));
                }
            }
        }
        // Source order across the namespaces' tables.
        out.sort_by_key(|(_, d)| d.span().start);
        for (ns, table) in &self.namespaces {
            out.extend(ScopeCollector::new(design).duplicates(*ns, table));
        }
        for (module, entries) in &self.members {
            let module_name = design.declaration_data(*module).name.as_ref().map_or("", |n| n.text.as_str());
            let mut firsts: BTreeMap<&str, DeclarationId> = BTreeMap::new();
            for (name, decl) in entries {
                let Some(first) = ScopeCollector::first_of(&mut firsts, name, *decl) else { continue };
                let span_of = |d: DeclarationId| {
                    let data = design.declaration_data(d);
                    data.name.as_ref().map_or(data.span, |n| n.span)
                };
                let message = format!("`{name}` is defined more than once in module `{module_name}`");
                let diagnostic = Diagnostic::new("E0330", message, span_of(*decl), "defined again here")
                    .with_label(span_of(first), "first defined here");
                out.push((design.declaration_data(*module).file, diagnostic));
            }
        }
        out
    }
}

/// Collects the names each namespace and module of one design declares.
struct ScopeCollector<'design> {
    design: &'design Design,
}

impl<'design> ScopeCollector<'design> {
    /// A collector over `design`.
    fn new(design: &'design Design) -> Self {
        Self { design }
    }

    /// The declaration that first took `name`, or none when `decl` is it (and now recorded).
    fn first_of<'a>(firsts: &mut BTreeMap<&'a str, DeclarationId>, name: &'a str, decl: DeclarationId) -> Option<DeclarationId> {
        match firsts.get(name) {
            Some(first) => Some(*first),
            None => {
                firsts.insert(name, decl);
                None
            }
        }
    }


    /// `E0162` for each declaration that repeats a name of its table, at its name,
    /// with a label at the first. A declaration in both tables is reported once.
    /// Two functions are an overload: the parser reports them as `E0143`.
    fn duplicates(&self, ns: DeclarationId, table: &NamespaceTable) -> Vec<(FileId, Diagnostic)> {
        let mut out = Vec::new();
        let mut reported: BTreeSet<DeclarationId> = BTreeSet::new();
        for entries in [&table.types, &table.values] {
            let mut firsts: BTreeMap<&str, DeclarationId> = BTreeMap::new();
            for (name, decl) in entries {
                let Some(first) = Self::first_of(&mut firsts, name, *decl) else { continue };
                if first == *decl {
                    continue;
                }
                let is_fn = |d: DeclarationId| matches!(self.design.declaration_data(d).kind, DeclarationKind::Fn(_));
                if (is_fn(*decl) && is_fn(first)) || !reported.insert(*decl) {
                    continue;
                }
                let span_of = |d: DeclarationId| {
                    let data = self.design.declaration_data(d);
                    data.name.as_ref().map_or(data.span, |n| n.span)
                };
                let message = format!("`{name}` is defined more than once in this namespace");
                let diagnostic = Diagnostic::new("E0162", message, span_of(*decl), "defined again here").with_label(span_of(first), "first defined here");
                out.push((self.design.declaration_data(ns).file, diagnostic));
            }
        }
        out
    }


    /// The named children of a namespace.
    fn namespace_table(&self, ns: DeclarationId) -> NamespaceTable {
        let mut table = NamespaceTable::default();
        for child in &self.design.declaration_data(ns).children {
            let data = self.design.declaration_data(*child);
            let Some(name) = &data.name else { continue };
            let entry = (name.text.clone(), *child);
            match &data.kind {
                // A unit struct is a value too, as a module is (§3.4.7).
                DeclarationKind::Struct(s) if s.form == DeclaredFieldsForm::Unit => {
                    table.types.push(entry.clone());
                    table.values.push(entry);
                }
                DeclarationKind::Nature(_) | DeclarationKind::Struct(_) | DeclarationKind::Enum(_) | DeclarationKind::Trait(_) | DeclarationKind::Namespace(_) => {
                    table.types.push(entry)
                }
                DeclarationKind::Fn(_) | DeclarationKind::Const(_) => table.values.push(entry),
                // an alias is a callable and a template like a module, reached by `use` through the type table (§8.6.1)
                DeclarationKind::Module(_) | DeclarationKind::Alias(_) => {
                    table.types.push(entry.clone());
                    table.values.push(entry);
                }
                _ => {}
            }
        }
        table
    }


    /// The ports, params, signals and `let` names under `parent`, entering
    /// generations (their loop bindings are not members). A `let` contributes
    /// the names of its pattern, not those bound inside its value.
    fn collect_members(&self, parent: DeclarationId, out: &mut Named) {
        for child in &self.design.declaration_data(parent).children {
            let data = self.design.declaration_data(*child);
            match &data.kind {
                DeclarationKind::Port(_) | DeclarationKind::Param(_) | DeclarationKind::Signal(_) => {
                    if let Some(name) = &data.name {
                        out.push((name.text.clone(), *child));
                    }
                }
                DeclarationKind::Let(l) => {
                    // Only the names the `let`'s own pattern binds: a `match` arm or an `if let` in
                    // its value binds names of that arm alone, which are no members.
                    let pat = self.design.pattern_node(l.pattern).span;
                    for binding in &data.children {
                        let b = self.design.declaration_data(*binding);
                        if let (DeclarationKind::Binding(_), Some(name)) = (&b.kind, &b.name)
                            && b.span.start >= pat.start
                            && b.span.end <= pat.end
                        {
                            out.push((name.text.clone(), *binding));
                        }
                    }
                }
                DeclarationKind::Generation(_) => self.collect_members(*child, out),
                _ => {}
            }
        }
    }
}

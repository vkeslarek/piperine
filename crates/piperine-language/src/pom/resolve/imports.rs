//! Stage 3: `use` items, `self`/`super`/`crate`, visibility and prelude
//! sources. Imports are resolved on demand, with a guard against cycles, so
//! chains of aliases and globs that feed globs need no iteration order.

use std::collections::BTreeMap;

use super::super::body::PathSegment;
use super::super::declaration::DeclarationKind;
use super::super::design::Design;
use super::super::ids::{DeclarationId, PathId};
use super::super::resolution::PomResolution;
use crate::msl::Diagnostic;

/// One leaf of a `use` tree, as the namespace that holds it sees it.
#[derive(Debug)]
pub(super) struct ImportEntry {
    /// The name it introduces; empty for a glob.
    pub name: String,
    pub path: PathId,
    pub use_declaration: DeclarationId,
    /// `pub use`: the name is visible outside the namespace.
    pub public: bool,
}

/// Named and glob imports belonging to one namespace.
#[derive(Debug, Default)]
pub(super) struct NamespaceImports {
    pub named: Vec<ImportEntry>,
    pub globs: Vec<ImportEntry>,
}

/// Namespace-level imports indexed by their enclosing declaration.
#[derive(Debug, Default)]
pub(super) struct Imports {
    pub by_namespace: BTreeMap<DeclarationId, NamespaceImports>,
}

impl Imports {
    /// Collect namespace-level use leaves, preserving their written order within each category.
    pub fn build(design: &Design) -> Imports {
        let mut imports = Imports::default();
        for i in 0..design.declaration_count() {
            let id = DeclarationId(i as u32);
            let data = design.declaration_data(id);
            let DeclarationKind::Use(u) = &data.kind else { continue };
            let Some(parent) = data.parent else { continue };
            if !matches!(design.declaration_data(parent).kind, DeclarationKind::Namespace(_)) {
                continue;
            }
            let table = imports.by_namespace.entry(parent).or_default();
            for import in &u.imports {
                let last = design.path_node(import.path).segments.last().map(|s| s.name.text.clone()).unwrap_or_default();
                let name = import.alias.as_ref().map_or(last, |a| a.text.clone());
                let entry = ImportEntry { name, path: import.path, use_declaration: id, public: data.public };
                if import.glob {
                    table.globs.push(ImportEntry { name: String::new(), ..entry });
                } else {
                    table.named.push(entry);
                }
            }
        }
        imports
    }
}

/// Which table a lookup tries first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Prefer {
    Types,
    Values,
    /// The first segment of a path of several: the type namespace only.
    Head,
}

impl Prefer {
    /// What the last segment of a `use` path is looked up as: a glob names a namespace or an enum.
    pub(super) fn of_import(glob: bool) -> Prefer {
        if glob { Prefer::Head } else { Prefer::Types }
    }
}

/// An import being resolved: the namespace and the entry's place in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Visit {
    pub(super) namespace: DeclarationId,
    pub(super) glob: bool,
    pub(super) index: usize,
}

/// Why a path stopped resolving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WalkError {
    /// Segment `at` names nothing.
    Missing { at: usize },
    /// Segment `at` is an item that is not visible from here.
    Private { at: usize },
    /// Segment `at` is provided by two glob imports for different declarations.
    Ambiguous { at: usize },
    /// Segment `at` of a `use` path names both a dependency and an item or import of the
    /// enclosing namespace (`E0163`).
    CrateClash { at: usize },
}

/// The outcome of walking a path: a resolution per segment (those after a
/// failure stay unresolved) and the first problem found.
#[derive(Debug)]
pub(super) struct Walked {
    pub resolution: Vec<PomResolution>,
    pub error: Option<WalkError>,
}

impl WalkError {
    /// The `E0161` for a path that stopped at this error.
    pub(super) fn diagnostic(self, design: &Design, segments: &[PathSegment], span: crate::msl::Span) -> Diagnostic {
    match self {
            WalkError::Missing { at } => {
                let name = &segments[at].name.text;
                let diagnostic = Diagnostic::new("E0161", format!("cannot find `{name}` in this scope"), span, "not found");
                // A first segment that is a crate of the design but no dependency of this one.
                if at == 0 && design.crates.iter().any(|c| c.name == *name) {
                    return diagnostic.with_help("name it under [dependencies] in Piperine.toml");
                }
                // The names value semantics and the explicit model of unknowns took out (§1.4.6, §3.3).
                if let Some(help) = crate::msl::diagnostic::RemovedNames::path_help(name) {
                    return diagnostic.with_help(help);
                }
                diagnostic
            }
            WalkError::Private { at } => {
                let name = &segments[at].name.text;
                Diagnostic::new("E0161", format!("`{name}` is private"), span, "private item")
            }
            WalkError::CrateClash { at } => {
                let name = &segments[at].name.text;
                Diagnostic::new("E0163", format!("`{name}` names both a dependency and an item of this namespace"), span, "ambiguous name").with_help(format!(
                    "rename the dependency in Piperine.toml (other = {{ package = \"{name}\", .. }}) or write crate::{name} for the local one"
                ))
            }
            WalkError::Ambiguous { at } => {
                let name = &segments[at].name.text;
                Diagnostic::new("E0162", format!("`{name}` is provided by two glob imports"), span, "ambiguous name")
                    .with_help("import the one you mean by name: `use path::name;`")
            }
        }
    }
}

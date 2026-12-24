//! The doc comments of a design (§21, A.4 rule 2): read from the object model at elaboration as the source holds them, and found
//! again by the origin the elaborated design keeps of each item.

use std::collections::HashMap;
use std::sync::Arc;

use piperine_ir::IrOrigin;
use piperine_language::elaboration::{DocumentedItem, Elaborator};
use piperine_language::pom::Design;

/// A declaration of the design's own source that has doc comments: a module, a nature, a quantity, a reaction, a definition, a
/// generation, a behavior block or any other item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentationInfo {
    /// The kind of the declaration: `Module`, `Param`, `Reaction`.
    pub kind: &'static str,
    /// The qualified name of the declaration, a `let` once under each name it binds; one with no name of its own has that of
    /// what holds it.
    pub name: String,
    /// The file the declaration is written in.
    pub file: String,
    /// The line it starts at, from 1.
    pub line: u32,
    /// Its doc comments in the order written, each the text after the marker.
    pub docs: Vec<String>,
}

/// The place of an item in the source: file, line and column.
type Place = (Arc<str>, u32, u32);

/// The doc comments, and the default and `where` texts of the params, of a design, by the place of what they are written on.
#[derive(Debug, Clone, Default)]
pub(crate) struct DeclaredDocs {
    /// Every declaration with doc comments, in declaration order.
    items: Vec<DocumentedItem>,
    /// The entries of `items` found at each place.
    places: HashMap<Place, Vec<usize>>,
    /// The default of each param that writes one, as spelled.
    defaults: HashMap<Place, String>,
    /// The `where` of each param that writes one, as spelled.
    conditions: HashMap<Place, String>,
}

impl DeclaredDocs {
    /// What `design` documents.
    pub(crate) fn of_design(design: &Design) -> DeclaredDocs {
        let elaborator = Elaborator::new(design);
        let items = elaborator.documented_items();
        let mut places: HashMap<Place, Vec<usize>> = HashMap::new();
        for (index, item) in items.iter().enumerate() {
            for origin in &item.origins {
                places.entry(Self::place(origin)).or_default().push(index);
            }
        }
        let by_place = |texts: Vec<(IrOrigin, String)>| texts.into_iter().map(|(origin, text)| (Self::place(&origin), text)).collect();
        let (defaults, conditions) = (by_place(elaborator.param_defaults()), by_place(elaborator.param_conditions()));
        DeclaredDocs { items, places, defaults, conditions }
    }

    /// The place of `origin`.
    fn place(origin: &IrOrigin) -> Place {
        (origin.file.clone(), origin.line, origin.column)
    }

    /// The doc comments of the declaration of one of `kinds` found at `origin`.
    pub(super) fn at(&self, origin: &IrOrigin, kinds: &[&str]) -> Vec<String> {
        let found = self.places.get(&Self::place(origin)).into_iter().flatten().filter_map(|index| self.items.get(*index));
        found.filter(|item| kinds.contains(&item.kind)).flat_map(|item| item.docs.iter().cloned()).collect()
    }

    /// The doc comments of the declaration of `kind` with the qualified name `name`.
    pub(super) fn named(&self, kind: &str, name: &str) -> Vec<String> {
        self.items.iter().find(|item| item.kind == kind && item.names.iter().any(|held| held == name)).map_or_else(Vec::new, |item| item.docs.clone())
    }

    /// The default the param at `origin` writes, as spelled; `None` for one with none.
    pub(super) fn default_at(&self, origin: &IrOrigin) -> Option<String> {
        self.defaults.get(&Self::place(origin)).cloned()
    }

    /// The `where` the param at `origin` writes, as spelled; `None` for one with none.
    pub(super) fn condition_at(&self, origin: &IrOrigin) -> Option<String> {
        self.conditions.get(&Self::place(origin)).cloned()
    }

    /// Every documented declaration outside the standard library, in declaration order.
    pub(super) fn listed(&self) -> Vec<DocumentationInfo> {
        self.items
            .iter()
            .filter(|item| !item.standard)
            .filter_map(|item| Some((item, item.origins.first()?)))
            .flat_map(|(item, origin)| {
                item.names.iter().map(move |name| DocumentationInfo { kind: item.kind, name: name.clone(), file: origin.file.to_string(), line: origin.line, docs: item.docs.clone() })
            })
            .collect()
    }
}

//! The doc comments of a design (§21, A.4 rule 2): read from the object model at elaboration as the source holds them, and found
//! again by the origin the elaborated design keeps of each item.

use std::collections::HashMap;
use std::sync::Arc;

use piperine_ir::IrOrigin;
use piperine_language::elaboration::{DocumentedItem, Elaborator, WrittenCarrierType};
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
    /// The written type of each port and signal, by its place and its name: the fields of a bundle share a place.
    carrier_types: HashMap<(Place, String), WrittenCarrierType>,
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
        let carrier_types = elaborator.written_carrier_types().into_iter().map(|written| ((Self::place(&written.origin), written.name.clone()), written)).collect();
        DeclaredDocs { items, places, defaults, conditions, carrier_types }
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

    /// The type of the port or signal `name` at `origin`, whose carrier holds a value spelled `held`: the nature the source
    /// names, with `held` as its argument where the source gives one, so an argument written as a generic parameter reads as
    /// the type it took. `held` itself for a carrier the source does not declare. An element of an array kept as separate
    /// carriers (`xs[1]`) is found under its array's name.
    pub(super) fn carrier_type(&self, origin: &IrOrigin, name: &str, held: String) -> String {
        let declared = name.split('[').next().unwrap_or(name);
        match self.carrier_types.get(&(Self::place(origin), declared.to_string())) {
            Some(written) if written.has_arguments => format!("{}<{held}>", written.nature),
            Some(written) => written.nature.clone(),
            None => held,
        }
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

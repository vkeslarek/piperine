//! What a host may list of a design besides its params, ports and aliases (§21): its `pub` items, and every `emit` site with the
//! fields it writes.

use std::collections::HashSet;

use piperine_ir::{Body, CarrierRole, EmitField, Ir, IrOrigin, NodeRole, ReachedItem};
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::Design;

use super::DeclaredAlias;
use super::documentation::DeclaredDocs;
use super::signals::ListedSignal;

/// A `pub` item of an instance: a signal, a `let` or a placement a parent's code may read (§8.2.8). The host reads every item by
/// its path, `pub` or not (§21 rule 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInfo {
    /// Full path: `Top.dut.mid`.
    pub path: String,
    /// `node`, `carrier`, `let` or `instance`.
    pub kind: &'static str,
    /// The nature of a node, the type of a carrier or a `let`, the module of an instance; `None` for a `let` whose value places an
    /// instance, which has a type once a run reads it.
    pub value_type: Option<String>,
    /// The doc comments of the signal or the `let`, as written.
    pub docs: Vec<String>,
}

/// One `emit` of an instance: the stream it writes and the fields it gives, in source order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteInfo {
    /// Full pin path of the stream: `Top.c.tick`.
    pub stream: String,
    /// The fields of the site and their types; a text written at the site is a `str`.
    pub fields: Vec<(String, String)>,
}

/// What the source of a design declares that its elaborated form does not say: its aliases, which of its items are `pub`, its
/// doc comments and the defaults of its params.
#[derive(Debug, Clone, Default)]
pub(crate) struct DeclaredItems {
    /// Every alias, in source order.
    pub(crate) aliases: Vec<DeclaredAlias>,
    /// The file, line and column of each `pub` item.
    public: HashSet<(std::sync::Arc<str>, u32, u32)>,
    /// The doc comments and default texts.
    docs: DeclaredDocs,
}

impl DeclaredItems {
    /// What `design` declares.
    pub(crate) fn of_design(design: &Design) -> DeclaredItems {
        let public = Elaborator::new(design).public_items().into_iter().map(|origin| (origin.file, origin.line, origin.column)).collect();
        DeclaredItems { aliases: DeclaredAlias::of_design(design), public, docs: DeclaredDocs::of_design(design) }
    }

    /// The doc comments and default texts of the design.
    pub(super) fn docs(&self) -> &DeclaredDocs {
        &self.docs
    }

    /// Whether the item written at `origin` is `pub`.
    fn is_public(&self, origin: &IrOrigin) -> bool {
        self.public.contains(&(origin.file.clone(), origin.line, origin.column))
    }

    /// The `pub` items of every instance of `ir`: in the order of the instances, each instance followed by its nodes, its carriers and
    /// its `let`s.
    pub(super) fn items(&self, ir: &Ir) -> Vec<ItemInfo> {
        let mut items = Vec::new();
        for instance in ir.instances() {
            if instance.parent().is_some() && self.is_public(instance.origin()) {
                items.push(ItemInfo { path: instance.path().to_string(), kind: "instance", value_type: Some(instance.body().name().to_string()), docs: self.docs.at(instance.origin(), &["Let"]) });
            }
            items.extend(self.body_items(ir, instance.path(), instance.body()));
        }
        items
    }

    /// The `pub` signals and `let`s of `body`, the body of the instance at `path`, those of the operators in it included.
    fn body_items(&self, ir: &Ir, path: &str, body: Body<'_>) -> Vec<ItemInfo> {
        let item = |name: &str, kind: &'static str, value_type: Option<String>, origin: &IrOrigin| {
            ItemInfo { path: format!("{path}.{name}"), kind, value_type, docs: self.docs.at(origin, &["Let", "Signal"]) }
        };
        let mut items = Vec::new();
        for node in body.nodes().iter().filter(|node| node.role == NodeRole::Signal && self.is_public(&node.origin)) {
            items.push(item(&node.name, "node", Some(ir.nature(node.nature).name().to_string()), &node.origin));
        }
        let explicit = ListedSignal::explicit(body).filter(|signal| self.is_public(signal.origin));
        items.extend(explicit.map(|signal| item(signal.name, "node", Some(ir.nature(signal.nature).name().to_string()), signal.origin)));
        // the body's own: a signal of a child it drives (`c.line`) is the child's item
        let reached = |index: usize| body.reaches().iter().any(|reach| matches!(reach.item, ReachedItem::Carrier { carrier, .. } if carrier as usize == index));
        let signals = body.carriers().iter().enumerate().filter(|(_, carrier)| matches!(carrier.role, CarrierRole::Signal | CarrierRole::Resolved { port: false, .. }) && self.is_public(&carrier.origin));
        for (_, carrier) in signals.filter(|(index, _)| !reached(*index)) {
            let element = self.docs.carrier_type(&carrier.origin, &carrier.name, ir.written(&carrier.value_type));
            items.push(item(&carrier.name, "carrier", Some(carrier.count.map_or_else(|| element.clone(), |count| format!("[{element}; {count}]"))), &carrier.origin));
        }
        for observable in body.observables().iter().filter(|observable| observable.signal_nature().is_none() && self.is_public(&observable.origin)) {
            items.push(item(&observable.host_name(), "let", Some(ir.written(ir.expression_type(observable.expression))), &observable.origin));
        }
        for unlisted in body.unlisted_observables().iter().filter(|unlisted| self.is_public(&unlisted.origin)) {
            items.push(item(&unlisted.name, "let", None, &unlisted.origin));
        }
        items
    }
}

impl SiteInfo {
    /// Every `emit` of every instance of `ir`: those of the reactions, then those of the `analog` block, each in the order of the code.
    pub(super) fn of(ir: &Ir) -> Vec<SiteInfo> {
        let mut sites = Vec::new();
        for instance in ir.instances() {
            let streams = instance.body().streams();
            for (stream, fields) in instance.body().emit_sites() {
                let Some(stream) = streams.get(stream as usize) else { continue };
                let fields = fields
                    .iter()
                    .filter_map(|field| match field {
                        EmitField::Value { field, .. } => stream.fields.get(*field as usize).map(|field| (field.name.clone(), ir.written(&field.value_type))),
                        EmitField::Text { name, .. } => Some((name.clone(), "str".to_string())),
                    })
                    .collect();
                sites.push(SiteInfo { stream: stream.path(instance.path()), fields });
            }
        }
        sites
    }
}

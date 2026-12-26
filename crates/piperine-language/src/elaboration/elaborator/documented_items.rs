//! The doc comments and the default and `where` texts a design's source holds, each with the places the elaborated design keeps of the item
//! it is written on: what a host's metadata lists (§21, A.4 rule 2) is read by this. The text is the one the object model holds;
//! statements are left out, since their docs have no effect.

use piperine_ir::IrOrigin;

use super::Elaborator;
use super::origin::Locator;
use crate::elaboration::constants::ConstEval;
use crate::pom::{AttributeInputNode, BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyTypeKind, Declaration, DeclarationId, DeclarationKind, Design, ParamData, PomMetadata, Reflect, ReflectedAttribute};
use crate::types::AttributeCatalogue;

/// A declaration with doc comments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentedItem {
    /// Where the elaborated design places what the declaration declares: the declaration's own origin and, for a `let`, the
    /// origin of each name it binds and of the instance it places.
    pub origins: Vec<IrOrigin>,
    /// The kind of the declaration: `Module`, `Param`, `Reaction`.
    pub kind: &'static str,
    /// The qualified names of what is declared, never empty: a `let` has one for each name it binds; a declaration with no
    /// name of its own, as a reaction, has that of what holds it.
    pub names: Vec<String>,
    /// Its doc comments, `#[doc = ".."]` among them, in the order written, each the text after the marker.
    pub docs: Vec<String>,
    /// Whether the standard library declares it.
    pub standard: bool,
}

/// The type of a port or a signal as the source writes it, down to the nature it connects: array lengths, `flip` and `?`
/// left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenCarrierType {
    /// Where the elaborated design places the port or the signal.
    pub origin: IrOrigin,
    /// Its name; a field of a bundle is named by its path (`tx.valid`).
    pub name: String,
    /// The path of the nature as written, without its arguments (`Bit`).
    pub nature: String,
    /// Whether the source gives the nature arguments (`Bit<u8>`).
    pub has_arguments: bool,
}

impl Elaborator<'_> {
    /// The written type of every port and signal whose type names a nature, a field of a bundle as its `struct` writes it.
    pub fn written_carrier_types(&self) -> Vec<WrittenCarrierType> {
        let locator = Locator::new(self.design);
        (0..self.design.declaration_count())
            .map(|index| DeclarationId(index as u32))
            .filter_map(|id| {
                let data = self.design.declaration_data(id);
                let mut written = match &data.kind {
                    DeclarationKind::Port(port) => port.value_type,
                    DeclarationKind::Signal(signal) => signal.value_type,
                    _ => return None,
                };
                let name = data.name.as_ref()?;
                let path = loop {
                    match &self.design.type_node(written).kind {
                        BodyTypeKind::Path(path) => break self.design.path_node(*path),
                        BodyTypeKind::Array { element, .. } => written = *element,
                        BodyTypeKind::Flip(inner) | BodyTypeKind::Optional(inner) => written = *inner,
                        BodyTypeKind::Tuple(_) | BodyTypeKind::FnPointer { .. } | BodyTypeKind::Infer => return None,
                    }
                };
                let nature = path.segments.iter().map(|segment| segment.name.text.as_str()).collect::<Vec<_>>().join("::");
                let has_arguments = path.segments.last().is_some_and(|segment| segment.arguments.is_some());
                Some(WrittenCarrierType { origin: locator.declaration(id), name: name.text.clone(), nature, has_arguments })
            })
            .collect()
    }

    /// Every declaration of the design that has a doc comment, in declaration order.
    pub fn documented_items(&self) -> Vec<DocumentedItem> {
        let locator = Locator::new(self.design);
        let mut items = Vec::new();
        for id in (0..self.design.declaration_count()).map(|index| DeclarationId(index as u32)) {
            items.extend(self.documented_declaration(&locator, id));
            let statements = self.design.analog_block_statements(id).unwrap_or_default();
            items.extend(statements.iter().filter_map(|statement| self.documented_analog_let(&locator, *statement)));
        }
        items
    }

    /// The declaration `id`, when it has a doc comment.
    fn documented_declaration(&self, locator: &Locator<'_>, id: DeclarationId) -> Option<DocumentedItem> {
        let declaration = Declaration::new(self.design, id);
        let data = self.design.declaration_data(id);
        let docs = self.docs_of(&data.meta, declaration.attributes());
        (!docs.is_empty()).then(|| DocumentedItem {
            origins: Self::origins_of(self.design, locator, id),
            kind: declaration.kind().label(),
            names: Self::names_of(self.design, id),
            docs,
            standard: declaration.owning_crate().is_std(),
        })
    }

    /// The `let` of one name `statement` writes at the top level of an `analog` block, when it has a doc comment: a named
    /// `let` is an item a host reads (§21 rule 5).
    fn documented_analog_let(&self, locator: &Locator<'_>, statement: BodyStatementId) -> Option<DocumentedItem> {
        let binding = self.design.single_name_let(statement)?;
        let handle = self.design.statement(statement);
        let docs = self.docs_of(&handle.node().meta, handle.attributes());
        let declaration = Declaration::new(self.design, binding);
        (!docs.is_empty()).then(|| DocumentedItem {
            origins: vec![locator.declaration(binding)],
            kind: "Let",
            names: vec![declaration.qualified_name()],
            docs,
            standard: declaration.owning_crate().is_std(),
        })
    }

    /// The names `id` is listed under: those a `let` binds, else its own qualified name.
    fn names_of(design: &Design, id: DeclarationId) -> Vec<String> {
        let declaration = Declaration::new(design, id);
        let bound: Vec<String> = match design.declaration_data(id).kind {
            DeclarationKind::Let(_) => declaration.children().iter().map(|binding| binding.qualified_name()).collect(),
            _ => Vec::new(),
        };
        if bound.is_empty() { vec![declaration.qualified_name()] } else { bound }
    }

    /// The default of every param that writes one, as the source spells it, with the origin of the param.
    pub fn param_defaults(&self) -> Vec<(IrOrigin, String)> {
        self.param_texts(|param| param.default)
    }

    /// The `where` of every param that writes one, as the source spells it, with the origin of the param.
    pub fn param_conditions(&self) -> Vec<(IrOrigin, String)> {
        self.param_texts(|param| param.where_)
    }

    /// The expression `written` picks of every param that writes it, as the source spells it, with the origin of the param.
    fn param_texts(&self, written: impl Fn(&ParamData) -> Option<BodyExpressionId>) -> Vec<(IrOrigin, String)> {
        let locator = Locator::new(self.design);
        (0..self.design.declaration_count())
            .map(|index| DeclarationId(index as u32))
            .filter_map(|id| {
                let DeclarationKind::Param(param) = &self.design.declaration_data(id).kind else { return None };
                let text = self.design.expression(written(param)?).text();
                Some((locator.declaration(id), text.to_string()))
            })
            .collect()
    }

    /// The doc comments of `meta` and the strings of its `#[doc = ".."]`, in source order.
    fn docs_of(&self, meta: &PomMetadata, attributes: Vec<ReflectedAttribute<'_>>) -> Vec<String> {
        let design = self.design;
        let written = meta.docs.iter().map(|doc| (doc.span.start, doc.text.clone()));
        let assigned = meta.attributes.iter().zip(attributes).filter_map(|(node, attribute)| {
            let AttributeInputNode::Eq(value) = &node.input else { return None };
            let BodyExpressionKind::Literal(literal) = &design.expression_node(*value).kind else { return None };
            AttributeCatalogue::is_documentation(&attribute.name()).then(|| literal.str_value()).flatten().map(|text| (node.span.start, text))
        });
        let mut docs: Vec<(usize, String)> = written.chain(assigned).collect();
        docs.sort_by_key(|(start, _)| *start);
        docs.into_iter().map(|(_, text)| text).collect()
    }

    /// The origins the elaborated design may hold of the declaration `id`.
    fn origins_of(design: &Design, locator: &Locator<'_>, id: DeclarationId) -> Vec<IrOrigin> {
        let mut origins = vec![locator.declaration(id)];
        if !matches!(design.declaration_data(id).kind, DeclarationKind::Let(_)) {
            return origins;
        }
        for binding in Declaration::new(design, id).children() {
            origins.push(locator.declaration(binding.id()));
            let Some(value) = ConstEval::body_let_value(design, binding.id()) else { continue };
            let node = design.expression_node(design.inside_parentheses(value));
            if matches!(node.kind, BodyExpressionKind::Call { .. }) {
                origins.push(locator.origin(design.declaration_data(node.owner).file, node.span));
            }
        }
        origins
    }
}

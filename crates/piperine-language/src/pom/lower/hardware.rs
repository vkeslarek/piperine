//! Hardware items: natures, modules with their body items, behavior blocks
//! and the generation constructs that repeat module and digital items.

use super::Lowerer;
use crate::msl::ast;
use crate::pom::body::QuantityRole;
use crate::pom::declaration::{
    BehaviorData, DeclarationKind, DefinitionData, GenerationElseNode, GenerationData, LetData, ModuleData, DeclaredNatureData,
    NatureFieldNode, ParamData, PortData, QuantityData, SignalData,
};
use crate::pom::ids::DeclarationId;
use crate::pom::resolution::{NatureKind, PortKind};

impl Lowerer<'_> {
    /// The kind of a nature from the fields it declares: one `potential` is
    /// `SignalFlow`, with one `flow` `Conservative`, one `value` `Discrete`, none at all `ByCapability`; anything else is
    /// `Invalid`. Whether a discrete nature is resolved is the checker's question (its `impl Resolve`).
    fn nature_kind(fields: &[ast::NatureField]) -> NatureKind {
        let count = |f: fn(&ast::NatureFieldKind) -> bool| fields.iter().filter(|n| f(&n.kind)).count();
        let potentials = count(|k| matches!(k, ast::NatureFieldKind::Quantity { which: QuantityRole::Potential, .. }));
        let flows = count(|k| matches!(k, ast::NatureFieldKind::Quantity { which: QuantityRole::Flow, .. }));
        let values = count(|k| matches!(k, ast::NatureFieldKind::Value(_)));
        match (potentials, flows, values) {
            (0, 0, 0) => NatureKind::ByCapability,
            (1, 1, 0) => NatureKind::Conservative,
            (1, 0, 0) => NatureKind::SignalFlow,
            (0, 0, 1) => NatureKind::Discrete,
            _ => NatureKind::Invalid,
        }
    }

    /// A nature: generics, then one `Quantity` per quantity field, as
    /// children of the nature (the current owner).
    pub(crate) fn nature_declaration(&mut self, n: &ast::NatureDeclaration) -> DeclarationKind {
        self.generics(&n.generics);
        let fields = n
            .fields
            .iter()
            .map(|f| match &f.kind {
                ast::NatureFieldKind::Quantity { which, name: ident, attributes: attrs } => {
                    let id = self.new_declaration(DeclarationKind::Error, Some(ident), f.span.0, false);
                    let (attrs, meta) =
                        self.within(id, |lw| (attrs.iter().map(|a| lw.field_initializer(a)).collect(), lw.meta(&f.meta)));
                    let decl = self.design.declaration_mut(id);
                    decl.kind = DeclarationKind::Quantity(QuantityData { role: *which, attributes: attrs });
                    decl.meta = meta;
                    NatureFieldNode::Quantity(id)
                }
                ast::NatureFieldKind::Value(t) => {
                    NatureFieldNode::Value { meta: self.meta(&f.meta), value_type: self.value_type(t), span: f.span.0 }
                }
            })
            .collect();
        DeclarationKind::Nature(DeclaredNatureData { fields, kind: Self::nature_kind(&n.fields) })
    }

    /// A module: generics, ports, then the body items, as children.
    pub(crate) fn module_declaration(&mut self, m: &ast::SyntaxModuleDeclaration) -> DeclarationKind {
        self.generics(&m.generics);
        for p in &m.ports {
            let id = self.new_declaration(DeclarationKind::Error, Some(&p.name), p.span.0, false);
            let (kind, meta) = self.within(id, |lw| {
                let data = PortData {
                    direction: p.direction,
                    value_type: lw.value_type(&p.value_type),
                    default: p.default.as_ref().map(|e| lw.expression(e)),
                    kind: PortKind::Unknown,
                };
                (DeclarationKind::Port(data), lw.meta(&p.meta))
            });
            let decl = self.design.declaration_mut(id);
            decl.kind = kind;
            decl.meta = meta;
        }
        let ret = m.return_type.as_ref().map(|t| self.value_type(t));
        let where_ = m.where_.as_ref().map(|e| self.expression(e));
        for item in &m.body {
            self.module_item(item);
        }
        let result = m.result.as_ref().map(|e| self.expression(e));
        DeclarationKind::Module(ModuleData { abi: m.abi.clone(), return_type: ret, where_, result, behaviors: Vec::new(), instances: Vec::new() })
    }

    /// One declaration per body item, as the last child of the owner.
    fn module_item(&mut self, item: &ast::ModuleItem) -> DeclarationId {
        let ident = match &item.kind {
            ast::ModuleItemKind::Param { name, .. } | ast::ModuleItemKind::Signal { name, .. } => Some(name),
            _ => None,
        };
        let id = self.new_declaration(DeclarationKind::Error, ident, item.span.0, item.public);
        let (kind, meta) = self.within(id, |lw| (lw.module_item_kind(&item.kind), lw.meta(&item.meta)));
        let decl = self.design.declaration_mut(id);
        decl.kind = kind;
        decl.meta = meta;
        id
    }

    /// Lowers a module-body item into its declaration payload and owned nodes.
    fn module_item_kind(&mut self, kind: &ast::ModuleItemKind) -> DeclarationKind {
        match kind {
            ast::ModuleItemKind::Param { value_type: ty, default, where_, .. } => DeclarationKind::Param(ParamData {
                value_type: self.value_type(ty),
                default: default.as_ref().map(|e| self.expression(e)),
                where_: where_.as_ref().map(|e| self.expression(e)),
            }),
            ast::ModuleItemKind::Signal { value_type: ty, initial_value: init, .. } => {
                DeclarationKind::Signal(SignalData { value_type: self.value_type(ty), initial_value: init.as_ref().map(|e| self.expression(e)) })
            }
            ast::ModuleItemKind::Let { pattern: pat, value } => {
                let pat = self.pattern(pat, crate::pom::declaration::BindingOrigin::BodyLet);
                DeclarationKind::Let(LetData { pattern: pat, value: self.expression(value) })
            }
            ast::ModuleItemKind::Definition { place, value, after } => DeclarationKind::Definition(DefinitionData {
                place: self.expression(place),
                value: self.expression(value),
                after: after.as_ref().map(|e| self.expression(e)),
            }),
            ast::ModuleItemKind::Generation(g) => self.generation_kind(g, Self::module_item),
            ast::ModuleItemKind::Error => DeclarationKind::Error,
        }
    }

    /// The payload of a generation: its items are lowered by `item` as
    /// children of the generation (the current owner), held exactly once.
    fn generation_kind<X>(&mut self, g: &ast::SyntaxGeneration<X>, item: fn(&mut Self, &X) -> DeclarationId) -> DeclarationKind {
        let data = match &g.kind {
            ast::GenerationKind::For { pattern: pat, iter, body } => {
                let pat = self.pattern(pat, crate::pom::declaration::BindingOrigin::GenerationFor);
                let iter = self.expression(iter);
                GenerationData::For { pattern: pat, iter, body: body.iter().map(|x| item(self, x)).collect() }
            }
            ast::GenerationKind::If { condition: cond, then, else_ } => {
                let cond = self.expression(cond);
                let then = then.iter().map(|x| item(self, x)).collect();
                let else_ = else_.as_ref().map(|e| match &**e {
                    ast::GenerationElse::Block(items) => GenerationElseNode::Block(items.iter().map(|x| item(self, x)).collect()),
                    ast::GenerationElse::If(nested) => GenerationElseNode::If(self.generation(nested, item)),
                });
                GenerationData::If { condition: cond, then, else_ }
            }
        };
        DeclarationKind::Generation(data)
    }

    /// A `Generation` declaration as the last child of the owner.
    fn generation<X>(&mut self, g: &ast::SyntaxGeneration<X>, item: fn(&mut Self, &X) -> DeclarationId) -> DeclarationId {
        let id = self.new_declaration(DeclarationKind::Error, None, g.span.0, false);
        let kind = self.within(id, |lw| lw.generation_kind(g, item));
        self.design.declaration_mut(id).kind = kind;
        id
    }

    /// A behavior block at file scope: kind, names and target, then either
    /// the analog statements or the digital items.
    pub(crate) fn behavior_declaration(&mut self, b: &ast::BehaviorBlock) -> DeclarationKind {
        let names = b.names.iter().map(Self::name).collect();
        let target = self.path(&b.target);
        let body = match &b.body {
            ast::BehaviorBody::Analog(stmts) => stmts.iter().map(|s| self.statement(s)).collect(),
            ast::BehaviorBody::Digital(items) => {
                for i in items {
                    self.digital_item(i);
                }
                Vec::new()
            }
        };
        DeclarationKind::Behavior(BehaviorData { kind: b.kind, names, target, body, module: None })
    }

    /// Adds a digital reaction, generation or error as a child and returns its identifier.
    fn digital_item(&mut self, item: &ast::DigitalItem) -> DeclarationId {
        let id = match &item.kind {
            ast::DigitalItemKind::Reaction(r) => self.reaction(r, item.span.0),
            ast::DigitalItemKind::Generation(g) => self.generation(g, Self::digital_item),
            ast::DigitalItemKind::Error => self.new_declaration(DeclarationKind::Error, None, item.span.0, false),
        };
        let meta = self.within(id, |lw| lw.meta(&item.meta));
        self.design.declaration_mut(id).meta = meta;
        id
    }
}

//! The state of one lowering walk and the declaration spine.

use super::Lowerer;
use crate::pom::declaration::{ConstData, DeclarationData, DeclarationKind, NamespaceData, NamespaceOrigin};
use crate::pom::Design;
use crate::pom::meta::PomMetadata;
use crate::pom::source::SourceProvider;
use crate::pom::standard_library::StandardLibraryReach;
use std::path::PathBuf;
use crate::pom::ids::{DeclarationId, FileId};
use crate::msl::Span;
use crate::msl::ast;

impl Lowerer<'_> {
    /// Push a declaration as the last child of the current owner.
    pub(crate) fn new_declaration(
        &mut self,
        kind: DeclarationKind,
        name: Option<&ast::Identifier>,
        span: Span,
        public: bool,
    ) -> DeclarationId {
        let data = DeclarationData {
            kind,
            name: name.map(|n| crate::pom::declaration::Name { text: n.name.clone(), raw: n.raw, span: n.span.0 }),
            parent: Some(self.owner),
            children: Vec::new(),
            file: self.file,
            span,
            generics_span: None,
            public,
            meta: PomMetadata::default(),
        };
        let id = self.design.push_declaration(data);
        self.design.declaration_mut(self.owner).children.push(id);
        id
    }

    /// Run `f` with `owner` as the enclosing declaration, then restore.
    pub(crate) fn within<R>(&mut self, owner: DeclarationId, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = std::mem::replace(&mut self.owner, owner);
        let out = f(self);
        self.owner = saved;
        out
    }

    /// One declaration per item. The declaration is pushed first (so ids
    /// follow source order and the item's own bodies have an owner), then its
    /// payload is lowered with the declaration as owner and stored.
    pub(crate) fn item(&mut self, item: &ast::Item) -> DeclarationId {
        let id = self.new_declaration(DeclarationKind::Error, Self::item_name(&item.kind), item.span.0, item.public);
        let kind = self.within(id, |lw| lw.item_kind(&item.kind));
        let meta = self.within(id, |lw| lw.meta(&item.meta));
        let decl = self.design.declaration_mut(id);
        decl.kind = kind;
        decl.meta = meta;
        if let ast::ItemKind::Mod(m) = &item.kind {
            if m.items.is_none() {
                self.load_mod(id, item.span.0, &m.name.name);
            }
        }
        id
    }

    /// The payload of an item's declaration.
    fn item_kind(&mut self, kind: &ast::ItemKind) -> DeclarationKind {
        match kind {
            ast::ItemKind::Fn(f) => self.fn_declaration(f),
            ast::ItemKind::Struct(s) => self.struct_declaration(s),
            ast::ItemKind::Enum(e) => self.enum_declaration(e),
            ast::ItemKind::Impl(i) => self.impl_declaration(i),
            ast::ItemKind::Trait(t) => self.trait_declaration(t),
            ast::ItemKind::Const(c) => self.const_item(c),
            ast::ItemKind::Use(u) => self.use_declaration(u),
            ast::ItemKind::Mod(m) => {
                let origin = match &m.items {
                    Some(items) => {
                        self.inline.push(m.name.name.clone());
                        for inner in items {
                            self.item(inner);
                        }
                        self.inline.pop();
                        NamespaceOrigin::Inline
                    }
                    None => NamespaceOrigin::External { file: None },
                };
                DeclarationKind::Namespace(NamespaceData { origin })
            }
            ast::ItemKind::Nature(n) => self.nature_declaration(n),
            ast::ItemKind::Module(m) => self.module_declaration(m),
            ast::ItemKind::Behavior(b) => self.behavior_declaration(b),
            ast::ItemKind::Alias(a) => self.alias_declaration(a),
            ast::ItemKind::Error => DeclarationKind::Error,
        }
    }

    /// An `alias` item as written (§8.6): its generics as children, its target path and its binding block.
    fn alias_declaration(&mut self, a: &ast::AliasDeclaration) -> DeclarationKind {
        self.generics(&a.generics);
        let target = self.path(&a.target);
        let bindings = a.bindings.as_ref().map(|fields| fields.iter().map(|f| self.field_initializer(f)).collect());
        DeclarationKind::Alias(crate::pom::declaration::AliasData { target, bindings })
    }

    /// `const NAME: ty = value;` (the owner is the constant itself).
    pub(crate) fn const_item(&mut self, c: &ast::ConstItem) -> DeclarationKind {
        let ty = self.value_type(&c.value_type);
        let value = c.value.as_ref().map(|v| self.expression(v));
        DeclarationKind::Const(ConstData { value_type: ty, value })
    }

    /// Lower every item of `ast` as a child of the namespace `ns`.
    pub(crate) fn lower_file(
        design: &mut Design,
        file: FileId,
        ns: DeclarationId,
        ast: &ast::File,
        provider: &dyn SourceProvider,
        path: PathBuf,
        standard_library: Option<&mut StandardLibraryReach>,
    ) {
        let chain = vec![provider.canonical(&path)];
        let mut lw = Lowerer { design, file, owner: ns, provider, path, is_root: true, inline: Vec::new(), chain, standard_library };
        // The `//!` comments at the top of a file are the file namespace's docs.
        lw.design.declaration_mut(ns).meta.docs = ast.inner_docs.iter().map(|d| Self::doc(d, true, file)).collect();
        for item in &ast.items {
            lw.item(item);
        }
    }

    /// The name an item declares, when it declares one.
    fn item_name(kind: &ast::ItemKind) -> Option<&ast::Identifier> {
        match kind {
            ast::ItemKind::Fn(f) => Some(&f.name),
            ast::ItemKind::Struct(s) => Some(&s.name),
            ast::ItemKind::Enum(e) => Some(&e.name),
            ast::ItemKind::Trait(t) => Some(&t.name),
            ast::ItemKind::Const(c) => Some(&c.name),
            ast::ItemKind::Mod(m) => Some(&m.name),
            ast::ItemKind::Nature(n) => Some(&n.name),
            ast::ItemKind::Module(m) => Some(&m.name),
            ast::ItemKind::Alias(a) => Some(&a.name),
            ast::ItemKind::Impl(_) | ast::ItemKind::Use(_) | ast::ItemKind::Behavior(_) | ast::ItemKind::Error => None,
        }
    }
}

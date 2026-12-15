//! Value items: functions and the generic parameters every item kind shares.

use super::Lowerer;
use crate::msl::ast;
use crate::pom::declaration::{DeclarationKind, EnumData, FieldData, DeclaredFieldsForm, FnData, FnParamData, GenericParamData, ImplData, Import, StructData, TraitData, UseData, UseTreeKind, UseTreeNode, DeclaredVariantData};
use crate::pom::body::{PathNode, PathSegment};
use crate::pom::resolution::PomResolution;

impl Lowerer<'_> {
    /// One `GenericParam` declaration per parameter, as children of the
    /// current owner, in source order. Shared by every item that has
    /// generics.
    pub(crate) fn generics(&mut self, generics: &Option<ast::Generics>) {
        let Some(g) = generics else { return };
        self.design.declaration_mut(self.owner).generics_span = Some(g.span.0);
        for p in &g.params {
            let id = self.new_declaration(DeclarationKind::Error, Some(&p.name), p.span.0, false);
            let data = self.within(id, |lw| match &p.kind {
                ast::GenericParamKind::Type { bounds, default } => GenericParamData::Type {
                    bounds: bounds.iter().map(|b| lw.path(b)).collect(),
                    default: default.as_ref().map(|t| lw.value_type(t)),
                },
                ast::GenericParamKind::Const { value_type: ty, default } => GenericParamData::Const {
                    value_type: lw.value_type(ty),
                    default: default.as_ref().map(|e| lw.expression(e)),
                },
            });
            self.design.declaration_mut(id).kind = DeclarationKind::GenericParam(data);
        }
    }

    /// A function: generics, then parameters, then the body, all children of
    /// the function declaration (the current owner).
    pub(crate) fn fn_declaration(&mut self, f: &ast::FnDeclaration) -> DeclarationKind {
        self.generics(&f.generics);
        for p in &f.params {
            self.fn_param(p);
        }
        let ret = f.return_type.as_ref().map(|t| self.value_type(t));
        let where_ = f.where_.as_ref().map(|e| self.expression(e));
        let body = f.body.as_ref().map(|b| self.block(b));
        DeclarationKind::Fn(FnData { is_const: f.is_const, abi: f.abi.clone(), return_type: ret, where_, body })
    }

    /// Adds a function parameter declaration under the current owner.
    fn fn_param(&mut self, p: &ast::SyntaxFnParam) {
        match p {
            ast::SyntaxFnParam::SelfValue(loc) => {
                let name = ast::Identifier { name: "self".to_string(), raw: false, span: *loc };
                self.new_declaration(DeclarationKind::FnParam(FnParamData::SelfValue), Some(&name), loc.0, false);
            }
            ast::SyntaxFnParam::Named { meta, name, value_type: ty, span } => {
                let id = self.new_declaration(DeclarationKind::Error, Some(name), span.0, false);
                let (ty, meta) = self.within(id, |lw| (lw.value_type(ty), lw.meta(meta)));
                let declaration = self.design.declaration_mut(id);
                declaration.kind = DeclarationKind::FnParam(FnParamData::Named { value_type: ty });
                declaration.meta = meta;
            }
            ast::SyntaxFnParam::Variadic { meta, name, value_type: ty, span } => {
                let id = self.new_declaration(DeclarationKind::Error, Some(name), span.0, false);
                let (ty, meta) = self.within(id, |lw| (lw.value_type(ty), lw.meta(meta)));
                let declaration = self.design.declaration_mut(id);
                declaration.kind = DeclarationKind::FnParam(FnParamData::Variadic { value_type: ty });
                declaration.meta = meta;
            }
            ast::SyntaxFnParam::Error(loc) => {
                self.new_declaration(DeclarationKind::FnParam(FnParamData::Error), None, loc.0, false);
            }
        }
    }

    /// A struct: generics, then fields, as children of the struct.
    pub(crate) fn struct_declaration(&mut self, s: &ast::StructDeclaration) -> DeclarationKind {
        self.generics(&s.generics);
        let form = self.fields(&s.fields);
        DeclarationKind::Struct(StructData { form, abi: s.abi.clone(), bundle: None })
    }

    /// An enum: generics, then one `Variant` per variant.
    pub(crate) fn enum_declaration(&mut self, e: &ast::EnumDeclaration) -> DeclarationKind {
        self.generics(&e.generics);
        for v in &e.variants {
            let id = self.new_declaration(DeclarationKind::Error, Some(&v.name), v.span.0, false);
            let (kind, meta) = self.within(id, |lw| {
                let form = lw.fields(&v.fields);
                let discriminant = v.discriminant.as_ref().map(|d| lw.expression(d));
                (DeclarationKind::Variant(DeclaredVariantData { form, discriminant }), lw.meta(&v.meta))
            });
            let decl = self.design.declaration_mut(id);
            decl.kind = kind;
            decl.meta = meta;
        }
        DeclarationKind::Enum(EnumData::default())
    }

    /// One `Field` child of the current owner per field; the form as written.
    fn fields(&mut self, fields: &ast::Fields) -> DeclaredFieldsForm {
        let (list, form) = match fields {
            ast::Fields::Named(f) => (f.as_slice(), DeclaredFieldsForm::Named),
            ast::Fields::Tuple(f) => (f.as_slice(), DeclaredFieldsForm::Tuple),
            ast::Fields::Unit => return DeclaredFieldsForm::Unit,
        };
        for f in list {
            let id = self.new_declaration(DeclarationKind::Error, f.name.as_ref(), f.span.0, f.public);
            let (kind, meta) = self.within(id, |lw| {
                (DeclarationKind::Field(FieldData { direction: f.direction, value_type: lw.value_type(&f.value_type), initial_value: f.initial_value.as_ref().map(|init| lw.expression(init)) }), lw.meta(&f.meta))
            });
            let decl = self.design.declaration_mut(id);
            decl.kind = kind;
            decl.meta = meta;
        }
        form
    }

    /// A trait: generics, then its items, as children of the trait.
    pub(crate) fn trait_declaration(&mut self, t: &ast::TraitDeclaration) -> DeclarationKind {
        self.generics(&t.generics);
        let supertraits = t.supertraits.iter().map(|p| self.path(p)).collect();
        self.impl_items(&t.items);
        DeclarationKind::Trait(TraitData { abi: t.abi.clone(), supertraits })
    }

    /// An `impl`: generics, then its items, as children of the block.
    pub(crate) fn impl_declaration(&mut self, i: &ast::ImplBlock) -> DeclarationKind {
        self.generics(&i.generics);
        let trait_ = i.trait_.as_ref().map(|p| self.path(p));
        let self_ty = self.value_type(&i.self_value_type);
        self.impl_items(&i.items);
        DeclarationKind::Impl(ImplData { trait_, self_value_type: self_ty })
    }

    /// The functions and constants of an `impl` or a `trait`.
    fn impl_items(&mut self, items: &[ast::ImplItem]) {
        for item in items {
            let name = match &item.kind {
                ast::ImplItemKind::Fn(f) => &f.name,
                ast::ImplItemKind::Const(c) => &c.name,
            };
            let id = self.new_declaration(DeclarationKind::Error, Some(name), item.span.0, item.public);
            let (kind, meta) = self.within(id, |lw| {
                let kind = match &item.kind {
                    ast::ImplItemKind::Fn(f) => lw.fn_declaration(f),
                    ast::ImplItemKind::Const(c) => lw.const_item(c),
                };
                (kind, lw.meta(&item.meta))
            });
            let decl = self.design.declaration_mut(id);
            decl.kind = kind;
            decl.meta = meta;
        }
    }

    /// A `use`: the tree as written plus the flattened imports.
    pub(crate) fn use_declaration(&mut self, u: &ast::UseTree) -> DeclarationKind {
        let tree = Self::use_tree(u);
        let mut imports = Vec::new();
        self.flatten_use(&tree, &mut Vec::new(), &mut imports);
        DeclarationKind::Use(UseData { tree, imports })
    }

    /// One import per leaf, each with the prefixes above it.
    fn flatten_use(&mut self, node: &UseTreeNode, prefix: &mut Vec<crate::pom::declaration::Name>, out: &mut Vec<Import>) {
        let depth = prefix.len();
        prefix.extend(node.path.iter().cloned());
        match &node.kind {
            UseTreeKind::Group(children) => {
                for c in children {
                    self.flatten_use(c, prefix, out);
                }
            }
            UseTreeKind::Simple { alias } => out.push(self.import(prefix, node, alias.clone(), false)),
            UseTreeKind::Glob => out.push(self.import(prefix, node, None, true)),
        }
        prefix.truncate(depth);
    }

    /// One leaf. Its path holds every segment from the root of the tree, but
    /// its span covers only the segments the leaf itself writes (a leaf of a
    /// group never includes the braces around it). A `self` leaf names the
    /// namespace its prefix names, so it drops the `self` segment.
    fn import(&mut self, path: &[crate::pom::declaration::Name], leaf: &UseTreeNode, alias: Option<crate::pom::declaration::Name>, glob: bool) -> Import {
        let own = match (leaf.path.first(), leaf.path.last()) {
            (Some(first), Some(last)) => crate::msl::Span::new(first.span.start, last.span.end),
            _ => leaf.span,
        };
        let takes_prefix = !glob && path.len() > 1 && leaf.path.last().is_some_and(|n| n.text == crate::msl::words::PathWord::SELF_VALUE);
        let kept = if takes_prefix { &path[..path.len() - 1] } else { path };
        let segments = kept
            .iter()
            .map(|n| PathSegment { name: n.clone(), arguments: None, resolution: PomResolution::Unresolved })
            .collect();
        let path = self.design.push_path(PathNode { segments, span: own, owner: self.owner });
        Import { path, alias, glob }
    }

    /// The tree of a `use`, as nodes.
    fn use_tree(u: &ast::UseTree) -> UseTreeNode {
        let kind = match &u.kind {
            ast::UseKind::Simple { alias } => UseTreeKind::Simple { alias: alias.as_ref().map(Self::name) },
            ast::UseKind::Glob => UseTreeKind::Glob,
            ast::UseKind::Group(children) => UseTreeKind::Group(children.iter().map(Self::use_tree).collect()),
        };
        UseTreeNode { path: u.path.iter().map(Self::name).collect(), kind, span: u.span.0 }
    }
}

//! The reverse conversion: rebuild an `ast::File` from the arenas alone. It
//! never reads the retained tree (`SourceFile::ast`); that it can rebuild the
//! tree the parser returned is the proof that the POM keeps every construct.
//! Resolution results are dropped: they are not syntax.

use std::collections::BTreeSet;

use super::body::{
    Arg, Arm, BlockNode, ClosureParam, ExprKind, FieldInit, FieldPatNode, GenericArgNode, GenericArgsNode, PatKind,
    PathNode, StmtKind, TypeKind,
};
use super::decl::{
    DeclData, DeclKind, FieldsForm, FnParamData, GenElseNode, GenericParamData, GenerationData, Name, NamespaceOrigin,
    NatureFieldNode, UseTreeKind, UseTreeNode,
};
use super::design::Design;
use super::ids::{DeclId, ExprId, PatId, PathId, StmtId, TypeId};
use super::meta::{AttrArgNode, AttrInputNode, Meta};
use super::reflect::SourceFile;
use crate::msl::{Span, ast};

impl SourceFile<'_> {
    /// The syntax tree of this file, rebuilt from the declaration tree and
    /// the body arenas, spans included.
    pub fn to_ast(self) -> ast::File {
        Rebuild::new(self.design()).file(self)
    }
}

/// The rebuilding walk over one design. `embedded` holds the declarations
/// that a statement of a block owns (items, signals, reactions): they are
/// children of the enclosing declaration like its own items, and this set
/// tells the two apart.
struct Rebuild<'d> {
    design: &'d Design,
    embedded: BTreeSet<DeclId>,
}

impl<'d> Rebuild<'d> {
    fn new(design: &'d Design) -> Self {
        let embedded = (0..design.stmt_count())
            .filter_map(|i| match design.stmt_node(StmtId(i as u32)).kind {
                StmtKind::Item(d) | StmtKind::Signal(d) | StmtKind::Reaction(d) => Some(d),
                _ => None,
            })
            .collect();
        Rebuild { design, embedded }
    }

    fn data(&self, id: DeclId) -> &DeclData {
        self.design.decl_data(id)
    }

    // ---- file -----------------------------------------------------------------------------

    fn file(&self, file: SourceFile<'_>) -> ast::File {
        let root = self.data(self.design.file_root(file.id()));
        // A loaded file's namespace is its `mod b;` item, whose span is not
        // the file's: the file spans its whole text. Its `//!` comments are
        // told from the item's own docs by their kind and file.
        let external = !matches!(root.kind, DeclKind::Namespace(ref n) if n.origin == NamespaceOrigin::Root);
        let span = if external { Span::new(0, file.text().len()) } else { root.span };
        let inner_docs = root
            .meta
            .docs
            .iter()
            .filter(|d| d.inner && d.file == file.id())
            .map(|d| self.doc(d))
            .collect();
        let items = root.children.iter().map(|c| self.item(*c)).collect();
        ast::File { inner_docs, items, span: Self::loc(span) }
    }

    fn doc(&self, d: &super::meta::Doc) -> ast::Doc {
        ast::Doc { text: d.text.clone(), block: d.block, span: Self::loc(d.span) }
    }

    fn meta(&self, meta: &Meta) -> ast::Meta {
        ast::Meta {
            docs: meta.docs.iter().map(|d| self.doc(d)).collect(),
            attributes: meta
                .attrs
                .iter()
                .map(|a| ast::SyntaxAttribute {
                    path: self.path(a.path),
                    input: match &a.input {
                        AttrInputNode::None => ast::AttributeInput::None,
                        AttrInputNode::Eq(e) => ast::AttributeInput::Eq(self.expr(*e)),
                        AttrInputNode::List(args) => ast::AttributeInput::List(
                            args.iter()
                                .map(|arg| match arg {
                                    AttrArgNode::Path(p) => ast::AttributeArgument::Path(self.path(*p)),
                                    AttrArgNode::Lit(l) => ast::AttributeArgument::Literal(l.clone()),
                                    AttrArgNode::NameValue(n, l) => ast::AttributeArgument::NameValue(Self::ident(n), l.clone()),
                                })
                                .collect(),
                        ),
                    },
                    span: Self::loc(a.span),
                })
                .collect(),
        }
    }

    // ---- paths, generic arguments, types --------------------------------------------------

    fn path(&self, id: PathId) -> ast::Path {
        let PathNode { segments, span, .. } = self.design.path_node(id);
        ast::Path {
            segments: segments
                .iter()
                .map(|s| ast::SyntaxPathSegment { identifier: Self::ident(&s.name), arguments: s.args.as_ref().map(|a| self.generic_args(a)) })
                .collect(),
            span: Self::loc(*span),
        }
    }

    fn generic_args(&self, g: &GenericArgsNode) -> ast::GenericArguments {
        match g {
            GenericArgsNode::Angle { args, turbofish, span } => ast::GenericArguments::Angle {
                arguments: args
                    .iter()
                    .map(|a| match a {
                        GenericArgNode::Type(t) => ast::GenericArgument::Type(self.ty(*t)),
                        GenericArgNode::Const(e) => ast::GenericArgument::Const(self.expr(*e)),
                    })
                    .collect(),
                after_double_colon: *turbofish,
                span: Self::loc(*span),
            },
            GenericArgsNode::Paren { inputs, output, span } => ast::GenericArguments::Parenthesized {
                inputs: inputs.iter().map(|t| self.ty(*t)).collect(),
                output: output.map(|t| Box::new(self.ty(t))),
                span: Self::loc(*span),
            },
        }
    }

    fn ty(&self, id: TypeId) -> ast::Type {
        let node = self.design.type_node(id);
        let kind = match &node.kind {
            TypeKind::Path(p) => ast::TypeKind::Path(self.path(*p)),
            TypeKind::Array { elem, len } => {
                ast::TypeKind::Array { element: Box::new(self.ty(*elem)), len: Box::new(self.expr(*len)) }
            }
            TypeKind::Tuple(items) => ast::TypeKind::Tuple(items.iter().map(|t| self.ty(*t)).collect()),
            TypeKind::FnPtr { params, ret } => ast::TypeKind::FnPointer {
                params: params.iter().map(|t| self.ty(*t)).collect(),
                return_type: ret.map(|r| Box::new(self.ty(r))),
            },
            TypeKind::Flip(inner) => ast::TypeKind::Flip(Box::new(self.ty(*inner))),
            TypeKind::Infer => ast::TypeKind::Infer,
        };
        ast::Type { kind, span: Self::loc(node.span) }
    }

    // ---- patterns -------------------------------------------------------------------------

    fn pat(&self, id: PatId) -> ast::SyntaxPattern {
        let node = self.design.pat_node(id);
        let pats = |items: &[PatId]| items.iter().map(|p| self.pat(*p)).collect::<Vec<_>>();
        let kind = match &node.kind {
            PatKind::Wild => ast::SyntaxPatternKind::Wild,
            PatKind::Rest => ast::SyntaxPatternKind::Rest,
            PatKind::Ident { name, sub, .. } => ast::SyntaxPatternKind::Identifier { name: Self::ident(name), sub: sub.map(|s| Box::new(self.pat(s))) },
            PatKind::Lit(e) => ast::SyntaxPatternKind::Literal(Box::new(self.expr(*e))),
            PatKind::Path(p) => ast::SyntaxPatternKind::Path(self.path(*p)),
            PatKind::Tuple(items) => ast::SyntaxPatternKind::Tuple(pats(items)),
            PatKind::TupleStruct { path, pats: items } => {
                ast::SyntaxPatternKind::TupleStruct { path: self.path(*path), patterns: pats(items) }
            }
            PatKind::Struct { path, fields, rest } => ast::SyntaxPatternKind::Struct {
                path: self.path(*path),
                fields: fields.iter().map(|f| self.field_pat(f)).collect(),
                rest: *rest,
            },
            PatKind::Or(items) => ast::SyntaxPatternKind::Or(pats(items)),
            PatKind::Range { lo, hi, inclusive } => ast::SyntaxPatternKind::Range {
                low: lo.map(|e| Box::new(self.expr(e))),
                high: hi.map(|e| Box::new(self.expr(e))),
                inclusive: *inclusive,
            },
            PatKind::Array(items) => ast::SyntaxPatternKind::Array(pats(items)),
        };
        ast::SyntaxPattern { kind, span: Self::loc(node.span) }
    }

    fn field_pat(&self, f: &FieldPatNode) -> ast::FieldPattern {
        ast::FieldPattern { name: Self::ident(&f.name), pattern: f.pat.map(|p| self.pat(p)), span: Self::loc(f.span) }
    }

    // ---- expressions ----------------------------------------------------------------------

    fn arg(&self, a: &Arg) -> ast::SyntaxArgument {
        ast::SyntaxArgument { name: a.name.as_ref().map(Self::ident), forward: a.forward, value: self.expr(a.value), span: Self::loc(a.span) }
    }

    fn field_init(&self, f: &FieldInit) -> ast::SyntaxFieldInitializer {
        ast::SyntaxFieldInitializer { name: Self::ident(&f.name), value: self.expr(f.value), shorthand: f.shorthand, span: Self::loc(f.span) }
    }

    fn boxed(&self, id: ExprId) -> Box<ast::SyntaxExpression> {
        Box::new(self.expr(id))
    }

    fn opt_boxed(&self, id: Option<ExprId>) -> Option<Box<ast::SyntaxExpression>> {
        id.map(|e| self.boxed(e))
    }

    fn expr(&self, id: ExprId) -> ast::SyntaxExpression {
        crate::stack::Stack::deep(|| self.expr_inner(id))
    }

    fn expr_inner(&self, id: ExprId) -> ast::SyntaxExpression {
        let node = self.design.expr_node(id);
        let exprs = |items: &[ExprId]| items.iter().map(|e| self.expr(*e)).collect::<Vec<_>>();
        let kind = match &node.kind {
            ExprKind::Lit(l) => ast::SyntaxExpressionKind::Literal(l.clone()),
            ExprKind::Path(p) => ast::SyntaxExpressionKind::Path(self.path(*p)),
            ExprKind::Unary { op, expr } => ast::SyntaxExpressionKind::Unary { op: *op, expression: self.boxed(*expr) },
            ExprKind::Binary { op, lhs, rhs } => {
                ast::SyntaxExpressionKind::Binary { op: *op, left: self.boxed(*lhs), right: self.boxed(*rhs) }
            }
            ExprKind::Assign { op, lhs, rhs } => {
                ast::SyntaxExpressionKind::Assign { op: *op, left: self.boxed(*lhs), right: self.boxed(*rhs) }
            }
            ExprKind::Cast { expr, ty } => ast::SyntaxExpressionKind::Cast { expression: self.boxed(*expr), value_type: self.ty(*ty) },
            ExprKind::Call { callee, args, params, .. } => ast::SyntaxExpressionKind::Call {
                callee: self.boxed(*callee),
                arguments: args.iter().map(|a| self.arg(a)).collect(),
                params: params.as_ref().map(|ps| ps.iter().map(|f| self.field_init(f)).collect()),
            },
            ExprKind::MethodCall { recv, method, generics, args, .. } => ast::SyntaxExpressionKind::MethodCall {
                receiver: self.boxed(*recv),
                method: Self::ident(method),
                generics: generics.as_ref().map(|g| self.generic_args(g)),
                arguments: args.iter().map(|a| self.arg(a)).collect(),
            },
            ExprKind::Field { expr, name, .. } => ast::SyntaxExpressionKind::Field { expression: self.boxed(*expr), name: Self::ident(name) },
            ExprKind::Index { expr, index } => {
                ast::SyntaxExpressionKind::Index { expression: self.boxed(*expr), index: self.boxed(*index) }
            }
            ExprKind::Range { lo, hi, inclusive } => {
                ast::SyntaxExpressionKind::Range { low: self.opt_boxed(*lo), high: self.opt_boxed(*hi), inclusive: *inclusive }
            }
            ExprKind::Paren(inner) => ast::SyntaxExpressionKind::Parenthesized(self.boxed(*inner)),
            ExprKind::Tuple(items) => ast::SyntaxExpressionKind::Tuple(exprs(items)),
            ExprKind::Array(items) => ast::SyntaxExpressionKind::Array(exprs(items)),
            ExprKind::ArrayRepeat { elem, len } => {
                ast::SyntaxExpressionKind::ArrayRepeat { element: self.boxed(*elem), len: self.boxed(*len) }
            }
            ExprKind::Struct { path, fields, .. } => ast::SyntaxExpressionKind::Struct {
                path: self.path(*path),
                fields: fields.iter().map(|f| self.field_init(f)).collect(),
            },
            ExprKind::Block(b) => ast::SyntaxExpressionKind::Block(self.block(b)),
            ExprKind::If { cond, then, else_ } => ast::SyntaxExpressionKind::If {
                condition: self.boxed(*cond),
                then: self.block(then),
                else_: self.opt_boxed(*else_),
            },
            ExprKind::Let { pat, expr } => ast::SyntaxExpressionKind::Let { pattern: self.pat(*pat), expression: self.boxed(*expr) },
            ExprKind::Match { scrutinee, arms } => ast::SyntaxExpressionKind::Match {
                scrutinee: self.boxed(*scrutinee),
                arms: arms.iter().map(|a| self.arm(a)).collect(),
            },
            ExprKind::While { cond, body } => ast::SyntaxExpressionKind::While { condition: self.boxed(*cond), body: self.block(body) },
            ExprKind::Loop { body } => ast::SyntaxExpressionKind::Loop { body: self.block(body) },
            ExprKind::For { pat, iter, body } => {
                ast::SyntaxExpressionKind::For { pattern: self.pat(*pat), iter: self.boxed(*iter), body: self.block(body) }
            }
            ExprKind::Break(v) => ast::SyntaxExpressionKind::Break(self.opt_boxed(*v)),
            ExprKind::Continue => ast::SyntaxExpressionKind::Continue,
            ExprKind::Return(v) => ast::SyntaxExpressionKind::Return(self.opt_boxed(*v)),
            ExprKind::Closure { params, ret, body } => ast::SyntaxExpressionKind::Closure {
                params: params.iter().map(|p| self.closure_param(p)).collect(),
                return_type: ret.map(|t| self.ty(t)),
                body: self.boxed(*body),
            },
            ExprKind::Try(inner) => ast::SyntaxExpressionKind::Try(self.boxed(*inner)),
            ExprKind::Error => ast::SyntaxExpressionKind::Error,
        };
        ast::SyntaxExpression { kind, span: Self::loc(node.span) }
    }

    fn arm(&self, a: &Arm) -> ast::Arm {
        ast::Arm {
            meta: self.meta(&a.meta),
            pattern: self.pat(a.pat),
            guard: a.guard.map(|g| self.expr(g)),
            body: self.expr(a.body),
            span: Self::loc(a.span),
        }
    }

    fn closure_param(&self, p: &ClosureParam) -> ast::ClosureParam {
        ast::ClosureParam { pattern: self.pat(p.pat), value_type: p.ty.map(|t| self.ty(t)), span: Self::loc(p.span) }
    }

    // ---- statements -----------------------------------------------------------------------

    fn block(&self, b: &BlockNode) -> ast::Block {
        ast::Block { statements: b.stmts.iter().map(|s| self.stmt(*s)).collect(), span: Self::loc(b.span) }
    }

    fn stmt(&self, id: StmtId) -> ast::SyntaxStatement {
        let node = self.design.stmt_node(id);
        let kind = match &node.kind {
            StmtKind::Let { pat, ty, init, else_ } => ast::SyntaxStatementKind::Let {
                pattern: self.pat(*pat),
                value_type: ty.map(|t| self.ty(t)),
                initial_value: init.map(|e| self.expr(e)),
                else_: else_.as_ref().map(|b| self.block(b)),
            },
            StmtKind::Expr { expr, semi } => ast::SyntaxStatementKind::Expression { expression: self.expr(*expr), semi: *semi },
            StmtKind::Item(d) => ast::SyntaxStatementKind::Item(Box::new(self.item(*d))),
            StmtKind::Contribution { lhs, rhs } => {
                ast::SyntaxStatementKind::Contribution { left: self.expr(*lhs), right: self.expr(*rhs) }
            }
            StmtKind::Commit { place, value, after } => ast::SyntaxStatementKind::Commit {
                place: self.expr(*place),
                value: self.expr(*value),
                after: after.map(|e| self.expr(e)),
            },
            StmtKind::Empty => ast::SyntaxStatementKind::Empty,
            StmtKind::Signal(d) => {
                let DeclKind::Signal(s) = &self.data(*d).kind else { unreachable!("a Signal statement holds a Signal") };
                ast::SyntaxStatementKind::Signal { name: Self::ident(self.name(*d)), value_type: self.ty(s.ty), initial_value: s.init.map(|e| self.expr(e)) }
            }
            StmtKind::Reaction(d) => ast::SyntaxStatementKind::Reaction(self.reaction(*d)),
        };
        ast::SyntaxStatement { meta: self.meta(&node.meta), kind, span: Self::loc(node.span) }
    }

    fn reaction(&self, d: DeclId) -> ast::Reaction {
        let DeclKind::Reaction(r) = &self.data(d).kind else { unreachable!("a Reaction statement holds a Reaction") };
        ast::Reaction { event: self.expr(r.event), body: self.block(&r.body) }
    }

    // ---- declarations ---------------------------------------------------------------------

    /// The declared name of a declaration that always has one.
    fn name(&self, d: DeclId) -> &Name {
        self.data(d).name.as_ref().expect("this declaration kind always has a name")
    }

    /// The children of `d` of one kind, in order.
    fn children_of<T>(&self, d: DeclId, pick: impl Fn(DeclId, &DeclData) -> Option<T>) -> Vec<T> {
        self.data(d).children.iter().filter(|c| !self.embedded.contains(c)).filter_map(|c| pick(*c, self.data(*c))).collect()
    }

    fn generics(&self, d: DeclId) -> Option<ast::Generics> {
        let span = self.data(d).generics_span?;
        let params = self.children_of(d, |c, data| match &data.kind {
            DeclKind::GenericParam(p) => Some(ast::GenericParam {
                name: Self::ident(self.name(c)),
                kind: match p {
                    GenericParamData::Type { bounds, default } => ast::GenericParamKind::Type {
                        bounds: bounds.iter().map(|b| self.path(*b)).collect(),
                        default: default.map(|t| self.ty(t)),
                    },
                    GenericParamData::Const { ty, default } => {
                        ast::GenericParamKind::Const { value_type: self.ty(*ty), default: default.map(|e| self.expr(e)) }
                    }
                },
                span: Self::loc(data.span),
            }),
            _ => None,
        });
        Some(ast::Generics { params, span: Self::loc(span) })
    }

    fn const_item(&self, d: DeclId) -> ast::ConstItem {
        let DeclKind::Const(c) = &self.data(d).kind else { unreachable!("caller matched Const") };
        ast::ConstItem { name: Self::ident(self.name(d)), value_type: self.ty(c.ty), value: c.value.map(|e| self.expr(e)) }
    }

    fn fn_decl(&self, d: DeclId) -> ast::FnDeclaration {
        let DeclKind::Fn(f) = &self.data(d).kind else { unreachable!("caller matched Fn") };
        let params = self.children_of(d, |c, data| match &data.kind {
            DeclKind::FnParam(FnParamData::SelfValue) => Some(ast::FnParam::SelfValue(Self::loc(data.span))),
            DeclKind::FnParam(FnParamData::Named { ty }) => {
                Some(ast::FnParam::Named { name: Self::ident(self.name(c)), value_type: self.ty(*ty), span: Self::loc(data.span) })
            }
            DeclKind::FnParam(FnParamData::Variadic { ty }) => {
                Some(ast::FnParam::Variadic { name: Self::ident(self.name(c)), value_type: self.ty(*ty), span: Self::loc(data.span) })
            }
            DeclKind::FnParam(FnParamData::Error) => Some(ast::FnParam::Error(Self::loc(data.span))),
            _ => None,
        });
        ast::FnDeclaration {
            is_const: f.is_const,
            abi: f.abi.clone(),
            name: Self::ident(self.name(d)),
            generics: self.generics(d),
            params,
            return_type: f.ret.map(|t| self.ty(t)),
            where_: f.where_.map(|e| self.expr(e)),
            body: f.body.as_ref().map(|b| self.block(b)),
        }
    }

    /// The docs and attributes of a declaration. A `mod b;` item that loaded
    /// a file also holds that file's `//!` comments: only the docs the
    /// declaring file wrote (`Doc::inner` is false) belong to the item.
    fn item_meta(&self, data: &DeclData) -> ast::Meta {
        let mut meta = self.meta(&data.meta);
        let outer = data.meta.docs.iter().filter(|d| !d.inner);
        meta.docs = outer.map(|d| self.doc(d)).collect();
        meta
    }

    /// One item of a file, a module or a block.
    fn item(&self, d: DeclId) -> ast::Item {
        let data = self.data(d);
        let kind = match &data.kind {
            DeclKind::Const(_) => ast::ItemKind::Const(self.const_item(d)),
            DeclKind::Fn(_) => ast::ItemKind::Fn(self.fn_decl(d)),
            DeclKind::Struct(s) => ast::ItemKind::Struct(ast::StructDeclaration {
                abi: s.abi.clone(),
                name: Self::ident(self.name(d)),
                generics: self.generics(d),
                fields: self.fields(d, s.form),
            }),
            DeclKind::Enum(_) => ast::ItemKind::Enum(ast::EnumDeclaration {
                name: Self::ident(self.name(d)),
                generics: self.generics(d),
                variants: self.children_of(d, |c, v| match &v.kind {
                    DeclKind::Variant(vd) => Some(ast::Variant {
                        meta: self.meta(&v.meta),
                        name: Self::ident(self.name(c)),
                        fields: self.fields(c, vd.form),
                        discriminant: vd.discriminant.map(|e| self.expr(e)),
                        span: Self::loc(v.span),
                    }),
                    _ => None,
                }),
            }),
            DeclKind::Trait(t) => ast::ItemKind::Trait(ast::TraitDeclaration {
                name: Self::ident(self.name(d)),
                generics: self.generics(d),
                supertraits: t.supertraits.iter().map(|p| self.path(*p)).collect(),
                items: self.impl_items(d),
            }),
            DeclKind::Impl(i) => ast::ItemKind::Impl(ast::ImplBlock {
                generics: self.generics(d),
                trait_: i.trait_.map(|p| self.path(p)),
                self_value_type: self.ty(i.self_ty),
                items: self.impl_items(d),
            }),
            DeclKind::Use(u) => ast::ItemKind::Use(Self::use_tree(&u.tree)),
            DeclKind::Namespace(n) => ast::ItemKind::Mod(ast::ModItem {
                name: Self::ident(self.name(d)),
                items: match n.origin {
                    NamespaceOrigin::Inline => Some(self.children_of(d, |c, _| Some(self.item(c)))),
                    NamespaceOrigin::External { .. } | NamespaceOrigin::Root => None,
                },
            }),
            DeclKind::Nature(n) => ast::ItemKind::Nature(ast::NatureDeclaration {
                name: Self::ident(self.name(d)),
                generics: self.generics(d),
                fields: n.fields.iter().map(|f| self.nature_field(f)).collect(),
            }),
            DeclKind::Module(m) => ast::ItemKind::Module(self.module_decl(d, m)),
            DeclKind::Behavior(b) => ast::ItemKind::Behavior(self.behavior(d, b)),
            DeclKind::Error => ast::ItemKind::Error,
            other => unreachable!("a {} is not an item", other.label()),
        };
        ast::Item { meta: self.item_meta(data), public: data.public, kind, span: Self::loc(data.span) }
    }

    /// The fields of a struct or variant: its `Field` children, in the form
    /// it was written.
    fn fields(&self, d: DeclId, form: FieldsForm) -> ast::Fields {
        let fields = self.children_of(d, |_, f| match &f.kind {
            DeclKind::Field(fd) => Some(ast::Field {
                meta: self.meta(&f.meta),
                public: f.public,
                directory: fd.dir,
                name: f.name.as_ref().map(Self::ident),
                value_type: self.ty(fd.ty),
                initial_value: fd.init.map(|init| self.expr(init)),
                span: Self::loc(f.span),
            }),
            _ => None,
        });
        match form {
            FieldsForm::Named => ast::Fields::Named(fields),
            FieldsForm::Tuple => ast::Fields::Tuple(fields),
            FieldsForm::Unit => ast::Fields::Unit,
        }
    }

    /// The functions and constants of an `impl` or a `trait`.
    fn impl_items(&self, d: DeclId) -> Vec<ast::ImplItem> {
        self.children_of(d, |c, data| {
            let kind = match &data.kind {
                DeclKind::Fn(_) => ast::ImplItemKind::Fn(self.fn_decl(c)),
                DeclKind::Const(_) => ast::ImplItemKind::Const(self.const_item(c)),
                _ => return None,
            };
            Some(ast::ImplItem { meta: self.meta(&data.meta), public: data.public, kind, span: Self::loc(data.span) })
        })
    }

    fn nature_field(&self, f: &NatureFieldNode) -> ast::NatureField {
        match f {
            NatureFieldNode::Quantity(q) => {
                let data = self.data(*q);
                let DeclKind::Quantity(qd) = &data.kind else { unreachable!("a nature field names a Quantity") };
                ast::NatureField {
                    meta: self.meta(&data.meta),
                    kind: ast::NatureFieldKind::Quantity {
                        which: qd.role,
                        name: Self::ident(self.name(*q)),
                        attributes: qd.attrs.iter().map(|a| self.field_init(a)).collect(),
                    },
                    span: Self::loc(data.span),
                }
            }
            NatureFieldNode::Value { meta, ty, span } => ast::NatureField {
                meta: self.meta(meta),
                kind: ast::NatureFieldKind::Value(self.ty(*ty)),
                span: Self::loc(*span),
            },
        }
    }

    // ---- modules and behavior -------------------------------------------------------------

    fn module_decl(&self, d: DeclId, m: &super::decl::ModuleData) -> ast::SyntaxModuleDeclaration {
        let ports = self.children_of(d, |c, p| match &p.kind {
            DeclKind::Port(pd) => Some(ast::Port {
                meta: self.meta(&p.meta),
                directory: pd.dir,
                name: Self::ident(self.name(c)),
                value_type: self.ty(pd.ty),
                default: pd.default.map(|e| self.expr(e)),
                span: Self::loc(p.span),
            }),
            _ => None,
        });
        ast::SyntaxModuleDeclaration {
            abi: m.abi.clone(),
            name: Self::ident(self.name(d)),
            generics: self.generics(d),
            ports,
            return_type: m.ret.map(|t| self.ty(t)),
            where_: m.where_.map(|e| self.expr(e)),
            body: self.children_of(d, |c, data| self.module_item(c, data)),
            result: m.result.map(|e| self.expr(e)),
        }
    }

    /// A body item of a module or a generation; none for a child of another
    /// kind (a generic parameter, a port, a binding).
    fn module_item(&self, c: DeclId, data: &DeclData) -> Option<ast::ModuleItem> {
        let kind = match &data.kind {
            DeclKind::Param(p) => ast::ModuleItemKind::Param {
                name: Self::ident(self.name(c)),
                value_type: self.ty(p.ty),
                default: p.default.map(|e| self.expr(e)),
                where_: p.where_.map(|e| self.expr(e)),
            },
            DeclKind::Signal(s) => ast::ModuleItemKind::Signal {
                name: Self::ident(self.name(c)),
                value_type: self.ty(s.ty),
                initial_value: s.init.map(|e| self.expr(e)),
            },
            DeclKind::Let(l) => ast::ModuleItemKind::Let { pattern: self.pat(l.pat), value: self.expr(l.value) },
            DeclKind::Definition(def) => ast::ModuleItemKind::Definition {
                place: self.expr(def.place),
                value: self.expr(def.value),
                after: def.after.map(|e| self.expr(e)),
            },
            DeclKind::Generation(_) => ast::ModuleItemKind::Generation(self.generation(c, &|x| self.module_item_of(x))),
            DeclKind::Error => ast::ModuleItemKind::Error,
            _ => return None,
        };
        Some(ast::ModuleItem { meta: self.meta(&data.meta), public: data.public, kind, span: Self::loc(data.span) })
    }

    fn module_item_of(&self, c: DeclId) -> ast::ModuleItem {
        self.module_item(c, self.data(c)).expect("a generation holds module items")
    }

    /// `gen<X>`: a generation, its items rebuilt by `item`.
    fn generation<X>(&self, d: DeclId, item: &dyn Fn(DeclId) -> X) -> ast::SyntaxGeneration<X> {
        let data = self.data(d);
        let DeclKind::Generation(g) = &data.kind else { unreachable!("caller matched Generation") };
        let items = |ids: &[DeclId]| ids.iter().map(|i| item(*i)).collect::<Vec<_>>();
        let kind = match g {
            GenerationData::For { pat, iter, body } => {
                ast::GenerationKind::For { pattern: self.pat(*pat), iter: self.expr(*iter), body: items(body) }
            }
            GenerationData::If { cond, then, else_ } => ast::GenerationKind::If {
                condition: self.expr(*cond),
                then: items(then),
                else_: else_.as_ref().map(|e| {
                    Box::new(match e {
                        GenElseNode::Block(ids) => ast::GenerationElse::Block(items(ids)),
                        GenElseNode::If(nested) => ast::GenerationElse::If(self.generation(*nested, item)),
                    })
                }),
            },
        };
        ast::SyntaxGeneration { kind, span: Self::loc(data.span) }
    }

    fn behavior(&self, d: DeclId, b: &super::decl::BehaviorData) -> ast::BehaviorBlock {
        let body = match b.kind {
            super::body::BehaviorKind::Analog => ast::BehaviorBody::Analog(b.body.iter().map(|s| self.stmt(*s)).collect()),
            super::body::BehaviorKind::Digital => {
                ast::BehaviorBody::Digital(self.children_of(d, |c, data| self.digital_item(c, data)))
            }
        };
        ast::BehaviorBlock {
            kind: b.kind,
            names: b.names.iter().map(Self::ident).collect(),
            target: self.path(b.target),
            body,
        }
    }

    fn digital_item(&self, c: DeclId, data: &DeclData) -> Option<ast::DigitalItem> {
        let kind = match &data.kind {
            DeclKind::Reaction(_) => ast::DigitalItemKind::Reaction(self.reaction(c)),
            DeclKind::Generation(_) => ast::DigitalItemKind::Generation(self.generation(c, &|x| self.digital_item_of(x))),
            DeclKind::Error => ast::DigitalItemKind::Error,
            _ => return None,
        };
        Some(ast::DigitalItem { meta: self.meta(&data.meta), kind, span: Self::loc(data.span) })
    }

    fn digital_item_of(&self, c: DeclId) -> ast::DigitalItem {
        self.digital_item(c, self.data(c)).expect("a generation holds digital items")
    }

    /// A span as the location the syntax tree carries.
    fn loc(span: Span) -> ast::Location {
        ast::Location(span)
    }

    /// A name as an identifier of the syntax tree.
    fn ident(name: &Name) -> ast::Identifier {
        ast::Identifier { name: name.text.clone(), raw: name.raw, span: Self::loc(name.span) }
    }

    /// A `use` tree of the design as a syntax-tree one.
    fn use_tree(t: &UseTreeNode) -> ast::UseTree {
        let kind = match &t.kind {
            UseTreeKind::Simple { alias } => ast::UseKind::Simple { alias: alias.as_ref().map(Self::ident) },
            UseTreeKind::Glob => ast::UseKind::Glob,
            UseTreeKind::Group(children) => ast::UseKind::Group(children.iter().map(Self::use_tree).collect()),
        };
        ast::UseTree { path: t.path.iter().map(Self::ident).collect(), kind, span: Self::loc(t.span) }
    }
}

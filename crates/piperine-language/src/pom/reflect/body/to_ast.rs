//! The reverse conversion: rebuild an `ast::File` from the arenas alone. It
//! never reads the retained tree (`SourceFile::ast`); that it can rebuild the
//! tree the parser returned is the proof that the POM keeps every construct.
//! Resolution results are dropped: they are not syntax.

use std::collections::BTreeSet;

use crate::pom::body::{
    BodyArgument, BodyArm, BlockNode, BodyClosureParam, BodyExpressionKind, BodyFieldInitializer, FieldPatternNode, GenericArgumentNode, GenericArgumentsNode, BodyPatternKind,
    PathNode, BodyStatementKind, BodyTypeKind,
};
use crate::pom::declaration::{
    DeclarationData, DeclarationKind, DeclaredFieldsForm, FnParamData, GenerationElseNode, GenericParamData, GenerationData, Name, NamespaceOrigin,
    NatureFieldNode, UseTreeKind, UseTreeNode,
};
use crate::pom::Design;
use crate::pom::ids::{DeclarationId, BodyExpressionId, PatternId, PathId, BodyStatementId, BodyTypeId};
use crate::pom::meta::{AttributeArgumentNode, AttributeInputNode, PomMetadata};
use super::super::SourceFile;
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
    embedded: BTreeSet<DeclarationId>,
}

impl<'d> Rebuild<'d> {
    /// Index declarations owned by block statements so they are not rebuilt twice.
    fn new(design: &'d Design) -> Self {
        let embedded = (0..design.statement_count())
            .filter_map(|i| match design.statement_node(BodyStatementId(i as u32)).kind {
                BodyStatementKind::Item(d) | BodyStatementKind::Signal(d) | BodyStatementKind::Reaction(d) => Some(d),
                _ => None,
            })
            .collect();
        Rebuild { design, embedded }
    }

    /// Look up a declaration in the design being rebuilt.
    fn data(&self, id: DeclarationId) -> &DeclarationData {
        self.design.declaration_data(id)
    }

    // ---- file -----------------------------------------------------------------------------

    /// Rebuild a file from its root declaration, including its own inner docs.
    fn file(&self, file: SourceFile<'_>) -> ast::File {
        let root = self.data(self.design.file_root(file.id()));
        // A loaded file's namespace is its `mod b;` item, whose span is not
        // the file's: the file spans its whole text. Its `//!` comments are
        // told from the item's own docs by their kind and file.
        let external = !matches!(root.kind, DeclarationKind::Namespace(ref n) if n.origin == NamespaceOrigin::Root);
        let span = if external { Span::new(0, file.text().len()) } else { root.span };
        let inner_docs = root
            .meta
            .docs
            .iter()
            .filter(|d| d.inner && d.file == file.id())
            .map(|d| self.doc(d))
            .collect();
        let items = root.children.iter().map(|c| self.item(*c)).collect();
        ast::File { inner_docs, items, span: Self::location(span) }
    }

    /// Rebuild a syntax doc comment with its text, style and span.
    fn doc(&self, d: &crate::pom::meta::PomDoc) -> ast::SyntaxDoc {
        ast::SyntaxDoc { text: d.text.clone(), block: d.block, span: Self::location(d.span) }
    }

    /// Rebuild doc comments and attributes, including their syntax inputs.
    fn meta(&self, meta: &PomMetadata) -> ast::SyntaxMetadata {
        ast::SyntaxMetadata {
            docs: meta.docs.iter().map(|d| self.doc(d)).collect(),
            attributes: meta
                .attributes
                .iter()
                .map(|a| ast::SyntaxAttribute {
                    path: self.path(a.path),
                    input: match &a.input {
                        AttributeInputNode::None => ast::AttributeInput::None,
                        AttributeInputNode::Eq(e) => ast::AttributeInput::Eq(self.expression(*e)),
                        AttributeInputNode::List(args) => ast::AttributeInput::List(
                            args.iter()
                                .map(|arg| match arg {
                                    AttributeArgumentNode::Path(p) => ast::AttributeArgument::Path(self.path(*p)),
                                    AttributeArgumentNode::Literal(l) => ast::AttributeArgument::Literal(l.clone()),
                                    AttributeArgumentNode::NameValue(n, l) => ast::AttributeArgument::NameValue(Self::identifier(n), l.clone()),
                                })
                                .collect(),
                        ),
                    },
                    span: Self::location(a.span),
                })
                .collect(),
        }
    }

    // ---- paths, generic arguments, types --------------------------------------------------

    /// Rebuild a path and its segment arguments without resolution links.
    fn path(&self, id: PathId) -> ast::SyntaxPath {
        let PathNode { segments, span, .. } = self.design.path_node(id);
        ast::SyntaxPath {
            segments: segments
                .iter()
                .map(|s| ast::SyntaxPathSegment { identifier: Self::identifier(&s.name), arguments: s.arguments.as_ref().map(|a| self.generic_arguments(a)) })
                .collect(),
            span: Self::location(*span),
        }
    }

    /// Rebuild angle or parenthesized generic arguments in their written form.
    fn generic_arguments(&self, g: &GenericArgumentsNode) -> ast::GenericArguments {
        match g {
            GenericArgumentsNode::Angle { arguments: args, after_double_colon: turbofish, span } => ast::GenericArguments::Angle {
                arguments: args
                    .iter()
                    .map(|a| match a {
                        GenericArgumentNode::Type(t) => ast::GenericArgument::Type(self.value_type(*t)),
                        GenericArgumentNode::Const(e) => ast::GenericArgument::Const(self.expression(*e)),
                    })
                    .collect(),
                after_double_colon: *turbofish,
                span: Self::location(*span),
            },
            GenericArgumentsNode::Parenthesized { inputs, output, span } => ast::GenericArguments::Parenthesized {
                inputs: inputs.iter().map(|t| self.value_type(*t)).collect(),
                output: output.map(|t| Box::new(self.value_type(t))),
                span: Self::location(*span),
            },
        }
    }

    /// Rebuild a type and its nested types and expressions.
    fn value_type(&self, id: BodyTypeId) -> ast::SyntaxType {
        let node = self.design.type_node(id);
        let kind = match &node.kind {
            BodyTypeKind::Path(p) => ast::SyntaxTypeKind::Path(self.path(*p)),
            BodyTypeKind::Array { element: elem, len } => {
                ast::SyntaxTypeKind::Array { element: Box::new(self.value_type(*elem)), len: Box::new(self.expression(*len)) }
            }
            BodyTypeKind::Tuple(items) => ast::SyntaxTypeKind::Tuple(items.iter().map(|t| self.value_type(*t)).collect()),
            BodyTypeKind::FnPointer { params, return_type: ret } => ast::SyntaxTypeKind::FnPointer {
                params: params.iter().map(|t| self.value_type(*t)).collect(),
                return_type: ret.map(|r| Box::new(self.value_type(r))),
            },
            BodyTypeKind::Flip(inner) => ast::SyntaxTypeKind::Flip(Box::new(self.value_type(*inner))),
            BodyTypeKind::Optional(inner) => ast::SyntaxTypeKind::Optional(Box::new(self.value_type(*inner))),
            BodyTypeKind::Infer => ast::SyntaxTypeKind::Infer,
        };
        ast::SyntaxType { kind, span: Self::location(node.span) }
    }

    // ---- patterns -------------------------------------------------------------------------

    /// Rebuild a pattern, omitting its resolved bindings.
    fn pattern(&self, id: PatternId) -> ast::SyntaxPattern {
        let node = self.design.pattern_node(id);
        let pats = |items: &[PatternId]| items.iter().map(|p| self.pattern(*p)).collect::<Vec<_>>();
        let kind = match &node.kind {
            BodyPatternKind::Wild => ast::SyntaxPatternKind::Wild,
            BodyPatternKind::Rest => ast::SyntaxPatternKind::Rest,
            BodyPatternKind::Identifier { name, sub, .. } => ast::SyntaxPatternKind::Identifier { name: Self::identifier(name), sub: sub.map(|s| Box::new(self.pattern(s))) },
            BodyPatternKind::Literal(e) => ast::SyntaxPatternKind::Literal(Box::new(self.expression(*e))),
            BodyPatternKind::Path(p) => ast::SyntaxPatternKind::Path(self.path(*p)),
            BodyPatternKind::Tuple(items) => ast::SyntaxPatternKind::Tuple(pats(items)),
            BodyPatternKind::TupleStruct { path, patterns: items } => {
                ast::SyntaxPatternKind::TupleStruct { path: self.path(*path), patterns: pats(items) }
            }
            BodyPatternKind::Struct { path, fields, rest } => ast::SyntaxPatternKind::Struct {
                path: self.path(*path),
                fields: fields.iter().map(|f| self.field_pattern(f)).collect(),
                rest: *rest,
            },
            BodyPatternKind::Or(items) => ast::SyntaxPatternKind::Or(pats(items)),
            BodyPatternKind::Range { low: lo, high: hi, inclusive } => ast::SyntaxPatternKind::Range {
                low: lo.map(|e| Box::new(self.expression(e))),
                high: hi.map(|e| Box::new(self.expression(e))),
                inclusive: *inclusive,
            },
            BodyPatternKind::Array(items) => ast::SyntaxPatternKind::Array(pats(items)),
        };
        ast::SyntaxPattern { kind, span: Self::location(node.span) }
    }

    /// Rebuild a struct field pattern, preserving shorthand when no pattern is given.
    fn field_pattern(&self, f: &FieldPatternNode) -> ast::FieldPattern {
        ast::FieldPattern { name: Self::identifier(&f.name), pattern: f.pattern.map(|p| self.pattern(p)), span: Self::location(f.span) }
    }

    // ---- expressions ----------------------------------------------------------------------

    /// Rebuild a call argument, including its name and forwarding marker.
    fn argument(&self, a: &BodyArgument) -> ast::SyntaxArgument {
        ast::SyntaxArgument { name: a.name.as_ref().map(Self::identifier), forward: a.forward, value: self.expression(a.value), span: Self::location(a.span) }
    }

    /// Rebuild a field initializer, preserving its shorthand marker.
    fn field_initializer(&self, f: &BodyFieldInitializer) -> ast::SyntaxFieldInitializer {
        ast::SyntaxFieldInitializer { name: Self::identifier(&f.name), value: self.expression(f.value), shorthand: f.shorthand, span: Self::location(f.span) }
    }

    /// Rebuild an expression into the box required by recursive syntax nodes.
    fn boxed(&self, id: BodyExpressionId) -> Box<ast::SyntaxExpression> {
        Box::new(self.expression(id))
    }

    /// Rebuild an optional expression into a box when present.
    fn optional_boxed(&self, id: Option<BodyExpressionId>) -> Option<Box<ast::SyntaxExpression>> {
        id.map(|e| self.boxed(e))
    }

    /// Rebuild an expression with stack growth for deeply nested syntax.
    fn expression(&self, id: BodyExpressionId) -> ast::SyntaxExpression {
        crate::stack::Stack::deep(|| self.expression_inner(id))
    }

    /// Rebuild an expression node and recursively reconstruct its syntax children.
    fn expression_inner(&self, id: BodyExpressionId) -> ast::SyntaxExpression {
        let node = self.design.expression_node(id);
        let exprs = |items: &[BodyExpressionId]| items.iter().map(|e| self.expression(*e)).collect::<Vec<_>>();
        let kind = match &node.kind {
            BodyExpressionKind::Literal(l) => ast::SyntaxExpressionKind::Literal(l.clone()),
            BodyExpressionKind::Path(p) => ast::SyntaxExpressionKind::Path(self.path(*p)),
            BodyExpressionKind::Unary { op, expression: expr } => ast::SyntaxExpressionKind::Unary { op: *op, expression: self.boxed(*expr) },
            BodyExpressionKind::Binary { op, left: lhs, right: rhs } => {
                ast::SyntaxExpressionKind::Binary { op: *op, left: self.boxed(*lhs), right: self.boxed(*rhs) }
            }
            BodyExpressionKind::Assign { op, left: lhs, right: rhs } => {
                ast::SyntaxExpressionKind::Assign { op: *op, left: self.boxed(*lhs), right: self.boxed(*rhs) }
            }
            BodyExpressionKind::Cast { expression: expr, value_type: ty } => ast::SyntaxExpressionKind::Cast { expression: self.boxed(*expr), value_type: self.value_type(*ty) },
            BodyExpressionKind::Call { callee, arguments: args, params, .. } => ast::SyntaxExpressionKind::Call {
                callee: self.boxed(*callee),
                arguments: args.iter().map(|a| self.argument(a)).collect(),
                params: params.as_ref().map(|ps| ps.iter().map(|f| self.field_initializer(f)).collect()),
            },
            BodyExpressionKind::MethodCall { receiver: recv, method, generics, arguments: args, .. } => ast::SyntaxExpressionKind::MethodCall {
                receiver: self.boxed(*recv),
                method: Self::identifier(method),
                generics: generics.as_ref().map(|g| self.generic_arguments(g)),
                arguments: args.iter().map(|a| self.argument(a)).collect(),
            },
            BodyExpressionKind::Field { expression: expr, name, .. } => ast::SyntaxExpressionKind::Field { expression: self.boxed(*expr), name: Self::identifier(name) },
            BodyExpressionKind::Index { expression: expr, index } => {
                ast::SyntaxExpressionKind::Index { expression: self.boxed(*expr), index: self.boxed(*index) }
            }
            BodyExpressionKind::Range { low: lo, high: hi, inclusive } => {
                ast::SyntaxExpressionKind::Range { low: self.optional_boxed(*lo), high: self.optional_boxed(*hi), inclusive: *inclusive }
            }
            BodyExpressionKind::Parenthesized(inner) => ast::SyntaxExpressionKind::Parenthesized(self.boxed(*inner)),
            BodyExpressionKind::Tuple(items) => ast::SyntaxExpressionKind::Tuple(exprs(items)),
            BodyExpressionKind::Array(items) => ast::SyntaxExpressionKind::Array(exprs(items)),
            BodyExpressionKind::ArrayRepeat { element: elem, len } => {
                ast::SyntaxExpressionKind::ArrayRepeat { element: self.boxed(*elem), len: self.boxed(*len) }
            }
            BodyExpressionKind::Struct { path, fields, .. } => ast::SyntaxExpressionKind::Struct {
                path: self.path(*path),
                fields: fields.iter().map(|f| self.field_initializer(f)).collect(),
            },
            BodyExpressionKind::Block(b) => ast::SyntaxExpressionKind::Block(self.block(b)),
            BodyExpressionKind::If { condition: cond, then, else_ } => ast::SyntaxExpressionKind::If {
                condition: self.boxed(*cond),
                then: self.block(then),
                else_: self.optional_boxed(*else_),
            },
            BodyExpressionKind::Let { pattern: pat, expression: expr } => ast::SyntaxExpressionKind::Let { pattern: self.pattern(*pat), expression: self.boxed(*expr) },
            BodyExpressionKind::Match { scrutinee, arms } => ast::SyntaxExpressionKind::Match {
                scrutinee: self.boxed(*scrutinee),
                arms: arms.iter().map(|a| self.arm(a)).collect(),
            },
            BodyExpressionKind::While { condition: cond, body } => ast::SyntaxExpressionKind::While { condition: self.boxed(*cond), body: self.block(body) },
            BodyExpressionKind::Loop { body } => ast::SyntaxExpressionKind::Loop { body: self.block(body) },
            BodyExpressionKind::For { pattern: pat, iter, body } => {
                ast::SyntaxExpressionKind::For { pattern: self.pattern(*pat), iter: self.boxed(*iter), body: self.block(body) }
            }
            BodyExpressionKind::Break(v) => ast::SyntaxExpressionKind::Break(self.optional_boxed(*v)),
            BodyExpressionKind::Continue => ast::SyntaxExpressionKind::Continue,
            BodyExpressionKind::Return(v) => ast::SyntaxExpressionKind::Return(self.optional_boxed(*v)),
            BodyExpressionKind::Closure { params, return_type: ret, body } => ast::SyntaxExpressionKind::Closure {
                params: params.iter().map(|p| self.closure_param(p)).collect(),
                return_type: ret.map(|t| self.value_type(t)),
                body: self.boxed(*body),
            },
            BodyExpressionKind::Try(inner) => ast::SyntaxExpressionKind::Try(self.boxed(*inner)),
            BodyExpressionKind::Error => ast::SyntaxExpressionKind::Error,
        };
        ast::SyntaxExpression { kind, span: Self::location(node.span) }
    }

    /// Rebuild a match arm, including metadata and its optional guard.
    fn arm(&self, a: &BodyArm) -> ast::SyntaxArm {
        ast::SyntaxArm {
            meta: self.meta(&a.meta),
            pattern: self.pattern(a.pattern),
            guard: a.guard.map(|g| self.expression(g)),
            body: self.expression(a.body),
            span: Self::location(a.span),
        }
    }

    /// Rebuild a closure parameter and its optional type annotation.
    fn closure_param(&self, p: &BodyClosureParam) -> ast::SyntaxClosureParam {
        ast::SyntaxClosureParam { pattern: self.pattern(p.pattern), value_type: p.value_type.map(|t| self.value_type(t)), span: Self::location(p.span) }
    }

    // ---- statements -----------------------------------------------------------------------

    /// Rebuild a block's statements in order and preserve its span.
    fn block(&self, b: &BlockNode) -> ast::SyntaxBlock {
        ast::SyntaxBlock { statements: b.statements.iter().map(|s| self.statement(*s)).collect(), span: Self::location(b.span) }
    }

    /// Rebuild a statement, following embedded declarations for items and hardware.
    fn statement(&self, id: BodyStatementId) -> ast::SyntaxStatement {
        let node = self.design.statement_node(id);
        let kind = match &node.kind {
            BodyStatementKind::Let { pattern: pat, value_type: ty, initial_value: init, else_ } => ast::SyntaxStatementKind::Let {
                pattern: self.pattern(*pat),
                value_type: ty.map(|t| self.value_type(t)),
                initial_value: init.map(|e| self.expression(e)),
                else_: else_.as_ref().map(|b| self.block(b)),
            },
            BodyStatementKind::Expression { expression: expr, semi } => ast::SyntaxStatementKind::Expression { expression: self.expression(*expr), semi: *semi },
            BodyStatementKind::Item(d) => ast::SyntaxStatementKind::Item(Box::new(self.item(*d))),
            BodyStatementKind::Contribution { left: lhs, right: rhs } => {
                ast::SyntaxStatementKind::Contribution { left: self.expression(*lhs), right: self.expression(*rhs) }
            }
            BodyStatementKind::Commit { place, value, after } => ast::SyntaxStatementKind::Commit {
                place: self.expression(*place),
                value: self.expression(*value),
                after: after.map(|e| self.expression(e)),
            },
            BodyStatementKind::Empty => ast::SyntaxStatementKind::Empty,
            BodyStatementKind::Signal(d) => {
                let DeclarationKind::Signal(s) = &self.data(*d).kind else { unreachable!("a Signal statement holds a Signal") };
                ast::SyntaxStatementKind::Signal { name: Self::identifier(self.name(*d)), value_type: self.value_type(s.value_type), initial_value: s.initial_value.map(|e| self.expression(e)) }
            }
            BodyStatementKind::Reaction(d) => ast::SyntaxStatementKind::Reaction(self.reaction(*d)),
        };
        ast::SyntaxStatement { meta: self.meta(&node.meta), kind, span: Self::location(node.span) }
    }

    /// Rebuild the event and body of a reaction declaration.
    fn reaction(&self, d: DeclarationId) -> ast::SyntaxReaction {
        let DeclarationKind::Reaction(r) = &self.data(d).kind else { unreachable!("a Reaction statement holds a Reaction") };
        ast::SyntaxReaction { event: self.expression(r.event), body: self.block(&r.body) }
    }

    // ---- declarations ---------------------------------------------------------------------

    /// The declared name of a declaration that always has one.
    fn name(&self, d: DeclarationId) -> &Name {
        self.data(d).name.as_ref().expect("this declaration kind always has a name")
    }

    /// The children of `d` of one kind, in order.
    fn children_of<T>(&self, d: DeclarationId, pick: impl Fn(DeclarationId, &DeclarationData) -> Option<T>) -> Vec<T> {
        self.data(d).children.iter().filter(|c| !self.embedded.contains(c)).filter_map(|c| pick(*c, self.data(*c))).collect()
    }

    /// Rebuild the written generic parameter list, if the declaration has one.
    fn generics(&self, d: DeclarationId) -> Option<ast::Generics> {
        let span = self.data(d).generics_span?;
        let params = self.children_of(d, |c, data| match &data.kind {
            DeclarationKind::GenericParam(p) => Some(ast::SyntaxGenericParam {
                name: Self::identifier(self.name(c)),
                kind: match p {
                    GenericParamData::Type { bounds, default } => ast::GenericParamKind::Type {
                        bounds: bounds.iter().map(|b| self.path(*b)).collect(),
                        default: default.map(|t| self.value_type(t)),
                    },
                    GenericParamData::Const { value_type: ty, default } => {
                        ast::GenericParamKind::Const { value_type: self.value_type(*ty), default: default.map(|e| self.expression(e)) }
                    }
                },
                span: Self::location(data.span),
            }),
            _ => None,
        });
        Some(ast::Generics { params, span: Self::location(span) })
    }

    /// Rebuild a constant's name, type and optional value.
    fn const_item(&self, d: DeclarationId) -> ast::ConstItem {
        let DeclarationKind::Const(c) = &self.data(d).kind else { unreachable!("caller matched Const") };
        ast::ConstItem { name: Self::identifier(self.name(d)), value_type: self.value_type(c.value_type), value: c.value.map(|e| self.expression(e)) }
    }

    /// Rebuild a function signature and its optional body from its declaration.
    fn fn_declaration(&self, d: DeclarationId) -> ast::FnDeclaration {
        let DeclarationKind::Fn(f) = &self.data(d).kind else { unreachable!("caller matched Fn") };
        let params = self.children_of(d, |c, data| match &data.kind {
            DeclarationKind::FnParam(FnParamData::SelfValue) => Some(ast::SyntaxFnParam::SelfValue(Self::location(data.span))),
            DeclarationKind::FnParam(FnParamData::Named { value_type: ty }) => {
                Some(ast::SyntaxFnParam::Named { meta: self.meta(&data.meta), name: Self::identifier(self.name(c)), value_type: self.value_type(*ty), span: Self::location(data.span) })
            }
            DeclarationKind::FnParam(FnParamData::Variadic { value_type: ty }) => {
                Some(ast::SyntaxFnParam::Variadic { meta: self.meta(&data.meta), name: Self::identifier(self.name(c)), value_type: self.value_type(*ty), span: Self::location(data.span) })
            }
            DeclarationKind::FnParam(FnParamData::Error) => Some(ast::SyntaxFnParam::Error(Self::location(data.span))),
            _ => None,
        });
        ast::FnDeclaration {
            is_const: f.is_const,
            abi: f.abi.clone(),
            name: Self::identifier(self.name(d)),
            generics: self.generics(d),
            params,
            return_type: f.return_type.map(|t| self.value_type(t)),
            where_: f.where_.map(|e| self.expression(e)),
            body: f.body.as_ref().map(|b| self.block(b)),
        }
    }

    /// The docs and attributes of a declaration. A `mod b;` item that loaded
    /// a file also holds that file's `//!` comments: only the docs the
    /// declaring file wrote (`Doc::inner` is false) belong to the item.
    fn item_meta(&self, data: &DeclarationData) -> ast::SyntaxMetadata {
        let mut meta = self.meta(&data.meta);
        let outer = data.meta.docs.iter().filter(|d| !d.inner);
        meta.docs = outer.map(|d| self.doc(d)).collect();
        meta
    }

    /// One item of a file, a module or a block.
    fn item(&self, d: DeclarationId) -> ast::Item {
        let data = self.data(d);
        let kind = match &data.kind {
            DeclarationKind::Const(_) => ast::ItemKind::Const(self.const_item(d)),
            DeclarationKind::Fn(_) => ast::ItemKind::Fn(self.fn_declaration(d)),
            DeclarationKind::Struct(s) => ast::ItemKind::Struct(ast::StructDeclaration {
                abi: s.abi.clone(),
                name: Self::identifier(self.name(d)),
                generics: self.generics(d),
                fields: self.fields(d, s.form),
            }),
            DeclarationKind::Enum(_) => ast::ItemKind::Enum(ast::EnumDeclaration {
                name: Self::identifier(self.name(d)),
                generics: self.generics(d),
                variants: self.children_of(d, |c, v| match &v.kind {
                    DeclarationKind::Variant(vd) => Some(ast::SyntaxVariant {
                        meta: self.meta(&v.meta),
                        name: Self::identifier(self.name(c)),
                        fields: self.fields(c, vd.form),
                        discriminant: vd.discriminant.map(|e| self.expression(e)),
                        span: Self::location(v.span),
                    }),
                    _ => None,
                }),
            }),
            DeclarationKind::Trait(t) => ast::ItemKind::Trait(ast::TraitDeclaration {
                abi: t.abi.clone(),
                name: Self::identifier(self.name(d)),
                generics: self.generics(d),
                supertraits: t.supertraits.iter().map(|p| self.path(*p)).collect(),
                items: self.impl_items(d),
            }),
            DeclarationKind::Impl(i) => ast::ItemKind::Impl(ast::ImplBlock {
                generics: self.generics(d),
                trait_: i.trait_.map(|p| self.path(p)),
                self_value_type: self.value_type(i.self_value_type),
                items: self.impl_items(d),
            }),
            DeclarationKind::Use(u) => ast::ItemKind::Use(Self::use_tree(&u.tree)),
            DeclarationKind::Namespace(n) => ast::ItemKind::Mod(ast::ModItem {
                name: Self::identifier(self.name(d)),
                items: match n.origin {
                    NamespaceOrigin::Inline => Some(self.children_of(d, |c, _| Some(self.item(c)))),
                    NamespaceOrigin::External { .. } | NamespaceOrigin::Root => None,
                },
            }),
            DeclarationKind::Nature(n) => ast::ItemKind::Nature(ast::NatureDeclaration {
                name: Self::identifier(self.name(d)),
                generics: self.generics(d),
                fields: n.fields.iter().map(|f| self.nature_field(f)).collect(),
            }),
            DeclarationKind::Module(m) => ast::ItemKind::Module(self.module_declaration(d, m)),
            DeclarationKind::Behavior(b) => ast::ItemKind::Behavior(self.behavior(d, b)),
            DeclarationKind::Alias(a) => ast::ItemKind::Alias(self.alias(d, a)),
            DeclarationKind::Error => ast::ItemKind::Error,
            other => unreachable!("a {} is not an item", other.label()),
        };
        ast::Item { meta: self.item_meta(data), public: data.public, kind, span: Self::location(data.span) }
    }

    /// The fields of a struct or variant: its `Field` children, in the form
    /// it was written.
    fn fields(&self, d: DeclarationId, form: DeclaredFieldsForm) -> ast::Fields {
        let fields = self.children_of(d, |_, f| match &f.kind {
            DeclarationKind::Field(fd) => Some(ast::SyntaxField {
                meta: self.meta(&f.meta),
                public: f.public,
                direction: fd.direction,
                name: f.name.as_ref().map(Self::identifier),
                value_type: self.value_type(fd.value_type),
                initial_value: fd.initial_value.map(|init| self.expression(init)),
                span: Self::location(f.span),
            }),
            _ => None,
        });
        match form {
            DeclaredFieldsForm::Named => ast::Fields::Named(fields),
            DeclaredFieldsForm::Tuple => ast::Fields::Tuple(fields),
            DeclaredFieldsForm::Unit => ast::Fields::Unit,
        }
    }

    /// The functions and constants of an `impl` or a `trait`.
    fn impl_items(&self, d: DeclarationId) -> Vec<ast::ImplItem> {
        self.children_of(d, |c, data| {
            let kind = match &data.kind {
                DeclarationKind::Fn(_) => ast::ImplItemKind::Fn(self.fn_declaration(c)),
                DeclarationKind::Const(_) => ast::ImplItemKind::Const(self.const_item(c)),
                _ => return None,
            };
            Some(ast::ImplItem { meta: self.meta(&data.meta), public: data.public, kind, span: Self::location(data.span) })
        })
    }

    /// Rebuild a nature's quantity or value field and its metadata.
    fn nature_field(&self, f: &NatureFieldNode) -> ast::NatureField {
        match f {
            NatureFieldNode::Quantity(q) => {
                let data = self.data(*q);
                let DeclarationKind::Quantity(qd) = &data.kind else { unreachable!("a nature field names a Quantity") };
                ast::NatureField {
                    meta: self.meta(&data.meta),
                    kind: ast::NatureFieldKind::Quantity {
                        which: qd.role,
                        name: Self::identifier(self.name(*q)),
                        attributes: qd.attributes.iter().map(|a| self.field_initializer(a)).collect(),
                    },
                    span: Self::location(data.span),
                }
            }
            NatureFieldNode::Value { meta, value_type: ty, span } => ast::NatureField {
                meta: self.meta(meta),
                kind: ast::NatureFieldKind::Value(self.value_type(*ty)),
                span: Self::location(*span),
            },
        }
    }

    // ---- modules and behavior -------------------------------------------------------------

    /// Rebuild a module signature, its ordered body items and optional result.
    fn module_declaration(&self, d: DeclarationId, m: &crate::pom::declaration::ModuleData) -> ast::SyntaxModuleDeclaration {
        let ports = self.children_of(d, |c, p| match &p.kind {
            DeclarationKind::Port(pd) => Some(ast::SyntaxPort {
                meta: self.meta(&p.meta),
                direction: pd.direction,
                name: Self::identifier(self.name(c)),
                value_type: self.value_type(pd.value_type),
                default: pd.default.map(|e| self.expression(e)),
                span: Self::location(p.span),
            }),
            _ => None,
        });
        ast::SyntaxModuleDeclaration {
            abi: m.abi.clone(),
            name: Self::identifier(self.name(d)),
            generics: self.generics(d),
            ports,
            return_type: m.return_type.map(|t| self.value_type(t)),
            where_: m.where_.map(|e| self.expression(e)),
            body: self.children_of(d, |c, data| self.module_item(c, data)),
            result: m.result.map(|e| self.expression(e)),
        }
    }

    /// A body item of a module or a generation; none for a child of another
    /// kind (a generic parameter, a port, a binding).
    fn module_item(&self, c: DeclarationId, data: &DeclarationData) -> Option<ast::ModuleItem> {
        let kind = match &data.kind {
            DeclarationKind::Param(p) => ast::ModuleItemKind::Param {
                name: Self::identifier(self.name(c)),
                value_type: self.value_type(p.value_type),
                default: p.default.map(|e| self.expression(e)),
                where_: p.where_.map(|e| self.expression(e)),
            },
            DeclarationKind::Signal(s) => ast::ModuleItemKind::Signal {
                name: Self::identifier(self.name(c)),
                value_type: self.value_type(s.value_type),
                initial_value: s.initial_value.map(|e| self.expression(e)),
            },
            DeclarationKind::Let(l) => ast::ModuleItemKind::Let { pattern: self.pattern(l.pattern), value: self.expression(l.value) },
            DeclarationKind::Definition(def) => ast::ModuleItemKind::Definition {
                place: self.expression(def.place),
                value: self.expression(def.value),
                after: def.after.map(|e| self.expression(e)),
            },
            DeclarationKind::Generation(_) => ast::ModuleItemKind::Generation(self.generation(c, &|x| self.module_item_of(x))),
            DeclarationKind::Error => ast::ModuleItemKind::Error,
            _ => return None,
        };
        Some(ast::ModuleItem { meta: self.meta(&data.meta), public: data.public, kind, span: Self::location(data.span) })
    }

    /// Rebuild a generation child known to be a module item.
    fn module_item_of(&self, c: DeclarationId) -> ast::ModuleItem {
        self.module_item(c, self.data(c)).expect("a generation holds module items")
    }

    /// `gen<X>`: a generation, its items rebuilt by `item`.
    fn generation<X>(&self, d: DeclarationId, item: &dyn Fn(DeclarationId) -> X) -> ast::SyntaxGeneration<X> {
        let data = self.data(d);
        let DeclarationKind::Generation(g) = &data.kind else { unreachable!("caller matched Generation") };
        let items = |ids: &[DeclarationId]| ids.iter().map(|i| item(*i)).collect::<Vec<_>>();
        let kind = match g {
            GenerationData::For { pattern: pat, iter, body } => {
                ast::GenerationKind::For { pattern: self.pattern(*pat), iter: self.expression(*iter), body: items(body) }
            }
            GenerationData::If { condition: cond, then, else_ } => ast::GenerationKind::If {
                condition: self.expression(*cond),
                then: items(then),
                else_: else_.as_ref().map(|e| {
                    Box::new(match e {
                        GenerationElseNode::Block(ids) => ast::GenerationElse::Block(items(ids)),
                        GenerationElseNode::If(nested) => ast::GenerationElse::If(self.generation(*nested, item)),
                    })
                }),
            },
        };
        ast::SyntaxGeneration { kind, span: Self::location(data.span) }
    }

    /// Rebuild an `alias` item: its generics, target and block as written (§8.6).
    fn alias(&self, d: DeclarationId, a: &crate::pom::declaration::AliasData) -> ast::AliasDeclaration {
        ast::AliasDeclaration {
            name: Self::identifier(self.name(d)),
            generics: self.generics(d),
            target: self.path(a.target),
            bindings: a.bindings.as_ref().map(|fields| fields.iter().map(|f| self.field_initializer(f)).collect()),
        }
    }

    /// Rebuild an analog statement body or digital item body for a behavior.
    fn behavior(&self, d: DeclarationId, b: &crate::pom::declaration::BehaviorData) -> ast::BehaviorBlock {
        let body = match b.kind {
            crate::pom::body::BehaviorKind::Analog => ast::BehaviorBody::Analog(b.body.iter().map(|s| self.statement(*s)).collect()),
            crate::pom::body::BehaviorKind::Digital => {
                ast::BehaviorBody::Digital(self.children_of(d, |c, data| self.digital_item(c, data)))
            }
        };
        ast::BehaviorBlock {
            kind: b.kind,
            names: b.names.iter().map(Self::identifier).collect(),
            target: self.path(b.target),
            body,
        }
    }

    /// Rebuild a digital behavior item, skipping children of other kinds.
    fn digital_item(&self, c: DeclarationId, data: &DeclarationData) -> Option<ast::DigitalItem> {
        let kind = match &data.kind {
            DeclarationKind::Reaction(_) => ast::DigitalItemKind::Reaction(self.reaction(c)),
            DeclarationKind::Generation(_) => ast::DigitalItemKind::Generation(self.generation(c, &|x| self.digital_item_of(x))),
            DeclarationKind::Error => ast::DigitalItemKind::Error,
            _ => return None,
        };
        Some(ast::DigitalItem { meta: self.meta(&data.meta), kind, span: Self::location(data.span) })
    }

    /// Rebuild a generation child known to be a digital item.
    fn digital_item_of(&self, c: DeclarationId) -> ast::DigitalItem {
        self.digital_item(c, self.data(c)).expect("a generation holds digital items")
    }

    /// A span as the location the syntax tree carries.
    fn location(span: Span) -> ast::Location {
        ast::Location(span)
    }

    /// A name as an identifier of the syntax tree.
    fn identifier(name: &Name) -> ast::Identifier {
        ast::Identifier { name: name.text.clone(), raw: name.raw, span: Self::location(name.span) }
    }

    /// A `use` tree of the design as a syntax-tree one.
    fn use_tree(t: &UseTreeNode) -> ast::UseTree {
        let kind = match &t.kind {
            UseTreeKind::Simple { alias } => ast::UseKind::Simple { alias: alias.as_ref().map(Self::identifier) },
            UseTreeKind::Glob => ast::UseKind::Glob,
            UseTreeKind::Group(children) => ast::UseKind::Group(children.iter().map(Self::use_tree).collect()),
        };
        ast::UseTree { path: t.path.iter().map(Self::identifier).collect(), kind, span: Self::location(t.span) }
    }
}

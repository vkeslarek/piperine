//! Paths, types, patterns, expressions and statements into the arenas. One
//! node per syntax node; nothing desugared, nothing resolved.

use super::Lowerer;
use crate::msl::ast;
use crate::pom::body::{
    Arg, Arm, BlockNode, ClosureParam, ExprKind, ExprNode, FieldInit, FieldPatNode, GenericArgNode,
    GenericArgsNode, PatKind, PatNode, PathNode, PathSegment, StmtKind, StmtNode, TypeKind, TypeNode,
};
use crate::pom::decl::{BindingData, BindingOrigin, DeclKind, Name, ReactionData, SignalData};
use crate::pom::ids::{DeclId, ExprId, PatId, PathId, StmtId, TypeId};
use crate::pom::resolution::{CallClass, Resolution, StructClass};

impl Lowerer<'_> {
    /// The name an identifier gives its declaration.
    pub(super) fn name(i: &ast::Identifier) -> Name {
        Name { text: i.name.clone(), raw: i.raw, span: i.span.0 }
    }

    // ---- paths, generic arguments, types --------------------------------------------------

    pub(crate) fn path(&mut self, p: &ast::Path) -> PathId {
        let segments = p
            .segments
            .iter()
            .map(|s| PathSegment {
                name: Self::name(&s.identifier),
                args: s.arguments.as_ref().map(|a| self.generic_args(a)),
                res: Resolution::Unresolved,
            })
            .collect();
        self.design.push_path(PathNode { segments, span: p.span.0, owner: self.owner })
    }

    pub(crate) fn generic_args(&mut self, g: &ast::GenericArguments) -> GenericArgsNode {
        match g {
            ast::GenericArguments::Angle { arguments: args, after_double_colon: turbofish, span } => GenericArgsNode::Angle {
                args: args
                    .iter()
                    .map(|a| match a {
                        ast::GenericArgument::Type(t) => GenericArgNode::Type(self.ty(t)),
                        ast::GenericArgument::Const(e) => GenericArgNode::Const(self.expr(e)),
                    })
                    .collect(),
                turbofish: *turbofish,
                span: span.0,
            },
            ast::GenericArguments::Parenthesized { inputs, output, span } => GenericArgsNode::Paren {
                inputs: inputs.iter().map(|t| self.ty(t)).collect(),
                output: output.as_ref().map(|t| self.ty(t)),
                span: span.0,
            },
        }
    }

    pub(crate) fn ty(&mut self, t: &ast::Type) -> TypeId {
        let kind = match &t.kind {
            ast::TypeKind::Path(p) => TypeKind::Path(self.path(p)),
            ast::TypeKind::Array { element: elem, len } => TypeKind::Array { elem: self.ty(elem), len: self.expr(len) },
            ast::TypeKind::Tuple(items) => TypeKind::Tuple(items.iter().map(|i| self.ty(i)).collect()),
            ast::TypeKind::FnPointer { params, return_type: ret } => TypeKind::FnPtr {
                params: params.iter().map(|i| self.ty(i)).collect(),
                ret: ret.as_ref().map(|r| self.ty(r)),
            },
            ast::TypeKind::Flip(inner) => TypeKind::Flip(self.ty(inner)),
            ast::TypeKind::Infer => TypeKind::Infer,
        };
        self.design.push_type(TypeNode { kind, span: t.span.0, owner: self.owner })
    }

    // ---- patterns -------------------------------------------------------------------------

    /// A `Binding` declaration for one identifier, parented to the owner. Its
    /// `pat` is patched once the pattern node exists.
    fn binding(&mut self, ident: &ast::Identifier, span: crate::msl::Span, origin: BindingOrigin) -> DeclId {
        let data = BindingData { pat: PatId(0), origin };
        self.new_declaration(DeclKind::Binding(data), Some(ident), span, false)
    }

    fn set_binding_pat(&mut self, binding: DeclId, pat: PatId) {
        if let DeclKind::Binding(b) = &mut self.design.decl_mut(binding).kind {
            b.pat = pat;
        }
    }

    pub(crate) fn pat(&mut self, p: &ast::SyntaxPattern, origin: BindingOrigin) -> PatId {
        let mut introduced: Vec<DeclId> = Vec::new();
        let kind = match &p.kind {
            ast::SyntaxPatternKind::Wild => PatKind::Wild,
            ast::SyntaxPatternKind::Rest => PatKind::Rest,
            ast::SyntaxPatternKind::Identifier { name: ident, sub } => {
                let binding = self.binding(ident, p.span.0, origin);
                introduced.push(binding);
                PatKind::Ident {
                    name: Self::name(ident),
                    sub: sub.as_ref().map(|s| self.pat(s, origin)),
                    binding,
                    res: Resolution::Unresolved,
                }
            }
            ast::SyntaxPatternKind::Literal(e) => PatKind::Lit(self.expr(e)),
            ast::SyntaxPatternKind::Path(path) => PatKind::Path(self.path(path)),
            ast::SyntaxPatternKind::Tuple(items) => PatKind::Tuple(items.iter().map(|i| self.pat(i, origin)).collect()),
            ast::SyntaxPatternKind::TupleStruct { path, patterns: pats } => PatKind::TupleStruct {
                path: self.path(path),
                pats: pats.iter().map(|i| self.pat(i, origin)).collect(),
            },
            ast::SyntaxPatternKind::Struct { path, fields, rest } => {
                let path = self.path(path);
                let fields = fields
                    .iter()
                    .map(|f| match &f.pattern {
                        Some(sub) => FieldPatNode {
                            name: Self::name(&f.name),
                            pat: Some(self.pat(sub, origin)),
                            binding: None,
                            res: Resolution::Unresolved,
                            span: f.span.0,
                        },
                        None => {
                            let binding = self.binding(&f.name, f.span.0, origin);
                            introduced.push(binding);
                            FieldPatNode { name: Self::name(&f.name), pat: None, binding: Some(binding), res: Resolution::Unresolved, span: f.span.0 }
                        }
                    })
                    .collect();
                PatKind::Struct { path, fields, rest: *rest }
            }
            ast::SyntaxPatternKind::Or(items) => PatKind::Or(items.iter().map(|i| self.pat(i, origin)).collect()),
            ast::SyntaxPatternKind::Range { low: lo, high: hi, inclusive } => PatKind::Range {
                lo: lo.as_ref().map(|e| self.expr(e)),
                hi: hi.as_ref().map(|e| self.expr(e)),
                inclusive: *inclusive,
            },
            ast::SyntaxPatternKind::Array(items) => PatKind::Array(items.iter().map(|i| self.pat(i, origin)).collect()),
        };
        let id = self.design.push_pat(PatNode { kind, span: p.span.0, owner: self.owner });
        for b in introduced {
            self.set_binding_pat(b, id);
        }
        id
    }

    // ---- expressions ----------------------------------------------------------------------

    fn arg(&mut self, a: &ast::SyntaxArgument) -> Arg {
        Arg { name: a.name.as_ref().map(Self::name), forward: a.forward, value: self.expr(&a.value), res: Resolution::Unresolved, span: a.span.0 }
    }

    pub(crate) fn field_init(&mut self, f: &ast::SyntaxFieldInitializer) -> FieldInit {
        FieldInit { name: Self::name(&f.name), value: self.expr(&f.value), shorthand: f.shorthand, res: Resolution::Unresolved, span: f.span.0 }
    }

    fn opt_expr(&mut self, e: &Option<Box<ast::SyntaxExpression>>) -> Option<ExprId> {
        e.as_ref().map(|e| self.expr(e))
    }

    pub(crate) fn expr(&mut self, e: &ast::SyntaxExpression) -> ExprId {
        crate::stack::Stack::deep(|| self.expr_inner(e))
    }

    fn expr_inner(&mut self, e: &ast::SyntaxExpression) -> ExprId {
        let kind = match &e.kind {
            ast::SyntaxExpressionKind::Literal(l) => ExprKind::Lit(l.clone()),
            ast::SyntaxExpressionKind::Path(p) => ExprKind::Path(self.path(p)),
            ast::SyntaxExpressionKind::Unary { op, expression: expr } => ExprKind::Unary { op: *op, expr: self.expr(expr) },
            ast::SyntaxExpressionKind::Binary { op, left: lhs, right: rhs } => {
                ExprKind::Binary { op: *op, lhs: self.expr(lhs), rhs: self.expr(rhs) }
            }
            ast::SyntaxExpressionKind::Assign { op, left: lhs, right: rhs } => {
                ExprKind::Assign { op: *op, lhs: self.expr(lhs), rhs: self.expr(rhs) }
            }
            ast::SyntaxExpressionKind::Cast { expression: expr, value_type: ty } => ExprKind::Cast { expr: self.expr(expr), ty: self.ty(ty) },
            ast::SyntaxExpressionKind::Call { callee, arguments: args, params } => ExprKind::Call {
                callee: self.expr(callee),
                args: args.iter().map(|a| self.arg(a)).collect(),
                params: params.as_ref().map(|ps| ps.iter().map(|f| self.field_init(f)).collect()),
                class: CallClass::Unclassified,
            },
            ast::SyntaxExpressionKind::MethodCall { receiver: recv, method, generics, arguments: args } => ExprKind::MethodCall {
                recv: self.expr(recv),
                method: Self::name(method),
                generics: generics.as_ref().map(|g| self.generic_args(g)),
                args: args.iter().map(|a| self.arg(a)).collect(),
                res: Resolution::Unresolved,
            },
            ast::SyntaxExpressionKind::Field { expression: expr, name: n } => {
                ExprKind::Field { expr: self.expr(expr), name: Self::name(n), res: Resolution::Unresolved }
            }
            ast::SyntaxExpressionKind::Index { expression: expr, index } => ExprKind::Index { expr: self.expr(expr), index: self.expr(index) },
            ast::SyntaxExpressionKind::Range { low: lo, high: hi, inclusive } => {
                ExprKind::Range { lo: self.opt_expr(lo), hi: self.opt_expr(hi), inclusive: *inclusive }
            }
            ast::SyntaxExpressionKind::Parenthesized(inner) => ExprKind::Paren(self.expr(inner)),
            ast::SyntaxExpressionKind::Tuple(items) => ExprKind::Tuple(items.iter().map(|i| self.expr(i)).collect()),
            ast::SyntaxExpressionKind::Array(items) => ExprKind::Array(items.iter().map(|i| self.expr(i)).collect()),
            ast::SyntaxExpressionKind::ArrayRepeat { element: elem, len } => {
                ExprKind::ArrayRepeat { elem: self.expr(elem), len: self.expr(len) }
            }
            ast::SyntaxExpressionKind::Struct { path, fields } => ExprKind::Struct {
                path: self.path(path),
                fields: fields.iter().map(|f| self.field_init(f)).collect(),
                class: StructClass::Unclassified,
            },
            ast::SyntaxExpressionKind::Block(b) => ExprKind::Block(self.block(b)),
            ast::SyntaxExpressionKind::If { condition: cond, then, else_ } => {
                ExprKind::If { cond: self.expr(cond), then: self.block(then), else_: self.opt_expr(else_) }
            }
            ast::SyntaxExpressionKind::Let { pattern: pat, expression: expr } => {
                ExprKind::Let { pat: self.pat(pat, BindingOrigin::IfLet), expr: self.expr(expr) }
            }
            ast::SyntaxExpressionKind::Match { scrutinee, arms } => ExprKind::Match {
                scrutinee: self.expr(scrutinee),
                arms: arms
                    .iter()
                    .map(|a| Arm {
                        meta: self.meta(&a.meta),
                        pat: self.pat(&a.pattern, BindingOrigin::MatchArm),
                        guard: a.guard.as_ref().map(|g| self.expr(g)),
                        body: self.expr(&a.body),
                        span: a.span.0,
                    })
                    .collect(),
            },
            ast::SyntaxExpressionKind::While { condition: cond, body } => ExprKind::While { cond: self.expr(cond), body: self.block(body) },
            ast::SyntaxExpressionKind::Loop { body } => ExprKind::Loop { body: self.block(body) },
            ast::SyntaxExpressionKind::For { pattern: pat, iter, body } => ExprKind::For {
                pat: self.pat(pat, BindingOrigin::For),
                iter: self.expr(iter),
                body: self.block(body),
            },
            ast::SyntaxExpressionKind::Break(v) => ExprKind::Break(self.opt_expr(v)),
            ast::SyntaxExpressionKind::Continue => ExprKind::Continue,
            ast::SyntaxExpressionKind::Return(v) => ExprKind::Return(self.opt_expr(v)),
            ast::SyntaxExpressionKind::Closure { params, return_type: ret, body } => ExprKind::Closure {
                params: params
                    .iter()
                    .map(|p| ClosureParam {
                        pat: self.pat(&p.pattern, BindingOrigin::ClosureParam),
                        ty: p.value_type.as_ref().map(|t| self.ty(t)),
                        span: p.span.0,
                    })
                    .collect(),
                ret: ret.as_ref().map(|t| self.ty(t)),
                body: self.expr(body),
            },
            ast::SyntaxExpressionKind::Try(inner) => ExprKind::Try(self.expr(inner)),
            ast::SyntaxExpressionKind::Error => ExprKind::Error,
        };
        self.design.push_expr(ExprNode { kind, span: e.span.0, owner: self.owner })
    }

    // ---- statements -----------------------------------------------------------------------

    pub(crate) fn block(&mut self, b: &ast::Block) -> BlockNode {
        BlockNode { stmts: b.statements.iter().map(|s| self.stmt(s)).collect(), span: b.span.0 }
    }

    /// A `Reaction` declaration as the last child of the owner.
    pub(crate) fn reaction(&mut self, r: &ast::Reaction, span: crate::msl::Span) -> DeclId {
        let id = self.new_declaration(DeclKind::Error, None, span, false);
        let data = self.within(id, |lw| ReactionData { event: lw.expr(&r.event), body: lw.block(&r.body) });
        self.design.decl_mut(id).kind = DeclKind::Reaction(data);
        id
    }

    pub(crate) fn stmt(&mut self, s: &ast::SyntaxStatement) -> StmtId {
        let meta = self.meta(&s.meta);
        let kind = match &s.kind {
            ast::SyntaxStatementKind::Let { pattern: pat, value_type: ty, initial_value: init, else_ } => StmtKind::Let {
                pat: self.pat(pat, BindingOrigin::Local),
                ty: ty.as_ref().map(|t| self.ty(t)),
                init: init.as_ref().map(|e| self.expr(e)),
                else_: else_.as_ref().map(|b| self.block(b)),
            },
            ast::SyntaxStatementKind::Expression { expression: expr, semi } => StmtKind::Expr { expr: self.expr(expr), semi: *semi },
            ast::SyntaxStatementKind::Item(item) => StmtKind::Item(self.item(item)),
            ast::SyntaxStatementKind::Contribution { left: lhs, right: rhs } => {
                StmtKind::Contribution { lhs: self.expr(lhs), rhs: self.expr(rhs) }
            }
            ast::SyntaxStatementKind::Commit { place, value, after } => StmtKind::Commit {
                place: self.expr(place),
                value: self.expr(value),
                after: after.as_ref().map(|e| self.expr(e)),
            },
            ast::SyntaxStatementKind::Empty => StmtKind::Empty,
            ast::SyntaxStatementKind::Signal { name: ident, value_type: ty, initial_value: init } => {
                // The declaration is pushed first so its type and initial
                // value are owned by it.
                let id = self.new_declaration(DeclKind::Error, Some(ident), s.span.0, false);
                let data = self.within(id, |lw| SignalData {
                    ty: lw.ty(ty),
                    init: init.as_ref().map(|e| lw.expr(e)),
                });
                self.design.decl_mut(id).kind = DeclKind::Signal(data);
                StmtKind::Signal(id)
            }
            ast::SyntaxStatementKind::Reaction(r) => StmtKind::Reaction(self.reaction(r, s.span.0)),
        };
        self.design.push_stmt(StmtNode { meta, kind, span: s.span.0, owner: self.owner })
    }
}

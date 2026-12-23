//! Paths, types, patterns, expressions and statements into the arenas. One
//! node per syntax node; nothing desugared, nothing resolved.

use super::Lowerer;
use crate::msl::ast;
use crate::pom::body::{
    BodyArgument, BodyArm, BlockNode, BodyClosureParam, BodyExpressionKind, ExpressionNode, BodyFieldInitializer, FieldPatternNode, GenericArgumentNode,
    GenericArgumentsNode, BodyPatternKind, PatternNode, PathNode, PathSegment, BodyStatementKind, StatementNode, BodyTypeKind, TypeNode,
};
use crate::pom::declaration::{BindingData, BindingOrigin, DeclarationKind, Name, ReactionData, SignalData};
use crate::pom::ids::{DeclarationId, BodyExpressionId, PatternId, PathId, BodyStatementId, BodyTypeId};
use crate::pom::resolution::{CallClass, PomResolution, StructClass};

impl Lowerer<'_> {
    /// The name an identifier gives its declaration.
    pub(super) fn name(i: &ast::Identifier) -> Name {
        Name { text: i.name.clone(), raw: i.raw, span: i.span.0 }
    }

    // ---- paths, generic arguments, types --------------------------------------------------

    /// Stores a path under the current owner, leaving each segment unresolved.
    pub(crate) fn path(&mut self, p: &ast::SyntaxPath) -> PathId {
        let segments = p
            .segments
            .iter()
            .map(|s| PathSegment {
                name: Self::name(&s.identifier),
                arguments: s.arguments.as_ref().map(|a| self.generic_arguments(a)),
                resolution: PomResolution::Unresolved,
            })
            .collect();
        self.design.push_path(PathNode { segments, span: p.span.0, owner: self.owner })
    }

    /// Lowers angle or parenthesized arguments, preserving their written form and span.
    pub(crate) fn generic_arguments(&mut self, g: &ast::GenericArguments) -> GenericArgumentsNode {
        match g {
            ast::GenericArguments::Angle { arguments: args, after_double_colon: turbofish, span } => GenericArgumentsNode::Angle {
                arguments: args
                    .iter()
                    .map(|a| match a {
                        ast::GenericArgument::Type(t) => GenericArgumentNode::Type(self.value_type(t)),
                        ast::GenericArgument::Const(e) => GenericArgumentNode::Const(self.expression(e)),
                    })
                    .collect(),
                after_double_colon: *turbofish,
                span: span.0,
            },
            ast::GenericArguments::Parenthesized { inputs, output, span } => GenericArgumentsNode::Parenthesized {
                inputs: inputs.iter().map(|t| self.value_type(t)).collect(),
                output: output.as_ref().map(|t| self.value_type(t)),
                span: span.0,
            },
        }
    }

    /// Stores a type and its recursively lowered components under the current owner.
    pub(crate) fn value_type(&mut self, t: &ast::SyntaxType) -> BodyTypeId {
        let kind = match &t.kind {
            ast::SyntaxTypeKind::Path(p) => BodyTypeKind::Path(self.path(p)),
            ast::SyntaxTypeKind::Array { element: elem, len } => BodyTypeKind::Array { element: self.value_type(elem), len: self.expression(len) },
            ast::SyntaxTypeKind::Tuple(items) => BodyTypeKind::Tuple(items.iter().map(|i| self.value_type(i)).collect()),
            ast::SyntaxTypeKind::FnPointer { params, return_type: ret } => BodyTypeKind::FnPointer {
                params: params.iter().map(|i| self.value_type(i)).collect(),
                return_type: ret.as_ref().map(|r| self.value_type(r)),
            },
            ast::SyntaxTypeKind::Flip(inner) => BodyTypeKind::Flip(self.value_type(inner)),
            ast::SyntaxTypeKind::Optional(inner) => BodyTypeKind::Optional(self.value_type(inner)),
            ast::SyntaxTypeKind::Infer => BodyTypeKind::Infer,
        };
        self.design.push_type(TypeNode { kind, span: t.span.0, owner: self.owner })
    }

    // ---- patterns -------------------------------------------------------------------------

    /// A `Binding` declaration for one identifier, parented to the owner. Its
    /// `pat` is patched once the pattern node exists.
    fn binding(&mut self, ident: &ast::Identifier, span: crate::msl::Span, origin: BindingOrigin) -> DeclarationId {
        let data = BindingData { pattern: PatternId(0), origin };
        self.new_declaration(DeclarationKind::Binding(data), Some(ident), span, false)
    }

    /// Connects a newly created binding to its containing pattern once that node exists.
    fn set_binding_pattern(&mut self, binding: DeclarationId, pat: PatternId) {
        if let DeclarationKind::Binding(b) = &mut self.design.declaration_mut(binding).kind {
            b.pattern = pat;
        }
    }

    /// Stores a pattern, creating declarations for its bindings with the supplied origin.
    /// Each binding points back to the pattern node that directly introduced it.
    pub(crate) fn pattern(&mut self, p: &ast::SyntaxPattern, origin: BindingOrigin) -> PatternId {
        let mut introduced: Vec<DeclarationId> = Vec::new();
        let kind = match &p.kind {
            ast::SyntaxPatternKind::Wild => BodyPatternKind::Wild,
            ast::SyntaxPatternKind::Rest => BodyPatternKind::Rest,
            ast::SyntaxPatternKind::Identifier { name: ident, sub } => {
                let binding = self.binding(ident, p.span.0, origin);
                introduced.push(binding);
                BodyPatternKind::Identifier {
                    name: Self::name(ident),
                    sub: sub.as_ref().map(|s| self.pattern(s, origin)),
                    binding,
                    resolution: PomResolution::Unresolved,
                }
            }
            ast::SyntaxPatternKind::Literal(e) => BodyPatternKind::Literal(self.expression(e)),
            ast::SyntaxPatternKind::Path(path) => BodyPatternKind::Path(self.path(path)),
            ast::SyntaxPatternKind::Tuple(items) => BodyPatternKind::Tuple(items.iter().map(|i| self.pattern(i, origin)).collect()),
            ast::SyntaxPatternKind::TupleStruct { path, patterns: pats } => BodyPatternKind::TupleStruct {
                path: self.path(path),
                patterns: pats.iter().map(|i| self.pattern(i, origin)).collect(),
            },
            ast::SyntaxPatternKind::Struct { path, fields, rest } => {
                let path = self.path(path);
                let fields = fields
                    .iter()
                    .map(|f| match &f.pattern {
                        Some(sub) => FieldPatternNode {
                            name: Self::name(&f.name),
                            pattern: Some(self.pattern(sub, origin)),
                            binding: None,
                            resolution: PomResolution::Unresolved,
                            span: f.span.0,
                        },
                        None => {
                            let binding = self.binding(&f.name, f.span.0, origin);
                            introduced.push(binding);
                            FieldPatternNode { name: Self::name(&f.name), pattern: None, binding: Some(binding), resolution: PomResolution::Unresolved, span: f.span.0 }
                        }
                    })
                    .collect();
                BodyPatternKind::Struct { path, fields, rest: *rest }
            }
            ast::SyntaxPatternKind::Or(items) => BodyPatternKind::Or(items.iter().map(|i| self.pattern(i, origin)).collect()),
            ast::SyntaxPatternKind::Range { low: lo, high: hi, inclusive } => BodyPatternKind::Range {
                low: lo.as_ref().map(|e| self.expression(e)),
                high: hi.as_ref().map(|e| self.expression(e)),
                inclusive: *inclusive,
            },
            ast::SyntaxPatternKind::Array(items) => BodyPatternKind::Array(items.iter().map(|i| self.pattern(i, origin)).collect()),
        };
        let id = self.design.push_pattern(PatternNode { kind, span: p.span.0, owner: self.owner });
        for b in introduced {
            self.set_binding_pattern(b, id);
        }
        id
    }

    // ---- expressions ----------------------------------------------------------------------

    /// Lowers a call argument, retaining its name and forwarding flag for resolution.
    fn argument(&mut self, a: &ast::SyntaxArgument) -> BodyArgument {
        BodyArgument { name: a.name.as_ref().map(Self::name), forward: a.forward, value: self.expression(&a.value), resolution: PomResolution::Unresolved, span: a.span.0 }
    }

    /// Lowers a field initializer, preserving shorthand and leaving its field unresolved.
    pub(crate) fn field_initializer(&mut self, f: &ast::SyntaxFieldInitializer) -> BodyFieldInitializer {
        BodyFieldInitializer { name: Self::name(&f.name), value: self.expression(&f.value), shorthand: f.shorthand, resolution: PomResolution::Unresolved, span: f.span.0 }
    }

    /// Lowers an optional expression without inventing a node when it is absent.
    fn optional_expression(&mut self, e: &Option<Box<ast::SyntaxExpression>>) -> Option<BodyExpressionId> {
        e.as_ref().map(|e| self.expression(e))
    }

    /// Lowers an expression on a growable stack for deeply nested syntax.
    pub(crate) fn expression(&mut self, e: &ast::SyntaxExpression) -> BodyExpressionId {
        crate::stack::Stack::deep(|| self.expression_inner(e))
    }

    /// Stores the expression and its children under the current owner, without resolving names
    /// or classifying calls and struct expressions.
    fn expression_inner(&mut self, e: &ast::SyntaxExpression) -> BodyExpressionId {
        let kind = match &e.kind {
            ast::SyntaxExpressionKind::Literal(l) => BodyExpressionKind::Literal(l.clone()),
            ast::SyntaxExpressionKind::Path(p) => BodyExpressionKind::Path(self.path(p)),
            ast::SyntaxExpressionKind::Unary { op, expression: expr } => BodyExpressionKind::Unary { op: *op, expression: self.expression(expr) },
            ast::SyntaxExpressionKind::Binary { op, left: lhs, right: rhs } => {
                BodyExpressionKind::Binary { op: *op, left: self.expression(lhs), right: self.expression(rhs) }
            }
            ast::SyntaxExpressionKind::Assign { op, left: lhs, right: rhs } => {
                BodyExpressionKind::Assign { op: *op, left: self.expression(lhs), right: self.expression(rhs) }
            }
            ast::SyntaxExpressionKind::Cast { expression: expr, value_type: ty } => BodyExpressionKind::Cast { expression: self.expression(expr), value_type: self.value_type(ty) },
            ast::SyntaxExpressionKind::Call { callee, arguments: args, params } => BodyExpressionKind::Call {
                callee: self.expression(callee),
                arguments: args.iter().map(|a| self.argument(a)).collect(),
                params: params.as_ref().map(|ps| ps.iter().map(|f| self.field_initializer(f)).collect()),
                class: CallClass::Unclassified,
            },
            ast::SyntaxExpressionKind::MethodCall { receiver: recv, method, generics, arguments: args } => BodyExpressionKind::MethodCall {
                receiver: self.expression(recv),
                method: Self::name(method),
                generics: generics.as_ref().map(|g| self.generic_arguments(g)),
                arguments: args.iter().map(|a| self.argument(a)).collect(),
                resolution: PomResolution::Unresolved,
            },
            ast::SyntaxExpressionKind::Field { expression: expr, name: n } => {
                BodyExpressionKind::Field { expression: self.expression(expr), name: Self::name(n), resolution: PomResolution::Unresolved }
            }
            ast::SyntaxExpressionKind::Index { expression: expr, index } => BodyExpressionKind::Index { expression: self.expression(expr), index: self.expression(index) },
            ast::SyntaxExpressionKind::Range { low: lo, high: hi, inclusive } => {
                BodyExpressionKind::Range { low: self.optional_expression(lo), high: self.optional_expression(hi), inclusive: *inclusive }
            }
            ast::SyntaxExpressionKind::Parenthesized(inner) => BodyExpressionKind::Parenthesized(self.expression(inner)),
            ast::SyntaxExpressionKind::Tuple(items) => BodyExpressionKind::Tuple(items.iter().map(|i| self.expression(i)).collect()),
            ast::SyntaxExpressionKind::Array(items) => BodyExpressionKind::Array(items.iter().map(|i| self.expression(i)).collect()),
            ast::SyntaxExpressionKind::ArrayRepeat { element: elem, len } => {
                BodyExpressionKind::ArrayRepeat { element: self.expression(elem), len: self.expression(len) }
            }
            ast::SyntaxExpressionKind::Struct { path, fields } => BodyExpressionKind::Struct {
                path: self.path(path),
                fields: fields.iter().map(|f| self.field_initializer(f)).collect(),
                class: StructClass::Unclassified,
            },
            ast::SyntaxExpressionKind::Block(b) => BodyExpressionKind::Block(self.block(b)),
            ast::SyntaxExpressionKind::If { condition: cond, then, else_ } => {
                BodyExpressionKind::If { condition: self.expression(cond), then: self.block(then), else_: self.optional_expression(else_) }
            }
            ast::SyntaxExpressionKind::Let { pattern: pat, expression: expr } => {
                BodyExpressionKind::Let { pattern: self.pattern(pat, BindingOrigin::IfLet), expression: self.expression(expr) }
            }
            ast::SyntaxExpressionKind::Match { scrutinee, arms } => BodyExpressionKind::Match {
                scrutinee: self.expression(scrutinee),
                arms: arms
                    .iter()
                    .map(|a| BodyArm {
                        meta: self.meta(&a.meta),
                        pattern: self.pattern(&a.pattern, BindingOrigin::MatchArm),
                        guard: a.guard.as_ref().map(|g| self.expression(g)),
                        body: self.expression(&a.body),
                        span: a.span.0,
                    })
                    .collect(),
            },
            ast::SyntaxExpressionKind::While { condition: cond, body } => BodyExpressionKind::While { condition: self.expression(cond), body: self.block(body) },
            ast::SyntaxExpressionKind::Loop { body } => BodyExpressionKind::Loop { body: self.block(body) },
            ast::SyntaxExpressionKind::For { pattern: pat, iter, body } => BodyExpressionKind::For {
                pattern: self.pattern(pat, BindingOrigin::For),
                iter: self.expression(iter),
                body: self.block(body),
            },
            ast::SyntaxExpressionKind::Break(v) => BodyExpressionKind::Break(self.optional_expression(v)),
            ast::SyntaxExpressionKind::Continue => BodyExpressionKind::Continue,
            ast::SyntaxExpressionKind::Return(v) => BodyExpressionKind::Return(self.optional_expression(v)),
            ast::SyntaxExpressionKind::Closure { params, return_type: ret, body } => BodyExpressionKind::Closure {
                params: params
                    .iter()
                    .map(|p| BodyClosureParam {
                        pattern: self.pattern(&p.pattern, BindingOrigin::ClosureParam),
                        value_type: p.value_type.as_ref().map(|t| self.value_type(t)),
                        span: p.span.0,
                    })
                    .collect(),
                return_type: ret.as_ref().map(|t| self.value_type(t)),
                body: self.expression(body),
            },
            ast::SyntaxExpressionKind::Try(inner) => BodyExpressionKind::Try(self.expression(inner)),
            ast::SyntaxExpressionKind::Error => BodyExpressionKind::Error,
        };
        self.design.push_expression(ExpressionNode { kind, span: e.span.0, owner: self.owner })
    }

    // ---- statements -----------------------------------------------------------------------

    /// Lowers a block's statements in source order and preserves its span.
    pub(crate) fn block(&mut self, b: &ast::SyntaxBlock) -> BlockNode {
        BlockNode { statements: b.statements.iter().map(|s| self.statement(s)).collect(), span: b.span.0 }
    }

    /// A `Reaction` declaration as the last child of the owner.
    pub(crate) fn reaction(&mut self, r: &ast::SyntaxReaction, span: crate::msl::Span) -> DeclarationId {
        let id = self.new_declaration(DeclarationKind::Error, None, span, false);
        let data = self.within(id, |lw| ReactionData { event: lw.expression(&r.event), body: lw.block(&r.body) });
        self.design.declaration_mut(id).kind = DeclarationKind::Reaction(data);
        id
    }

    /// Stores a statement and its metadata under the current owner; nested items, signals,
    /// reactions and pattern bindings also introduce declarations.
    pub(crate) fn statement(&mut self, s: &ast::SyntaxStatement) -> BodyStatementId {
        let meta = self.meta(&s.meta);
        let kind = match &s.kind {
            ast::SyntaxStatementKind::Let { pattern: pat, value_type: ty, initial_value: init, else_ } => BodyStatementKind::Let {
                pattern: self.pattern(pat, BindingOrigin::Local),
                value_type: ty.as_ref().map(|t| self.value_type(t)),
                initial_value: init.as_ref().map(|e| self.expression(e)),
                else_: else_.as_ref().map(|b| self.block(b)),
            },
            ast::SyntaxStatementKind::Expression { expression: expr, semi } => BodyStatementKind::Expression { expression: self.expression(expr), semi: *semi },
            ast::SyntaxStatementKind::Item(item) => BodyStatementKind::Item(self.item(item)),
            ast::SyntaxStatementKind::Contribution { left: lhs, right: rhs } => {
                BodyStatementKind::Contribution { left: self.expression(lhs), right: self.expression(rhs) }
            }
            ast::SyntaxStatementKind::Commit { place, value, after } => BodyStatementKind::Commit {
                place: self.expression(place),
                value: self.expression(value),
                after: after.as_ref().map(|e| self.expression(e)),
            },
            ast::SyntaxStatementKind::Empty => BodyStatementKind::Empty,
            ast::SyntaxStatementKind::Signal { name: ident, value_type: ty, initial_value: init, where_ } => {
                // The declaration is pushed first so its type and initial
                // value are owned by it.
                let id = self.new_declaration(DeclarationKind::Error, Some(ident), s.span.0, false);
                let data = self.within(id, |lw| SignalData {
                    value_type: lw.value_type(ty),
                    initial_value: init.as_ref().map(|e| lw.expression(e)),
                    where_: where_.as_ref().map(|e| lw.expression(e)),
                });
                self.design.declaration_mut(id).kind = DeclarationKind::Signal(data);
                BodyStatementKind::Signal(id)
            }
            ast::SyntaxStatementKind::Reaction(r) => BodyStatementKind::Reaction(self.reaction(r, s.span.0)),
        };
        self.design.push_statement(StatementNode { meta, kind, span: s.span.0, owner: self.owner })
    }
}

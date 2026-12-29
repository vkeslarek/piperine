//! The walks over the bodies of a design: the expression tree below a node, and the
//! statements nested in a block.

mod operands;

use super::body::{BlockNode, BodyExpressionKind, BodyStatementKind};
use super::Design;
use super::check::Refs;
use super::ids::{BodyExpressionId, BodyStatementId, DeclarationId, PathId};

/// The walks over the expressions and statements of one design.
pub(crate) struct BodyWalk<'design> {
    design: &'design Design,
}

impl<'design> BodyWalk<'design> {
    /// The walks over `design`.
    pub(crate) fn new(design: &'design Design) -> Self {
        BodyWalk { design }
    }

    /// The design walked.
    pub(super) fn design(&self) -> &'design Design {
        self.design
    }

    /// The direct sub-expressions of an expression, in source order: the one
    /// enumeration of an `BodyExpressionKind`'s children that [`ReflectedExpression::children`], the
    /// parent table and `check()` all read. A form that holds a block lists the
    /// expressions of the block's statements (see [`BodyWalk::statement_children`]) where the
    /// block was written. Types, patterns and generic arguments are not
    /// expressions and are not entered.
    pub(crate) fn expression_children(&self, kind: &BodyExpressionKind) -> Vec<BodyExpressionId> {
        let mut out = Vec::new();
        match kind {
            BodyExpressionKind::Literal(_) | BodyExpressionKind::Path(_) | BodyExpressionKind::Continue | BodyExpressionKind::Error => {}
            BodyExpressionKind::Unary { expression: expr, .. } | BodyExpressionKind::Parenthesized(expr) | BodyExpressionKind::Try(expr) | BodyExpressionKind::Cast { expression: expr, .. } | BodyExpressionKind::Field { expression: expr, .. } => out.push(*expr),
            BodyExpressionKind::Binary { left: lhs, right: rhs, .. } | BodyExpressionKind::Assign { left: lhs, right: rhs, .. } => out.extend([*lhs, *rhs]),
            BodyExpressionKind::Call { callee, arguments: args, params, .. } => {
                out.push(*callee);
                out.extend(args.iter().map(|a| a.value));
                out.extend(params.iter().flatten().map(|f| f.value));
            }
            BodyExpressionKind::MethodCall { receiver: recv, arguments: args, .. } => {
                out.push(*recv);
                out.extend(args.iter().map(|a| a.value));
            }
            BodyExpressionKind::Index { expression: expr, index } => out.extend([*expr, *index]),
            BodyExpressionKind::Range { low: lo, high: hi, .. } => out.extend(lo.iter().chain(hi)),
            BodyExpressionKind::Tuple(items) | BodyExpressionKind::Array(items) => out.extend(items),
            BodyExpressionKind::ArrayRepeat { element: elem, len } => out.extend([*elem, *len]),
            BodyExpressionKind::Struct { fields, .. } => out.extend(fields.iter().map(|f| f.value)),
            BodyExpressionKind::Block(b) | BodyExpressionKind::Loop { body: b } => out.extend(self.block_expressions(b)),
            BodyExpressionKind::If { condition: cond, then, else_ } => {
                out.push(*cond);
                out.extend(self.block_expressions(then));
                out.extend(else_);
            }
            BodyExpressionKind::Let { expression: expr, .. } => out.push(*expr),
            BodyExpressionKind::Match { scrutinee, arms } => {
                out.push(*scrutinee);
                for a in arms {
                    out.extend(a.guard);
                    out.push(a.body);
                }
            }
            BodyExpressionKind::While { condition: cond, body } => {
                out.push(*cond);
                out.extend(self.block_expressions(body));
            }
            BodyExpressionKind::For { iter, body, .. } => {
                out.push(*iter);
                out.extend(self.block_expressions(body));
            }
            BodyExpressionKind::Break(v) | BodyExpressionKind::Return(v) => out.extend(v),
            BodyExpressionKind::Closure { body, .. } => out.push(*body),
        }
        out
    }

    /// The expressions a statement holds without any expression above them: its
    /// own, and those of the statements of a `let .. else` block.
    pub(crate) fn statement_children(&self, id: BodyStatementId) -> Vec<BodyExpressionId> {
        let mut out = self.statement_own_expressions(id);
        if let BodyStatementKind::Let { else_: Some(b), .. } = &self.design.statement_node(id).kind {
            out.extend(self.block_expressions(b));
        }
        out
    }

    /// The expressions a statement itself holds, in source order; the statements
    /// of a `let .. else` block hold their own.
    pub(crate) fn statement_own_expressions(&self, id: BodyStatementId) -> Vec<BodyExpressionId> {
        match &self.design.statement_node(id).kind {
            BodyStatementKind::Let { initial_value: init, .. } => init.iter().copied().collect(),
            BodyStatementKind::Expression { expression: expr, .. } => vec![*expr],
            BodyStatementKind::Contribution { left: lhs, right: rhs } => vec![*lhs, *rhs],
            BodyStatementKind::Commit { place, value, after } => [*place, *value].into_iter().chain(*after).collect(),
            BodyStatementKind::Item(_) | BodyStatementKind::Empty | BodyStatementKind::Signal(_) | BodyStatementKind::Reaction(_) => Vec::new(),
        }
    }

    /// The children of every statement of a block, in order.
    pub(crate) fn block_expressions(&self, block: &BlockNode) -> Vec<BodyExpressionId> {
        block.statements.iter().flat_map(|s| self.statement_children(*s)).collect()
    }

    /// The value of each `break` of the `loop` whose body is `body`: the ones written in it, outside the closures it writes and the
    /// loops inside it (a `break` there ends that loop). A `loop` yields the join of these, as a block yields its tail.
    pub(crate) fn breaks_of_loop(&self, body: &BlockNode) -> Vec<BodyExpressionId> {
        let mut pending = self.block_expressions(body);
        let mut breaks = Vec::new();
        while let Some(expression) = pending.pop() {
            match &self.design.expression_node(expression).kind {
                BodyExpressionKind::Closure { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::For { .. } => continue,
                BodyExpressionKind::Break(Some(value)) => breaks.push(*value),
                _ => {}
            }
            pending.extend(self.expression_children(&self.design.expression_node(expression).kind));
        }
        breaks
    }

    /// `id` and everything below it, pre-order.
    pub(crate) fn descendants_depth_first(&self, id: BodyExpressionId, out: &mut Vec<BodyExpressionId>) {
        crate::stack::Stack::deep(|| {
            out.push(id);
            for c in self.expression_children(&self.design.expression_node(id).kind) {
                self.descendants_depth_first(c, out);
            }
        })
    }

    /// Every path written in the expression `root`, in source order: those of its types, patterns, generic arguments and blocks
    /// included, which are no expressions of it.
    pub(crate) fn paths_in(&self, root: BodyExpressionId) -> Vec<PathId> {
        Refs::of_expression(root).paths_under(self.design)
    }

    /// Every path written in the declaration `root`, its signature and its body, in source order.
    pub(crate) fn paths_in_declaration(&self, root: DeclarationId) -> Vec<PathId> {
        Refs::of_declaration(root).paths_under(self.design)
    }

    /// The statements under `stmts`, each followed by those nested in it at any depth: in its blocks, its arms and its loops, and in
    /// a block that is an operand, an argument or the body of a closure. In source order. Items inside a block are declarations of their
    /// own and are not entered.
    pub(crate) fn nested_statements(&self, stmts: &[BodyStatementId]) -> Vec<BodyStatementId> {
        let mut out = Vec::new();
        for s in stmts {
            self.walk_statement(*s, &mut out);
        }
        out
    }

    /// The statements written in the expression `id`, as [`BodyWalk::nested_statements`] gives those of a statement.
    pub(crate) fn statements_in(&self, id: BodyExpressionId) -> Vec<BodyStatementId> {
        let mut out = Vec::new();
        self.walk_expression(id, &mut out);
        out
    }

    /// Push `id` and every statement nested in it.
    fn walk_statement(&self, id: BodyStatementId, out: &mut Vec<BodyStatementId>) {
        out.push(id);
        for expression in self.statement_own_expressions(id) {
            self.walk_expression(expression, out);
        }
        if let BodyStatementKind::Let { else_: Some(block), .. } = &self.design.statement_node(id).kind {
            self.walk_block(block, out);
        }
    }

    /// Push every statement of `block`, each followed by those nested in it.
    fn walk_block(&self, block: &BlockNode, out: &mut Vec<BodyStatementId>) {
        for s in &block.statements {
            self.walk_statement(*s, out);
        }
    }

    /// Push the statements nested in the expression `id`, on a deep stack.
    fn walk_expression(&self, id: BodyExpressionId, out: &mut Vec<BodyStatementId>) {
        crate::stack::Stack::deep(|| self.walk_expression_inner(id, out))
    }

    /// The statements nested in the expression `id`: those of the block it holds, and those of its sub-expressions.
    fn walk_expression_inner(&self, id: BodyExpressionId, out: &mut Vec<BodyStatementId>) {
        match &self.design.expression_node(id).kind {
            BodyExpressionKind::Block(body) | BodyExpressionKind::Loop { body } => self.walk_block(body, out),
            BodyExpressionKind::While { condition: head, body } | BodyExpressionKind::For { iter: head, body, .. } => {
                self.walk_expression(*head, out);
                self.walk_block(body, out);
            }
            BodyExpressionKind::If { condition, then, else_ } => {
                self.walk_expression(*condition, out);
                self.walk_block(then, out);
                if let Some(e) = else_ {
                    self.walk_expression(*e, out);
                }
            }
            kind => {
                for child in self.expression_children(kind) {
                    self.walk_expression(child, out);
                }
            }
        }
    }
}

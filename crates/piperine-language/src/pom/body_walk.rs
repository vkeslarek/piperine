//! The walks over the bodies of a design: the expression tree below a node, and the
//! statements nested in a block.

use super::body::{BlockNode, BodyExpressionKind, BodyStatementKind};
use super::Design;
use super::ids::{BodyExpressionId, BodyStatementId};

/// The walks over the expressions and statements of one design.
pub(crate) struct BodyWalk<'design> {
    design: &'design Design,
}

impl<'design> BodyWalk<'design> {
    /// The walks over `design`.
    pub(crate) fn new(design: &'design Design) -> Self {
        BodyWalk { design }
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

    /// `id` and everything below it, pre-order.
    pub(crate) fn descendants_depth_first(&self, id: BodyExpressionId, out: &mut Vec<BodyExpressionId>) {
        crate::stack::Stack::deep(|| {
            out.push(id);
            for c in self.expression_children(&self.design.expression_node(id).kind) {
                self.descendants_depth_first(c, out);
            }
        })
    }

    /// The statements under `stmts`, each followed by those nested in it
    /// (blocks, `if`, `match`, loops), in source order. Items inside a block are
    /// declarations of their own and are not entered.
    pub(crate) fn nested_statements(&self, stmts: &[BodyStatementId]) -> Vec<BodyStatementId> {
        let mut out = Vec::new();
        for s in stmts {
            self.walk_statement(*s, &mut out);
        }
        out
    }

    /// Push `id` and every statement nested in it.
    fn walk_statement(&self, id: BodyStatementId, out: &mut Vec<BodyStatementId>) {
        out.push(id);
        match &self.design.statement_node(id).kind {
            BodyStatementKind::Expression { expression: expr, .. } => self.walk_expression(*expr, out),
            BodyStatementKind::Let { initial_value: init, else_, .. } => {
                if let Some(e) = init {
                    self.walk_expression(*e, out);
                }
                if let Some(b) = else_ {
                    self.walk_block(b, out);
                }
            }
            BodyStatementKind::Item(_)
            | BodyStatementKind::Contribution { .. }
            | BodyStatementKind::Commit { .. }
            | BodyStatementKind::Empty
            | BodyStatementKind::Signal(_)
            | BodyStatementKind::Reaction(_) => {}
        }
    }

    /// The `break`s and `continue`s of the loop whose body is `body` that stand in an operand: a condition, a bound, an argument,
    /// the right side of an assignment, the value of a `let`. The others are statements of the body, or of the arms and blocks its
    /// statements are.
    pub(crate) fn exits_in_operands(&self, body: &BlockNode) -> Vec<BodyExpressionId> {
        let mut out = Vec::new();
        self.exits_below_block(body, false, &mut out);
        out
    }

    /// The `break`s and `continue`s in `expression` that leave the loop around it.
    pub(crate) fn exits_in(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        let mut out = Vec::new();
        self.exits_below(expression, true, &mut out);
        out
    }

    /// `exits_below` of every statement of `block`.
    fn exits_below_block(&self, block: &BlockNode, operand: bool, out: &mut Vec<BodyExpressionId>) {
        for statement in &block.statements {
            let is_expression = matches!(self.design.statement_node(*statement).kind, BodyStatementKind::Expression { .. });
            for own in self.statement_own_expressions(*statement) {
                self.exits_below(own, operand || !is_expression, out);
            }
            if let BodyStatementKind::Let { else_: Some(otherwise), .. } = &self.design.statement_node(*statement).kind {
                self.exits_below_block(otherwise, operand, out);
            }
        }
    }

    /// Pushes the exits at and below `id` that leave the loop around it and stand in an operand; all of them when `id` is an
    /// `operand` itself.
    fn exits_below(&self, id: BodyExpressionId, operand: bool, out: &mut Vec<BodyExpressionId>) {
        crate::stack::Stack::deep(|| match &self.design.expression_node(id).kind {
            BodyExpressionKind::Break(_) | BodyExpressionKind::Continue => out.extend(operand.then_some(id)),
            BodyExpressionKind::Parenthesized(inner) => self.exits_below(*inner, operand, out),
            BodyExpressionKind::Block(block) => self.exits_below_block(block, operand, out),
            BodyExpressionKind::If { condition, then, else_ } => {
                self.exits_below(*condition, true, out);
                self.exits_below_block(then, operand, out);
                if let Some(otherwise) = else_ {
                    self.exits_below(*otherwise, operand, out);
                }
            }
            BodyExpressionKind::Match { scrutinee, arms } => {
                self.exits_below(*scrutinee, true, out);
                for arm in arms {
                    if let Some(guard) = arm.guard {
                        self.exits_below(guard, true, out);
                    }
                    self.exits_below(arm.body, operand, out);
                }
            }
            // the exits of the body of a loop are its own, those of its head leave the loop around it
            BodyExpressionKind::While { condition: head, .. } | BodyExpressionKind::For { iter: head, .. } => self.exits_below(*head, true, out),
            BodyExpressionKind::Loop { .. } | BodyExpressionKind::Closure { .. } => {}
            kind => self.expression_children(kind).into_iter().for_each(|child| self.exits_below(child, true, out)),
        })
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

    /// The statements nested in the expression `id`: those of its blocks, arms and parenthesised body.
    fn walk_expression_inner(&self, id: BodyExpressionId, out: &mut Vec<BodyStatementId>) {
        match &self.design.expression_node(id).kind {
            BodyExpressionKind::Block(b) | BodyExpressionKind::Loop { body: b } | BodyExpressionKind::While { body: b, .. } | BodyExpressionKind::For { body: b, .. } => {
                self.walk_block(b, out)
            }
            BodyExpressionKind::If { then, else_, .. } => {
                self.walk_block(then, out);
                if let Some(e) = else_ {
                    self.walk_expression(*e, out);
                }
            }
            BodyExpressionKind::Match { arms, .. } => {
                for a in arms {
                    self.walk_expression(a.body, out);
                }
            }
            BodyExpressionKind::Parenthesized(inner) => self.walk_expression(*inner, out),
            _ => {}
        }
    }
}

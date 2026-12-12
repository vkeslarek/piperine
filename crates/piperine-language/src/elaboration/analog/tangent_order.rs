//! The order of tangent the `ddx` calls of a loop that stays a loop read (§14.2.3): a `ddx` reads the first tangent of what
//! its argument holds, so its order is one more than the order of the `ddx` its argument holds, written inside it or held by
//! a local the loop writes from one. The twins of the loop's locals are made up to the highest such order and no further
//! (`loop_tangents.rs`), so the code they print grows with the number of `ddx` calls, not with its power.

use std::collections::BTreeMap;

use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementKind, BodyWalk, DeclarationId, Design, LanguageItem, PatternId, PomResolution};
use crate::types::{Callee, Types};

/// What the `ddx` calls of one loop body read: the highest order of tangent one of them reads.
pub(in crate::elaboration) struct TangentReach {
    /// The highest order of tangent a `ddx` of the body reads: 0 with no `ddx`, 1 when every `ddx` reads values that hold none.
    pub(in crate::elaboration) order: usize,
    /// Whether a `ddx` reads, through a local the loop writes, a value made from its own result: its order grows with the
    /// iterations, and no twins of a fixed order hold it.
    pub(in crate::elaboration) unbounded: bool,
}

/// Reads the order of tangent of the expressions of one loop body: what each local the body writes holds, found by joining
/// the order of every value written to it until nothing changes.
pub(in crate::elaboration) struct TangentOrder<'d, 't> {
    /// The design the body is part of.
    design: &'d Design,
    /// The types of the design, which name the callee of each call.
    types: &'t Types<'d>,
    /// The highest order of tangent each local the body writes can hold.
    carried: BTreeMap<DeclarationId, usize>,
}

impl<'d, 't> TangentOrder<'d, 't> {
    /// The reader over `design`, with no local written yet.
    pub(in crate::elaboration) fn new(design: &'d Design, types: &'t Types<'d>) -> Self {
        TangentOrder { design, types, carried: BTreeMap::new() }
    }

    /// What the `ddx` calls of `body` read. The order a local holds is joined from every value written to it (a `let`, an
    /// assignment, a pattern over a scrutinee, the variable of a `for`) until it no longer rises; a local whose order passes
    /// the number of calls holds a value made from its own `ddx`, which is unbounded.
    pub(in crate::elaboration) fn of_body(mut self, body: &BlockNode) -> TangentReach {
        let walk = BodyWalk::new(self.design);
        let mut expressions = Vec::new();
        let mut writes = Vec::new();
        for statement in walk.nested_statements(&body.statements) {
            if let BodyStatementKind::Let { pattern, initial_value: Some(value), .. } = &self.design.statement_node(statement).kind {
                writes.push((self.pattern_bindings(*pattern), *value));
            }
            for own in walk.statement_own_expressions(statement) {
                walk.descendants_depth_first(own, &mut expressions);
            }
        }
        // a nested statement's expressions are met under the statement around it and again as its own
        expressions.sort_unstable();
        expressions.dedup();
        let calls: Vec<BodyExpressionId> = expressions.iter().copied().filter(|expression| self.is_ddx(*expression)).collect();
        for expression in &expressions {
            writes.extend(self.writes_of(*expression));
        }
        // a chain of distinct calls holds an order of at most their number, so a local that passes it is a cycle through a `ddx`
        while self.join_writes(&writes) && self.carried.values().all(|held| *held <= calls.len()) {}
        let order = calls.iter().map(|call| self.order_of(*call)).max().unwrap_or(0);
        let unbounded = order > calls.len() || self.carried.values().any(|held| *held > calls.len());
        TangentReach { order: order.min(calls.len()), unbounded }
    }

    /// Joins the order of each value of `writes` into the locals it is written to; whether one of them rose.
    fn join_writes(&mut self, writes: &[(Vec<DeclarationId>, BodyExpressionId)]) -> bool {
        let mut rose = false;
        for (bindings, value) in writes {
            let order = self.order_of(*value);
            for binding in bindings {
                let held = self.carried.entry(*binding).or_insert(0);
                if order > *held {
                    *held = order;
                    rose = true;
                }
            }
        }
        rose
    }

    /// The locals the expression `expression` writes and the value each is written from: the target of an assignment, the
    /// names of a pattern over its scrutinee, the variable of a `for` over what it iterates.
    fn writes_of(&self, expression: BodyExpressionId) -> Vec<(Vec<DeclarationId>, BodyExpressionId)> {
        match &self.design.expression_node(expression).kind {
            BodyExpressionKind::Assign { left, right, .. } => self.assigned_binding(*left).map(|binding| (vec![binding], *right)).into_iter().collect(),
            BodyExpressionKind::Let { pattern, expression: value } | BodyExpressionKind::For { pattern, iter: value, .. } => vec![(self.pattern_bindings(*pattern), *value)],
            BodyExpressionKind::Match { scrutinee, arms } => arms.iter().map(|arm| (self.pattern_bindings(arm.pattern), *scrutinee)).collect(),
            _ => Vec::new(),
        }
    }

    /// The local an assignment target writes: the root of its fields and elements.
    fn assigned_binding(&self, target: BodyExpressionId) -> Option<DeclarationId> {
        match &self.design.expression_node(target).kind {
            BodyExpressionKind::Path(_) => self.local_of(target),
            BodyExpressionKind::Field { expression, .. } | BodyExpressionKind::Index { expression, .. } | BodyExpressionKind::Parenthesized(expression) => self.assigned_binding(*expression),
            _ => None,
        }
    }

    /// The declaration the path expression `expression` names.
    fn local_of(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(expression).kind else { return None };
        match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
            Some(PomResolution::Declaration(binding)) => Some(binding),
            _ => None,
        }
    }

    /// The names the pattern `pattern` binds.
    fn pattern_bindings(&self, pattern: PatternId) -> Vec<DeclarationId> {
        let mut bound = Vec::new();
        let mut open = vec![pattern];
        while let Some(at) = open.pop() {
            match &self.design.pattern_node(at).kind {
                BodyPatternKind::Identifier { sub, binding, .. } => {
                    bound.push(*binding);
                    open.extend(sub);
                }
                BodyPatternKind::Tuple(items) | BodyPatternKind::Or(items) | BodyPatternKind::Array(items) | BodyPatternKind::TupleStruct { patterns: items, .. } => open.extend(items),
                BodyPatternKind::Struct { fields, .. } => {
                    bound.extend(fields.iter().filter_map(|field| field.binding));
                    open.extend(fields.iter().filter_map(|field| field.pattern));
                }
                BodyPatternKind::Wild | BodyPatternKind::Rest | BodyPatternKind::Literal(_) | BodyPatternKind::Path(_) | BodyPatternKind::Range { .. } => {}
            }
        }
        bound
    }

    /// Whether `expression` is a call of `ddx`.
    fn is_ddx(&self, expression: BodyExpressionId) -> bool {
        matches!(self.types.callee(expression), Some(Callee::CoreFunction(LanguageItem::Ddx)))
    }

    /// The highest order of tangent the value of `expression` holds: one more than its argument's for a `ddx`, what a local
    /// holds for a name, the highest of its parts for anything else.
    fn order_of(&self, expression: BodyExpressionId) -> usize {
        crate::stack::Stack::deep(|| {
            let kind = &self.design.expression_node(expression).kind;
            if self.is_ddx(expression)
                && let BodyExpressionKind::Call { arguments, .. } = kind
                && let Some(argument) = arguments.first()
            {
                return 1 + self.order_of(argument.value);
            }
            if let Some(binding) = self.local_of(expression) {
                return self.carried.get(&binding).copied().unwrap_or(0);
            }
            BodyWalk::new(self.design).expression_children(kind).into_iter().map(|child| self.order_of(child)).max().unwrap_or(0)
        })
    }
}

//! The part of an `analog` block that computes some of its `let`s: what a parent's read of `inst.analog.name` lowers (part III
//! §8.2.8). A contribution, a call for its effect and a `let` nothing wanted reads are left out, so the reader places no site the
//! value does not need; what is kept is lowered as written, under its own control flow.

use std::collections::BTreeSet;

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, BodyStatementKind, BodyWalk, DeclarationId, Design, PatternId, PomResolution};

/// The statements of an `analog` block left out when it is lowered for some of its `let`s.
#[derive(Debug)]
pub(in crate::elaboration) struct AnalogSlice {
    dropped: BTreeSet<BodyStatementId>,
    /// The expressions of the statements kept, with those of every block inside them.
    kept: Vec<BodyExpressionId>,
}

impl AnalogSlice {
    /// The slice of the block `statements` that computes the `let`s `targets` bind.
    pub(in crate::elaboration) fn of(design: &Design, statements: &[BodyStatementId], targets: &BTreeSet<DeclarationId>) -> Self {
        let mut builder = SliceBuilder { design, needed: targets.clone() };
        // the reads of a kept statement make their own `let`s wanted: until no statement adds one
        loop {
            let before = builder.needed.len();
            builder.want(statements, false);
            if builder.needed.len() == before {
                break;
            }
        }
        let mut slice = AnalogSlice { dropped: BTreeSet::new(), kept: Vec::new() };
        builder.drop_statements(statements, false, &mut slice);
        slice
    }

    /// Whether `statement` is left out.
    pub(in crate::elaboration) fn drops(&self, statement: BodyStatementId) -> bool {
        self.dropped.contains(&statement)
    }

    /// The expressions the kept statements write, at any depth of a control statement.
    pub(in crate::elaboration) fn kept_expressions(&self) -> &[BodyExpressionId] {
        &self.kept
    }
}

/// A statement that only steers which of the statements inside it run: the expressions it decides over and the statement lists
/// it holds.
struct ControlStatement {
    heads: Vec<BodyExpressionId>,
    blocks: Vec<Vec<BodyStatementId>>,
    /// Expressions that are a whole arm of a `match`, lowered as they are.
    arms: Vec<BodyExpressionId>,
    is_loop: bool,
}

/// The fixed point that finds what a slice keeps.
struct SliceBuilder<'d> {
    design: &'d Design,
    /// The bindings the targets depend on, the targets included.
    needed: BTreeSet<DeclarationId>,
}

impl SliceBuilder<'_> {
    /// Adds to the wanted bindings what the wanted statements of `statements` read; `in_loop` inside a loop that is kept, whose
    /// `break`s, `continue`s and `return`s are kept too.
    fn want(&mut self, statements: &[BodyStatementId], in_loop: bool) {
        for statement in statements {
            if self.is_effect(*statement) || !self.is_wanted(*statement, in_loop) {
                continue;
            }
            match self.control(*statement) {
                Some(control) => {
                    let loop_kept = in_loop || control.is_loop;
                    for head in control.heads.iter().chain(&control.arms) {
                        self.read(*head);
                    }
                    for block in &control.blocks {
                        self.want(block, loop_kept);
                    }
                }
                None => {
                    for expression in BodyWalk::new(self.design).statement_children(*statement) {
                        self.read(expression);
                    }
                }
            }
        }
    }

    /// Records every statement of `statements`, and of the lists of the kept control statements in it, that is left out.
    fn drop_statements(&self, statements: &[BodyStatementId], in_loop: bool, slice: &mut AnalogSlice) {
        for statement in statements {
            if self.is_effect(*statement) || !self.is_wanted(*statement, in_loop) {
                slice.dropped.insert(*statement);
                continue;
            }
            match self.control(*statement) {
                Some(control) => {
                    let loop_kept = in_loop || control.is_loop;
                    slice.kept.extend(control.heads.iter().chain(&control.arms).copied());
                    for block in &control.blocks {
                        self.drop_statements(block, loop_kept, slice);
                    }
                }
                None => slice.kept.extend(BodyWalk::new(self.design).statement_children(*statement)),
            }
        }
    }

    /// Whether `statement` acts and holds no value: a contribution, a commit.
    fn is_effect(&self, statement: BodyStatementId) -> bool {
        matches!(self.design.statement_node(statement).kind, BodyStatementKind::Contribution { .. } | BodyStatementKind::Commit { .. })
    }

    /// Whether `statement` binds or assigns a wanted binding, or leaves a kept loop.
    fn is_wanted(&self, statement: BodyStatementId, in_loop: bool) -> bool {
        let mut bound = BTreeSet::new();
        if let BodyStatementKind::Let { pattern, .. } = &self.design.statement_node(statement).kind {
            self.bindings_of(*pattern, &mut bound);
        }
        if bound.iter().any(|binding| self.needed.contains(binding)) {
            return true;
        }
        self.descendants(statement).iter().any(|expression| match &self.design.expression_node(*expression).kind {
            BodyExpressionKind::Assign { left, .. } => self.assigned_root(*left).is_some_and(|binding| self.needed.contains(&binding)),
            BodyExpressionKind::Break(_) | BodyExpressionKind::Continue | BodyExpressionKind::Return(_) => in_loop,
            _ => false,
        })
    }

    /// `statement` when it is an `if`, a `match`, a loop or a block written as a statement.
    fn control(&self, statement: BodyStatementId) -> Option<ControlStatement> {
        let BodyStatementKind::Expression { expression, .. } = &self.design.statement_node(statement).kind else { return None };
        self.control_expression(*expression)
    }

    /// The control form `expression` is.
    fn control_expression(&self, expression: BodyExpressionId) -> Option<ControlStatement> {
        let mut control = ControlStatement { heads: Vec::new(), blocks: Vec::new(), arms: Vec::new(), is_loop: false };
        match &self.design.expression_node(expression).kind {
            BodyExpressionKind::Parenthesized(inner) => return self.control_expression(*inner),
            BodyExpressionKind::Block(block) => control.blocks.push(block.statements.clone()),
            BodyExpressionKind::If { condition, then, else_ } => {
                control.heads.push(*condition);
                control.blocks.push(then.statements.clone());
                if let Some(otherwise) = else_ {
                    let nested = self.control_expression(*otherwise)?;
                    control.heads.extend(nested.heads);
                    control.blocks.extend(nested.blocks);
                    control.arms.extend(nested.arms);
                }
            }
            BodyExpressionKind::Match { scrutinee, arms } => {
                control.heads.push(*scrutinee);
                for arm in arms {
                    control.heads.extend(arm.guard);
                    match &self.design.expression_node(arm.body).kind {
                        BodyExpressionKind::Block(block) => control.blocks.push(block.statements.clone()),
                        _ => control.arms.push(arm.body),
                    }
                }
            }
            BodyExpressionKind::For { iter, body, .. } => {
                control.heads.push(*iter);
                control.blocks.push(body.statements.clone());
                control.is_loop = true;
            }
            BodyExpressionKind::While { condition, body } => {
                control.heads.push(*condition);
                control.blocks.push(body.statements.clone());
                control.is_loop = true;
            }
            BodyExpressionKind::Loop { body } => {
                control.blocks.push(body.statements.clone());
                control.is_loop = true;
            }
            _ => return None,
        }
        Some(control)
    }

    /// Every expression under `statement`.
    fn descendants(&self, statement: BodyStatementId) -> Vec<BodyExpressionId> {
        let walk = BodyWalk::new(self.design);
        let mut found = Vec::new();
        for expression in walk.statement_children(statement) {
            walk.descendants_depth_first(expression, &mut found);
        }
        found
    }

    /// Wants every binding `expression` names.
    fn read(&mut self, expression: BodyExpressionId) {
        let mut inside = Vec::new();
        BodyWalk::new(self.design).descendants_depth_first(expression, &mut inside);
        for each in inside {
            let BodyExpressionKind::Path(path) = &self.design.expression_node(each).kind else { continue };
            if let Some(PomResolution::Declaration(declaration)) = self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                self.needed.insert(declaration);
            }
        }
    }

    /// The binding the assignment target `place` writes: the name under its fields and indexes.
    fn assigned_root(&self, place: BodyExpressionId) -> Option<DeclarationId> {
        match &self.design.expression_node(place).kind {
            BodyExpressionKind::Parenthesized(inner) => self.assigned_root(*inner),
            BodyExpressionKind::Field { expression, .. } | BodyExpressionKind::Index { expression, .. } => self.assigned_root(*expression),
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(declaration)) => Some(declaration),
                _ => None,
            },
            _ => None,
        }
    }

    /// Adds every binding `pattern` introduces.
    fn bindings_of(&self, pattern: PatternId, bound: &mut BTreeSet<DeclarationId>) {
        match &self.design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { binding, sub, .. } => {
                bound.insert(*binding);
                if let Some(sub) = sub {
                    self.bindings_of(*sub, bound);
                }
            }
            BodyPatternKind::Tuple(parts) | BodyPatternKind::TupleStruct { patterns: parts, .. } | BodyPatternKind::Or(parts) | BodyPatternKind::Array(parts) => {
                for part in parts {
                    self.bindings_of(*part, bound);
                }
            }
            BodyPatternKind::Struct { fields, .. } => {
                for field in fields {
                    bound.extend(field.binding);
                    if let Some(inner) = field.pattern {
                        self.bindings_of(inner, bound);
                    }
                }
            }
            BodyPatternKind::Wild | BodyPatternKind::Rest | BodyPatternKind::Literal(_) | BodyPatternKind::Path(_) | BodyPatternKind::Range { .. } => {}
        }
    }
}

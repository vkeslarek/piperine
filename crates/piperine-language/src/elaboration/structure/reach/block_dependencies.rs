//! The def-use table of one `analog` block: for each of its statements the bindings it reads, the expressions it writes and the
//! statements inside it, and for each binding the statements that bind or assign it. One walk of the block builds it, the run
//! keeps it ([`BlockTables`]), and every slice of the block (`analog_slice.rs`) is read from it.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, Design, PatternId, PomResolution};

use super::analog_slice::AnalogSlice;

/// One statement of the block, or of a control statement of it.
#[derive(Debug)]
pub(in crate::elaboration) struct StatementDependencies {
    /// The place of the control statement that holds it, none at the top of the block.
    pub(in crate::elaboration) parent: Option<usize>,
    /// Whether it acts and holds no value: a contribution, a commit. No slice keeps it.
    pub(in crate::elaboration) effect: bool,
    /// Whether it sits inside a loop and holds a `break`, a `continue` or a `return`.
    pub(in crate::elaboration) leaves_loop: bool,
    /// The expressions it writes itself: of a control statement, what it decides over and its arms that are no block.
    pub(in crate::elaboration) expressions: Vec<BodyExpressionId>,
    /// The bindings `expressions` name.
    pub(in crate::elaboration) reads: Vec<DeclarationId>,
    /// The places of the statements of its blocks.
    pub(in crate::elaboration) children: Vec<usize>,
}

/// The def-use table of one `analog` block.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct BlockDependencies {
    /// The statements, in the order a walk of the block meets them: a control statement before the statements inside it.
    statements: Vec<StatementDependencies>,
    /// The place of each statement; one in a block that is an operand is part of the statement that writes it, and has its place.
    places: BTreeMap<BodyStatementId, usize>,
    /// The places of the statements that bind a binding, or assign it at any depth.
    defining_places: BTreeMap<DeclarationId, Vec<usize>>,
}

impl BlockDependencies {
    /// The table of the block `statements`.
    pub(in crate::elaboration) fn of(design: &Design, statements: &[BodyStatementId]) -> Self {
        let mut builder = TableBuilder { design, table: BlockDependencies::default() };
        for statement in statements {
            builder.add(*statement, None, false);
        }
        builder.table
    }

    /// The statement at `place`.
    pub(in crate::elaboration) fn statement(&self, place: usize) -> &StatementDependencies {
        &self.statements[place]
    }

    /// The place of `statement`, when the table holds it.
    pub(in crate::elaboration) fn place(&self, statement: BodyStatementId) -> Option<usize> {
        self.places.get(&statement).copied()
    }

    /// The places of the statements that bind or assign `binding`.
    pub(in crate::elaboration) fn defining_places(&self, binding: DeclarationId) -> &[usize] {
        self.defining_places.get(&binding).map_or(&[], Vec::as_slice)
    }
}

/// The tables and slices of the `analog` blocks a run reads `let`s of, each made once, and what they cost.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct BlockTables {
    /// The def-use table of each block read.
    tables: BTreeMap<DeclarationId, Rc<BlockDependencies>>,
    /// The slice of one `let`, by block and binding.
    slices: BTreeMap<(DeclarationId, DeclarationId), Rc<AnalogSlice>>,
    /// The `let`s of each block that some field read of the design names, found by one walk of the design.
    read_by_parents: Option<BTreeMap<DeclarationId, BTreeSet<DeclarationId>>>,
    /// How many statements the slices made so far keep, all together.
    steps: usize,
}

impl BlockTables {
    /// The table of the `analog` block `block`.
    fn table(&mut self, design: &Design, block: DeclarationId) -> Rc<BlockDependencies> {
        let table = self.tables.entry(block).or_insert_with(|| {
            let statements = match &design.declaration_data(block).kind {
                DeclarationKind::Behavior(behavior) => behavior.body.as_slice(),
                _ => &[],
            };
            Rc::new(BlockDependencies::of(design, statements))
        });
        Rc::clone(table)
    }

    /// The slice of `block` that computes the `let`s `targets` bind.
    pub(in crate::elaboration) fn slice(&mut self, design: &Design, block: DeclarationId, targets: &BTreeSet<DeclarationId>) -> Rc<AnalogSlice> {
        self.slice_with(design, block, targets, &BTreeSet::new())
    }

    /// The slice of `block` that computes the `let`s `targets` bind and the values the contributions `contributions` give.
    pub(in crate::elaboration) fn slice_with(&mut self, design: &Design, block: DeclarationId, targets: &BTreeSet<DeclarationId>, contributions: &BTreeSet<BodyStatementId>) -> Rc<AnalogSlice> {
        let slice = AnalogSlice::of(self.table(design, block), targets, contributions);
        self.steps += slice.steps();
        Rc::new(slice)
    }

    /// The slice of `block` that computes the `let` `binding` alone.
    pub(in crate::elaboration) fn slice_of_let(&mut self, design: &Design, block: DeclarationId, binding: DeclarationId) -> Rc<AnalogSlice> {
        if let Some(slice) = self.slices.get(&(block, binding)) {
            return Rc::clone(slice);
        }
        let slice = self.slice(design, block, &BTreeSet::from([binding]));
        self.slices.insert((block, binding), Rc::clone(&slice));
        slice
    }

    /// The `let`s of `block` that some field read of the design names.
    pub(in crate::elaboration) fn lets_read_by_parents(&mut self, design: &Design, block: DeclarationId) -> Vec<DeclarationId> {
        let read = self.read_by_parents.get_or_insert_with(|| {
            let mut read: BTreeMap<DeclarationId, BTreeSet<DeclarationId>> = BTreeMap::new();
            for index in 0..design.expression_count() {
                let Some(each) = design.analog_let_read(BodyExpressionId(index as u32)) else { continue };
                if let Some(block) = design.analog_let_block(each.binding) {
                    read.entry(block).or_default().insert(each.binding);
                }
            }
            read
        });
        read.get(&block).into_iter().flatten().copied().collect()
    }

    /// The slice of `block` that computes the `let` `binding` as it is at `point`, with the statements `point` stands in.
    pub(in crate::elaboration) fn slice_up_to(&mut self, design: &Design, block: DeclarationId, binding: DeclarationId, point: BodyStatementId) -> Rc<AnalogSlice> {
        let slice = AnalogSlice::up_to(self.table(design, block), binding, point);
        self.steps += slice.steps();
        Rc::new(slice)
    }

    /// How many tables were built.
    pub(in crate::elaboration) fn tables_built(&self) -> usize {
        self.tables.len()
    }

    /// How many statements the slices kept, all together.
    pub(in crate::elaboration) fn slice_steps(&self) -> usize {
        self.steps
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

/// What the expressions of a statement, and of every statement inside it, write: the bindings assigned and whether one leaves.
#[derive(Debug, Default)]
struct BlockStatementWrites {
    /// The bindings assigned.
    assigned: BTreeSet<DeclarationId>,
    /// Whether a `break`, a `continue` or a `return` is among them.
    leaves: bool,
}

/// The one walk of a block that fills its table.
struct TableBuilder<'d> {
    /// The design that holds the block.
    design: &'d Design,
    /// The table filled so far.
    table: BlockDependencies,
}

impl TableBuilder<'_> {
    /// Adds `statement`, held by the statement at `parent`, and the statements inside it; `in_loop` inside a loop.
    fn add(&mut self, statement: BodyStatementId, parent: Option<usize>, in_loop: bool) -> BlockStatementWrites {
        crate::stack::Stack::deep(|| self.add_on_deep_stack(statement, parent, in_loop))
    }

    /// The body of [`add`](Self::add).
    fn add_on_deep_stack(&mut self, statement: BodyStatementId, parent: Option<usize>, in_loop: bool) -> BlockStatementWrites {
        let design = self.design;
        let node = &design.statement_node(statement).kind;
        let effect = matches!(node, BodyStatementKind::Contribution { .. } | BodyStatementKind::Commit { .. });
        let place = self.table.statements.len();
        self.table.places.insert(statement, place);
        self.table.statements.push(StatementDependencies { parent, effect, leaves_loop: false, expressions: Vec::new(), reads: Vec::new(), children: Vec::new() });
        if let Some(parent) = parent {
            self.table.statements[parent].children.push(place);
        }
        let mut writes = BlockStatementWrites::default();
        let control = if effect { None } else { self.control(statement) };
        let expressions = match control {
            Some(control) => {
                let loop_inside = in_loop || control.is_loop;
                for block in &control.blocks {
                    for inside in block {
                        let inner = self.add(*inside, Some(place), loop_inside);
                        writes.assigned.extend(inner.assigned);
                        writes.leaves |= inner.leaves;
                    }
                }
                control.heads.into_iter().chain(control.arms).collect()
            }
            None => BodyWalk::new(design).statement_children(statement),
        };
        for inside in expressions.iter().flat_map(|expression| BodyWalk::new(design).statements_in(*expression)) {
            self.table.places.insert(inside, place);
        }
        let mut reads = BTreeSet::new();
        for each in self.descendants(&expressions) {
            match &design.expression_node(each).kind {
                BodyExpressionKind::Assign { left, .. } => writes.assigned.extend(self.assigned_root(*left)),
                BodyExpressionKind::Break(_) | BodyExpressionKind::Continue | BodyExpressionKind::Return(_) => writes.leaves = true,
                BodyExpressionKind::Path(path) => {
                    if let Some(PomResolution::Declaration(declaration)) = design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                        reads.insert(declaration);
                    }
                }
                _ => {}
            }
        }
        let mut defined = writes.assigned.clone();
        if let BodyStatementKind::Let { pattern, .. } = node {
            self.bindings_of(*pattern, &mut defined);
        }
        for binding in defined {
            self.table.defining_places.entry(binding).or_default().push(place);
        }
        let entry = &mut self.table.statements[place];
        entry.leaves_loop = in_loop && writes.leaves;
        entry.expressions = expressions;
        entry.reads = reads.into_iter().collect();
        writes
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

    /// `expressions` and everything below them.
    fn descendants(&self, expressions: &[BodyExpressionId]) -> Vec<BodyExpressionId> {
        let walk = BodyWalk::new(self.design);
        let mut found = Vec::new();
        for expression in expressions {
            walk.descendants_depth_first(*expression, &mut found);
        }
        found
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

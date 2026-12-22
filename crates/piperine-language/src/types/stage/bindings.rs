//! The value each binding of a design stands for: a `let` (a `let … else` too), the pattern of an `if let` or a `while let`,
//! the arm of a `match`, the pattern of a `for` (an element of what it iterates), a block's or a generation's. A closure's or
//! a function's parameter stands for no value of its own: it is given its argument, which the call that gives it reads. A read of a
//! binding has the stage of that value (Part I §3: "the stage of a function's result is the latest stage of what the call
//! reads", and a `let` is read through). Continuity is the stage of a read: it reads the solve (`Stage::reads_the_solve`).

use std::collections::BTreeMap;

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind, Design, GenerationData, PatternId, PomResolution};

use super::held::PartStep;

/// The expression each binding of a design stands for, built once from the POM, which it only reads.
#[derive(Debug)]
pub(in crate::types) struct BindingValues {
    /// The value of each binding: the component of a tuple expression a tuple pattern takes apart, else the whole value.
    values: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The part of its value each binding takes, as the steps into it (empty for the whole value); `None` for a part the
    /// pattern takes that no step names (the payload of a variant).
    parts: BTreeMap<DeclarationId, Option<Vec<PartStep>>>,
    /// The values assigned to each binding after it is bound (`g = later;`), in source order, each with whether the assignment is
    /// plain: a compound one (`g += x`) reads the value but yields none.
    assigned: BTreeMap<DeclarationId, Vec<(BodyExpressionId, bool)>>,
}

impl BindingValues {
    /// The bindings of every binding form of `design`: each `let` item and `let` statement, `if let`, `while let`, `match`
    /// arm, and `for` pattern, a block's or a generation's, which binds an element of what it iterates.
    pub(in crate::types) fn new(design: &Design) -> Self {
        let mut bindings = BindingValues { values: BTreeMap::new(), parts: BTreeMap::new(), assigned: BTreeMap::new() };
        for index in 0..design.declaration_count() {
            match &design.declaration_data(DeclarationId(index as u32)).kind {
                DeclarationKind::Let(item) => bindings.bind(design, item.pattern, item.value, Some(Vec::new())),
                DeclarationKind::Generation(GenerationData::For { pattern, iter, .. }) => bindings.bind(design, *pattern, *iter, Some(vec![PartStep::Element])),
                _ => {}
            }
        }
        for index in 0..design.statement_count() {
            if let BodyStatementKind::Let { pattern, initial_value: Some(value), .. } = &design.statement_node(BodyStatementId(index as u32)).kind {
                bindings.bind(design, *pattern, *value, Some(Vec::new()));
            }
        }
        for index in 0..design.expression_count() {
            match &design.expression_node(BodyExpressionId(index as u32)).kind {
                BodyExpressionKind::Let { pattern, expression } => bindings.bind(design, *pattern, *expression, Some(Vec::new())),
                BodyExpressionKind::Match { scrutinee, arms } => arms.iter().for_each(|arm| bindings.bind(design, arm.pattern, *scrutinee, Some(Vec::new()))),
                BodyExpressionKind::For { pattern, iter, .. } => bindings.bind(design, *pattern, *iter, Some(vec![PartStep::Element])),
                BodyExpressionKind::Assign { op, left, right } => bindings.assign(design, *left, *right, op.is_none()),
                _ => {}
            }
        }
        bindings
    }

    /// The values assigned to `binding` after it is bound, with whether each assignment is plain, in source order: a value of a
    /// local is the join of its initial value and of every value assigned to it (§1.2.11).
    pub(in crate::types) fn assigned_to(&self, binding: DeclarationId) -> &[(BodyExpressionId, bool)] {
        self.assigned.get(&binding).map_or(&[], Vec::as_slice)
    }

    /// Records `right` as a value assigned to the local `left` names, when `left` names one as a whole (through parentheses).
    fn assign(&mut self, design: &Design, left: BodyExpressionId, right: BodyExpressionId, plain: bool) {
        let target = design.same_value(left);
        let BodyExpressionKind::Path(path) = &design.expression_node(target).kind else { return };
        let Some(PomResolution::Declaration(binding)) = design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return };
        if matches!(design.declaration_data(binding).kind, DeclarationKind::Binding(_)) {
            self.assigned.entry(binding).or_default().push((right, plain));
        }
    }

    /// The expression `binding` stands for; `None` for a name that is no binding of a value (a parameter, an item).
    pub(in crate::types) fn value_of(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        self.values.get(&binding).copied()
    }

    /// The part of its value `binding` takes, as the steps into it (empty for the whole value); `None` for a part no step
    /// names, which may be any part.
    pub(in crate::types) fn part_of(&self, binding: DeclarationId) -> Option<&[PartStep]> {
        match self.parts.get(&binding) {
            Some(Some(steps)) => Some(steps),
            Some(None) => None,
            None => Some(&[]),
        }
    }

    /// Every binding of `pattern` stands for `value`, the part `taken` of it; the components of a tuple pattern for the
    /// matching components of a tuple expression, else for the components of `value` by their step, as the fields of a
    /// struct pattern are.
    fn bind(&mut self, design: &Design, pattern: PatternId, value: BodyExpressionId, taken: Option<Vec<PartStep>>) {
        let step = |taken: &Option<Vec<PartStep>>, next: PartStep| taken.clone().map(|mut steps| {
            steps.push(next);
            steps
        });
        match &design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { binding, sub, .. } => {
                self.values.insert(*binding, value);
                self.parts.insert(*binding, taken.clone());
                if let Some(sub) = sub {
                    self.bind(design, *sub, value, taken);
                }
            }
            BodyPatternKind::Tuple(items) => match &design.expression_node(value).kind {
                BodyExpressionKind::Tuple(values) if values.len() == items.len() && taken.as_ref().is_some_and(Vec::is_empty) => {
                    items.iter().zip(values).for_each(|(item, component)| self.bind(design, *item, *component, Some(Vec::new())))
                }
                _ => items.iter().enumerate().for_each(|(index, item)| self.bind(design, *item, value, step(&taken, PartStep::Field(index.to_string())))),
            },
            BodyPatternKind::Array(items) => items.iter().for_each(|item| self.bind(design, *item, value, step(&taken, PartStep::Element))),
            BodyPatternKind::Or(items) => items.iter().for_each(|item| self.bind(design, *item, value, taken.clone())),
            BodyPatternKind::TupleStruct { patterns: items, .. } => items.iter().for_each(|item| self.bind(design, *item, value, None)),
            BodyPatternKind::Struct { fields, .. } => {
                for field in fields {
                    let taken = step(&taken, PartStep::Field(field.name.text.clone()));
                    match (field.pattern, field.binding) {
                        (Some(sub), _) => self.bind(design, sub, value, taken),
                        (None, Some(binding)) => {
                            self.values.insert(binding, value);
                            self.parts.insert(binding, taken);
                        }
                        (None, None) => {}
                    }
                }
            }
            BodyPatternKind::Wild | BodyPatternKind::Rest | BodyPatternKind::Literal(_) | BodyPatternKind::Path(_) | BodyPatternKind::Range { .. } => {}
        }
    }
}

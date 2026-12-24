//! The value each binding of a design stands for: a `let`, the pattern of an `if let`, the arm of a `match`. A read of a
//! binding has the stage of that value (Part I §3: "the stage of a function's result is the latest stage of what the call
//! reads", and a `let` is read through). Continuity (`types/analog/continuity.rs`) follows the same map.

use std::collections::BTreeMap;

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind, Design, PatternId};

/// The expression each binding of a design stands for, built once from the POM, which it only reads.
#[derive(Debug)]
pub(in crate::types) struct BindingValues {
    /// The value of each binding: the component of a tuple expression a tuple pattern takes apart, else the whole value.
    values: BTreeMap<DeclarationId, BodyExpressionId>,
}

impl BindingValues {
    /// The bindings of every `let` item, `let` statement, `if let` and `match` arm of `design`.
    pub(in crate::types) fn new(design: &Design) -> Self {
        let mut bindings = BindingValues { values: BTreeMap::new() };
        for index in 0..design.declaration_count() {
            if let DeclarationKind::Let(item) = &design.declaration_data(DeclarationId(index as u32)).kind {
                bindings.bind(design, item.pattern, item.value);
            }
        }
        for index in 0..design.statement_count() {
            if let BodyStatementKind::Let { pattern, initial_value: Some(value), .. } = &design.statement_node(BodyStatementId(index as u32)).kind {
                bindings.bind(design, *pattern, *value);
            }
        }
        for index in 0..design.expression_count() {
            match &design.expression_node(BodyExpressionId(index as u32)).kind {
                BodyExpressionKind::Let { pattern, expression } => bindings.bind(design, *pattern, *expression),
                BodyExpressionKind::Match { scrutinee, arms } => arms.iter().for_each(|arm| bindings.bind(design, arm.pattern, *scrutinee)),
                _ => {}
            }
        }
        bindings
    }

    /// The expression `binding` stands for; `None` for a name that is no binding of a value (a parameter, an item).
    pub(in crate::types) fn value_of(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        self.values.get(&binding).copied()
    }

    /// Every binding of `pattern` stands for `value`; the components of a tuple pattern for the matching components of a
    /// tuple expression.
    fn bind(&mut self, design: &Design, pattern: PatternId, value: BodyExpressionId) {
        match &design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { binding, sub, .. } => {
                self.values.insert(*binding, value);
                if let Some(sub) = sub {
                    self.bind(design, *sub, value);
                }
            }
            BodyPatternKind::Tuple(items) => match &design.expression_node(value).kind {
                BodyExpressionKind::Tuple(values) if values.len() == items.len() => items.iter().zip(values).for_each(|(item, component)| self.bind(design, *item, *component)),
                _ => items.iter().for_each(|item| self.bind(design, *item, value)),
            },
            BodyPatternKind::Or(items) => {
                items.iter().for_each(|item| self.bind(design, *item, value));
                self.join_alternatives(design, items, value);
            }
            BodyPatternKind::TupleStruct { patterns: items, .. } | BodyPatternKind::Array(items) => items.iter().for_each(|item| self.bind(design, *item, value)),
            BodyPatternKind::Wild | BodyPatternKind::Rest | BodyPatternKind::Literal(_) | BodyPatternKind::Path(_) | BodyPatternKind::Struct { .. } | BodyPatternKind::Range { .. } => {}
        }
    }

    /// A name the `alternatives` of an or-pattern over `value` take from different places holds any part of `value`: the
    /// alternative that matches decides which, and a read of the name resolves to the declaration of the last one.
    fn join_alternatives(&mut self, design: &Design, alternatives: &[PatternId], value: BodyExpressionId) {
        let Some((last, earlier)) = alternatives.split_last() else { return };
        let read = design.names_read_from(*last);
        for (name, bound) in earlier.iter().flat_map(|alternative| design.names_read_from(*alternative)) {
            let Some(read) = read.get(&name) else { continue };
            if self.values.get(&bound) != self.values.get(read) {
                self.values.insert(*read, value);
            }
        }
    }
}

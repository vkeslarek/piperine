//! The value each binding of a design stands for: a `let` (a `let … else` too), the pattern of an `if let` or a `while let`,
//! the arm of a `match`, the pattern of a `for` (an element of what it iterates), a block's or a generation's. A closure's or
//! a function's parameter stands for no value of its own: it is given its argument, which the call that gives it reads. A read of a
//! binding has the stage of that value (Part I §3: "the stage of a function's result is the latest stage of what the call
//! reads", and a `let` is read through). Continuity is the stage of a read: it reads the solve (`Stage::reads_the_solve`).

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{BlockNode, BodyWalk, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, BodyPatternKind, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind, Design, GenerationData, PatternId, PomResolution, StructClass};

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
    /// The conditions that reach an assignment of each binding and not its declaration: which value the binding holds is
    /// decided by them, so its stage joins theirs.
    reaching: BTreeMap<DeclarationId, Vec<BodyExpressionId>>,
    /// The values assigned to a field or an element of each binding (`s.f = later;`, `a[0] = later;`), in source order, each
    /// with the steps from the value to the part it was assigned to.
    assigned_parts: BTreeMap<DeclarationId, Vec<(BodyExpressionId, Vec<PartStep>)>>,
    /// The values every placement and template of the design binds to each param of a module (an alias's bindings among them):
    /// what a param holds is one of these, or its default where a placement leaves it out.
    given: BTreeMap<DeclarationId, Vec<BodyExpressionId>>,
    /// The params some placement or template leaves out, which then hold their default.
    left_out: BTreeSet<DeclarationId>,
    /// The modules some placement or template places: one placed nowhere is a top, whose params hold their defaults.
    placed: BTreeSet<DeclarationId>,
}

impl BindingValues {
    /// The bindings of every binding form of `design`: each `let` item and `let` statement, `if let`, `while let`, `match`
    /// arm, and `for` pattern, a block's or a generation's, which binds an element of what it iterates.
    pub(in crate::types) fn new(design: &Design) -> Self {
        let mut bindings = BindingValues { values: BTreeMap::new(), parts: BTreeMap::new(), assigned: BTreeMap::new(), assigned_parts: BTreeMap::new(), reaching: BTreeMap::new(), given: BTreeMap::new(), left_out: BTreeSet::new(), placed: BTreeSet::new() };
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
                BodyExpressionKind::Call { .. } | BodyExpressionKind::Struct { .. } => bindings.place(design, BodyExpressionId(index as u32)),
                _ => {}
            }
        }
        bindings.reach(design);
        bindings
    }

    /// Records, for each assigned binding, the condition of every `if`, `while`, `match` and `for` around one of its
    /// assignments that does not also hold its declaration, and, for an assignment in a loop, the conditions around each
    /// `break` and `continue` of that loop, which decide whether it runs.
    fn reach(&mut self, design: &Design) {
        if self.assigned.is_empty() {
            return;
        }
        let mut decisions: Vec<(BodyExpressionId, Vec<BodyExpressionId>)> = (0..design.expression_count() as u32)
            .map(BodyExpressionId)
            .filter_map(|expression| {
                let conditions = design.expression_node(expression).kind.conditions();
                (!conditions.is_empty()).then_some((expression, conditions))
            })
            .collect();
        decisions.extend(Self::exit_decisions(design, &decisions));
        for (binding, assigned) in &self.assigned {
            let declared = design.declaration_data(*binding).span;
            let mut found = Vec::new();
            for (value, _) in assigned {
                let at = design.expression_node(*value);
                for (decision, conditions) in &decisions {
                    let around = design.expression_node(*decision);
                    let holds = |start: usize, end: usize| around.span.start <= start && end <= around.span.end;
                    if around.owner != at.owner || !holds(at.span.start, at.span.end) || holds(declared.start, declared.end) {
                        continue;
                    }
                    // an assignment written inside a condition is not decided by it
                    let decided = conditions.iter().copied().filter(|condition| {
                        let span = design.expression_node(*condition).span;
                        !(span.start <= at.span.start && at.span.end <= span.end) && !found.contains(condition)
                    });
                    found.extend(decided.collect::<Vec<_>>());
                }
            }
            if !found.is_empty() {
                self.reaching.insert(*binding, found);
            }
        }
    }

    /// Each loop with a `break` or a `continue` of its own, with the conditions of `decisions` inside it around one of
    /// them: the loop's later statements and iterations run or not by them.
    fn exit_decisions(design: &Design, decisions: &[(BodyExpressionId, Vec<BodyExpressionId>)]) -> Vec<(BodyExpressionId, Vec<BodyExpressionId>)> {
        let within = |outer: BodyExpressionId, inner: BodyExpressionId| {
            let (outer, inner) = (design.expression_node(outer), design.expression_node(inner));
            outer.owner == inner.owner && outer.span.start <= inner.span.start && inner.span.end <= outer.span.end
        };
        (0..design.expression_count() as u32)
            .map(BodyExpressionId)
            .filter_map(|expression| {
                let body = match &design.expression_node(expression).kind {
                    BodyExpressionKind::While { body, .. } | BodyExpressionKind::For { body, .. } | BodyExpressionKind::Loop { body } => body,
                    _ => return None,
                };
                let exits = Self::exits_of(design, body);
                let mut conditions = Vec::new();
                for (decision, found) in decisions {
                    if within(expression, *decision) && *decision != expression && exits.iter().any(|exit| within(*decision, *exit)) {
                        conditions.extend(found.iter().copied());
                    }
                }
                (!conditions.is_empty()).then_some((expression, conditions))
            })
            .collect()
    }

    /// The `break`s and `continue`s of the loop whose body is `body`: those of no loop or closure inside it.
    fn exits_of(design: &Design, body: &BlockNode) -> Vec<BodyExpressionId> {
        let walk = BodyWalk::new(design);
        let mut pending = walk.block_expressions(body);
        let mut exits = Vec::new();
        while let Some(expr) = pending.pop() {
            match &design.expression_node(expr).kind {
                BodyExpressionKind::Closure { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::For { .. } => continue,
                BodyExpressionKind::Break(_) | BodyExpressionKind::Continue => exits.push(expr),
                _ => {}
            }
            pending.extend(walk.expression_children(&design.expression_node(expr).kind));
        }
        exits
    }

    /// The conditions that decide which of its values `binding` holds.
    pub(in crate::types) fn reaching(&self, binding: DeclarationId) -> &[BodyExpressionId] {
        self.reaching.get(&binding).map_or(&[], Vec::as_slice)
    }

    /// Record what the placement or template literal `expr` gives the params of the module it places, an alias's bindings among
    /// them, and the params it leaves out. A call through a template value is no placement of its own: the literal is.
    fn place(&mut self, design: &Design, expr: BodyExpressionId) {
        let (module, head, written) = match &design.expression_node(expr).kind {
            BodyExpressionKind::Struct { fields, class: StructClass::Template(module), .. } => (*module, expr, fields.clone()),
            BodyExpressionKind::Call { callee, params, .. } => {
                let head = design.same_value(*callee);
                let BodyExpressionKind::Path(path) = &design.expression_node(head).kind else { return };
                let module = match design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                    Some(PomResolution::Declaration(declaration)) => match &design.declaration_data(declaration).kind {
                        DeclarationKind::Module(_) => declaration,
                        DeclarationKind::Alias(_) => match design.alias_module(declaration) {
                            Some(module) => module,
                            None => return,
                        },
                        _ => return,
                    },
                    _ => return,
                };
                (module, head, params.clone().unwrap_or_default())
            }
            _ => return,
        };
        self.place_fields(design, module, head, &written);
    }

    /// Records what a placement of `module` whose head is `head` gives its params with the block `written`.
    pub(in crate::types) fn place_fields(&mut self, design: &Design, module: DeclarationId, head: BodyExpressionId, written: &[BodyFieldInitializer]) {
        self.placed.insert(module);
        let fields = design.fields_through_alias(design.alias_named_by(head), written);
        // the value of each param the placement writes, the first of a param written twice
        let mut written_for: BTreeMap<DeclarationId, BodyExpressionId> = BTreeMap::new();
        for field in &fields {
            if let PomResolution::Declaration(param) = field.resolution {
                written_for.entry(param).or_insert(field.value);
            }
        }
        for param in design.declaration_data(module).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::Param(_))) {
            match written_for.get(&param) {
                Some(value) => self.given.entry(param).or_default().push(*value),
                None => {
                    self.left_out.insert(param);
                }
            }
        }
    }

    /// Whether the param `param` may hold its default: some placement leaves it out, or its module is placed nowhere (a top).
    pub(in crate::types) fn holds_default(&self, param: DeclarationId, module: Option<DeclarationId>) -> bool {
        self.left_out.contains(&param) || module.is_none_or(|module| !self.placed.contains(&module))
    }

    /// The values the placements, templates and aliases of the design give the param `param`.
    pub(in crate::types) fn given_to(&self, param: DeclarationId) -> &[BodyExpressionId] {
        self.given.get(&param).map_or(&[], Vec::as_slice)
    }

    /// The values assigned to `binding` after it is bound, with whether each assignment is plain, in source order: a value of a
    /// local is the join of its initial value and of every value assigned to it (§1.2.11).
    pub(in crate::types) fn assigned_to(&self, binding: DeclarationId) -> &[(BodyExpressionId, bool)] {
        self.assigned.get(&binding).map_or(&[], Vec::as_slice)
    }

    /// The values assigned to a field or an element of `binding`, each with the steps to the part, in source order.
    pub(in crate::types) fn parts_assigned_to(&self, binding: DeclarationId) -> &[(BodyExpressionId, Vec<PartStep>)] {
        self.assigned_parts.get(&binding).map_or(&[], Vec::as_slice)
    }

    /// Records `right` as a value assigned to the local `left` names, as a whole or at the field or element `left` writes
    /// (through parentheses).
    fn assign(&mut self, design: &Design, left: BodyExpressionId, right: BodyExpressionId, plain: bool) {
        let mut target = design.same_value(left);
        let mut steps = Vec::new();
        let path = loop {
            match &design.expression_node(target).kind {
                BodyExpressionKind::Path(path) => break *path,
                BodyExpressionKind::Field { expression, name, .. } => {
                    steps.push(PartStep::Field(name.text.clone()));
                    target = design.same_value(*expression);
                }
                BodyExpressionKind::Index { expression, .. } => {
                    steps.push(PartStep::Element);
                    target = design.same_value(*expression);
                }
                _ => return,
            }
        };
        let Some(PomResolution::Declaration(binding)) = design.path_node(path).segments.last().map(|segment| segment.resolution) else { return };
        if !matches!(design.declaration_data(binding).kind, DeclarationKind::Binding(_)) {
            return;
        }
        if steps.is_empty() {
            self.assigned.entry(binding).or_default().push((right, plain));
        } else if plain {
            // the steps were read from the part to the value; a path is written from the value
            steps.reverse();
            self.assigned_parts.entry(binding).or_default().push((right, steps));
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
            BodyPatternKind::Or(items) => {
                items.iter().for_each(|item| self.bind(design, *item, value, taken.clone()));
                self.join_alternatives(design, items, value);
            }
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

    /// A name the `alternatives` of an or-pattern over `value` take from different places holds any part of `value`: the
    /// alternative that matches decides which, and a read of the name resolves to the declaration of the last one.
    fn join_alternatives(&mut self, design: &Design, alternatives: &[PatternId], value: BodyExpressionId) {
        let Some((last, earlier)) = alternatives.split_last() else { return };
        let read = design.names_read_from(*last);
        for (name, bound) in earlier.iter().flat_map(|alternative| design.names_read_from(*alternative)) {
            let Some(read) = read.get(&name) else { continue };
            if (self.values.get(&bound), self.parts.get(&bound)) != (self.values.get(read), self.parts.get(read)) {
                self.values.insert(*read, value);
                self.parts.insert(*read, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BindingValues;
    use crate::pom::{DeclarationId, DeclarationKind, Design};

    #[test]
    fn params_of_one_name_each_take_the_values_given_to_their_own_module() {
        // two modules with a param `k`: each holds what its own placements write, and a param written twice in one placement
        // holds the first value
        const SOURCE: &str = "module First(p: Electrical) { k: f64 = 0.0; }\nmodule Second(p: Electrical) { k: f64 = 0.0; }\n\
            module Top() { signal s: Electrical; let a = First(s) { k: 1.0 }; let b = Second(s) { k: 2.0 }; let c = First(s) { k: 3.0, k: 4.0 }; }\n";
        let design = Design::builder().source("top.msl", SOURCE).build();
        let bindings = BindingValues::new(&design);
        let given = |module: &str| {
            let module = (0..design.declaration_count() as u32)
                .map(DeclarationId)
                .find(|decl| matches!(design.declaration_data(*decl).kind, DeclarationKind::Module(_)) && design.declaration_data(*decl).name.as_ref().is_some_and(|n| n.text == module))
                .expect("the module");
            let param = design.declaration_data(module).children.iter().copied().find(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::Param(_))).expect("the param `k`");
            bindings.given_to(param).iter().map(|value| { let span = design.expression_node(*value).span; &SOURCE[span.start..span.end] }).collect::<Vec<_>>()
        };
        assert_eq!(given("First"), ["1.0", "3.0"]);
        assert_eq!(given("Second"), ["2.0"]);
    }
}

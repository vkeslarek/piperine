//! Items of a child read through a template (§8.4.8): `c0.cs`, where `c0` is placed through a callable param (`cell: C`,
//! `C: Fn(..)`), names an item of a module the POM does not name (only elaboration knows the one of a callable param). A node read needs no type of its own (`v(c0.sn)`); any other
//! item takes the type the context wants of it, the way an open literal does (§1.4.4): a typed `let`, a contribution, a
//! condition, the other operand of an operator, or the use that fixes a `let` bound to the read. That type is recorded
//! (`Types::template_item`), and the elaborator checks the concrete item has it, an instantiation error (§3 rule 9) when it
//! does not. A read nothing gives a type is `E0181`.

use crate::msl::{Diagnostic, Span};
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyPatternKind, FileId, PatternId, PomResolution};

use super::ModuleTyping;
use crate::types::CheckedType;

/// What a part of a tuple is among the reads through a template.
pub(in crate::types) enum TemplatePart {
    /// No such read.
    None,
    /// A read whose name a pattern gives, typed by the use of the name.
    Waits,
    /// A read nothing types, reported.
    Untyped,
}

impl ModuleTyping<'_, '_> {
    /// The read through a template `expr` stands for, typed yet or not: the read itself (`c0.cs`, an item the resolver could not
    /// name, of a child placed through a callable param), or the read a `let` with no type was bound to (through parentheses).
    /// `None` for any other expression.
    pub(in crate::types) fn template_read_of(&mut self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.template_read_of(inner),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(local)) => {
                    // a `let` of the body is typed where it is read first, whatever the order they are written in (§8.2); one written in
                    // generation is the read itself inside its loops only, the array of the reads outside them (§8.2.23)
                    self.type_module_let_read(local);
                    let read = self.state.modules.template_locals.get(&local).copied()?;
                    self.outside_loops(local, expr).is_empty().then_some(read)
                }
                _ => None,
            },
            BodyExpressionKind::Field { expression: receiver, resolution: res, .. } if !matches!(res, PomResolution::Declaration(_)) => {
                let instance = self.instance_read_through_template(receiver);
                let read = self.state.modules.template_reads.contains(&expr) || self.placed_through_a_value(instance);
                read.then_some(expr)
            }
            _ => None,
        }
    }

    /// Gives the read through a template `expr` stands for the type `expected` the context wants of it, when that is a value
    /// type: recorded for the elaborator, and the `let` bound to it takes it too. `false` when `expr` is no such read or the
    /// context wants a node (the read then stays a node).
    pub(in crate::types) fn fix_template_read(&mut self, expr: BodyExpressionId, expected: &CheckedType) -> bool {
        let Some(read) = self.template_read_of(expr) else { return false };
        if !expected.is_value() {
            return false;
        }
        if let Some(binding) = self.state.modules.open_template_reads.remove(&read) {
            let name = self.state.design.declaration_data(binding).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
            let (file, span) = (self.file_of_expression(read), self.state.design.expression_node(read).span);
            self.coded(file, "E0332", span, format!("the `let` `{name}` reads its own name through a value of its child (§8.2.16)"), "a `let` that reads itself");
            self.state.values.poison(binding);
            return true;
        }
        self.state.result.expressions[expr.index()] = Some(expected.clone());
        self.state.result.template_items.insert(read, expected.clone());
        self.state.result.expressions[read.index()] = Some(expected.clone());
        // each `let` between the use and the read (`let t = c0.cs; let u = t;`) is one name of the read
        let mut named = expr;
        while let Some(local) = self.template_local_of(named) {
            self.state.modules.template_locals.remove(&local);
            let held = match self.state.design.declaration_data(local).parent {
                Some(item) if matches!(self.state.design.declaration_data(item).kind, DeclarationKind::Let(_)) => self.generated_type(item, expected.clone()),
                _ => expected.clone(),
            };
            self.state.result.locals.insert(local, held);
            let Some(value) = self.analog().binding_initial_value(local) else { break };
            self.state.result.expressions[value.index()] = Some(expected.clone());
            self.retype_tuples_around(value, expected);
            named = value;
        }
        true
    }

    /// Settles each count of the declaration just typed that reads an item through a template where nothing else said the type of the item
    /// (§8.4.8): a count is a `usize`. It gives that type to the open integer literal beside the item (`let k = c.n + 1;`), whose type
    /// is the item's, and to a name taken from a tuple, which holds a value (§1.2.4). An item read alone keeps the type of its module.
    pub(in crate::types) fn settle_counts(&mut self) {
        let count_type = CheckedType::UnsignedInteger(64);
        for count in std::mem::take(&mut self.state.modules.counts) {
            let written = self.state.design.same_value(count);
            if self.waits_as_a_part_of_a_tuple(written) {
                self.fix_template_read(written, &count_type);
            }
            let Some(counted) = self.state.result.value_type(count).cloned() else { continue };
            if self.is_open_type_of_an_item(&counted) {
                self.expressions().meet_literals(count, &counted, &count_type);
            }
        }
    }

    /// Whether `ty` is the type of an integer literal nothing fixed yet, which an item read through a template has with it.
    pub(in crate::types) fn is_open_type_of_an_item(&self, ty: &CheckedType) -> bool {
        let open = self.state.literals.resolved(ty);
        open.is_open_integer() && self.state.result.template_items.values().any(|item| self.state.literals.resolved(item) == open)
    }

    /// Whether `expr` names a read through a template with no type yet by a name taken from a tuple, through every `let` between.
    fn waits_as_a_part_of_a_tuple(&self, expr: BodyExpressionId) -> bool {
        let locals = std::iter::successors(self.template_local_of(expr), |local| self.state.analog.bindings().value_of(*local).and_then(|value| self.template_local_of(value)));
        locals.into_iter().any(|local| self.is_taken_from_a_tuple(local))
    }

    /// The `let` with no type that `expr` names, bound to a read through a template.
    fn template_local_of(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.template_local_of(*inner),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(local)) if self.state.modules.template_locals.contains_key(&local) => Some(local),
                _ => None,
            },
            _ => None,
        }
    }

    /// A `let` with no type bound to `init`: when `init` is a read through a template, the first use that wants a value of it
    /// gives it its type.
    pub(in crate::types) fn wait_for_template_use(&mut self, binding: DeclarationId, init: BodyExpressionId) {
        if let Some(read) = self.template_read_of(init) {
            self.state.modules.template_locals.insert(binding, read);
        }
    }

    /// The names the pattern `pattern` of a `let` with no type takes out of the tuples written in its value `init`
    /// (`let (p, q) = (c0.cs, 1.0);`), each with its component: such a name is a `let` of the component, so the component may be a read
    /// through a template that waits for the use of the name.
    pub(in crate::types) fn take_tuple_apart(&mut self, pattern: PatternId, init: BodyExpressionId) -> Vec<(DeclarationId, BodyExpressionId)> {
        let design = self.state.design;
        let mut taken = Vec::new();
        let mut pending = vec![(pattern, init)];
        while let Some((pattern, value)) = pending.pop() {
            match &design.pattern_node(pattern).kind {
                BodyPatternKind::Identifier { binding, sub: None, resolution: PomResolution::Unresolved, .. } => taken.push((*binding, value)),
                BodyPatternKind::Tuple(parts) => {
                    let whole = design.inside_parentheses(value);
                    let BodyExpressionKind::Tuple(components) = &design.expression_node(whole).kind else { continue };
                    if parts.len() != components.len() {
                        continue;
                    }
                    for (place, (part, component)) in parts.iter().zip(components).enumerate() {
                        // a part with no name (`_`) has no use to wait for
                        if !matches!(design.pattern_node(*part).kind, BodyPatternKind::Identifier { sub: None, resolution: PomResolution::Unresolved, .. } | BodyPatternKind::Tuple(_)) {
                            continue;
                        }
                        self.state.modules.template_components.insert(*component, (value, place));
                        pending.push((*part, *component));
                    }
                }
                _ => {}
            }
        }
        taken
    }

    /// Whether `part`, a part of a tuple typed as the node a read through a template is until a context wants a value of it, stands for
    /// such a read: one a `let` takes apart by name waits for the use of the name, and so does a tuple the `let` takes apart that holds
    /// one (`let ((p, q), r) = ((c0.cs, 1.0), 2.0);`); any other has no type, `E0181`.
    pub(in crate::types) fn template_part(&mut self, part: BodyExpressionId) -> TemplatePart {
        if self.template_read_of(part).is_none() {
            return if self.holds_waiting_part(part) { TemplatePart::Waits } else { TemplatePart::None };
        }
        if self.state.modules.template_components.contains_key(&part) {
            return TemplatePart::Waits;
        }
        self.untyped_template_operand(part);
        TemplatePart::Untyped
    }

    /// Whether `part` is a tuple a `let` takes apart with a read through a template among its own parts, at any depth, that waits for the
    /// use of its name.
    fn holds_waiting_part(&mut self, part: BodyExpressionId) -> bool {
        if !self.state.modules.template_components.contains_key(&part) {
            return false;
        }
        let BodyExpressionKind::Tuple(parts) = self.state.design.expression_node(self.state.design.inside_parentheses(part)).kind.clone() else { return false };
        parts.into_iter().any(|inner| {
            let waits = self.state.modules.template_components.contains_key(&inner) && self.template_read_of(inner).is_some();
            waits || self.holds_waiting_part(inner)
        })
    }

    /// Whether the name `local` is one a tuple pattern takes from a tuple written in its `let`.
    fn is_taken_from_a_tuple(&self, local: DeclarationId) -> bool {
        self.state.analog.bindings().value_of(local).is_some_and(|value| self.state.modules.template_components.contains_key(&value))
    }

    /// Gives the component `component` of a tuple a `let` takes apart its type `found` in the type of the tuple, and of each around it.
    fn retype_tuples_around(&mut self, component: BodyExpressionId, found: &CheckedType) {
        let mut inner = (component, found.clone());
        while let Some((tuple, place)) = self.state.modules.template_components.get(&inner.0).copied() {
            let Some(CheckedType::Tuple(mut parts)) = self.state.result.expressions[tuple.index()].clone() else { return };
            let Some(part) = parts.get_mut(place) else { return };
            *part = inner.1;
            let whole = CheckedType::Tuple(parts);
            let written = self.state.design.inside_parentheses(tuple);
            self.state.result.expressions[written.index()] = Some(whole.clone());
            self.state.result.expressions[tuple.index()] = Some(whole.clone());
            inner = (tuple, whole);
        }
    }

    /// `E0181` at the read through a template of every `let` with no type that no expression names, by its name or as an item of an
    /// instance (`c.t`), so no use gives it a type (§8.4.8): a `let` of a module body and a statement alike.
    pub(in crate::types) fn report_unread_template_locals(&mut self) {
        let named: std::collections::BTreeSet<DeclarationId> = (0..self.state.design.expression_count())
            .filter_map(|index| self.state.design.name_or_item(BodyExpressionId(index as u32)))
            .filter(|named| self.state.modules.template_locals.contains_key(named))
            .collect();
        // a name taken from a tuple holds a value (§1.2.4), so a use that wants none leaves its read with no type too
        let held = |local: &DeclarationId, read: &BodyExpressionId| self.is_taken_from_a_tuple(*local) && !self.state.result.template_items.contains_key(read);
        let unread: Vec<BodyExpressionId> = self.state.modules.template_locals.iter().filter(|(local, read)| !named.contains(local) || held(local, read)).map(|(_, read)| *read).collect();
        for read in unread {
            let (file, span) = (self.file_of_expression(read), self.state.design.expression_node(read).span);
            self.report_untyped_template_read(file, span);
        }
    }

    /// Whether the receiver `recv` of a method call is a read through a template, which nothing gives a type: `E0181` at the read,
    /// the arguments typed for their own diagnostics.
    pub(in crate::types) fn untyped_template_receiver(&mut self, recv: BodyExpressionId, args: &[crate::pom::BodyArgument]) -> bool {
        if !self.untyped_template_operand(recv) {
            return false;
        }
        for arg in args {
            self.expressions().infer(arg.value);
        }
        true
    }

    /// Whether `operand` of a form that gives it no type (a method's receiver, the operand of `as`) is a read through a template:
    /// `E0181` at the read when it is.
    pub(in crate::types) fn untyped_template_operand(&mut self, operand: BodyExpressionId) -> bool {
        let Some(read) = self.template_read_of(operand) else { return false };
        self.expressions().infer(operand);
        let (file, span) = (self.file_of_expression(read), self.state.design.expression_node(read).span);
        self.report_untyped_template_read(file, span);
        true
    }

    /// `E0181` at the read through a template at `span` of `file`, which no context gave a type.
    fn report_untyped_template_read(&mut self, file: FileId, span: Span) {
        let message = "the type of an item of a child placed through a value cannot be inferred here: the text of the placement names no \
                       module, so the item takes its type from its use (§8.4.8); use it where a type is wanted, as an argument of a \
                       function or in a typed `let` of a block"
            .to_string();
        self.report(file, Diagnostic::new("E0181", message, span, "type not inferred"));
    }

    /// Whether a mismatch that found `found` at `span` of `file` holds a read through a template that no context gave a type:
    /// `E0181` is reported for it instead of a mismatch.
    pub(in crate::types) fn untyped_template_read(&mut self, file: FileId, span: Span, found: &str) -> bool {
        if found != CheckedType::AnyNode.name(self.state.design) {
            return false;
        }
        let Some(read) = self.state.modules.template_reads.iter().copied().find(|read| {
            let at = self.state.design.expression_node(*read).span;
            self.file_of_expression(*read) == file && span.start <= at.start && at.end <= span.end
        }) else {
            return false;
        };
        let at = self.state.design.expression_node(read).span;
        self.report_untyped_template_read(file, at);
        true
    }
}

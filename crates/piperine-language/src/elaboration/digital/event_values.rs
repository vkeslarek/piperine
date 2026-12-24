//! An event as a value (part IV §13 rules 3, 8 and 10): an `Event` is bound, assigned, passed, returned, held in an aggregate and
//! chosen by an `if` or a `match` like any value.
//!
//! Two things read one. The head of an `on`, a module-body `let` and the body of a function called there ask for the event
//! **itself**: its disjuncts (`events.rs`). A name, a parameter or a part of an aggregate stands there for its source, read in
//! the environment of the point it was bound at ([`EventSourceBinding`]), and a choice guards the event of each arm by the
//! condition that selects it. A reaction body and a guard ask whether it **fired** (§13 rule 2): there an `Event` is held as the
//! `bool` it reads as, evaluated once where it is bound, so a local, a parameter, a field and an arm need no source.
//!
//! A `cross` or an `at` placed in an `analog` block is a placement like any other there: its event is watched by no reaction, so
//! the `let` that holds it binds no local.

use std::rc::Rc;

use super::DigitalLowering;
use super::events::Disjunct;
use crate::elaboration::analog::expansion::Environment;
use crate::elaboration::constants::ConstEval;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::operand_exits::HeldOperand;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BinaryOperator, BodyExpressionId, BodyExpressionKind, BodyPatternKind, DeclarationId, PathId, PatternId, PomResolution};
use crate::types::{Builtin, CheckedType, Nominal, Substitution};
use piperine_ir::{Expression, ExpressionId as LoweredExpr, TypeConstant, ValueType};

/// What a name that holds an event stands for: the expression it was bound to and what the names of that expression stood for
/// there, so an assignment or a call made later changes nothing it reads.
#[derive(Clone)]
pub(in crate::elaboration) struct EventSourceBinding {
    /// The expression bound.
    source: BodyExpressionId,
    /// The environment of the point it was bound at.
    environment: Rc<Environment>,
    /// The generic arguments the source stands under: those of the function that writes it, not of the one that reads the name.
    substitution: Rc<Substitution>,
    /// The parts that lead from the source to what the name holds, outermost first: none for the whole of it.
    path: Vec<EventPart>,
    /// The assignment `part op= value` the binding is the outcome of, whose source is the part as it was; `None` for a value bound as
    /// it is.
    compound: Option<BodyExpressionId>,
    /// The parts of what the name holds that were assigned since, each with what it holds, the last one written last.
    assigned: Vec<(Vec<EventPart>, EventSourceBinding)>,
}

impl EventSourceBinding {
    /// `source` bound where `scope` stands, under the generic arguments `substitution`.
    fn here(scope: &ElaboratorScope, source: BodyExpressionId, substitution: &Substitution) -> EventSourceBinding {
        EventSourceBinding { source, environment: Rc::new(Environment::of(scope)), substitution: Rc::new(substitution.clone()), path: Vec::new(), compound: None, assigned: Vec::new() }
    }

    /// The part of this one that `path` leads to.
    pub(in crate::elaboration) fn part(&self, path: Vec<EventPart>) -> EventSourceBinding {
        EventSourceBinding { path: self.path.iter().cloned().chain(path).collect(), ..self.clone() }
    }

    /// The expression bound.
    pub(in crate::elaboration) fn source(&self) -> BodyExpressionId {
        self.source
    }

    /// The assignment `part op= value` whose outcome is bound, when one is.
    pub(super) fn compound(&self) -> Option<BodyExpressionId> {
        self.compound
    }

    /// The parts that lead from the source to what the name holds, outermost first.
    pub(super) fn path(&self) -> &[EventPart] {
        &self.path
    }

    /// The parts of what the name holds that were assigned since, the last one written last.
    pub(super) fn assigned(&self) -> &[(Vec<EventPart>, EventSourceBinding)] {
        &self.assigned
    }
}

/// One part of an aggregate that holds events.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::elaboration) enum EventPart {
    /// The field of a struct or of a tuple, by its name or its place as written after the `.`.
    Field(String),
    /// The field of a variant of an enum, which a pattern takes.
    Payload {
        /// The variant.
        variant: DeclarationId,
        /// The name or the place of the field.
        name: String,
    },
    /// The element of an array.
    Element(usize),
}

impl EventPart {
    /// The place of the part among `count` parts listed by position.
    fn position(&self, count: usize) -> Option<usize> {
        let position = match self {
            EventPart::Field(name) | EventPart::Payload { name, .. } => name.parse().ok()?,
            EventPart::Element(position) => *position,
        };
        (position < count).then_some(position)
    }

    /// Whether the part is the field `field` of a literal written with names.
    pub(super) fn is_field(&self, field: &str) -> bool {
        matches!(self, EventPart::Field(name) | EventPart::Payload { name, .. } if name == field)
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// Whether a value of type `held` is an `Event` or an aggregate with one in a part.
    pub(in crate::elaboration) fn holds_event(&self, held: &CheckedType) -> bool {
        let mut pending = vec![held.clone()];
        let mut opened: Vec<Nominal> = Vec::new();
        while let Some(next) = pending.pop() {
            match next {
                CheckedType::Event => return true,
                CheckedType::Array(element, _) => pending.push(*element),
                CheckedType::Tuple(items) => pending.extend(items),
                CheckedType::Struct(nominal) if !opened.contains(&nominal) => {
                    pending.extend(self.state.types.instance_fields(nominal.declaration, &nominal).into_iter().map(|field| field.value_type));
                    opened.push(nominal);
                }
                CheckedType::Enum(nominal) if !opened.contains(&nominal) => {
                    for variant in self.state.constants.variants_of(nominal.declaration) {
                        pending.extend(self.state.types.instance_fields(variant, &nominal).into_iter().map(|field| field.value_type));
                    }
                    opened.push(nominal);
                }
                _ => {}
            }
        }
        false
    }

    /// Whether the `Event` `expr`, read in a guard or a reaction body, is a value already held or made of one: a local, a
    /// parameter of an inlined function, a choice, a part of an aggregate a local holds. It is then lowered as any `bool` is;
    /// otherwise it names an event of the body, read by `fired` (`event_reads.rs`).
    pub(in crate::elaboration) fn event_is_held(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        // an operand that ran already is what it gave (`value/operand_exits.rs`)
        match scope.values.held.get(&expr) {
            Some(HeldOperand::Event(_)) => return false,
            Some(HeldOperand::Value(_)) => return true,
            _ => {}
        }
        let node = self.state.design.expression_node(expr).clone();
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => self.event_is_held(scope, *inner),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(declaration)) => !scope.digital.event_sources.contains_key(&declaration) && Self::names_held_value(scope, declaration),
                _ => false,
            },
            BodyExpressionKind::Binary { op: BinaryOperator::Or, left, right } => self.event_is_held(scope, *left) || self.event_is_held(scope, *right),
            BodyExpressionKind::Binary { op: BinaryOperator::And, left, .. } => self.event_is_held(scope, *left),
            BodyExpressionKind::Field { expression, .. } => self.event_is_held(scope, *expression),
            BodyExpressionKind::Index { expression, index } => self.event_is_held(scope, *expression) || self.event_element(scope, *index).is_none(),
            BodyExpressionKind::MethodCall { .. } | BodyExpressionKind::Call { .. } if self.state.types.builtin(expr) == Some(Builtin::Changed) => false,
            BodyExpressionKind::MethodCall { receiver, arguments, .. } => {
                let operands: Vec<BodyExpressionId> = std::iter::once(*receiver).chain(arguments.iter().map(|argument| argument.value)).collect();
                self.takes_held_event(scope, &operands)
            }
            BodyExpressionKind::Call { arguments, .. } => {
                let operands: Vec<BodyExpressionId> = arguments.iter().map(|argument| argument.value).collect();
                self.takes_held_event(scope, &operands)
            }
            BodyExpressionKind::Tuple(_) | BodyExpressionKind::Array(_) | BodyExpressionKind::ArrayRepeat { .. } | BodyExpressionKind::Struct { .. } => false,
            _ => true,
        }
    }

    /// Whether `declaration` names a value the code of `scope` holds: a local, the value of an expanded name, or a block
    /// `let` read as its source.
    fn names_held_value(scope: &ElaboratorScope, declaration: DeclarationId) -> bool {
        let values = &scope.values;
        values.local_index.contains_key(&declaration) || values.let_sources.contains_key(&declaration) || scope.analog.values.contains_key(&declaration)
    }

    /// Whether one of the `operands` of a call holds an event as a value.
    fn takes_held_event(&mut self, scope: &ElaboratorScope, operands: &[BodyExpressionId]) -> bool {
        operands.iter().any(|operand| self.typed(*operand).is_some_and(|held| self.holds_event(&held) || self.state.types.event_read(*operand)) && self.event_is_held(scope, *operand))
    }

    /// The place `index` names in an array of events, when it folds.
    fn event_element(&mut self, scope: &ElaboratorScope, index: BodyExpressionId) -> Option<usize> {
        match self.analog().fold_scalar(scope, index)? {
            TypeConstant::Integer(position) => usize::try_from(position).ok(),
            _ => None,
        }
    }

    /// `E0188` at `span` for an element of an array of events at an index only the run knows: an event head is of stage `const`
    /// (row 4 of Appendix B.2.1).
    fn refuse_run_time_element(&mut self, scope: &ElaboratorScope, span: Span) {
        let message = "the index of an array of events is not known at elaboration: which event a guard waits for is structure, of stage `const` (Appendix B.2.1, row 4)".to_string();
        self.report(scope.values.file, Diagnostic::new("E0188", message, span, "not a const expression"));
    }

    /// The disjuncts of the name `path` standing as an event, or as the aggregate a part of which is one: those of what it was
    /// bound to, in the environment of that point, or of the value its module-body `let` holds. `None` after a diagnostic.
    pub(super) fn named_event_disjuncts(&mut self, scope: &mut ElaboratorScope, path: PathId, span: Span) -> Option<Vec<Disjunct>> {
        let resolved = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution);
        let Some(PomResolution::Declaration(declaration)) = resolved else {
            self.broken_invariant(scope.values.file, span, "this name as an event reached lowering");
            return None;
        };
        if let Some(binding) = scope.digital.event_sources.get(&declaration).cloned() {
            return self.bound_event_disjuncts(scope, &binding);
        }
        self.body_let_disjuncts(scope, declaration, span)
    }

    /// The disjuncts of the module-body `let` name `binding`, or of the part asked for of what it holds: those of the value its `let`
    /// gives, of the part its pattern takes out of it (`let (e, f) = both(x);`), or, for one written in generation and read outside its
    /// loops, of the element the outermost parts asked for name (§8.2.23). `None` after a diagnostic, at `span` when it is of the read.
    pub(in crate::elaboration) fn body_let_disjuncts(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, span: Span) -> Option<Vec<Disjunct>> {
        let (Some(item), Some(source)) = (self.state.design.declaration_data(binding).parent, self.body_let_source(binding)) else {
            self.broken_invariant(scope.values.file, span, "this name as an event reached lowering");
            return None;
        };
        let loops = self.state.design.generation_loops(item).len();
        let around = self.implicit_ordinals(item, &scope.digital.ordinals);
        if around.len() < loops {
            return self.generated_let_disjuncts(scope, binding, (loops, around), span);
        }
        let asked = scope.digital.event_parts.len();
        let taken = self.part_taken_by(scope, binding)?;
        scope.digital.event_parts.extend(taken.into_iter().rev());
        let found = self.disjuncts(scope, source);
        scope.digital.event_parts.truncate(asked);
        found
    }

    /// The parts that lead from the value of a module-body `let` to the name `binding` its pattern takes out of it: none when the name
    /// has a value of its own. `None` after the diagnostic of an or-pattern that takes it from different parts.
    fn part_taken_by(&mut self, scope: &ElaboratorScope, binding: DeclarationId) -> Option<Vec<EventPart>> {
        let Some(taken) = ConstEval::taken_from(self.state.design, binding) else { return Some(Vec::new()) };
        let parts = self.pattern_parts(taken.pattern, self.typed(taken.whole));
        let Some((_, path)) = parts.into_iter().find(|(name, _)| *name == binding) else { return Some(Vec::new()) };
        if path.is_none() {
            self.refuse_event_of_an_alternative(scope, binding);
        }
        path
    }

    /// The disjuncts of an element of the array the `let` name `binding` is, one written in `loops` generation `for`s of which the
    /// reader sits in the iteration `around` names: the outermost parts asked for are the ordinals of the others.
    fn generated_let_disjuncts(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, (loops, around): (usize, Vec<u64>), span: Span) -> Option<Vec<Disjunct>> {
        let Some(first) = scope.digital.event_parts.len().checked_sub(loops - around.len()) else {
            self.broken_invariant(scope.values.file, span, "an array of events reached lowering as one event");
            return None;
        };
        let elements = scope.digital.event_parts.split_off(first);
        let named = elements.iter().rev().filter_map(|part| match part {
            EventPart::Element(position) => u64::try_from(*position).ok(),
            EventPart::Field(_) | EventPart::Payload { .. } => None,
        });
        let ordinals: Vec<u64> = around.into_iter().chain(named).collect();
        let found = self.structure().iteration_of_let(scope, span, binding, &ordinals).and_then(|iteration| {
            let (outer, loops_around) = (Environment::of(scope), std::mem::take(&mut scope.digital.ordinals));
            self.enter_iteration(scope, &iteration);
            let found = self.body_let_disjuncts(scope, binding, span);
            outer.restore(scope);
            scope.digital.ordinals = loops_around;
            found
        });
        scope.digital.event_parts.extend(elements);
        found
    }

    /// The disjuncts of the part asked for of what `binding` holds: of the value last assigned to it, or of its source. `None` after a
    /// diagnostic.
    pub(super) fn bound_event_disjuncts(&mut self, scope: &mut ElaboratorScope, binding: &EventSourceBinding) -> Option<Vec<Disjunct>> {
        let asked = scope.digital.event_parts.len();
        let reaches = |path: &[EventPart]| path.len() <= asked && scope.digital.event_parts.iter().rev().zip(path).all(|(asked, part)| asked == part);
        if let Some((path, held)) = binding.assigned.iter().rev().find(|(path, _)| reaches(path)) {
            let taken = scope.digital.event_parts.split_off(asked - path.len());
            let found = self.bound_event_disjuncts(scope, held);
            scope.digital.event_parts.extend(taken);
            return found;
        }
        scope.digital.event_parts.extend(binding.path.iter().rev().cloned());
        let found = self.in_environment_of(scope, binding, |digital, scope, source| digital.disjuncts(scope, source));
        scope.digital.event_parts.truncate(asked);
        found
    }

    /// `target = value;` or `target op= value;`, the statement `assignment`, where `target` is a part of a name that holds an event: the
    /// name holds the new part from here on. `None` when `target` is a part of any other name; `Some(None)` after a diagnostic, of an
    /// element whose index does not fold or of an operator over a part that holds an event itself.
    pub(in crate::elaboration) fn assign_event_part(&mut self, scope: &mut ElaboratorScope, assignment: BodyExpressionId) -> Option<Option<()>> {
        let BodyExpressionKind::Assign { op, left: target, right: value } = self.state.design.expression_node(assignment).kind else { return None };
        let mut path = Vec::new();
        let mut at = target;
        let name = loop {
            at = self.state.design.inside_parentheses(at);
            match &self.state.design.expression_node(at).kind {
                BodyExpressionKind::Field { expression, name, .. } => {
                    path.push(Some(EventPart::Field(name.text.clone())));
                    at = *expression;
                }
                BodyExpressionKind::Index { expression, index } => {
                    path.push(self.event_element(scope, *index).map(EventPart::Element));
                    at = *expression;
                }
                BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                    Some(PomResolution::Declaration(name)) => break name,
                    _ => return None,
                },
                _ => return None,
            }
        };
        if !scope.digital.event_sources.contains_key(&name) {
            return None;
        }
        let Some(path) = path.into_iter().rev().collect::<Option<Vec<EventPart>>>() else {
            let span = self.state.design.expression_node(target).span;
            self.refuse_run_time_element(scope, span);
            return Some(None);
        };
        let held = match op {
            None => self.event_bound_here(scope, value),
            Some(_) if self.typed(target).is_some_and(|part| self.holds_event(&part)) => {
                let span = self.state.design.expression_node(target).span;
                self.broken_invariant(scope.values.file, span, "an operator over a part that holds an event reached lowering");
                return Some(None);
            }
            // the part as it was here, under the operator: the environment kept is the one before this assignment
            Some(_) => EventSourceBinding { compound: Some(assignment), ..self.event_bound_here(scope, target) },
        };
        if let Some(binding) = scope.digital.event_sources.get_mut(&name) {
            binding.assigned.push((path, held));
        }
        Some(Some(()))
    }

    /// The names `pattern` binds, each with the parts that lead to it from a value of type `whole`: `None` for a name the
    /// alternatives of an or-pattern take from different parts, which the alternative that matches decides.
    pub(in crate::elaboration) fn pattern_parts(&mut self, pattern: PatternId, whole: Option<CheckedType>) -> Vec<(DeclarationId, Option<Vec<EventPart>>)> {
        let mut found = Vec::new();
        let mut open = vec![(pattern, whole, Vec::new())];
        while let Some((at, whole, path)) = open.pop() {
            let variant = self.variant_taken(whole.as_ref(), at);
            let field = |name: String| variant.map_or_else(|| EventPart::Field(name.clone()), |variant| EventPart::Payload { variant, name: name.clone() });
            let inside = |part: EventPart| path.iter().cloned().chain([part]).collect::<Vec<EventPart>>();
            match &self.state.design.pattern_node(at).kind {
                // a name that resolves is a constant or a variant the pattern tests, and binds nothing
                BodyPatternKind::Identifier { resolution: PomResolution::Unresolved, binding, sub, .. } => {
                    open.extend(sub.map(|sub| (sub, whole, path.clone())));
                    found.push((*binding, Some(path)));
                }
                BodyPatternKind::Or(alternatives) => {
                    let inner = self.alternative_parts(alternatives, whole.as_ref());
                    found.extend(inner.into_iter().map(|(name, below)| (name, below.map(|below| path.iter().cloned().chain(below).collect()))));
                }
                BodyPatternKind::Array(items) => {
                    let (element, count) = match whole {
                        Some(CheckedType::Array(element, length)) => (Some(*element), length.fixed().and_then(|count| usize::try_from(count).ok())),
                        _ => (None, None),
                    };
                    open.extend(self.placed_parts(items, count.unwrap_or(items.len())).into_iter().map(|(item, place)| (item, element.clone(), inside(EventPart::Element(place)))));
                }
                BodyPatternKind::Tuple(items) | BodyPatternKind::TupleStruct { patterns: items, .. } => {
                    let parts = self.parts_of_type(whole.as_ref(), at);
                    open.extend(self.placed_parts(items, parts.len()).into_iter().map(|(item, place)| (item, parts.get(place).map(|(_, part)| part.clone()), inside(field(place.to_string())))));
                }
                BodyPatternKind::Struct { fields, .. } => {
                    let parts = self.parts_of_type(whole.as_ref(), at);
                    for taken in fields {
                        let part = inside(field(taken.name.text.clone()));
                        let held = parts.iter().find(|(name, _)| name.as_deref() == Some(taken.name.text.as_str())).map(|(_, held)| held.clone());
                        found.extend(taken.binding.map(|binding| (binding, Some(part.clone()))));
                        open.extend(taken.pattern.map(|inner| (inner, held, part)));
                    }
                }
                BodyPatternKind::Identifier { .. } | BodyPatternKind::Wild | BodyPatternKind::Rest | BodyPatternKind::Literal(_) | BodyPatternKind::Path(_) | BodyPatternKind::Range { .. } => {}
            }
        }
        found
    }

    /// The names of the or-pattern of `alternatives`, each under the declaration a read of it resolves to, with the parts the
    /// alternatives up to the first that takes every value all lead to it by from a value of type `whole`; `None` when they differ.
    fn alternative_parts(&mut self, alternatives: &[PatternId], whole: Option<&CheckedType>) -> Vec<(DeclarationId, Option<Vec<EventPart>>)> {
        let Some(last) = alternatives.last() else { return Vec::new() };
        let design = self.state.design;
        let reached = alternatives.iter().position(|alternative| self.analog().takes_every_value(*alternative)).map_or(alternatives.len(), |at| at + 1);
        let taken: Vec<Vec<(DeclarationId, Option<Vec<EventPart>>)>> = alternatives[..reached].iter().map(|alternative| self.pattern_parts(*alternative, whole.cloned())).collect();
        let named = |parts: &[(DeclarationId, Option<Vec<EventPart>>)], name: &str| {
            parts.iter().find(|(binding, _)| design.declaration_data(*binding).name.as_ref().is_some_and(|written| written.text == name)).and_then(|(_, path)| path.clone())
        };
        design
            .names_read_from(*last)
            .into_iter()
            .map(|(name, read)| {
                let mut paths = taken.iter().map(|parts| named(parts, &name));
                let first = paths.next().flatten();
                let agreed = paths.all(|path| path == first);
                (read, first.filter(|_| agreed))
            })
            .collect()
    }

    /// `E0188` at the name `name` of an or-pattern that takes an event from different parts of the value matched: which event a guard
    /// waits for is of stage `const` (row 4 of Appendix B.2.1).
    pub(in crate::elaboration) fn refuse_event_of_an_alternative(&mut self, scope: &ElaboratorScope, name: DeclarationId) {
        let span = self.state.design.declaration_data(name).span;
        let message = "the alternatives of this or-pattern take the event from different parts of the value: which event a guard waits for is structure, of stage `const` (Appendix B.2.1, row 4)".to_string();
        self.report(scope.values.file, Diagnostic::new("E0188", message, span, "not a const expression"));
    }

    /// The patterns `items` of the parts of a value of `count` parts, each with the place of its part: `..` stands for the parts
    /// between the ones before and after it (§1.6.5).
    fn placed_parts(&self, items: &[PatternId], count: usize) -> Vec<(PatternId, usize)> {
        let rest = items.iter().position(|item| matches!(self.state.design.pattern_node(*item).kind, BodyPatternKind::Rest));
        let place = |position: usize| if rest.is_some_and(|rest| position > rest) { (count + position).checked_sub(items.len()) } else { Some(position) };
        items.iter().enumerate().filter(|(position, _)| Some(*position) != rest).filter_map(|(position, item)| place(position).map(|place| (*item, place))).collect()
    }

    /// The variant the pattern `pattern` takes a value of the enum `whole` apart by.
    fn variant_taken(&self, whole: Option<&CheckedType>, pattern: PatternId) -> Option<DeclarationId> {
        let (Some(CheckedType::Enum(_)), BodyPatternKind::TupleStruct { path, .. } | BodyPatternKind::Struct { path, .. }) = (whole, &self.state.design.pattern_node(pattern).kind) else { return None };
        match self.state.design.path_node(*path).segments.last()?.resolution {
            PomResolution::Declaration(variant) => Some(variant),
            _ => None,
        }
    }

    /// The fields of a tuple, a struct or an enum of type `whole`, each with its name when it has one: of the variant the pattern
    /// `pattern` names, for an enum.
    fn parts_of_type(&self, whole: Option<&CheckedType>, pattern: PatternId) -> Vec<(Option<String>, CheckedType)> {
        let fields = |owner: DeclarationId, nominal: &Nominal| -> Vec<(Option<String>, CheckedType)> { self.state.types.instance_fields(owner, nominal).into_iter().map(|field| (field.name, field.value_type)).collect() };
        match whole {
            Some(CheckedType::Tuple(items)) => items.iter().map(|item| (None, item.clone())).collect(),
            Some(CheckedType::Struct(nominal)) => fields(nominal.declaration, nominal),
            Some(CheckedType::Enum(nominal)) => self.variant_taken(whole, pattern).map_or_else(Vec::new, |variant| fields(variant, nominal)),
            _ => Vec::new(),
        }
    }

    /// The element at `place` of the array `sequence` holds, as it was where it was bound, and the constant it folds to when it is
    /// written as one. `None` after a diagnostic.
    pub(in crate::elaboration) fn element_of(&mut self, scope: &mut ElaboratorScope, sequence: &EventSourceBinding, place: usize) -> Option<(LoweredExpr, Option<TypeConstant>)> {
        self.in_environment_of(scope, sequence, |digital, scope, source| {
            let source = digital.state.design.inside_parentheses(source);
            let written = match &digital.state.design.expression_node(source).kind {
                BodyExpressionKind::Array(items) => items.get(place).copied(),
                BodyExpressionKind::ArrayRepeat { element, .. } => Some(*element),
                _ => None,
            };
            if let Some(element) = written {
                let folded = digital.analog().fold_scalar(scope, element);
                return Some((digital.values().lower_expression(scope, element)?, folded));
            }
            let origin = digital.expression_origin(source);
            let whole = digital.values().lower_expression(scope, source)?;
            let ValueType::Array(element, _) = digital.type_of(whole) else {
                digital.internal_error("a `for` over an array whose value is no array");
                return None;
            };
            let index = digital.emit(Expression::Integer(place as i128), ValueType::UnsignedInteger(64), origin.clone());
            Some((digital.emit(Expression::Index { expression: whole, index }, *element, origin), None))
        })
    }

    /// `source` bound where `scope` stands, under the generic arguments of the instance being lowered.
    pub(in crate::elaboration) fn event_bound_here(&self, scope: &ElaboratorScope, source: BodyExpressionId) -> EventSourceBinding {
        EventSourceBinding::here(scope, source, self.state.constants.substitution())
    }

    /// What `read` gives for the source of `binding`, read where it was bound and under the generic arguments it was bound under.
    pub(super) fn in_environment_of<T>(&mut self, scope: &mut ElaboratorScope, binding: &EventSourceBinding, read: impl FnOnce(&mut Self, &mut ElaboratorScope, BodyExpressionId) -> T) -> T {
        let outer = Environment::of(scope);
        Environment::clone(&binding.environment).restore(scope);
        let found = self.under_instance(Some(&binding.substitution), |digital| crate::stack::Stack::deep(|| read(digital, scope, binding.source)));
        outer.restore(scope);
        found
    }

    /// The disjuncts of the part `part` of the aggregate `whole`. `None` after a diagnostic.
    pub(super) fn part_event_disjuncts(&mut self, scope: &mut ElaboratorScope, whole: BodyExpressionId, part: EventPart) -> Option<Vec<Disjunct>> {
        scope.digital.event_parts.push(part);
        let found = self.disjuncts(scope, whole);
        scope.digital.event_parts.pop();
        found
    }

    /// The disjuncts of the element `index` of the array `whole`, at an index that folds. `None` after a diagnostic.
    pub(super) fn element_event_disjuncts(&mut self, scope: &mut ElaboratorScope, whole: BodyExpressionId, index: BodyExpressionId, span: Span) -> Option<Vec<Disjunct>> {
        let Some(position) = self.event_element(scope, index) else {
            self.refuse_run_time_element(scope, span);
            return None;
        };
        self.part_event_disjuncts(scope, whole, EventPart::Element(position))
    }

    /// The disjuncts of the part asked for of an aggregate written as `parts`, in order. `None` after a diagnostic.
    pub(super) fn positional_event_disjuncts(&mut self, scope: &mut ElaboratorScope, parts: &[BodyExpressionId], span: Span) -> Option<Vec<Disjunct>> {
        let asked = scope.digital.event_parts.last().and_then(|part| part.position(parts.len()));
        self.written_part_disjuncts(scope, asked.map(|position| parts[position]), span)
    }

    /// The disjuncts of `written`, the expression that gives the part asked for of an aggregate; `None` after a diagnostic, one
    /// made here when the aggregate writes no such part.
    pub(super) fn written_part_disjuncts(&mut self, scope: &mut ElaboratorScope, written: Option<BodyExpressionId>, span: Span) -> Option<Vec<Disjunct>> {
        let (Some(written), Some(part)) = (written, scope.digital.event_parts.pop()) else {
            self.broken_invariant(scope.values.file, span, "an aggregate of events that writes no such part reached lowering");
            return None;
        };
        let found = self.disjuncts(scope, written);
        scope.digital.event_parts.push(part);
        found
    }
}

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
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Span;
use crate::pom::{BinaryOperator, BodyExpressionId, BodyExpressionKind, DeclarationId, PathId, PomResolution};
use crate::refusal::forms::AnalogForm;
use crate::types::{Builtin, CheckedType, Nominal};
use piperine_ir::{ExpressionId as LoweredExpr, TypeConstant};

/// What a name that holds an event stands for: the expression it was bound to and what the names of that expression stood for
/// there, so an assignment or a call made later changes nothing it reads.
#[derive(Clone)]
pub(in crate::elaboration) struct EventSourceBinding {
    /// The expression bound.
    source: BodyExpressionId,
    /// The environment of the point it was bound at.
    environment: Rc<Environment>,
}

impl EventSourceBinding {
    /// `source` bound where `scope` stands.
    pub(in crate::elaboration) fn here(scope: &ElaboratorScope, source: BodyExpressionId) -> EventSourceBinding {
        EventSourceBinding { source, environment: Rc::new(Environment::of(scope)) }
    }
}

/// One part of an aggregate that holds events.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::elaboration) enum EventPart {
    /// The field of a struct or of a tuple, by its name or its place as written after the `.`.
    Field(String),
    /// The element of an array.
    Element(usize),
}

impl EventPart {
    /// The place of the part among `count` parts listed by position.
    fn position(&self, count: usize) -> Option<usize> {
        let position = match self {
            EventPart::Field(name) => name.parse().ok()?,
            EventPart::Element(position) => *position,
        };
        (position < count).then_some(position)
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

    /// Whether `declaration` names a value the code of `scope` holds: a local, the value of an expanded name, a name a pattern
    /// bound, or a block `let` read as its source.
    fn names_held_value(scope: &ElaboratorScope, declaration: DeclarationId) -> bool {
        let values = &scope.values;
        values.local_index.contains_key(&declaration) || values.pattern_values.contains_key(&declaration) || values.let_sources.contains_key(&declaration) || scope.analog.values.contains_key(&declaration)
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

    /// The disjuncts of the name `path` standing as an event, or as the aggregate a part of which is one: those of what it was
    /// bound to, in the environment of that point, or of the value its module-body `let` holds. `None` after a diagnostic.
    pub(super) fn named_event_disjuncts(&mut self, scope: &mut ElaboratorScope, path: PathId, span: Span) -> Option<Vec<Disjunct>> {
        let resolved = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution);
        let Some(PomResolution::Declaration(declaration)) = resolved else {
            self.refuse(scope.values.file, span, AnalogForm::NameAsEvent);
            return None;
        };
        if let Some(binding) = scope.digital.event_sources.get(&declaration).cloned() {
            return Self::in_environment_of(scope, &binding, |scope, source| self.disjuncts(scope, source));
        }
        let Some(value) = self.body_let_value(declaration) else {
            self.refuse(scope.values.file, span, AnalogForm::NameAsEvent);
            return None;
        };
        self.disjuncts(scope, value)
    }

    /// What `read` gives for the source of `binding`, read where it was bound.
    fn in_environment_of<T>(scope: &mut ElaboratorScope, binding: &EventSourceBinding, read: impl FnOnce(&mut ElaboratorScope, BodyExpressionId) -> T) -> T {
        let outer = Environment::of(scope);
        Environment::clone(&binding.environment).restore(scope);
        let found = crate::stack::Stack::deep(|| read(scope, binding.source));
        outer.restore(scope);
        found
    }

    /// The value of the name `declaration` when it stands for a source that holds an event (an aggregate read whole where events
    /// are read): the source lowered where it was bound. `None` for any other name; `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn event_source_value(&mut self, scope: &mut ElaboratorScope, declaration: DeclarationId) -> Option<Option<LoweredExpr>> {
        let binding = scope.digital.event_sources.get(&declaration).cloned()?;
        Some(Self::in_environment_of(scope, &binding, |scope, source| self.values().lower_expression(scope, source)))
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
            self.refuse(scope.values.file, span, AnalogForm::FormOfEvent);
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
            self.refuse(scope.values.file, span, AnalogForm::FormOfEvent);
            return None;
        };
        let found = self.disjuncts(scope, written);
        scope.digital.event_parts.push(part);
        found
    }
}

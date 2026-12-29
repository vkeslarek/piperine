//! The steps of a body that runs at elaboration: a `fn` that returns an `Event` (§13 rule 7), whose value is the events it
//! names (`functions/events.rs`). The body is a list of steps, run in order over an environment that maps each parameter and each
//! `let` to what it holds (`AnalogScope::values`): a `let`, a pattern and an assignment set a name to the value of their right side
//! and, when it folds, to its constant.
//!
//! A statement that only computes (a loop over numbers, an assignment to a field) and does not fold is lowered as the code it is:
//! each name it assigns then holds a block that runs it and gives the name's value (`ValueLowering::values_after`).

use super::AnalogLowering;
use crate::elaboration::value::ValueLowering;
use piperine_ir::{TypeConstant, Expression, ExpressionId as LoweredExpr};

use crate::elaboration::constants::{Bindings, ConstFault};
use crate::elaboration::digital::event_values::{EventPart, EventSourceBinding};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::patterns::PatternSubject;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyPatternKind, PatternId, PomResolution, BodyStatementId, BodyStatementKind};
use crate::types::CheckedType;

/// What takes the value of an expression of the body.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum SymbolicTarget {
    /// Nothing: the expression is a statement.
    Statement,
    /// The run: it is the event the body yields.
    Result,
    /// The names of the pattern of a `let`.
    Pattern(PatternId),
    /// The expression that reads it, of which it is the operand `.0`: held until that expression runs.
    Operand(BodyExpressionId),
}

/// What an expanded body still has to run; the next step is the last of the list.
#[derive(Clone)]
pub(in crate::elaboration) enum SymbolicStep {
    /// A statement that is no expression: a `let`, a lone `;`.
    Statement(BodyStatementId),
    /// An expression, and what takes its value.
    Expression { expression: BodyExpressionId, target: SymbolicTarget },
    /// The next pass of a loop, where a `continue` lands.
    Pass(SymbolicPass),
    /// The end of the operand `.0`, which gave `()` when nothing holds a value of it.
    OperandEnd(BodyExpressionId),
    /// The end of a loop, where a `break` lands, and what takes the value it carries.
    LoopEnd(SymbolicTarget),
}

/// The next pass of a loop.
#[derive(Clone)]
pub(in crate::elaboration) struct SymbolicPass {
    /// The loop.
    pub(in crate::elaboration) looped: BodyExpressionId,
    /// How many passes ran before it.
    pub(in crate::elaboration) position: usize,
    /// How many passes a `for` has.
    pub(in crate::elaboration) end: Option<usize>,
    /// The integers a `for` over a range counts, one a pass.
    pub(in crate::elaboration) counted: Option<std::rc::Rc<[TypeConstant]>>,
    /// The array a `for` goes over, as it was where the loop began.
    pub(in crate::elaboration) sequence: Option<EventSourceBinding>,
    /// Whether what the condition of a `while` tests ran for this pass and is held. An exit in it leaves the loop around this one.
    pub(in crate::elaboration) tested: bool,
}

/// Where a step leaves the run: the body is done with a value, or the next step runs.
pub(in crate::elaboration) enum SymbolicFlow<T = LoweredExpr> {
    /// The body is done: the value of the call.
    Done(T),
    /// The next step runs.
    Next,
}

/// What a choice of the body reads.
#[derive(Clone, Copy)]
pub(in crate::elaboration) enum SymbolicSelector {
    /// A `bool`.
    Condition(BodyExpressionId),
    /// Whether `pattern` matches the value of `subject`.
    Pattern { subject: BodyExpressionId, pattern: PatternId },
}

impl SymbolicSelector {
    /// The expression the choice reads.
    pub(in crate::elaboration) fn expression(self) -> BodyExpressionId {
        match self {
            SymbolicSelector::Condition(expression) | SymbolicSelector::Pattern { subject: expression, .. } => expression,
        }
    }
}

/// Which way a choice of the body goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum SymbolicDecision {
    /// The condition holds, or the pattern matches.
    Taken,
    /// It does not.
    Skipped,
    /// The run decides.
    AtRun,
}

impl AnalogLowering<'_, '_, '_> {
    /// Pushes the statements `stmts` of a block on `steps`, the first to run last; `target` takes the value of the last of them,
    /// written with no `;`. A statement a parent's read of a `let` of an `analog` block does not need is left out (`analog_slice.rs`).
    pub(in crate::elaboration) fn push_block(&self, scope: &ElaboratorScope, steps: &mut Vec<SymbolicStep>, stmts: &[BodyStatementId], target: SymbolicTarget) {
        let is_left_out = |stmt: &BodyStatementId| scope.analog.slice.as_ref().is_some_and(|slice| slice.drops(*stmt));
        for (index, stmt) in stmts.iter().enumerate().rev().filter(|(_, stmt)| !is_left_out(stmt)) {
            steps.push(match &self.state.design.statement_node(*stmt).kind {
                BodyStatementKind::Expression { expression, semi } => {
                    let gives_value = !*semi && index + 1 == stmts.len();
                    SymbolicStep::Expression { expression: *expression, target: if gives_value { target } else { SymbolicTarget::Statement } }
                }
                _ => SymbolicStep::Statement(*stmt),
            });
        }
    }

    // ---- choices -----------------------------------------------------------------------------

    /// What the condition `condition` of an `if` or a `while` reads.
    pub(in crate::elaboration) fn selector_of(&self, condition: BodyExpressionId) -> SymbolicSelector {
        match self.state.design.expression_node(self.state.design.inside_parentheses(condition)).kind {
            BodyExpressionKind::Let { pattern, expression } => SymbolicSelector::Pattern { subject: expression, pattern },
            _ => SymbolicSelector::Condition(condition),
        }
    }

    /// Which way `selector` goes here.
    pub(in crate::elaboration) fn decide(&mut self, scope: &ElaboratorScope, selector: SymbolicSelector) -> SymbolicDecision {
        let holds = match selector {
            SymbolicSelector::Condition(condition) => self.folded_choice(scope, condition),
            SymbolicSelector::Pattern { pattern, .. } if self.takes_every_value(pattern) => Some(true),
            SymbolicSelector::Pattern { subject, pattern } => {
                let bindings = self.scope_bindings(scope);
                self.state.constants.naming_nodes(|constants| constants.matched_names(pattern, subject, &bindings)).ok().map(|matched| matched.is_some())
            }
        };
        match holds {
            Some(true) => SymbolicDecision::Taken,
            Some(false) => SymbolicDecision::Skipped,
            None => SymbolicDecision::AtRun,
        }
    }

    /// Whether the condition `condition` of a choice between events holds, when it is known at elaboration: a constant one is, and
    /// so is one over what the run holds.
    pub(in crate::elaboration) fn folded_choice(&mut self, scope: &ElaboratorScope, condition: BodyExpressionId) -> Option<bool> {
        if let Some(holds) = self.folded_decision(scope, condition) {
            return Some(holds);
        }
        let bindings = self.scope_bindings(scope);
        match self.state.constants.value(condition, &bindings) {
            Ok(TypeConstant::Bool(holds)) => Some(holds),
            _ => None,
        }
    }

    /// Whether `pattern` tests nothing of the value it is matched with.
    pub(in crate::elaboration) fn takes_every_value(&self, pattern: PatternId) -> bool {
        match &self.state.design.pattern_node(pattern).kind {
            BodyPatternKind::Wild | BodyPatternKind::Rest => true,
            BodyPatternKind::Identifier { resolution: PomResolution::Unresolved, sub, .. } => sub.is_none_or(|sub| self.takes_every_value(sub)),
            BodyPatternKind::Identifier { resolution, .. } => self.names_struct(*resolution),
            BodyPatternKind::Path(path) => self.names_struct(self.state.design.path_resolution(*path)),
            BodyPatternKind::Tuple(items) | BodyPatternKind::Array(items) => items.iter().all(|item| self.takes_every_value(*item)),
            BodyPatternKind::TupleStruct { path, patterns } => self.names_struct(self.state.design.path_resolution(*path)) && patterns.iter().all(|item| self.takes_every_value(*item)),
            BodyPatternKind::Struct { path, fields, .. } => self.names_struct(self.state.design.path_resolution(*path)) && fields.iter().filter_map(|field| field.pattern).all(|item| self.takes_every_value(item)),
            BodyPatternKind::Or(items) => items.iter().any(|item| self.takes_every_value(*item)),
            BodyPatternKind::Literal(_) | BodyPatternKind::Range { .. } => false,
        }
    }

    /// Whether `resolution` is a struct, whose pattern names its one form.
    fn names_struct(&self, resolution: PomResolution) -> bool {
        matches!(resolution, PomResolution::Declaration(named) if matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Struct(_)))
    }

    // ---- names -------------------------------------------------------------------------------

    /// `let pattern = source;`: each name of the pattern holds the part it takes. `None` after a diagnostic.
    pub(in crate::elaboration) fn bind_pattern(&mut self, scope: &mut ElaboratorScope, pattern: PatternId, source: BodyExpressionId) -> Option<()> {
        let source = self.state.design.inside_parentheses(source);
        let kinds = (&self.state.design.pattern_node(pattern).kind, &self.state.design.expression_node(source).kind);
        match kinds {
            (BodyPatternKind::Identifier { resolution: PomResolution::Unresolved, binding, sub: None, .. }, _) => {
                let binding = *binding;
                return self.bind_name(scope, binding, source);
            }
            // a tuple taken apart where it is written: each part is a source of its own
            (BodyPatternKind::Tuple(parts), BodyExpressionKind::Tuple(values)) if parts.len() == values.len() && !parts.iter().any(|part| matches!(self.state.design.pattern_node(*part).kind, BodyPatternKind::Rest)) => {
                let pairs: Vec<(PatternId, BodyExpressionId)> = parts.iter().copied().zip(values.iter().copied()).collect();
                return pairs.into_iter().try_for_each(|(part, value)| self.bind_pattern(scope, part, value));
            }
            _ => {}
        }
        let whole = self.typed(source);
        if self.holds_optional_node(whole.as_ref()) {
            return self.bind_matched(scope, pattern, source).map(|_| ());
        }
        // a value no name takes is read for what it computes, unless it is an event, which nothing reads
        if matches!(self.state.design.pattern_node(pattern).kind, BodyPatternKind::Wild) {
            let is_event = whole.is_some_and(|whole| self.digital().holds_event(&whole));
            return if is_event { Some(()) } else { self.values().lower_expression(scope, source).map(|_| ()) };
        }
        let held = self.digital().event_bound_here(scope, source);
        if self.bind_event_parts(scope, pattern, whole, &held)? {
            return Some(());
        }
        let bindings = self.scope_bindings(scope);
        let constants = self.state.constants.matched_names(pattern, source, &bindings).ok().flatten().unwrap_or_default();
        self.bind_tested(scope, pattern, &PatternSubject::Reread(source), &constants)
    }

    /// Binds each name of `pattern` that takes an event, or a part that holds one, out of `held`, a value of type `whole`; whether
    /// no other name is left to bind. `None` after a diagnostic.
    fn bind_event_parts(&mut self, scope: &mut ElaboratorScope, pattern: PatternId, whole: Option<CheckedType>, held: &EventSourceBinding) -> Option<bool> {
        let mut done = true;
        for (name, path) in self.digital().pattern_parts(pattern, whole) {
            if self.typed_local(name).is_some_and(|part| self.digital().holds_event(&part)) {
                let Some(path) = path else {
                    self.digital().refuse_event_of_an_alternative(scope, name);
                    return None;
                };
                scope.digital.event_sources.insert(name, held.part(path));
            } else {
                done = false;
            }
        }
        Some(done)
    }

    /// Binds each name of `pattern` that takes no event to the part of `subject` it takes, and to its constant among `constants`.
    /// `None` after a diagnostic.
    fn bind_tested(&mut self, scope: &mut ElaboratorScope, pattern: PatternId, subject: &PatternSubject, constants: &[(DeclarationId, TypeConstant)]) -> Option<()> {
        let held = std::mem::replace(&mut scope.digital.no_locals, true);
        let matched = self.values().test_pattern(scope, subject, pattern);
        scope.digital.no_locals = held;
        for (name, value) in matched?.bindings {
            if scope.digital.event_sources.contains_key(&name) {
                continue;
            }
            let constant = constants.iter().find(|(constant, _)| *constant == name).map(|(_, value)| *value);
            Self::set_value(scope, name, value, constant);
        }
        Some(())
    }

    /// `name` holds `value` from here on, and `constant` when it is a scalar one.
    fn set_value(scope: &mut ElaboratorScope, name: DeclarationId, value: LoweredExpr, constant: Option<TypeConstant>) {
        scope.digital.texts.remove(&name);
        scope.analog.values.insert(name, value);
        match constant {
            Some(constant @ (TypeConstant::Integer(_) | TypeConstant::Bool(_) | TypeConstant::Real(_))) => scope.values.unrolled.bind(name, constant),
            _ => {
                scope.values.unrolled.unbind(name);
            }
        }
    }

    /// `name` holds the value of `source` from here on (a `str` its text), and the constant it folds to, when it does.
    pub(in crate::elaboration) fn bind_name(&mut self, scope: &mut ElaboratorScope, name: DeclarationId, source: BodyExpressionId) -> Option<()> {
        match self.typed_local(name) {
            Some(CheckedType::Str) if self.digital().is_text_known(scope, source) => {
                let text = self.digital().text_of(scope, source)?;
                scope.analog.values.remove(&name);
                scope.digital.texts.insert(name, text);
            }
            Some(CheckedType::Node(_) | CheckedType::AnyNode) => {
                let node = self.node_bound_to(scope, source)?;
                scope.digital.handles.insert(name, node);
            }
            Some(held) if self.holds_optional_node(Some(&held)) => self.optional_argument(scope, name, source).bind(scope),
            // a function or a closure that reaches a site stands for its source
            _ if self.intrinsic_callable(scope, source).is_some() => {
                let (source, environment) = self.held_callable(scope, source);
                Self::name_callable(scope, name, source, environment);
            }
            // a name that holds an event stands for its source as it is here (§13 rule 8, `event_values.rs`)
            Some(held) if self.digital().holds_event(&held) => {
                let held = self.digital().event_bound_here(scope, source);
                scope.digital.event_sources.insert(name, held);
            }
            _ => {
                let folded = self.fold_scalar(scope, source);
                let value = self.values().lower_expression(scope, source)?;
                Self::set_value(scope, name, value, folded);
            }
        }
        Some(())
    }

    /// `let name;`: the name holds the zero of its type until it is assigned, which is before it is read (§1.7.5). An event has none.
    pub(in crate::elaboration) fn bind_deferred(&mut self, scope: &mut ElaboratorScope, pattern: PatternId) {
        for name in self.state.design.pattern_bindings(pattern) {
            let Some(value_type) = self.typed_local(name).filter(|held| !self.digital().holds_event(held)).and_then(|held| self.computed_value_type(&held)) else { continue };
            let origin = self.state.locator.declaration(name);
            if let Some(zero) = self.values().zero(&value_type, origin) {
                Self::set_value(scope, name, zero, None);
            }
        }
    }

    /// `name` holds the constant `constant`, read at `at`.
    fn hold_constant(&mut self, scope: &mut ElaboratorScope, name: DeclarationId, constant: TypeConstant, at: BodyExpressionId) {
        let Some(value_type) = self.typed_local(name).and_then(|held| self.computed_value_type(&held)) else {
            scope.values.unrolled.bind(name, constant);
            return;
        };
        let origin = self.expression_origin(at);
        let value = self.values().constant_expression(constant, value_type, origin);
        Self::set_value(scope, name, value, Some(constant));
    }

    // ---- assignments -------------------------------------------------------------------------

    /// `name = value;`, `name op= value;` and an assignment to a part of a name: the name holds the new value. `None` after a
    /// diagnostic.
    pub(in crate::elaboration) fn run_assignment(&mut self, scope: &mut ElaboratorScope, assignment: BodyExpressionId) -> Option<()> {
        let BodyExpressionKind::Assign { op, left, right } = self.state.design.expression_node(assignment).kind else { return None };
        let target = self.state.design.inside_parentheses(left);
        let whole = match self.state.design.expression_node(target).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_resolution(path) {
                PomResolution::Declaration(name) => Some(name),
                _ => None,
            },
            _ => None,
        };
        if let (Some(name), None) = (whole, op) {
            return self.bind_name(scope, name, right);
        }
        if whole.is_none() && let Some(assigned) = self.digital().assign_event_part(scope, assignment) {
            return assigned;
        }
        if self.run_folded(scope, assignment)? {
            return Some(());
        }
        // an operator the checker resolved to the `impl` of a type, and a part of a value, run as the statement they are
        let held = whole.and_then(|name| scope.analog.values.get(&name).map(|value| (name, *value)));
        let (Some(op), Some((name, value))) = (op, held.filter(|_| !matches!(self.state.types.callee(assignment), Some(crate::types::Callee::Method(_))))) else {
            return self.run_as_code(scope, assignment);
        };
        let old = self.own_copy(value);
        let operand = self.values().lower_expression(scope, right)?;
        let (value_type, origin) = (self.type_of(old), self.expression_origin(assignment));
        let value = self.emit(Expression::Binary { operator: ValueLowering::binary_op(op), left: old, right: operand }, value_type, origin);
        Self::set_value(scope, name, value, None);
        Some(())
    }

    /// Runs `statement`, which only assigns names, at elaboration: whether it folds. `None` after a diagnostic, of a loop that never
    /// ends (`E0106`). A statement that panics does not fold: it panics where it runs.
    pub(in crate::elaboration) fn run_folded(&mut self, scope: &mut ElaboratorScope, statement: BodyExpressionId) -> Option<bool> {
        let bindings: Bindings = self.scope_bindings(scope);
        let assigned = match self.state.constants.assigned_by(statement, &bindings) {
            Ok(assigned) => assigned,
            Err(fault @ ConstFault::Coded { .. }) => {
                self.const_fault(&fault, "the body of a function that returns an `Event`");
                return None;
            }
            Err(_) => return Some(false),
        };
        let held: Vec<(DeclarationId, TypeConstant)> = assigned.into_iter().filter(|(name, _)| scope.analog.values.contains_key(name) || scope.digital.texts.contains_key(name)).collect();
        if held.iter().any(|(_, constant)| !matches!(constant, TypeConstant::Integer(_) | TypeConstant::Bool(_) | TypeConstant::Real(_))) {
            return Some(false);
        }
        for (name, constant) in held {
            self.hold_constant(scope, name, constant, statement);
        }
        Some(true)
    }

    /// Runs `statement`, which only assigns names, as the code it is: each name it assigns holds the value the code leaves in it.
    /// `None` after a diagnostic.
    pub(in crate::elaboration) fn run_as_code(&mut self, scope: &mut ElaboratorScope, statement: BodyExpressionId) -> Option<()> {
        let written = self.state.constants.written_in(statement);
        if written.iter().any(|name| scope.digital.texts.contains_key(name) || scope.digital.event_sources.contains_key(name)) {
            let span = self.state.design.expression_node(statement).span;
            let message = "a name that holds an event or a text is assigned in code only the run counts: an event is hardware, known before the run (§13 rule 8, §1.4.7)".to_string();
            self.report(scope.values.file, crate::msl::Diagnostic::new("E0133", message, span, "an event chosen at run time"));
            return None;
        }
        for (name, value) in self.values().values_after(scope, statement)? {
            Self::set_value(scope, name, value, None);
        }
        Some(())
    }

    // ---- the variable of a `for` ---------------------------------------------------------------

    /// Binds the pattern `pattern` of the `for` of `pass` to what this pass goes over: the number of a range, or the element of the
    /// array as it was where the loop began. `None` after a diagnostic.
    pub(in crate::elaboration) fn bind_pass(&mut self, scope: &mut ElaboratorScope, pattern: PatternId, pass: &SymbolicPass) -> Option<()> {
        let place = pass.position;
        if let Some(value) = pass.counted.as_deref().and_then(|counted| counted.get(place)) {
            for name in self.state.design.pattern_bindings(pattern) {
                self.hold_constant(scope, name, *value, pass.looped);
            }
            return Some(());
        }
        let Some(sequence) = &pass.sequence else {
            self.internal_error("a pass of a `for` over neither a range nor an array");
            return None;
        };
        let element_type = match self.typed(sequence.source()) {
            Some(CheckedType::Array(element, _)) => Some(*element),
            _ => None,
        };
        if self.bind_event_parts(scope, pattern, element_type, &sequence.part(vec![EventPart::Element(place)]))? {
            return Some(());
        }
        let (element, folded) = self.digital().element_of(scope, sequence, place)?;
        let constants: Vec<(DeclarationId, TypeConstant)> = match self.state.design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => folded.map(|constant| (binding, constant)).into_iter().collect(),
            _ => Vec::new(),
        };
        self.bind_tested(scope, pattern, &PatternSubject::Value(element), &constants)
    }
}

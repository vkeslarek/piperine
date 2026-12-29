//! The run, at elaboration, of a body that yields an event (§13 rules 7 and 8): the body of a `fn` that returns an `Event`
//! (`events.rs`), and an `if`, a `match`, a block or a `loop` that gives one.
//!
//! The steps run in order (`analog/symbolic.rs`): a `let` and an assignment set names, and a choice that folds takes its branch. One
//! the run decides chooses between events, so each branch runs on to the end of the body and its disjuncts are guarded by the
//! choice, `(c && e₁) || (!c && e₂)` (§13 rule 1: a guard is evaluated in the microstep the event fires in). `if let`, `while let`
//! and `let .. else` choose by the test of their pattern.
//!
//! An operand that leaves the body or assigns a name runs before the expression that reads it, and so do the operands before it, in
//! order (§1.5.18): what each gave is held (`value/operand_exits.rs`) and read where the operand stands. The run so knows one
//! expression at a time, and an exit ends it wherever it is written (§1.5.16).
//!
//! A loop that gives the event, returns from the function or assigns an event is run pass by pass, so its trip count is constant or
//! is `E0416` (§11 rule 12). Any other loop only computes: it is folded, or it is lowered as the loop it is.

use std::collections::BTreeSet;

use super::FunctionLowering;
use crate::elaboration::analog::expansion::Environment;
use crate::elaboration::analog::selectors::ArmSelector;
use crate::elaboration::analog::symbolic::{SymbolicDecision, SymbolicFlow, SymbolicPass, SymbolicSelector, SymbolicStep, SymbolicTarget};
use crate::elaboration::analog::unroll::DEPTH;
use crate::elaboration::digital::events::Disjunct;
use crate::elaboration::constants::{CountedRange, HeldConstant};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::operand_exits::HeldOperand;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BlockNode, BodyArm, BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, BodyWalk};
use crate::stack::Stack;
use crate::types::CheckedType;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, UnaryOp, ValueType};

/// The most passes of a loop that only computes which are run one by one when it does not fold: past it the loop is lowered.
const PASSES: usize = 64;

/// The most passes of a loop that are run at elaboration (§1 rule 11).
const MOST_PASSES: usize = 1 << 24;

/// What a step does to the run: the disjuncts of the event, or the next step.
type EventFlow = SymbolicFlow<Vec<Disjunct>>;

impl FunctionLowering<'_, '_, '_> {
    /// Runs `steps` to the event the body yields. `None` after a diagnostic.
    pub(super) fn run_event_steps(&mut self, scope: &mut ElaboratorScope, mut steps: Vec<SymbolicStep>) -> Option<Vec<Disjunct>> {
        while let Some(step) = steps.pop() {
            let flow = match step {
                SymbolicStep::Statement(statement) => self.run_event_statement(scope, statement, &mut steps)?,
                SymbolicStep::Expression { expression, target } => self.run_event_expression(scope, expression, target, &mut steps)?,
                SymbolicStep::Pass(pass) => self.run_event_pass(scope, pass, &mut steps)?,
                SymbolicStep::OperandEnd(operand) => {
                    scope.values.held.entry(operand).or_insert(HeldOperand::Nothing);
                    SymbolicFlow::Next
                }
                SymbolicStep::LoopEnd(_) => SymbolicFlow::Next,
            };
            if let SymbolicFlow::Done(disjuncts) = flow {
                return Some(disjuncts);
            }
        }
        // the check types the body: it ends in its event, or in an exit
        self.internal_error("the body of a function that returns an `Event` ran to its end and gave none");
        None
    }

    /// A statement that is no expression: a `let`, an item or a lone `;`.
    fn run_event_statement(&mut self, scope: &mut ElaboratorScope, statement: BodyStatementId, steps: &mut Vec<SymbolicStep>) -> Option<EventFlow> {
        match &self.state.design.statement_node(statement).kind {
            // an item is in scope in its block, and running the block declares nothing
            BodyStatementKind::Empty | BodyStatementKind::Item(_) => {}
            BodyStatementKind::Let { pattern, initial_value: None, .. } => self.analog().bind_deferred(scope, *pattern),
            BodyStatementKind::Let { pattern, initial_value: Some(source), else_: None, .. } => {
                // an initializer that leaves the body, or assigns a name, runs step by step up to its value
                if self.leaves(*source) || self.assigns_a_name(scope, *source) {
                    steps.push(SymbolicStep::Expression { expression: *source, target: SymbolicTarget::Pattern(*pattern) });
                } else {
                    self.analog().bind_pattern(scope, *pattern, *source)?;
                }
            }
            BodyStatementKind::Let { initial_value: Some(source), else_: Some(_), .. } if self.runs_ahead(scope, *source) => {
                steps.push(SymbolicStep::Statement(statement));
                self.push_operand(steps, *source);
            }
            BodyStatementKind::Let { pattern, initial_value: Some(source), else_: Some(otherwise), .. } => {
                let selector = SymbolicSelector::Pattern { subject: *source, pattern: *pattern };
                let mut skipped = steps.clone();
                self.analog().push_block(scope, &mut skipped, &otherwise.statements, SymbolicTarget::Statement);
                return self.run_choice(scope, selector, steps.clone(), skipped, steps);
            }
            BodyStatementKind::Expression { .. } | BodyStatementKind::Contribution { .. } | BodyStatementKind::Commit { .. } | BodyStatementKind::Signal(_) | BodyStatementKind::Reaction(_) => {
                self.internal_error("a statement of a module reached the body of a function that returns an `Event`");
                return None;
            }
        }
        Some(SymbolicFlow::Next)
    }

    /// An expression of the body, whose value `target` takes.
    fn run_event_expression(&mut self, scope: &mut ElaboratorScope, expression: BodyExpressionId, target: SymbolicTarget, steps: &mut Vec<SymbolicStep>) -> Option<EventFlow> {
        let expression = self.state.design.inside_parentheses(expression);
        if self.push_operands(scope, expression, target, steps) {
            return Some(SymbolicFlow::Next);
        }
        match &self.state.design.expression_node(expression).kind {
            BodyExpressionKind::Return(Some(returned)) => {
                steps.clear();
                steps.push(SymbolicStep::Expression { expression: *returned, target: SymbolicTarget::Result });
            }
            BodyExpressionKind::Break(value) => self.leave_loop(*value, steps)?,
            BodyExpressionKind::Continue => self.next_pass(steps)?,
            BodyExpressionKind::Block(block) => self.analog().push_block(scope, steps, &block.statements, target),
            BodyExpressionKind::If { condition, then, else_ } => {
                let (mut taken, mut skipped) = (steps.clone(), steps.clone());
                self.analog().push_block(scope, &mut taken, &then.statements, target);
                skipped.extend(else_.map(|otherwise| SymbolicStep::Expression { expression: otherwise, target }));
                let selector = self.analog().selector_of(*condition);
                return self.run_choice(scope, selector, taken, skipped, steps);
            }
            BodyExpressionKind::Match { scrutinee, arms } => return self.run_event_match(scope, *scrutinee, arms, target, steps),
            BodyExpressionKind::For { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } => self.run_event_loop(scope, expression, target, steps)?,
            BodyExpressionKind::Assign { .. } => self.analog().run_assignment(scope, expression)?,
            _ => return self.take_event_value(scope, expression, target),
        }
        Some(SymbolicFlow::Next)
    }

    /// Gives the value of `expression`, which holds no exit, to `target`.
    fn take_event_value(&mut self, scope: &mut ElaboratorScope, expression: BodyExpressionId, target: SymbolicTarget) -> Option<EventFlow> {
        match target {
            SymbolicTarget::Result => return Some(SymbolicFlow::Done(self.digital().disjuncts(scope, expression)?)),
            SymbolicTarget::Pattern(pattern) => self.analog().bind_pattern(scope, pattern, expression)?,
            SymbolicTarget::Operand(operand) => self.hold_operand(scope, operand, expression)?,
            // an event nothing takes is still judged as one
            SymbolicTarget::Statement if self.typed(expression).is_some_and(|value| self.digital().holds_event(&value)) => {
                if self.typed(expression) == Some(CheckedType::Event) {
                    self.digital().disjuncts(scope, expression)?;
                }
            }
            SymbolicTarget::Statement if self.assigns_a_name(scope, expression) => self.analog().run_as_code(scope, expression)?,
            SymbolicTarget::Statement => {
                self.values().lower_expression(scope, expression)?;
            }
        }
        Some(SymbolicFlow::Next)
    }

    // ---- operands ------------------------------------------------------------------------------

    /// Whether running `expression` may leave the code around it.
    fn leaves(&self, expression: BodyExpressionId) -> bool {
        BodyWalk::new(self.state.design).leaves(expression)
    }

    /// Whether the operand `operand` runs before the expression that reads it: it leaves the body or assigns a name, and did not run yet.
    fn runs_ahead(&self, scope: &ElaboratorScope, operand: BodyExpressionId) -> bool {
        !scope.values.held.contains_key(&self.state.design.inside_parentheses(operand)) && (self.leaves(operand) || self.assigns_a_name(scope, operand))
    }

    /// Pushes the operands of `expression` up to the last that runs ahead, the first to run first, and `expression` itself after them;
    /// whether there is one. The value of an exit is what the exit gives, run where it is.
    fn push_operands(&self, scope: &ElaboratorScope, expression: BodyExpressionId, target: SymbolicTarget, steps: &mut Vec<SymbolicStep>) -> bool {
        if matches!(self.state.design.expression_node(expression).kind, BodyExpressionKind::Return(_) | BodyExpressionKind::Break(_)) {
            return false;
        }
        let operands = BodyWalk::new(self.state.design).operands(expression);
        let Some(last) = operands.iter().rposition(|operand| self.runs_ahead(scope, *operand)) else { return false };
        steps.push(SymbolicStep::Expression { expression, target });
        for operand in operands[..=last].iter().rev().filter(|operand| !scope.values.held.contains_key(operand)) {
            self.push_operand(steps, *operand);
        }
        true
    }

    /// Pushes the run of the operand `operand`, whose value is then held.
    fn push_operand(&self, steps: &mut Vec<SymbolicStep>, operand: BodyExpressionId) {
        let operand = self.state.design.inside_parentheses(operand);
        steps.push(SymbolicStep::OperandEnd(operand));
        steps.push(SymbolicStep::Expression { expression: operand, target: SymbolicTarget::Operand(operand) });
    }

    /// Holds the operand `operand`, whose value `given` gives: itself, or what a choice, a block or a loop in it led to. `None` after a
    /// diagnostic.
    fn hold_operand(&mut self, scope: &mut ElaboratorScope, operand: BodyExpressionId, given: BodyExpressionId) -> Option<()> {
        let held_type = self.typed(given);
        let mut constant = HeldConstant::AtRun;
        let held = if held_type.as_ref().is_some_and(|held| self.digital().holds_event(held)) {
            HeldOperand::Event(self.digital().event_bound_here(scope, given))
        } else if held_type == Some(CheckedType::Str) && self.digital().is_text_known(scope, given) {
            let text = self.digital().text_of(scope, given)?;
            constant = self.state.constants.hold_text(&text);
            HeldOperand::Text(text)
        } else if self.names_a_place(scope, given, held_type.as_ref()) {
            // what finds the place is read now: a later operand may assign it
            for inside in BodyWalk::new(self.state.design).operands(given).into_iter().filter(|inside| !scope.values.held.contains_key(inside)).collect::<Vec<_>>() {
                self.hold_operand(scope, inside, inside)?;
            }
            HeldOperand::Place(given)
        } else {
            // the lift of the operand itself is applied where it is read
            let lifted = operand == given && self.state.types.lifted(operand).is_some();
            if !lifted {
                constant = self.held_constant(scope, given);
            }
            let value = if operand == given { self.values().lower_before_its_lift(scope, given)? } else { self.values().lower_expression(scope, given)? };
            HeldOperand::Value(value)
        };
        // one read as it is written is folded as it is written
        if !matches!(held, HeldOperand::Place(place) if place == operand) {
            scope.values.unrolled.hold(operand, constant);
        }
        scope.values.held.insert(operand, held);
        Some(())
    }

    /// The constant `given` folds to here, taken apart when it is composite.
    fn held_constant(&mut self, scope: &ElaboratorScope, given: BodyExpressionId) -> HeldConstant {
        if let Some(known) = self.analog().fold_scalar(scope, given) {
            return HeldConstant::Known(known);
        }
        let bindings = self.scope_bindings(scope);
        self.state.constants.tree(given, &bindings).map_or(HeldConstant::AtRun, HeldConstant::Composite)
    }

    /// Whether `given`, of type `held`, names a node, a carrier, a bundle or a function, or is a range, and no value of the run.
    fn names_a_place(&mut self, scope: &ElaboratorScope, given: BodyExpressionId, held: Option<&CheckedType>) -> bool {
        match held {
            Some(CheckedType::Carrier { .. } | CheckedType::Fn(..)) | None => true,
            Some(held) => self.is_bundle(Some(held)) || self.computed_value_type(held).is_none() || self.analog().intrinsic_callable(scope, given).is_some(),
        }
    }

    /// Forgets what the operands inside `looped` hold: the pass about to begin runs them again.
    fn forget_operands_of(&self, scope: &mut ElaboratorScope, looped: BodyExpressionId) {
        if scope.values.held.is_empty() {
            return;
        }
        let mut inside = Vec::new();
        BodyWalk::new(self.state.design).descendants_depth_first(looped, &mut inside);
        let inside: BTreeSet<BodyExpressionId> = inside.into_iter().filter(|expression| *expression != looped).collect();
        scope.values.held.retain(|operand, _| !inside.contains(operand));
        scope.values.unrolled.forget_held(|operand| inside.contains(&operand));
    }

    /// Whether `expression` assigns a name the run holds.
    fn assigns_a_name(&self, scope: &ElaboratorScope, expression: BodyExpressionId) -> bool {
        self.state.constants.written_in(expression).iter().any(|name| scope.analog.values.contains_key(name) || scope.digital.texts.contains_key(name) || scope.digital.event_sources.contains_key(name))
    }

    // ---- choices -----------------------------------------------------------------------------

    /// Goes on by `selector`: with `taken` when it holds, its names bound, and with `skipped` when it does not, put in `steps`; one
    /// the run decides forks the run. `None` after a diagnostic.
    fn run_choice(&mut self, scope: &mut ElaboratorScope, selector: SymbolicSelector, taken: Vec<SymbolicStep>, skipped: Vec<SymbolicStep>, steps: &mut Vec<SymbolicStep>) -> Option<EventFlow> {
        match self.analog().decide(scope, selector) {
            SymbolicDecision::Taken => {
                self.bind_selected(scope, selector)?;
                *steps = taken;
            }
            SymbolicDecision::Skipped => *steps = skipped,
            SymbolicDecision::AtRun => return self.fork(scope, selector, taken, skipped),
        }
        Some(SymbolicFlow::Next)
    }

    /// Binds the names of the pattern of `selector`, which matched. `None` after a diagnostic.
    fn bind_selected(&mut self, scope: &mut ElaboratorScope, selector: SymbolicSelector) -> Option<()> {
        match selector {
            SymbolicSelector::Condition(_) => Some(()),
            SymbolicSelector::Pattern { subject, pattern } => self.analog().bind_pattern(scope, pattern, subject),
        }
    }

    /// Runs `taken` and `skipped` each to the end of the body, the event of the first guarded by `selector` and the one of the second
    /// by its negation. `None` after a diagnostic.
    fn fork(&mut self, scope: &mut ElaboratorScope, selector: SymbolicSelector, taken: Vec<SymbolicStep>, skipped: Vec<SymbolicStep>) -> Option<EventFlow> {
        self.open_decision(scope, selector.expression())?;
        let before = Environment::of(scope);
        scope.values.decisions += 1;
        let first = self.bind_selected(scope, selector).and_then(|()| Stack::deep(|| self.run_event_steps(scope, taken)));
        before.clone().restore(scope);
        let second = if first.is_some() { Stack::deep(|| self.run_event_steps(scope, skipped)) } else { None };
        before.restore(scope);
        scope.values.decisions -= 1;
        let (mut first, mut second) = (first?, second?);
        for disjunct in &mut first {
            self.guard_by_selector(scope, selector, true, disjunct)?;
        }
        for disjunct in &mut second {
            self.guard_by_selector(scope, selector, false, disjunct)?;
        }
        first.extend(second);
        Some(SymbolicFlow::Done(first))
    }

    /// Judges a decision of the run at `at` inside the ones around it: past 1 024 of them the loop that makes them has no end the
    /// elaboration knows, `E0416`. `None` after the diagnostic.
    fn open_decision(&mut self, scope: &ElaboratorScope, at: BodyExpressionId) -> Option<()> {
        if (scope.values.decisions as usize) < DEPTH {
            return Some(());
        }
        let span = self.state.design.expression_node(at).span;
        self.analog().not_constant(scope, span, "the run decides more than 1 024 times whether the loop goes on");
        None
    }

    /// `selector`, or its negation when it does not hold, joins the guard of `disjunct`, before what it leads to; each
    /// disjunct has its own lowering (an IR expression has one place). `None` after a diagnostic.
    fn guard_by_selector(&mut self, scope: &mut ElaboratorScope, selector: SymbolicSelector, holds: bool, disjunct: &mut Disjunct) -> Option<()> {
        let locals = scope.values.locals.len();
        let tests = match selector {
            SymbolicSelector::Condition(condition) => {
                let lowered = self.analog().lower_guard_tests(scope, |values, scope| Some(vec![values.lower_expression(scope, condition)?]))?.pop()?;
                vec![if holds { lowered } else { self.negated(lowered, condition) }]
            }
            SymbolicSelector::Pattern { subject, pattern } => {
                let arm = ArmSelector { pattern, guard: None };
                if holds { self.arm_tests(scope, subject, &[], Some(arm))? } else { self.arm_tests(scope, subject, &[arm], None)? }
            }
        };
        self.guard_by_tests(scope, tests, locals, disjunct);
        Some(())
    }

    /// `tests`, in order, join the guard of `disjunct` (`DigitalLowering::guard_under`); `locals` is how many locals the
    /// scope held before they were lowered.
    fn guard_by_tests(&mut self, scope: &ElaboratorScope, tests: Vec<LoweredExpr>, locals: usize, disjunct: &mut Disjunct) {
        let digital = self.digital();
        let outer = tests.into_iter().map(|test| digital.conjunct(scope, test, locals)).collect();
        digital.guard_under(outer, disjunct);
    }

    /// `!lowered`, the negation of the condition `condition`.
    fn negated(&mut self, lowered: LoweredExpr, condition: BodyExpressionId) -> LoweredExpr {
        let origin = self.expression_origin(condition);
        self.emit(Expression::Unary { operator: UnaryOp::Not, expression: lowered }, ValueType::Bool, origin)
    }

    /// The tests that select `arm` after `earlier` did not match `scrutinee`. When one of them has a guard or binds a name they are read
    /// where no local is bound, so a name is its value. `None` after a diagnostic.
    fn arm_tests(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, earlier: &[ArmSelector], arm: Option<ArmSelector>) -> Option<Vec<LoweredExpr>> {
        let names_read = earlier.iter().chain(&arm).any(|arm| arm.guard.is_some() || !self.state.design.pattern_bindings(arm.pattern).is_empty());
        let before = Environment::of(scope);
        let held = scope.digital.no_locals;
        scope.digital.no_locals = held || names_read;
        let tests = self.analog().lower_guard_tests(scope, |values, scope| values.standalone_arm_tests(scope, scrutinee, earlier, arm));
        scope.digital.no_locals = held;
        before.restore(scope);
        tests
    }

    /// `match scrutinee { arms }`, whose value `target` takes. A scrutinee that folds takes its arm. One decided at the instant
    /// forks the run per arm, the event of arm `k` guarded by the tests that select it: no earlier arm matched and this one did, its
    /// guard included. The names a pattern binds are read as the values they are bound to. `None` after a diagnostic.
    fn run_event_match(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, arms: &[BodyArm], target: SymbolicTarget, steps: &mut Vec<SymbolicStep>) -> Option<EventFlow> {
        let reachable = self.analog().reachable_arms(scope, scrutinee, arms)?;
        let arms = reachable.as_slice();
        if let Some(selected) = self.selected_arm(scope, scrutinee, arms)? {
            let arm = &arms[selected];
            self.analog().bind_pattern(scope, arm.pattern, scrutinee)?;
            steps.push(SymbolicStep::Expression { expression: arm.body, target });
            return Some(SymbolicFlow::Next);
        }
        self.open_decision(scope, scrutinee)?;
        let before = Environment::of(scope);
        let mut all = Vec::new();
        // the arms with no guard cover every value (§1.8.6): the last of them takes what no other did
        let last_unguarded = arms.iter().rposition(|arm| arm.guard.is_none());
        for (position, arm) in arms.iter().enumerate() {
            let mut rest = steps.clone();
            rest.push(SymbolicStep::Expression { expression: arm.body, target });
            scope.values.decisions += 1;
            let found = self.analog().bind_pattern(scope, arm.pattern, scrutinee).and_then(|()| Stack::deep(|| self.run_event_steps(scope, rest)));
            scope.values.decisions -= 1;
            before.clone().restore(scope);
            // and so does one that tests nothing: no arm after it is reached
            let takes_the_rest = arm.guard.is_none() && (last_unguarded == Some(position) || self.analog().takes_every_value(arm.pattern));
            let earlier: Vec<ArmSelector> = arms[..position].iter().map(ArmSelector::of).collect();
            for mut disjunct in found? {
                let locals = scope.values.locals.len();
                let tested = (!takes_the_rest).then(|| ArmSelector::of(arm));
                let tests = self.arm_tests(scope, scrutinee, &earlier, tested)?;
                self.guard_by_tests(scope, tests, locals, &mut disjunct);
                all.push(disjunct);
            }
            if takes_the_rest {
                break;
            }
        }
        Some(SymbolicFlow::Done(all))
    }

    /// The arm a `match` on `scrutinee` takes when every test before it folds: `Some(None)` when the run decides, `None` after a
    /// diagnostic.
    fn selected_arm(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, arms: &[BodyArm]) -> Option<Option<usize>> {
        if let Some(selected) = self.analog().folded_selection(scope, scrutinee, arms) {
            return Some(Some(selected.position));
        }
        for (position, arm) in arms.iter().enumerate() {
            match self.analog().decide(scope, SymbolicSelector::Pattern { subject: scrutinee, pattern: arm.pattern }) {
                SymbolicDecision::Skipped => continue,
                SymbolicDecision::AtRun => return Some(None),
                SymbolicDecision::Taken => {}
            }
            let Some(guard) = arm.guard else { return Some(Some(position)) };
            let before = Environment::of(scope);
            self.analog().bind_pattern(scope, arm.pattern, scrutinee)?;
            let held = self.analog().folded_choice(scope, guard);
            before.restore(scope);
            match held {
                Some(true) => return Some(Some(position)),
                Some(false) => {}
                None => return Some(None),
            }
        }
        Some(None)
    }

    // ---- loops -------------------------------------------------------------------------------

    /// The loop `looped`, whose value `target` takes: run pass by pass when it steers the event, else folded or lowered as it is.
    /// `None` after a diagnostic.
    fn run_event_loop(&mut self, scope: &mut ElaboratorScope, looped: BodyExpressionId, target: SymbolicTarget, steps: &mut Vec<SymbolicStep>) -> Option<()> {
        if target == SymbolicTarget::Statement && !self.steers_event(scope, looped) {
            if self.analog().run_folded(scope, looped)? {
                return Some(());
            }
            if !self.runs_few_plain_passes(scope, looped) {
                return self.analog().run_as_code(scope, looped);
            }
        }
        let pass = self.first_pass(scope, looped)?;
        steps.push(SymbolicStep::LoopEnd(target));
        steps.push(SymbolicStep::Pass(pass));
        Some(())
    }

    /// Whether the loop `looped` decides which event the body yields: it returns, or it assigns a name that holds an event or a text
    /// known here, which no local of the run holds.
    fn steers_event(&self, scope: &ElaboratorScope, looped: BodyExpressionId) -> bool {
        self.leaves(looped) || self.state.constants.written_in(looped).iter().any(|name| scope.digital.event_sources.contains_key(name) || scope.digital.texts.contains_key(name))
    }

    /// Whether `looped` is a `for` of few passes over a range that folds whose body chooses nothing: its passes are the expressions
    /// they compute, which need no local.
    fn runs_few_plain_passes(&mut self, scope: &ElaboratorScope, looped: BodyExpressionId) -> bool {
        let BodyExpressionKind::For { iter, body, .. } = &self.state.design.expression_node(looped).kind else { return false };
        let chooses = self.body_expressions(body).iter().any(|inside| {
            matches!(
                self.state.design.expression_node(*inside).kind,
                BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::Break(_) | BodyExpressionKind::Continue
            )
        });
        !chooses && self.folded_range(scope, *iter).is_some_and(|range| matches!(range, CountedRange::Values(values) if values.len() <= PASSES))
    }

    /// The integers of the range `iter`, when both its bounds fold.
    fn folded_range(&mut self, scope: &ElaboratorScope, iter: BodyExpressionId) -> Option<CountedRange> {
        let BodyExpressionKind::Range { low: Some(low), high: Some(high), inclusive } = self.state.design.expression_node(self.named_place(scope, iter)).kind else { return None };
        let bounds = (self.analog().fold_scalar(scope, low)?, self.analog().fold_scalar(scope, high)?);
        self.state.constants.counted_range(low, bounds, inclusive).ok()
    }

    /// The first pass of the loop `looped`. A `for` goes over a range that folds or over an array, whose length is constant; any other
    /// is `E0416`. `None` after a diagnostic.
    fn first_pass(&mut self, scope: &ElaboratorScope, looped: BodyExpressionId) -> Option<SymbolicPass> {
        let node = self.state.design.expression_node(looped);
        let BodyExpressionKind::For { iter, .. } = &node.kind else {
            return Some(SymbolicPass { looped, position: 0, end: None, counted: None, sequence: None, tested: false });
        };
        let (iter, span) = (*iter, node.span);
        let (end, counted, sequence) = match self.folded_range(scope, iter) {
            Some(CountedRange::Values(values)) => (Some(values.len()), Some(values.into()), None),
            Some(CountedRange::TooMany(_)) => (None, None, None),
            None => {
                let Some(CheckedType::Array(_, length)) = self.typed(iter) else { return self.unknown_passes(scope, span) };
                let Some(count) = length.fixed() else { return self.unknown_passes(scope, span) };
                (usize::try_from(count).ok(), None, Some(self.digital().event_bound_here(scope, iter)))
            }
        };
        let Some(end) = end.filter(|end| *end <= MOST_PASSES) else {
            self.report_too_many(scope, span);
            return None;
        };
        Some(SymbolicPass { looped, position: 0, end: Some(end), counted, sequence, tested: false })
    }

    /// `E0416`: the `for` at `span` has no constant count of passes.
    fn unknown_passes(&mut self, scope: &ElaboratorScope, span: Span) -> Option<SymbolicPass> {
        self.analog().not_constant(scope, span, "this `for` goes over neither a range whose bounds are constant nor an array");
        None
    }

    /// `E0104`: the loop at `span` runs past the most passes a loop is run for at elaboration (§1 rule 11).
    fn report_too_many(&mut self, scope: &ElaboratorScope, span: Span) {
        let message = "a loop that gives the event of a function runs more than 2^24 iterations (§1 rule 11)".to_string();
        self.report(scope.values.file, Diagnostic::new("E0104", message, span, "too many iterations"));
    }

    /// Runs the pass `pass` of its loop: its body and then the next pass, unless the loop is over. `None` after a diagnostic.
    fn run_event_pass(&mut self, scope: &mut ElaboratorScope, pass: SymbolicPass, steps: &mut Vec<SymbolicStep>) -> Option<EventFlow> {
        let node = self.state.design.expression_node(pass.looped);
        if !pass.tested {
            self.forget_operands_of(scope, pass.looped);
        }
        match &node.kind {
            BodyExpressionKind::For { pattern, body, .. } => {
                if pass.end.is_none_or(|end| pass.position >= end) {
                    return Some(SymbolicFlow::Next);
                }
                self.analog().bind_pass(scope, *pattern, &pass)?;
                self.push_pass(scope, steps, pass, body);
            }
            BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } if pass.position >= MOST_PASSES => {
                self.report_too_many(scope, node.span);
                return None;
            }
            BodyExpressionKind::While { condition, .. } if self.runs_ahead(scope, BodyWalk::new(self.state.design).tested(*condition)) => {
                steps.push(SymbolicStep::Pass(SymbolicPass { tested: true, ..pass }));
                self.push_operand(steps, BodyWalk::new(self.state.design).tested(*condition));
            }
            BodyExpressionKind::While { condition, body } => {
                let selector = self.analog().selector_of(*condition);
                let mut taken = steps.clone();
                self.push_pass(scope, &mut taken, pass, body);
                return self.run_choice(scope, selector, taken, steps.clone(), steps);
            }
            BodyExpressionKind::Loop { body } => self.push_pass(scope, steps, pass, body),
            _ => {
                self.internal_error("a pass of an expression that is no loop");
                return None;
            }
        }
        Some(SymbolicFlow::Next)
    }

    /// Pushes the statements `body` of the pass `pass` and, to run after them, the pass that follows it.
    fn push_pass(&mut self, scope: &ElaboratorScope, steps: &mut Vec<SymbolicStep>, pass: SymbolicPass, body: &BlockNode) {
        steps.push(SymbolicStep::Pass(SymbolicPass { position: pass.position + 1, tested: false, ..pass }));
        self.analog().push_block(scope, steps, &body.statements, SymbolicTarget::Statement);
    }

    /// `break` and `break value`: the innermost loop is over, and what takes its value takes `value`. `None` when no loop is open,
    /// which the check refuses.
    fn leave_loop(&mut self, value: Option<BodyExpressionId>, steps: &mut Vec<SymbolicStep>) -> Option<()> {
        self.leave_tested_loops(steps);
        while let Some(step) = steps.pop() {
            if let SymbolicStep::LoopEnd(target) = step {
                steps.extend(value.map(|expression| SymbolicStep::Expression { expression, target }));
                return Some(());
            }
        }
        self.internal_error("a `break` outside a loop reached the body of a function that returns an `Event`");
        None
    }

    /// `continue`: the next pass of the innermost loop. `None` when no loop is open, which the check refuses.
    fn next_pass(&mut self, steps: &mut Vec<SymbolicStep>) -> Option<()> {
        self.leave_tested_loops(steps);
        while let Some(step) = steps.last() {
            if matches!(step, SymbolicStep::Pass(_)) {
                return Some(());
            }
            steps.pop();
        }
        self.internal_error("a `continue` outside a loop reached the body of a function that returns an `Event`");
        None
    }

    /// Drops the loops whose `while` condition is being run, the innermost ones: a `break` and a `continue` there are of the loop around
    /// them (§1.8.10).
    fn leave_tested_loops(&self, steps: &mut Vec<SymbolicStep>) {
        while let Some(at) = steps.iter().rposition(|step| matches!(step, SymbolicStep::Pass(_) | SymbolicStep::LoopEnd(_))).filter(|at| matches!(&steps[*at], SymbolicStep::Pass(pass) if pass.tested)) {
            let end = steps[..at].iter().rposition(|step| matches!(step, SymbolicStep::LoopEnd(_)));
            steps.truncate(end.unwrap_or(0));
        }
    }
}

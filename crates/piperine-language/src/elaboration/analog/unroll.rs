//! Analog loops and recursions that cannot stay what they are are expanded at elaboration
//! (part IV §11 rule 12, part III §8.3.4, part I §3 rule 12).
//!
//! * A loop in an `analog` block that holds a contribution, a placement or a site (a `ddt`, a `noise`, a `limit`, a `delay`, a
//!   `convolve`, a `last_accepted`: the one list of `core_sites.rs`), in its body or in a function it calls, is its unrolling: the
//!   trip count is folded by `ConstEval` over the params and constants of the frame (and the loop
//!   variables of the loops around it), and each iteration is the body lowered again with the loop
//!   variable bound to its constant (`ValueScope::unrolled`). A placement in iteration `k` is a distinct
//!   instance, hoisted by the existing rule and numbered in unrolled order (D16). A trip count that
//!   does not fold is `E0416`, the one code of §11 rule 12, whatever the loop holds. A loop that holds
//!   none of them stays a loop in the IR, but one of known count that makes function values each pass has its own of (§14.2.1) or calls
//!   `ac_stim` or `bound_step`.
//! * A recursion that makes no structure is a residual recursive function in `analog` as anywhere else: the IR holds a
//!   function that calls itself, and a run bounds its depth.
//! * A call from an `analog` block of a function that reaches a recursion that makes structure (a site of `core_sites.rs`, an
//!   `ac_stim` or a `bound_step` in one of its functions) is expanded where it stands, its parameters bound to the constants
//!   its arguments fold to, so each decision the recursion hangs on folds and only the arm it selects is lowered. A decision
//!   that does not fold, or a depth past 1 024, is `E0126` naming the function.

use super::AnalogLowering;
use std::collections::BTreeSet;

use piperine_ir::{TypeConstant, ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt};

use crate::elaboration::constants::{Bindings, ConstFault, CountedRange};
use super::core_sites::CoreSite;
use crate::elaboration::digital::emitting_callables::{CapturedNames, InlinedArgument};
use crate::elaboration::digital::records::InlinedCall;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::state::{RuntimeExit, UnrolledExit, UnrolledLoop};
use crate::elaboration::value::ValueLowering;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyArm, BlockNode, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution, BodyStatementKind};
use crate::types::{Callee, Substitution};

/// The deepest call an expansion follows (Q5, §1 rule 11).
pub(in crate::elaboration) const DEPTH: usize = 1024;

/// One recursive call being expanded: the function, and how many decisions that did not fold the
/// code sat under when its expansion began.
#[derive(Clone)]
pub(in crate::elaboration) struct Expansion {
    /// The function whose body is being lowered in place.
    function: DeclarationId,
    /// `ValueScope::decisions` at the call.
    decisions: u32,
}

impl Expansion {
    /// The expansion of a call of `function` that begins with `decisions` decisions that did not fold around it.
    pub(in crate::elaboration) fn begin(function: DeclarationId, decisions: u32) -> Expansion {
        Expansion { function, decisions }
    }

    /// Whether this expansion is of `function`: a call of it now is a recursion.
    pub(in crate::elaboration) fn is_of(&self, function: DeclarationId) -> bool {
        self.function == function
    }

    /// Whether this expansion is of `function` and a decision that did not fold lies between it and a call of
    /// `function` made under `decisions` of them: the recursion hangs on it, so it never ends.
    pub(super) fn hangs_on_unfolded(&self, function: DeclarationId, decisions: u32) -> bool {
        self.function == function && decisions > self.decisions
    }
}

impl AnalogLowering<'_, '_, '_> {
    // ---- loops -------------------------------------------------------------------------------

    /// The loop statement `expr` of an `analog` block as its unrolling, its statements appended to
    /// `out`; `None` when it is no loop of an `analog` block or holds nothing that unrolls it,
    /// `Some(false)` after a diagnostic.
    pub(in crate::elaboration) fn lower_analog_loop(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, expr: BodyExpressionId) -> Option<bool> {
        if !scope.analog.in_analog_block {
            return None;
        }
        let node = self.state.design.expression_node(self.state.design.inside_parentheses(expr)).clone();
        let body = match &node.kind {
            BodyExpressionKind::For { body, .. } | BodyExpressionKind::While { body, .. } | BodyExpressionKind::Loop { body } => body.clone(),
            _ => return None,
        };
        let counted = matches!(&node.kind, BodyExpressionKind::For { iter, .. } if matches!(self.state.design.expression_node(self.state.design.inside_parentheses(*iter)).kind, BodyExpressionKind::Range { low: Some(_), high: Some(_), .. }));
        if !(self.adds_structure(&body) || (counted && self.raises_an_order(&body)) || self.makes_functions_in_known_passes(scope, &node.kind) || self.calls_the_solver_in_known_passes(scope, &node.kind)) {
            return None;
        }
        let BodyExpressionKind::For { pattern: pat, iter, .. } = &node.kind else {
            self.not_constant(scope, node.span, "a `while` or a `loop` has no trip count");
            return Some(false);
        };
        let iter = self.state.design.inside_parentheses(*iter);
        let BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive } = self.state.design.expression_node(iter).kind else {
            self.not_constant(scope, node.span, "a `for` that is not over a range with both bounds has no constant trip count");
            return Some(false);
        };
        // the pattern of a `for` is irrefutable (§1.6.11), so over the integers of a range each name in it is the integer
        let variables = self.state.design.pattern_bindings(*pat);
        let Some(values) = self.trip_values(scope, (lo, hi), inclusive, node.span) else { return Some(false) };
        Some(self.unroll(scope, out, &variables, values, &body))
    }

    /// Whether `body` contributes, places a module, a core site or an event source (§13 rule 10), or reads an element of an array of
    /// nodes (the node an index names is fixed at elaboration, `elements.rs`): the loop around it is unrolled, so it has a constant trip
    /// count or is `E0416` (§11 rule 12). A loop that does none of these stays a run-time loop whatever its bounds.
    pub(in crate::elaboration) fn adds_structure(&mut self, body: &BlockNode) -> bool {
        if crate::pom::BodyWalk::new(self.state.design).nested_statements(&body.statements).iter().any(|s| matches!(self.state.design.statement_node(*s).kind, BodyStatementKind::Contribution { .. })) {
            return true;
        }
        let inside = self.body_expressions(body);
        let reach = self.code_reach(&inside);
        if reach.limits || reach.reads_history || !self.placements_in(body).is_empty() || !self.children_in(body).is_empty() {
            return true;
        }
        let node_element = |expr: &BodyExpressionId| match &self.state.design.expression_node(*expr).kind {
            BodyExpressionKind::Index { expression: base, .. } => match &self.state.design.expression_node(*base).kind {
                BodyExpressionKind::Path(path) => matches!(self.state.design.path_node(*path).segments.last().map(|s| s.resolution), Some(PomResolution::Declaration(decl)) if self.state.types.node_array(decl).is_some()),
                _ => false,
            },
            _ => false,
        };
        inside.iter().any(|expr| node_element(expr) || CoreSite::of(self.state.types.core_item(*expr)).is_some()) || inside.iter().any(|expr| self.functions().gives_event(*expr))
    }

    /// Whether the loop `kind` counts between bounds known at elaboration and its body makes function values each pass has its own of. One
    /// whose count is not known stays a loop of the run, where making such a value is refused (`value/numbered_functions.rs`).
    fn makes_functions_in_known_passes(&mut self, scope: &ElaboratorScope, kind: &BodyExpressionKind) -> bool {
        let BodyExpressionKind::For { iter, body, .. } = kind else { return false };
        let BodyExpressionKind::Range { low: Some(low), high: Some(high), .. } = self.state.design.expression_node(self.state.design.inside_parentheses(*iter)).kind else { return false };
        self.makes_functions_by_pass(body) && self.is_known(scope, (low, high))
    }

    /// Whether the loop `kind` counts between bounds known at elaboration and its body calls `ac_stim` or `bound_step`, each call of a
    /// pass one of its own. §11 rule 12 asks no constant count for them: one whose count is not known stays a loop of the run, where
    /// the call is refused by name (`site_shadow.rs`).
    fn calls_the_solver_in_known_passes(&mut self, scope: &ElaboratorScope, kind: &BodyExpressionKind) -> bool {
        let BodyExpressionKind::For { iter, body, .. } = kind else { return false };
        let BodyExpressionKind::Range { low: Some(low), high: Some(high), .. } = self.state.design.expression_node(self.state.design.inside_parentheses(*iter)).kind else { return false };
        self.calls_the_solver(body) && self.is_known(scope, (low, high))
    }

    /// Whether `body` calls `ac_stim` or `bound_step`, itself or in a function it calls.
    fn calls_the_solver(&self, body: &BlockNode) -> bool {
        let reach = self.code_reach(&self.body_expressions(body));
        reach.holds_stimulus || reach.bounds
    }

    /// Whether elaboration knows the bounds `(low, high)` of a loop `scope` stands in.
    fn is_known(&mut self, scope: &ElaboratorScope, (low, high): (BodyExpressionId, BodyExpressionId)) -> bool {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        [low, high].into_iter().all(|bound| self.state.constants.value(bound, &bindings).is_ok())
    }

    /// Whether `body` makes a function value held as a number that a loop of the run cannot hold: a closure that keeps what it captured in
    /// the pass, or any where the body calls such a value, which may be one an earlier pass made.
    fn makes_functions_by_pass(&self, body: &BlockNode) -> bool {
        let inside = self.body_expressions(body);
        let names_a_function = |expression: BodyExpressionId| self.state.design.path_declaration(expression).is_some_and(|named| matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Fn(_)));
        let callees: BTreeSet<BodyExpressionId> = inside.iter().filter_map(|expression| match &self.state.design.expression_node(*expression).kind {
            BodyExpressionKind::Call { callee, .. } => Some(*callee),
            _ => None,
        }).collect();
        let calls_a_value = callees.iter().any(|callee| !names_a_function(*callee) && self.is_numbered(*callee));
        inside.into_iter().filter(|expression| !callees.contains(expression)).any(|expression| match self.state.design.expression_node(expression).kind {
            BodyExpressionKind::Closure { .. } => self.is_numbered(expression) && (calls_a_value || self.state.types.closure_captures(expression).is_none_or(|captured| !captured.is_empty())),
            _ => calls_a_value && names_a_function(expression) && self.is_numbered(expression),
        })
    }

    /// The `For` loops over a range that the `analog` blocks of `module` write and that unroll (`adds_structure`, `raises_an_order`,
    /// `makes_functions_by_pass`, `calls_the_solver`): the bounds of each.
    pub(in crate::elaboration) fn unrolled_loop_ranges(&mut self, module: DeclarationId) -> Vec<(BodyExpressionId, BodyExpressionId)> {
        let design = self.state.design;
        let DeclarationKind::Module(data) = &design.declaration_data(module).kind else { return Vec::new() };
        let mut ranges = Vec::new();
        for block in &data.behaviors {
            let DeclarationKind::Behavior(behavior) = &design.declaration_data(*block).kind else { continue };
            if behavior.kind != crate::pom::BehaviorKind::Analog {
                continue;
            }
            for statement in crate::pom::BodyWalk::new(design).nested_statements(&behavior.body) {
                for expr in crate::pom::BodyWalk::new(design).statement_own_expressions(statement) {
                    let BodyExpressionKind::For { iter, body, .. } = &design.expression_node(self.state.design.inside_parentheses(expr)).kind else { continue };
                    let BodyExpressionKind::Range { low: Some(low), high: Some(high), .. } = design.expression_node(self.state.design.inside_parentheses(*iter)).kind else { continue };
                    if self.adds_structure(body) || self.raises_an_order(body) || self.makes_functions_by_pass(body) || self.calls_the_solver(body) || self.may_give_events(body) {
                        ranges.push((low, high));
                    }
                }
            }
        }
        ranges
    }

    /// Whether `body` holds an event source in some instance of the module it stands in, which is not known where the params that fix
    /// structure are read off the module.
    fn may_give_events(&self, body: &BlockNode) -> bool {
        let events = self.state.types.event_sources();
        self.body_expressions(body).into_iter().any(|expr| events.may_give(expr))
    }

    /// The placements of hoisted modules inside `body`.
    fn placements_in(&self, body: &BlockNode) -> Vec<BodyExpressionId> {
        self.body_expressions(body).into_iter().filter(|e| self.hoisted_callee(*e).is_some()).collect()
    }

    /// The placements of modules with no result inside `body`, each a child of the body being lowered (`children.rs`).
    fn children_in(&self, body: &BlockNode) -> Vec<BodyExpressionId> {
        self.body_expressions(body).into_iter().filter(|e| matches!(self.state.types.callee(*e), Some(Callee::Module(_))) && self.hoisted_callee(*e).is_none()).collect()
    }

    /// The placements of hoisted modules that `module` writes inside a loop: hoisted by the
    /// unrolling of the loop, never up front.
    pub(in crate::elaboration) fn looped_placements(&mut self, module: DeclarationId) -> BTreeSet<BodyExpressionId> {
        if let Some(known) = self.state.analog.looped.get(&module) {
            return known.clone();
        }
        let mut found = BTreeSet::new();
        if let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind {
            for block in data.behaviors.clone() {
                let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(block).kind else { continue };
                for stmt in crate::pom::BodyWalk::new(self.state.design).nested_statements(&behavior.body) {
                    for expr in crate::pom::BodyWalk::new(self.state.design).statement_own_expressions(stmt) {
                        if let BodyExpressionKind::For { body, .. } | BodyExpressionKind::While { body, .. } | BodyExpressionKind::Loop { body } = &self.state.design.expression_node(expr).kind {
                            found.extend(self.placements_in(body));
                        }
                    }
                }
            }
        }
        self.state.analog.looped.insert(module, found.clone());
        found
    }

    /// The integers a loop over `(lo, hi)` counts, folded over the frame's params and the loop variables around it; `None` after a
    /// diagnostic: `E0416` when a bound does not fold, `E0104` when one panics or the trips pass 2^24.
    fn trip_values(&mut self, scope: &ElaboratorScope, (lo, hi): (BodyExpressionId, BodyExpressionId), inclusive: bool, span: Span) -> Option<Vec<TypeConstant>> {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let bounds = match (self.state.constants.value(lo, &bindings), self.state.constants.value(hi, &bindings)) {
            (Ok(first), Ok(last)) => (first, last),
            (Err(fault @ ConstFault::Panic { .. }), _) | (_, Err(fault @ ConstFault::Panic { .. })) => {
                self.const_fault(&fault, "the bound of a loop");
                return None;
            }
            _ => {
                self.not_constant(scope, span, "a bound reads something that is not known at elaboration (a probe, a carrier or a local); a bound may read only params, constants and the loop variables of the loops around it");
                return None;
            }
        };
        match self.state.constants.counted_range(lo, bounds, inclusive) {
            Ok(CountedRange::Values(values)) => Some(values),
            Ok(CountedRange::TooMany(count)) => {
                let message = format!("this loop runs more than 2^24 iterations: {count} (§1 rule 11)");
                self.report(scope.values.file, Diagnostic::new("E0104", message, span, "too many iterations"));
                None
            }
            Err(fault) => {
                self.const_fault(&fault, "the bound of a loop");
                None
            }
        }
    }

    /// `E0416`, the one code of §11 rule 12: the body of the loop at `span` adds structure and `why` its trip count is not
    /// constant.
    pub(in crate::elaboration) fn not_constant(&mut self, scope: &ElaboratorScope, span: Span, why: &str) {
        let message = format!("a loop whose body adds structure must have a constant trip count: {why} (§11 rule 12, §8.3.4)");
        self.report(scope.values.file, Diagnostic::new("E0416", message, span, "not a constant trip count"));
    }

    /// The body of a loop lowered once per value of `values`, which each name of `variables` is, the statements of every
    /// iteration appended to `out`; `false` after a diagnostic. Each iteration hoists its placements
    /// and core sites afresh: the body is a different expression there.
    fn unroll(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, variables: &[DeclarationId], values: Vec<TypeConstant>, body: &BlockNode) -> bool {
        let inside = self.body_expressions(body);
        let placements: Vec<BodyExpressionId> = inside.iter().copied().filter(|e| self.hoisted_callee(*e).is_some()).collect();
        let mut ok = true;
        let may_leave = inside.iter().any(|expr| matches!(self.state.design.expression_node(*expr).kind, BodyExpressionKind::Break(_) | BodyExpressionKind::Continue));
        let unrolled = UnrolledLoop::opened_in(scope, may_leave);
        scope.values.unrolled_loops.push(unrolled);
        let opened = out.len();
        let outer_exit = scope.values.unrolled_exit.take();
        let mut earlier_breaks: Vec<RuntimeExit> = Vec::new();
        for (ordinal, value) in (0u64..).zip(values) {
            scope.values.loop_ordinals.push(ordinal);
            let Some(copies) = self.enter_iteration(scope, variables, value, body.span) else {
                ok = false;
                scope.values.loop_ordinals.pop();
                break;
            };
            self.forget_placements_of_the_body(scope, &inside, &placements);
            let lowered = self.values().lower_statements(scope, &body.statements);
            scope.values.loop_ordinals.pop();
            let Some((mut stmts, tail)) = lowered else {
                ok = false;
                break;
            };
            if let Some(unrolled) = scope.values.unrolled_loops.last_mut() {
                out.append(&mut unrolled.flags);
                unrolled.skipped = None;
            }
            // the tail of the body is its last statement, guarded as the others are
            if let Some(tail) = tail {
                stmts.push(self.statement(Statement::Expression(tail)));
            }
            stmts.splice(0..0, copies);
            // after a `break` decided in the run the iteration does not run: its statements are one `if` over the test that none happened
            if earlier_breaks.is_empty() || stmts.is_empty() {
                out.extend(stmts);
            } else {
                out.push(self.values().guard_after_exits(stmts, &earlier_breaks));
            }
            // a `break` decided at elaboration ends the unrolling here: the loop is its iterations up to it
            if scope.values.unrolled_exit.take() == Some(UnrolledExit::Break) {
                break;
            }
            // a `break` decided in the run leaves every later iteration in the arm where it did not happen
            if earlier_breaks.is_empty() {
                earlier_breaks = self.values().enter_after_exits(scope, 0, true);
            }
        }
        ValueLowering::leave_after_exits(scope, earlier_breaks.len());
        scope.values.unrolled_exit = outer_exit;
        if let Some(unrolled) = scope.values.unrolled_loops.pop() {
            out.splice(opened..opened, unrolled.opening);
        }
        for variable in variables {
            scope.values.unrolled.unbind(*variable);
        }
        ok
    }

    /// Forgets what the iteration before placed in the body of the loop, so this one places its own.
    fn forget_placements_of_the_body(&mut self, scope: &ElaboratorScope, inside: &[BodyExpressionId], placements: &[BodyExpressionId]) {
        let frame = &mut self.state.structure.frames[scope.values.frame];
        frame.placements.retain(|key, _| !placements.contains(&key.call));
        frame.failed.retain(|key| !placements.contains(&key.call));
        frame.block_placements.retain(|call| !inside.contains(call));
        frame.forget_sites_of(inside);
    }

    /// Each name of `variables` is `value` in the iteration about to be lowered: a constant or, when the body assigns it (§1.5.12), a
    /// local of the iteration, whose `let`s are returned. `None` after a diagnostic.
    fn enter_iteration(&mut self, scope: &mut ElaboratorScope, variables: &[DeclarationId], value: TypeConstant, span: Span) -> Option<Vec<LoweredStmt>> {
        let mut copies = Vec::new();
        for variable in variables {
            if !self.state.types.is_assigned(*variable) {
                scope.values.unrolled.bind(*variable, value);
                continue;
            }
            let value_type = self.typed_local(*variable).and_then(|held| self.computed_value_type(&held))?;
            let origin = self.state.locator.origin(scope.values.file, span);
            let initial = self.values().constant_expression(value, value_type, origin);
            let names = self.values().bind_names(scope, &[(*variable, initial)])?;
            copies.extend(self.values().binding_lets(&names));
        }
        Some(copies)
    }

    // ---- folds over the bindings of an unrolling ---------------------------------------------

    /// Whether the condition `cond` is decided at elaboration: it reads only the key params and
    /// constants (§11 rule 3), or the loop variables and parameters an unrolling has bound.
    pub(in crate::elaboration) fn folded_decision(&mut self, scope: &ElaboratorScope, cond: BodyExpressionId) -> Option<bool> {
        let chain = self.structure().placement_chain(scope.values.frame);
        if let Some(holds) = self.structure().folded_condition(&scope.values.keys.clone(), &chain, cond) {
            return Some(holds);
        }
        let bindings = self.unrolled_bindings(scope)?;
        match self.state.constants.value(cond, &bindings) {
            Ok(TypeConstant::Bool(holds)) => Some(holds),
            _ => None,
        }
    }

    /// The arm a `match` on `scrutinee` selects at elaboration, by the same two rules.
    pub(in crate::elaboration) fn folded_selection(&mut self, scope: &ElaboratorScope, scrutinee: BodyExpressionId, arms: &[BodyArm]) -> Option<usize> {
        let chain = self.structure().placement_chain(scope.values.frame);
        if let Some(selected) = self.structure().folded_arm(&scope.values.keys.clone(), &chain, scrutinee, arms) {
            return Some(selected);
        }
        let bindings = self.unrolled_bindings(scope)?;
        let subject = self.state.constants.value(scrutinee, &bindings).ok()?;
        for (position, arm) in arms.iter().enumerate() {
            if arm.guard.is_some() {
                return None;
            }
            if self.structure().constant_pattern_holds(&bindings, arm.pattern, subject)? {
                return Some(position);
            }
        }
        None
    }

    /// What a fold reads in `scope` when an unrolling has bound something: the frame's params and
    /// the bindings of the unrolling; `None` when nothing is bound.
    fn unrolled_bindings(&self, scope: &ElaboratorScope) -> Option<Bindings> {
        (!scope.values.unrolled.is_empty()).then(|| self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled))
    }

    /// The assignments of `module` to a `let` or to a part of it, each with the `let`.
    pub(in crate::elaboration) fn assignments_of_lets(&self, module: DeclarationId) -> Vec<(DeclarationId, BodyExpressionId)> {
        self.module_expressions(module).into_iter().filter_map(|expression| self.assigned_root(expression).map(|binding| (binding, expression))).collect()
    }

    /// The `let` the assignment `expression` writes, whole or a part of it; `None` for any other expression.
    fn assigned_root(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Assign { left, .. } = &self.state.design.expression_node(expression).kind else { return None };
        let mut at = self.state.design.inside_parentheses(*left);
        while let BodyExpressionKind::Field { expression: base, .. } | BodyExpressionKind::Index { expression: base, .. } = &self.state.design.expression_node(at).kind {
            at = self.state.design.inside_parentheses(*base);
        }
        self.state.design.named_by(at)
    }

    // ---- recursion ---------------------------------------------------------------------------

    /// `E0126`: the recursion of `function` cannot be expanded; `why` says what stops it.
    pub(in crate::elaboration) fn unfoldable_recursion(&mut self, scope: &ElaboratorScope, function: DeclarationId, span: Span, why: &str) {
        let name = self.state.design.declaration_data(function).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let message = format!("the recursion of `{name}` cannot be unrolled: {why} (§3 rule 12)");
        self.report(scope.values.file, Diagnostic::new("E0126", message, span, "recursion does not fold"));
    }

    /// The call `inlined` of a function which is or reaches a recursion, from an `analog` block: its body lowered in place as a block, each
    /// parameter a local holding its argument and, when the argument folds, bound to that constant too, so the decisions of the body
    /// fold; a parameter given a function value that emits or reaches an analog intrinsic stands for it. The arguments are the caller's and are read before any
    /// parameter is rebound. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_expanded_call(&mut self, scope: &mut ElaboratorScope, inlined: &InlinedCall<'_>, origin: IrOrigin) -> Option<LoweredExpr> {
        let InlinedCall { call, slots, function, under } = inlined;
        let (call, slots, function) = (*call, *slots, *function);
        let span = self.state.design.expression_node(call).span;
        let data = self.state.design.declaration_data(function).clone();
        let DeclarationKind::Fn(f) = &data.kind else { return None };
        let Some(body) = &f.body else {
            self.internal_error("a function with no body, which is `E0125`, reached the expansion of a recursion");
            return None;
        };
        if !self.can_expand_recursion(scope, function, span) {
            return None;
        }
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let folded: Vec<Option<TypeConstant>> = slots.iter().map(|slot| slot.and_then(|arg| self.state.constants.value(arg, &bindings).ok())).collect();
        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let mut stmts = Vec::new();
        let arguments = self.digital().inlined_arguments(scope, &mut stmts, inlined, &name)?;
        let caller = CapturedNames::of(scope, Substitution::new());
        for (argument, constant) in arguments.into_iter().zip(folded) {
            let parameter = argument.parameter();
            let constant = constant.filter(|_| matches!(argument, InlinedArgument::Value { .. }));
            // what the parameter stood for at the level around is gone with this (`InlinedArgument::bind`)
            argument.bind(scope);
            if let Some(value) = constant {
                scope.values.unrolled.bind(parameter, value);
            }
        }
        scope.analog.expanding.push(Expansion { function, decisions: scope.values.decisions });
        let lowered = self.digital().under_instance(under.as_ref(), |digital| crate::stack::Stack::deep(|| digital.values().lower_inlined_body_value(scope, body, function, origin.clone())));
        scope.analog.expanding.pop();
        caller.restore(scope);
        let (inner, value) = lowered?;
        stmts.extend(inner);
        Some(self.digital().inlined_block(stmts, value, origin))
    }

    /// Whether the recursion of `function` may be expanded one level more at the call written at `span`; `false`
    /// after a diagnostic.
    fn can_expand_recursion(&mut self, scope: &ElaboratorScope, function: DeclarationId, span: Span) -> bool {
        if scope.analog.expanding.len() >= DEPTH {
            self.unfoldable_recursion(scope, function, span, "it is deeper than 1 024 calls");
            return false;
        }
        if scope.analog.expanding.iter().any(|open| open.function == function && scope.values.decisions > open.decisions) {
            self.unfoldable_recursion(scope, function, span, "a decision it hangs on does not fold");
            return false;
        }
        true
    }
}

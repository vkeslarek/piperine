//! Analog loops and recursions that cannot stay what they are are expanded at elaboration
//! (part IV §11 rule 12, part III §8.3.4, part I §3 rule 12).
//!
//! * A loop in an `analog` block that holds a contribution or a placement is its unrolling: the
//!   trip count is folded by `ConstEval` over the params and constants of the frame (and the loop
//!   variables of the loops around it), and each iteration is the body lowered again with the loop
//!   variable bound to its constant (`ValueScope::unrolled`). A placement in iteration `k` is a distinct
//!   instance, hoisted by the existing rule and numbered in unrolled order (D16). A trip count that
//!   does not fold is `E0416` for a contribution and `E0351` for a placement. A loop that holds
//!   neither stays a loop in the IR.
//! * A call from an `analog` block of a function that reaches a call cycle is expanded where it
//!   stands, its parameters bound to the constants its arguments fold to, so each decision the
//!   recursion hangs on folds and only the arm it selects is lowered. A decision that does not fold,
//!   or a depth past 1 024, is `E0126` naming the function: the IR never holds a recursion reached
//!   from `analog`.

use super::AnalogLowering;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{TypeConstant, Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Statement, StatementId as LoweredStmt};

use crate::elaboration::constants::{Bindings, ConstFault};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::state::{RuntimeExit, UnrolledExit, UnrolledLoop};
use crate::elaboration::value::ValueLowering;
use crate::refusal::forms::StructureForm;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyArm, BlockNode, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem, BodyPatternKind, PomResolution, BodyStatementKind};
use crate::types::{Callee, CheckedType};

/// The most iterations one loop is unrolled into, and the deepest call an expansion follows
/// (Q5, §1 rule 11).
const TRIPS: i128 = 1 << 24;
pub(super) const DEPTH: usize = 1024;

/// What an analog loop holds that cannot stay a loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum UnrollHeld {
    /// A contribution to a branch (§11 rule 12).
    Contribution,
    /// A placement of a module with a result (§8.3.4).
    Placement,
    /// An element `w[k]` of an array of nodes: the node an index names is fixed at elaboration (`elements.rs`).
    NodeElement,
    /// A `delay` (§22.2.1): each call is a site of its own, and its delay folds at elaboration.
    Delay,
    /// A `convolve` (§14.14): each call is a site of its own.
    Convolve,
    /// A `last_accepted` (§14.15): each call is a site of its own.
    LastAccepted,
    /// A `limit` (§14.7.5a): each call is a site of its own, one per iteration.
    Limit,
    /// An assignment to a `let` that a `ddx`, a `ddt`, a `delay`, a `noise`, a `convolve` or a `limit` reads: those read the value
    /// the `let` holds where code stands alone, which is the value of each iteration (`value/assignments.rs`).
    Assignment,
}

impl UnrollHeld {
    /// The code of a trip count that does not fold.
    fn code(self) -> &'static str {
        match self {
            UnrollHeld::Contribution | UnrollHeld::NodeElement | UnrollHeld::Delay | UnrollHeld::Convolve | UnrollHeld::LastAccepted | UnrollHeld::Limit | UnrollHeld::Assignment => "E0416",
            UnrollHeld::Placement => "E0351",
        }
    }

    /// What the loop holds, as the diagnostic names it.
    fn noun(self) -> &'static str {
        match self {
            UnrollHeld::Contribution => "a contribution",
            UnrollHeld::Placement => "a placement",
            UnrollHeld::NodeElement => "an element of an array of nodes",
            UnrollHeld::Delay => "a `delay`",
            UnrollHeld::Convolve => "a `convolve`",
            UnrollHeld::LastAccepted => "a `last_accepted`",
            UnrollHeld::Limit => "a `limit`",
            UnrollHeld::Assignment => "an assignment to a `let` that a primitive reads",
        }
    }
}

/// One recursive call being expanded: the function, and how many decisions that did not fold the
/// code sat under when its expansion began.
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
    pub(super) fn is_of(&self, function: DeclarationId) -> bool {
        self.function == function
    }

    /// Whether this expansion is of `function` and a decision that did not fold lies between it and a call of
    /// `function` made under `decisions` of them: the recursion hangs on it, so it never ends.
    pub(super) fn hangs_on_unfolded(&self, function: DeclarationId, decisions: u32) -> bool {
        self.function == function && decisions > self.decisions
    }
}

/// The functions on a call cycle, and the functions that reach one: asked often, answered once.
#[derive(Default)]
pub(in crate::elaboration) struct CallCycles {
    /// Whether a function can call itself, directly or through others.
    cyclic: BTreeMap<DeclarationId, bool>,
    /// Whether a function is, or calls, one on a cycle.
    reaching: BTreeMap<DeclarationId, bool>,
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
        let node = self.state.design.expression_node(self.peel_parentheses(expr)).clone();
        let body = match &node.kind {
            BodyExpressionKind::For { body, .. } | BodyExpressionKind::While { body, .. } | BodyExpressionKind::Loop { body } => body.clone(),
            _ => return None,
        };
        let held = self.held_by_loop(self.state.structure.frames[scope.values.frame].module, &body)?;
        // a loop that holds nothing but an assignment to a `let` a primitive reads stays a loop when it has no constant trip count:
        // the `let` holds what the loop leaves in it, the loop replayed where it ends (`value/replays.rs`)
        let stays_a_loop = held == UnrollHeld::Assignment;
        let BodyExpressionKind::For { pattern: pat, iter, .. } = &node.kind else {
            if stays_a_loop {
                return None;
            }
            self.not_constant(scope, node.span, held, "a `while` or a `loop` has no trip count");
            return Some(false);
        };
        let iter = self.peel_parentheses(*iter);
        let BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive } = self.state.design.expression_node(iter).kind else {
            if stays_a_loop {
                return None;
            }
            self.not_constant(scope, node.span, held, "a `for` that is not over a range with both bounds has no constant trip count");
            return Some(false);
        };
        let variable = match self.state.design.pattern_node(*pat).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => Some(binding),
            BodyPatternKind::Wild => None,
            _ => {
                self.refuse(scope.values.file, node.span, StructureForm::AnalogLoopWhoseVariableIsNotName);
                return Some(false);
            }
        };
        let reported = self.state.diagnostics.len();
        let Some((first, end)) = self.trip_range(scope, (lo, hi), inclusive, held, node.span) else {
            if stays_a_loop {
                self.state.diagnostics.truncate(reported);
                return None;
            }
            return Some(false);
        };
        Some(self.unroll(scope, out, variable, (first, end), &body))
    }

    /// What `body` holds that unrolls the loop around it: a contribution first, else a placement.
    pub(in crate::elaboration) fn held_by_loop(&self, module: DeclarationId, body: &BlockNode) -> Option<UnrollHeld> {
        if crate::pom::BodyWalk::new(self.state.design).nested_statements(&body.statements).iter().any(|s| matches!(self.state.design.statement_node(*s).kind, BodyStatementKind::Contribution { .. })) {
            return Some(UnrollHeld::Contribution);
        }
        if !self.placements_in(body).is_empty() {
            return Some(UnrollHeld::Placement);
        }
        let node_element = |expr: &BodyExpressionId| match &self.state.design.expression_node(*expr).kind {
            BodyExpressionKind::Index { expression: base, .. } => match &self.state.design.expression_node(*base).kind {
                BodyExpressionKind::Path(path) => matches!(self.state.design.path_node(*path).segments.last().map(|s| s.resolution), Some(PomResolution::Declaration(decl)) if self.state.types.node_array(decl).is_some()),
                _ => false,
            },
            _ => false,
        };
        if self.body_expressions(body).iter().any(node_element) {
            return Some(UnrollHeld::NodeElement);
        }
        let delay = |expr: &BodyExpressionId| matches!(self.state.types.callee(*expr), Some(Callee::CoreModule(LanguageItem::Delay)));
        if self.body_expressions(body).iter().any(delay) {
            return Some(UnrollHeld::Delay);
        }
        let convolve = |expr: &BodyExpressionId| matches!(self.state.types.callee(*expr), Some(Callee::CoreModule(LanguageItem::Convolve)));
        if self.body_expressions(body).iter().any(convolve) {
            return Some(UnrollHeld::Convolve);
        }
        let last_accepted = |expr: &BodyExpressionId| matches!(self.state.types.callee(*expr), Some(Callee::CoreModule(LanguageItem::LastAccepted)));
        if self.body_expressions(body).iter().any(last_accepted) {
            return Some(UnrollHeld::LastAccepted);
        }
        let limit = |expr: &BodyExpressionId| matches!(self.state.types.callee(*expr), Some(Callee::CoreModule(LanguageItem::Limit)));
        if self.body_expressions(body).iter().any(limit) {
            return Some(UnrollHeld::Limit);
        }
        self.assigns_a_let_a_primitive_reads(module, body).then_some(UnrollHeld::Assignment)
    }

    /// Whether `body` assigns a `let` that a primitive of the module (`ddx`, `ddt`, `delay`, `noise`, `convolve`, `limit`)
    /// reads, directly or through the initializer of another `let`.
    fn assigns_a_let_a_primitive_reads(&self, module: DeclarationId, body: &BlockNode) -> bool {
        let assigned: BTreeSet<DeclarationId> = self.body_expressions(body).into_iter().filter_map(|expr| self.assigned_root(expr)).collect();
        if assigned.is_empty() {
            return false;
        }
        let read = self.bindings_read_where_code_stands_alone(module);
        assigned.iter().any(|binding| read.contains(binding))
    }

    /// The `let` an assignment expression `expr` is rooted at; `None` for any other expression.
    fn assigned_root(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Assign { left, .. } = &self.state.design.expression_node(expr).kind else { return None };
        let mut at = self.peel_parentheses(*left);
        loop {
            match &self.state.design.expression_node(at).kind {
                BodyExpressionKind::Field { expression: base, .. } | BodyExpressionKind::Index { expression: base, .. } => at = self.peel_parentheses(*base),
                BodyExpressionKind::Path(path) => {
                    return match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution)? {
                        PomResolution::Declaration(binding) => Some(binding),
                        _ => None,
                    };
                }
                _ => return None,
            }
        }
    }

    /// The bindings read inside the arguments of a primitive of `module` that evaluates them where code stands alone, and
    /// inside the initializer of every `let` among them.
    pub(in crate::elaboration) fn bindings_read_where_code_stands_alone(&self, module: DeclarationId) -> BTreeSet<DeclarationId> {
        let mut read = BTreeSet::new();
        for expr in self.module_expressions(module) {
            let reads_alone = matches!(self.state.types.callee(expr), Some(Callee::CoreModule(LanguageItem::Limit | LanguageItem::Ddt | LanguageItem::Delay | LanguageItem::Noise | LanguageItem::Convolve | LanguageItem::LastAccepted) | Callee::CoreFunction(LanguageItem::Ddx)));
            if let (true, BodyExpressionKind::Call { arguments, .. }) = (reads_alone, &self.state.design.expression_node(expr).kind) {
                arguments.iter().for_each(|argument| self.collect_bindings_read(argument.value, &mut read));
            }
        }
        let lets = self.writes_of_lets(module);
        loop {
            let known = read.len();
            for (binding, initializer) in &lets {
                if read.contains(binding) {
                    self.collect_bindings_read(*initializer, &mut read);
                }
            }
            if read.len() == known {
                return read;
            }
        }
    }

    /// Adds to `out` every binding read inside `expr`.
    pub(in crate::elaboration) fn collect_bindings_read(&self, expr: BodyExpressionId, out: &mut BTreeSet<DeclarationId>) {
        let mut inside = vec![expr];
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(expr, &mut inside);
        for node in inside {
            let BodyExpressionKind::Path(path) = &self.state.design.expression_node(node).kind else { continue };
            if let Some(PomResolution::Declaration(binding)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                out.insert(binding);
            }
        }
    }

    /// Every expression that gives a `let` of `module` a value: its initializer, and each assignment to it or to a part of it
    /// (the whole assignment, whose left side indexes and whose right side is the value). What a `let` reads where code
    /// stands alone is any of these.
    pub(in crate::elaboration) fn writes_of_lets(&self, module: DeclarationId) -> Vec<(DeclarationId, BodyExpressionId)> {
        let mut writes = self.initializers_of_lets(module);
        writes.extend(self.module_expressions(module).into_iter().filter_map(|expression| self.assigned_root(expression).map(|binding| (binding, expression))));
        writes
    }

    /// The `let`s written in the behaviors of `module` that bind a name, each with its initializer.
    pub(in crate::elaboration) fn initializers_of_lets(&self, module: DeclarationId) -> Vec<(DeclarationId, BodyExpressionId)> {
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return Vec::new() };
        let mut lets = Vec::new();
        for block in &data.behaviors {
            let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(*block).kind else { continue };
            for statement in crate::pom::BodyWalk::new(self.state.design).nested_statements(&behavior.body) {
                let BodyStatementKind::Let { pattern, initial_value: Some(initializer), .. } = &self.state.design.statement_node(statement).kind else { continue };
                if let BodyPatternKind::Identifier { binding, sub: None, .. } = &self.state.design.pattern_node(*pattern).kind {
                    lets.push((*binding, *initializer));
                }
            }
        }
        lets
    }

    /// The `For` loops over a range that the `analog` blocks of `module` write and that unroll (`held_by_loop`): the bounds of each.
    pub(in crate::elaboration) fn unrolled_loop_ranges(&self, module: DeclarationId) -> Vec<(BodyExpressionId, BodyExpressionId)> {
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return Vec::new() };
        let mut ranges = Vec::new();
        for block in &data.behaviors {
            let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(*block).kind else { continue };
            if behavior.kind != crate::pom::BehaviorKind::Analog {
                continue;
            }
            for statement in crate::pom::BodyWalk::new(self.state.design).nested_statements(&behavior.body) {
                for expr in crate::pom::BodyWalk::new(self.state.design).statement_own_expressions(statement) {
                    let BodyExpressionKind::For { iter, body, .. } = &self.state.design.expression_node(self.peel_parentheses(expr)).kind else { continue };
                    let BodyExpressionKind::Range { low: Some(low), high: Some(high), .. } = self.state.design.expression_node(self.peel_parentheses(*iter)).kind else { continue };
                    if self.held_by_loop(module, body).is_some() {
                        ranges.push((low, high));
                    }
                }
            }
        }
        ranges
    }

    /// The placements of hoisted modules inside `body`.
    fn placements_in(&self, body: &BlockNode) -> Vec<BodyExpressionId> {
        self.body_expressions(body).into_iter().filter(|e| self.hoisted_callee(*e).is_some()).collect()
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

    /// The first value and the end (exclusive) a loop over `(lo, hi)` counts, folded over the
    /// frame's params and the loop variables around it; `None` after a diagnostic: `E0416` or
    /// `E0351` when a bound does not fold, `E0104` when one panics or the trips pass 2^24.
    fn trip_range(&mut self, scope: &ElaboratorScope, (lo, hi): (BodyExpressionId, BodyExpressionId), inclusive: bool, held: UnrollHeld, span: Span) -> Option<(i128, i128)> {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let (low, high) = (self.state.constants.value(lo, &bindings), self.state.constants.value(hi, &bindings));
        let (first, last) = match (low, high) {
            (Ok(TypeConstant::Integer(first)), Ok(TypeConstant::Integer(last))) => (first, last),
            (Err(fault @ ConstFault::Panic { .. }), _) | (_, Err(fault @ ConstFault::Panic { .. })) => {
                self.const_fault(&fault, "the bound of a loop");
                return None;
            }
            _ => {
                self.not_constant(scope, span, held, "a bound reads something that is not known at elaboration (a probe, a carrier or a local); a bound may read only params, constants and the loop variables of the loops around it");
                return None;
            }
        };
        let end = if inclusive { last + 1 } else { last };
        if end - first > TRIPS {
            let message = format!("this loop runs more than 2^24 iterations: {} (§1 rule 11)", end - first);
            self.report(scope.values.file, Diagnostic::new("E0104", message, span, "too many iterations"));
            return None;
        }
        Some((first, end.max(first)))
    }

    /// `E0416` or `E0351`: the loop at `span` holds `held` and `why` its trip count is not constant.
    fn not_constant(&mut self, scope: &ElaboratorScope, span: Span, held: UnrollHeld, why: &str) {
        let message = format!("a loop that holds {} must have a constant trip count: {why} (§11 rule 12, §8.3.4)", held.noun());
        self.report(scope.values.file, Diagnostic::new(held.code(), message, span, "not a constant trip count"));
    }

    /// The body of a loop lowered once per value of its variable, the statements of every
    /// iteration appended to `out`; `false` after a diagnostic. Each iteration hoists its placements
    /// and derivative sites afresh: the body is a different expression there.
    fn unroll(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, variable: Option<DeclarationId>, (first, end): (i128, i128), body: &BlockNode) -> bool {
        let inside = self.body_expressions(body);
        let placements: Vec<BodyExpressionId> = inside.iter().copied().filter(|e| self.hoisted_callee(*e).is_some()).collect();
        let mut ok = true;
        scope.values.unrolled_loops.push(UnrolledLoop { decisions: scope.values.decisions, loops: scope.values.loops.len(), conditions: scope.analog.conditions.len(), guards: scope.analog.guards.len(), exits: Vec::new() });
        let outer_exit = scope.values.unrolled_exit.take();
        let mut earlier_breaks: Vec<RuntimeExit> = Vec::new();
        for value in first..end {
            let exits_before = ValueLowering::recorded_exits(scope);
            if let Some(variable) = variable {
                scope.values.unrolled.bind(variable, TypeConstant::Integer(value));
            }
            let frame = &mut self.state.structure.frames[scope.values.frame];
            frame.placements.retain(|key, _| !placements.contains(&key.call));
            frame.failed.retain(|key| !placements.contains(&key.call));
            for expr in &inside {
                frame.derivatives.remove(expr);
            }
            let Some((stmts, tail)) = self.values().lower_statements(scope, &body.statements) else {
                ok = false;
                break;
            };
            // after a `break` decided in the run the iteration does not run: its statements are one `if` over the test that none happened
            if earlier_breaks.is_empty() || stmts.is_empty() {
                out.extend(stmts);
            } else {
                out.push(self.values().guard_after_exits(stmts, &earlier_breaks));
            }
            if let Some(tail) = tail {
                out.push(self.statement(Statement::Expression(tail)));
            }
            // a `break` decided at elaboration ends the unrolling here: the loop is its iterations up to it
            if scope.values.unrolled_exit.take() == Some(UnrolledExit::Break) {
                break;
            }
            // a `break` decided in the run leaves every later iteration in the arm where it did not happen
            earlier_breaks.extend(self.values().enter_after_exits(scope, exits_before, true));
        }
        ValueLowering::leave_after_exits(scope, earlier_breaks.len());
        scope.values.unrolled_exit = outer_exit;
        scope.values.unrolled_loops.pop();
        if let Some(variable) = variable {
            scope.values.unrolled.unbind(variable);
        }
        ok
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

    // ---- recursion ---------------------------------------------------------------------------

    /// The functions `function`'s body calls by name.
    fn callees(&self, function: DeclarationId) -> Vec<DeclarationId> {
        let DeclarationKind::Fn(f) = &self.state.design.declaration_data(function).kind else { return Vec::new() };
        let Some(body) = &f.body else { return Vec::new() };
        let mut found = Vec::new();
        for expr in self.body_expressions(body) {
            if matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Call { .. })
                && let Some(Callee::Function(callee)) = self.state.types.callee(expr)
                && !found.contains(&callee)
            {
                found.push(callee);
            }
        }
        found
    }

    /// Whether `function` can call itself, directly or through others.
    fn on_cycle(&mut self, function: DeclarationId) -> bool {
        if let Some(known) = self.state.analog.cycles.cyclic.get(&function) {
            return *known;
        }
        let mut seen = BTreeSet::new();
        let mut open = self.callees(function);
        let mut cyclic = false;
        while let Some(next) = open.pop() {
            if next == function {
                cyclic = true;
                break;
            }
            if seen.insert(next) {
                open.extend(self.callees(next));
            }
        }
        self.state.analog.cycles.cyclic.insert(function, cyclic);
        cyclic
    }

    /// Whether `function` is on a call cycle or calls a function that is: the functions an `analog`
    /// block must expand rather than call (§3 rule 12).
    pub(in crate::elaboration) fn reaches_recursion(&mut self, function: DeclarationId) -> bool {
        if let Some(known) = self.state.analog.cycles.reaching.get(&function) {
            return *known;
        }
        let mut seen = BTreeSet::from([function]);
        let mut open = vec![function];
        let mut reaches = false;
        while let Some(next) = open.pop() {
            if self.on_cycle(next) {
                reaches = true;
                break;
            }
            for callee in self.callees(next) {
                if seen.insert(callee) {
                    open.push(callee);
                }
            }
        }
        self.state.analog.cycles.reaching.insert(function, reaches);
        reaches
    }

    /// `E0126`: the recursion of `function` cannot be expanded; `why` says what stops it.
    pub(in crate::elaboration) fn unfoldable_recursion(&mut self, scope: &ElaboratorScope, function: DeclarationId, span: Span, why: &str) {
        let name = self.state.design.declaration_data(function).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let message = format!("the recursion of `{name}` cannot be unrolled: {why} (§3 rule 12)");
        self.report(scope.values.file, Diagnostic::new("E0126", message, span, "recursion does not fold"));
    }

    /// A call of `function`, which is or reaches a recursion, from an `analog` block: its body lowered
    /// in place as a block, each parameter a local holding its argument and, when the argument
    /// folds, bound to that constant too, so the decisions of the body fold. `None` after a
    /// diagnostic.
    pub(in crate::elaboration) fn lower_expanded_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, function: DeclarationId, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        let data = self.state.design.declaration_data(function).clone();
        let DeclarationKind::Fn(f) = &data.kind else { return None };
        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let Some(body) = f.body.clone() else {
            self.refuse(scope.values.file, span, StructureForm::RecursionThroughFunctionWithoutBody);
            return None;
        };
        if self.values().calls_option_function(expr).is_some() || self.expands_forms_it_cannot(&body) {
            self.refuse(scope.values.file, span, StructureForm::RecursionReachedFromAnalogWhoseFunctionReturns);
            return None;
        }
        if scope.analog.expanding.len() >= DEPTH {
            self.unfoldable_recursion(scope, function, span, "it is deeper than 1 024 calls");
            return None;
        }
        if scope.analog.expanding.iter().any(|open| open.function == function && scope.values.decisions > open.decisions) {
            self.unfoldable_recursion(scope, function, span, "a decision it hangs on does not fold");
            return None;
        }
        let params: Vec<DeclarationId> = data.children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::FnParam(_))).collect();
        if params.iter().any(|p| matches!(self.typed_local(*p), Some(CheckedType::Option(_)))) {
            self.refuse(scope.values.file, span, StructureForm::RecursionReachedFromAnalogWithOptionParameter);
            return None;
        }
        // The arguments are read where the call stands, before any parameter is rebound.
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let slots = self.state.types.binding(expr).map(<[_]>::to_vec).unwrap_or_default();
        let folded: Vec<Option<TypeConstant>> = slots.iter().map(|slot| slot.and_then(|arg| self.state.constants.value(arg, &bindings).ok())).collect();
        let arguments = self.values().lower_arguments(scope, expr, function)?;
        let (saved_locals, saved_unrolled) = (scope.values.local_index.clone(), scope.values.unrolled.clone());
        let mut stmts = Vec::new();
        for (k, param) in params.iter().enumerate() {
            let parameter = self.state.design.declaration_data(*param).name.as_ref().map_or_else(String::new, |n| n.text.clone());
            let init = *arguments.get(k)?;
            let local = scope.values.locals.len() as u32;
            let ty = self.type_of(init);
            scope.values.locals.push(Local { name: format!("{name}.{parameter}"), value_type: ty, mutable: false });
            scope.values.local_index.insert(*param, local);
            scope.values.unrolled.unbind(*param);
            if let Some(Some(value)) = folded.get(k) {
                scope.values.unrolled.bind(*param, *value);
            }
            stmts.push(self.statement(Statement::Let { local, initial_value: init }));
        }
        scope.analog.expanding.push(Expansion { function, decisions: scope.values.decisions });
        let lowered = crate::stack::Stack::deep(|| self.values().lower_statements(scope, &body.statements));
        scope.analog.expanding.pop();
        scope.values.local_index = saved_locals;
        scope.values.unrolled = saved_unrolled;
        let (inner, value) = lowered?;
        stmts.extend(inner);
        let ty = value.map_or(piperine_ir::ValueType::Unit, |v| self.type_of(v));
        Some(self.emit(Expression::Block { statements: stmts, value }, ty, origin))
    }

    /// Whether `body` holds an exit an expansion cannot place: `return` or `?`.
    fn expands_forms_it_cannot(&self, body: &BlockNode) -> bool {
        self.body_expressions(body).iter().any(|e| matches!(self.state.design.expression_node(*e).kind, BodyExpressionKind::Return(_) | BodyExpressionKind::Try(_)))
    }
}

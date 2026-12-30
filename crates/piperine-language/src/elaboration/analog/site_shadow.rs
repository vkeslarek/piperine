//! Where the inputs of the sites of an `analog` block are computed (§14 rule 9).
//!
//! A core module's inputs are evaluated at every accepted solution, whatever control flow surrounds its placement. The input is
//! lowered where the call stands, over the locals of the block, and the call is left there as a *marked* expression
//! ([`MarkedSite`]). Once the statements of a block are lowered, one walk over each top-level statement that holds a mark moves
//! the input to the top of the block, ahead of that statement: `let d0_state = E;`, read by the site's table.
//!
//! An input that reads a local bound or assigned below the top (in an arm, in a nested block, in the body of an inlined call)
//! reads a **shadow** of it: the statements the input depends on, written once more straight ahead of the top-level statement.
//! Each statement is shadowed at most once however many inputs read it, so a block at most doubles. Two arms that write one
//! local meet in `let x = if c { of_then } else { of_else };`, so nothing forks.
//!
//! What a shadow must not do where its arm is off, and what holds it:
//!
//! * end the run: a shadow that can fault runs only where the arm holds, and is the zero of its type elsewhere;
//! * write twice: a contribution, a trace, an `emit` and a step bound are never shadowed, and a site inside a shadowed value is
//!   the read of the one site;
//! * reach the solver with a value the source never asked for: the input is `0.0` there where it, or a partial of it, is not
//!   finite (`ValueMethod::FiniteOrZero`), and the density of a noise source is `0.0`. Where the arm is off for a whole analysis
//!   (`AnalysisConstants`) the input, the gain, the kernel and the response of a `convolve` are
//!   `0.0`: nothing in that analysis reads them. The state of a `ddt` there is that of `idle_sites.rs`.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, FaultFree, HistoryOperator, HistoryRole, HistorySiteId, IrOrigin, Local, Place, Projection, Statement, StatementId as LoweredStmt, UnaryOp, ValueMethod, ValueType};

use super::AnalogLowering;
use super::analysis_constants::AnalysisConstants;
use super::site_uses::SiteUses;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyExpressionId, FileId};
use crate::refusal::{Refusal, ValueForm};

/// A site whose call stands in an `analog` block, by its place in its table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum MarkedSite {
    /// A `noise`: its density.
    Noise(u32),
    /// A `delay`: its input, its time, then its maximum.
    Delay(u32),
    /// A `convolve`: its input, its `steady`, its two closures, then the tolerances it was given.
    Convolution(u32),
    /// A `limit`: the marked expression is its node.
    Limit(u32),
    /// An `ac_stim`: the marked expression is its node.
    Stimulus(u32),
    /// A `bound_step`: its step.
    BoundStep(u32),
    /// The placement of a hoisted module, by its frame: its value inputs that read a local of the block, in the order of their ports.
    Placement(u32),
}

impl MarkedSite {
    /// Whether §11 rule 12 asks a constant trip count of a loop around the call: every site but a `bound_step`, whose calls in the
    /// passes are one cap, the smallest (`looped_steps.rs`).
    fn unrolls_its_loop(self) -> bool {
        !matches!(self, MarkedSite::BoundStep(_))
    }
}

/// The call of a site in an `analog` block, not hoisted yet.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) struct SiteCall {
    /// The site.
    pub(super) site: MarkedSite,
    /// The call, or the placement of a hoisted module, as it is written.
    pub(super) written: BodyExpressionId,
    /// The file the call is written in.
    pub(super) file: FileId,
    /// Where the call stands in it.
    pub(super) span: Span,
}

/// The value of an input where the arm its call stands in is off.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WhereOff {
    /// The value it has, `0.0` where that is not finite.
    Finite,
    /// `0.0`.
    Zero,
    /// The value it has: a tolerance, the steady gain of a `convolve` or the greatest time of a `delay`, fixed before the run.
    Same,
}

/// The control flow a statement below the top is reached through, and what the locals hold there.
#[derive(Default)]
struct ShadowArm {
    /// The local that says whether the code is reached; `None` where it always is.
    on: Option<u32>,
    /// The shadow of each local, where it has one.
    shadows: BTreeMap<u32, u32>,
    /// The shadows this arm made to write a part of: it may write them again in place.
    writable: BTreeSet<u32>,
    /// The locals the arm declares, which nothing after it reads.
    declared: BTreeSet<u32>,
    /// Whether the code is below the statement list of the block.
    nested: bool,
    /// Whether a `break` left the code: nothing after it runs.
    left: bool,
}

impl ShadowArm {
    /// The arm reached from this one where the local `on` holds.
    fn entered(&self, on: Option<u32>) -> ShadowArm {
        ShadowArm { on, shadows: self.shadows.clone(), nested: true, ..ShadowArm::default() }
    }

    /// The local that holds `local` here.
    fn held(&self, local: u32) -> u32 {
        self.shadows.get(&local).copied().unwrap_or(local)
    }
}

/// How the body an inlined call runs in a loop of its own was left before its end.
struct ShadowLoopExit {
    /// The local that says the exit was taken.
    taken: u32,
    /// The shadow of each local where it was.
    shadows: BTreeMap<u32, u32>,
}

/// A loop being walked.
#[derive(Default)]
struct WalkedLoop {
    /// The exits met so far, in the order they are reached.
    exits: Vec<ShadowLoopExit>,
    /// The locals its body declares, which nothing after the loop reads.
    declared: BTreeSet<u32>,
    /// The first site its body calls.
    site: Option<SiteCall>,
}

/// The walk of one top-level statement.
struct ShadowWalk<'a> {
    /// What the statement holds: where its marks are and which locals their inputs depend on.
    uses: SiteUses,
    /// What is known to raise no fault.
    free: &'a mut FaultFree,
    /// The statements that go ahead of the one walked.
    ahead: Vec<LoweredStmt>,
    /// The loops being walked, innermost last.
    loops: Vec<WalkedLoop>,
    /// The origin of what the walk adds that no expression of the source stands for: the first site's.
    origin: IrOrigin,
}

/// What of a code is copied.
enum CopiedPart<'a> {
    /// The value of an input: a write of a local that is not among these, which the inputs depend on, is left out, and so is a
    /// contribution, a record or a step bound.
    Input(&'a BTreeSet<u32>),
    /// The records, or one value, with what they need (`record_order.rs`, `statement_parts.rs`).
    Records(CopiedRecords<'a>),
}

/// The records, or the one value, a copy is made for.
pub(super) struct CopiedRecords<'a> {
    /// The statements copied.
    pub(super) kept: &'a BTreeSet<LoweredStmt>,
    /// The locals that are flow sums, which the copy adds nothing to.
    pub(super) flows: &'a [u32],
    /// Whether the copy writes the records.
    pub(super) records: bool,
}

/// The code a copy is made of: the locals it binds take new places.
pub(super) struct CopiedCode<'a> {
    /// What the locals hold where the copy stands.
    shadows: &'a BTreeMap<u32, u32>,
    /// What of the code is copied.
    part: CopiedPart<'a>,
    /// The new place of each local the code binds itself.
    bound: BTreeMap<u32, u32>,
    /// How many statements were copied.
    statements: usize,
}

impl<'a> CopiedCode<'a> {
    /// The copy of the value of an input over `shadows`, with the writes of the locals `needed`.
    fn of_input(shadows: &'a BTreeMap<u32, u32>, needed: &'a BTreeSet<u32>) -> CopiedCode<'a> {
        CopiedCode { shadows, part: CopiedPart::Input(needed), bound: BTreeMap::new(), statements: 0 }
    }

    /// The copy of `records` over `shadows`.
    pub(super) fn of_records(shadows: &'a BTreeMap<u32, u32>, records: CopiedRecords<'a>) -> CopiedCode<'a> {
        CopiedCode { shadows, part: CopiedPart::Records(records), bound: BTreeMap::new(), statements: 0 }
    }

    /// Whether the statement `id` has a part in the copy.
    fn takes(&self, id: LoweredStmt) -> bool {
        match &self.part {
            CopiedPart::Input(_) => true,
            CopiedPart::Records(records) => records.kept.contains(&id),
        }
    }

    /// Whether a statement of the copy writes `local`.
    fn writes(&self, local: u32) -> bool {
        match &self.part {
            CopiedPart::Input(needed) => needed.contains(&local),
            CopiedPart::Records(records) => !records.flows.contains(&local),
        }
    }

    /// Whether the copy writes the records of the code.
    fn records(&self) -> bool {
        matches!(&self.part, CopiedPart::Records(CopiedRecords { records: true, .. }))
    }

    /// The place of `local` in the copy.
    pub(super) fn place(&self, local: u32) -> u32 {
        self.bound.get(&local).or_else(|| self.shadows.get(&local)).copied().unwrap_or(local)
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// Marks `at`, the call `call` of a site in an `analog` block.
    pub(super) fn mark_site(&mut self, at: LoweredExpr, call: SiteCall) {
        self.state.analog.marked_sites.insert(at, call);
    }

    /// What the source calls at `written`: the name the core item it calls is declared with; a placement of a hoisted module
    /// calls none.
    fn name_of_the_call(&self, written: BodyExpressionId) -> String {
        let design = self.state.design;
        let declared = self.state.types.core_item(written).and_then(|item| design.language_items().declaration(item));
        declared.and_then(|declaration| design.declaration_data(declaration).name.as_ref()).map_or_else(|| "placed module".to_string(), |name| name.text.clone())
    }

    /// The call of `site` the expression `written` of the file `scope` reads makes.
    pub(super) fn site_called_at(&self, scope: &ElaboratorScope, site: MarkedSite, written: BodyExpressionId) -> SiteCall {
        SiteCall { site, written, file: scope.values.file, span: self.state.design.expression_node(written).span }
    }

    /// The call `call` in an `analog` block, marked: its `inputs` where they stand, and `read`, what the call gives.
    pub(super) fn marked_call(&mut self, call: SiteCall, inputs: Vec<LoweredExpr>, read: Option<Expression>, origin: IrOrigin) -> LoweredExpr {
        let statements = inputs.into_iter().map(|input| self.statement(Statement::Expression(input))).collect();
        let (value, value_type) = match read {
            Some(read) => (Some(self.emit(read, ValueType::F64, origin.clone())), ValueType::F64),
            None => (None, ValueType::Unit),
        };
        let marked = self.emit(Expression::Block { statements, value }, value_type, origin);
        self.mark_site(marked, call);
        marked
    }

    /// `statements`, the statement list of an `analog` block, with the inputs of the sites marked in them moved to the top.
    pub(super) fn hoist_sites(&mut self, scope: &mut ElaboratorScope, statements: Vec<LoweredStmt>) -> Vec<LoweredStmt> {
        // after a diagnostic no IR is built
        if self.state.analog.marked_sites.is_empty() || !self.state.diagnostics.is_empty() {
            return statements;
        }
        // the places of locals are those of one block
        self.state.analog.arm_chosen_inputs.clear();
        let statements: Vec<LoweredStmt> = statements.into_iter().flat_map(|statement| self.bound_after_loops(scope, statement)).collect();
        // whether a shadow can fault is read in the functions it calls
        self.functions().flush_functions();
        let mut free = FaultFree::default();
        let sums: Vec<u32> = scope.analog.flow_sums.iter().map(|sum| sum.local).collect();
        let mut hoisted = Vec::with_capacity(statements.len());
        for statement in statements {
            let uses = SiteUses::of(&self.state.builder, &self.state.analog.marked_sites, &sums, statement);
            let Some(first) = uses.first_site() else {
                hoisted.push(statement);
                continue;
            };
            let origin = self.state.values.expression_origins[first.index()].clone();
            let mut walk = ShadowWalk { uses, free: &mut free, ahead: Vec::new(), loops: Vec::new(), origin };
            self.walk_statement(scope, &mut walk, &mut ShadowArm::default(), statement);
            hoisted.append(&mut walk.ahead);
            // a `bound_step` alone in its statement leaves nothing behind it
            if !matches!(self.state.builder.statement_kind(statement), Some(Statement::Expression(left)) if self.is_unit(*left)) {
                hoisted.push(statement);
            }
        }
        hoisted
    }

    // ---- the walk -----------------------------------------------------------------------------

    /// The statement `id` as it is reached in `arm`: the sites under it are hoisted, and what it writes of the locals the
    /// inputs depend on is shadowed.
    fn walk_statement(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, id: LoweredStmt) {
        if arm.left {
            return;
        }
        let Some(statement) = self.state.builder.statement_kind(id).cloned() else { return };
        match &statement {
            Statement::Let { local, initial_value } => {
                let shadowed = arm.nested && walk.uses.needs(*local);
                let value = self.walk_value(scope, walk, arm, *initial_value, shadowed);
                if let (true, Some(value)) = (shadowed, value) {
                    self.shadow(scope, walk, arm, *local, value);
                    arm.declared.insert(*local);
                    if let Some(walked) = walk.loops.last_mut() {
                        walked.declared.insert(*local);
                    }
                }
            }
            Statement::Assign { place, operator, value } => {
                let shadowed = arm.nested && walk.uses.needs(place.local);
                let operands = statement.operands();
                let values = self.walk_values(scope, walk, arm, &operands, shadowed);
                if let (true, Some(mut indexes), Some(at)) = (shadowed, values, operands.iter().position(|operand| operand == value)) {
                    let value = indexes.remove(at);
                    self.shadow_assignment(scope, walk, arm, (place, &indexes), *operator, value);
                }
            }
            _ => {
                for operand in statement.operands() {
                    self.walk_value(scope, walk, arm, operand, false);
                }
            }
        }
    }

    /// The expressions `ids`, in order: the value of each where they are `wanted`.
    fn walk_values(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, ids: &[LoweredExpr], wanted: bool) -> Option<Vec<LoweredExpr>> {
        let mut values = Vec::with_capacity(ids.len());
        for (index, id) in ids.iter().enumerate() {
            if index > 0 && (walk.uses.reaches_site(*id) || !walk.uses.needed_writes_in(&self.state.builder, *id).is_empty()) {
                // the values before it are read after it: what it writes goes to shadows of its own
                arm.writable.clear();
            }
            values.push(self.walk_value(scope, walk, arm, *id, wanted));
        }
        values.into_iter().collect()
    }

    /// The expression `id` as it is reached in `arm`: the sites under it are hoisted, what it writes is shadowed, and its value
    /// is given where it is `wanted`; `None` otherwise, and where a `break` leaves the code.
    fn walk_value(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, id: LoweredExpr, wanted: bool) -> Option<LoweredExpr> {
        crate::stack::Stack::deep(|| {
            if arm.left {
                return None;
            }
            if !walk.uses.reaches_site(id) && !(walk.uses.leaves(id) && !walk.loops.is_empty()) {
                return self.walk_plain_value(scope, walk, arm, id, wanted);
            }
            if let Some(call) = self.state.analog.marked_sites.remove(&id) {
                self.hoist(scope, walk, arm, id, (call, wanted));
                return wanted.then(|| self.copied(scope, walk, arm, id));
            }
            let kind = self.state.builder.expression_kind(id).cloned()?;
            match kind {
                Expression::Block { statements, value } => self.walk_block(scope, walk, arm, (id, &statements, value), wanted),
                Expression::If { condition, then, otherwise } => self.walk_choice(scope, walk, arm, (id, condition, then, otherwise), wanted),
                Expression::Binary { operator: operator @ (BinaryOp::And | BinaryOp::Or), left, right } => self.walk_short_circuit(scope, walk, arm, (id, operator, left, right), wanted),
                Expression::Loop { body } => {
                    self.walk_loop(scope, walk, arm, (id, &body));
                    self.unit_where(id, wanted)
                }
                Expression::Continue => {
                    // the code around the site runs again: the loop is no inlined call
                    self.refuse_repeated(walk.loops.last().and_then(|walked| walked.site));
                    arm.left = true;
                    None
                }
                Expression::Break(_) => {
                    for operand in kind.operands() {
                        self.walk_value(scope, walk, arm, operand, false);
                    }
                    arm.left = true;
                    None
                }
                Expression::ForRange { ref body, .. } if !body.iter().any(|statement| walk.uses.statement_reaches_site(&self.state.builder, *statement)) => self.walk_range(scope, walk, arm, (id, &kind), wanted),
                Expression::While { .. } | Expression::ForRange { .. } => {
                    let call = self.first_site_in(id);
                    self.refuse_repeated(call);
                    None
                }
                Expression::Closure { .. } => {
                    let call = self.first_site_in(id);
                    self.refuse_in_function_value(call);
                    None
                }
                Expression::Dispatch { .. } | Expression::Return(_) => {
                    self.internal_error("a site of an `analog` block stands where the walk that hoists it does not go");
                    None
                }
                _ => {
                    let values = self.walk_values(scope, walk, arm, &kind.operands(), wanted)?;
                    let form = kind.with_operands(&values)?;
                    Some(self.like(id, form))
                }
            }
        })
    }

    /// `walk_value` of code that holds no site: a copy of it, ahead of the statement where it writes a local an input depends on.
    fn walk_plain_value(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, id: LoweredExpr, wanted: bool) -> Option<LoweredExpr> {
        let written = if arm.nested { walk.uses.needed_writes_in(&self.state.builder, id) } else { BTreeSet::new() };
        if written.is_empty() {
            return wanted.then(|| self.copied(scope, walk, arm, id));
        }
        for local in written {
            self.own(scope, walk, arm, local);
        }
        let copy = self.copied(scope, walk, arm, id);
        if !wanted {
            let statement = self.statement(Statement::Expression(copy));
            self.push_where_on(walk, arm, statement);
            return None;
        }
        // what it writes is written before the code after it is read
        let value_type = self.type_of(copy);
        let held = self.hold(scope, walk, arm, "held$", copy);
        Some(self.read(held, value_type, copy))
    }

    /// The statements of the block `id`, then its value.
    fn walk_block(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, (id, statements, value): (LoweredExpr, &[LoweredStmt], Option<LoweredExpr>), wanted: bool) -> Option<LoweredExpr> {
        let outer = std::mem::replace(&mut arm.nested, true);
        for statement in statements {
            self.walk_statement(scope, walk, arm, *statement);
        }
        let value = match value {
            Some(value) => self.walk_value(scope, walk, arm, value, wanted),
            None if !arm.left => self.unit_where(id, wanted),
            None => None,
        };
        arm.nested = outer;
        value
    }

    /// The `if` `id`: its condition is held once, each arm is walked where it holds, and what the two write meets after them.
    fn walk_choice(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, (id, condition, then, otherwise): (LoweredExpr, LoweredExpr, LoweredExpr, LoweredExpr), wanted: bool) -> Option<LoweredExpr> {
        let condition = self.walk_value(scope, walk, arm, condition, true)?;
        let test = self.hold(scope, walk, arm, "when$", condition);
        let exits = walk.loops.last().map_or(0, |walked| walked.exits.len());
        let mut taken = arm.entered(Some(self.reached(scope, walk, arm, test, true)));
        let taken_value = self.walk_value(scope, walk, &mut taken, then, wanted);
        let mut other = if self.is_unit(otherwise) { arm.entered(arm.on) } else { arm.entered(Some(self.reached(scope, walk, arm, test, false))) };
        let other_value = self.walk_value(scope, walk, &mut other, otherwise, wanted);
        match (taken.left, other.left) {
            (false, false) => {
                self.meet(scope, walk, arm, test, (&taken, &other));
                self.pass_exits(scope, walk, arm, exits);
                let (then, otherwise) = (taken_value?, other_value?);
                let value_type = self.type_of(id);
                let condition = self.read(test, ValueType::Bool, id);
                let origin = self.state.values.expression_origins[id.index()].clone();
                Some(self.emit(Expression::If { condition, then, otherwise }, value_type, origin))
            }
            (true, true) => {
                self.leave_loop(walk, &taken);
                self.go_on(arm, other);
                arm.left = true;
                None
            }
            (true, false) => {
                self.leave_loop(walk, &taken);
                // the code after a `break` that was not taken runs where it was not
                if other.on == arm.on {
                    other.on = Some(self.reached(scope, walk, arm, test, false));
                }
                self.go_on(arm, other);
                other_value
            }
            (false, true) => {
                self.leave_loop(walk, &other);
                self.go_on(arm, taken);
                taken_value
            }
        }
    }

    /// `left && right` and `left || right`, whose right side runs only where the left asks for it.
    fn walk_short_circuit(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, (id, operator, left, right): (LoweredExpr, BinaryOp, LoweredExpr, LoweredExpr), wanted: bool) -> Option<LoweredExpr> {
        if !walk.uses.reaches_site(right) {
            let left = self.walk_value(scope, walk, arm, left, wanted)?;
            let right = self.walk_value(scope, walk, arm, right, wanted)?;
            return Some(self.like(id, Expression::Binary { operator, left, right }));
        }
        let condition = self.walk_value(scope, walk, arm, left, true)?;
        let test = self.hold(scope, walk, arm, "when$", condition);
        let asks = operator == BinaryOp::And;
        let mut taken = arm.entered(Some(self.reached(scope, walk, arm, test, asks)));
        let right = self.walk_value(scope, walk, &mut taken, right, wanted);
        let skipped = arm.entered(arm.on);
        self.meet(scope, walk, arm, test, if asks { (&taken, &skipped) } else { (&skipped, &taken) });
        let left = self.read(test, ValueType::Bool, id);
        Some(self.like(id, Expression::Binary { operator, left, right: right? }))
    }

    /// The `for` `id` over a range, whose bounds alone hold a site: they are read once, before the first pass, and the passes are copied
    /// whole where they are read ahead of the statement.
    fn walk_range(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, (id, kind): (LoweredExpr, &Expression), wanted: bool) -> Option<LoweredExpr> {
        let copied = wanted || arm.nested && !walk.uses.needed_writes_in(&self.state.builder, id).is_empty();
        let bounds = self.walk_values(scope, walk, arm, &kind.operands(), copied);
        if !copied {
            return None;
        }
        let form = kind.with_operands(&bounds?)?;
        let ahead = self.like(id, form);
        self.walk_plain_value(scope, walk, arm, ahead, wanted)
    }

    /// The first site called under `id` that is not hoisted yet, in the order the source writes them.
    pub(in crate::elaboration) fn first_site_in(&self, id: LoweredExpr) -> Option<SiteCall> {
        let inside = SiteUses::expressions_in(&self.state.builder, id);
        inside.iter().filter_map(|at| self.state.analog.marked_sites.get(at)).min_by_key(|call| (call.file, call.span.start)).copied()
    }

    /// The first site called under `id` that asks a constant trip count of a loop around it.
    pub(in crate::elaboration) fn first_unrolled_site_in(&self, id: LoweredExpr) -> Option<SiteCall> {
        let inside = SiteUses::expressions_in(&self.state.builder, id);
        inside.iter().filter_map(|at| self.state.analog.marked_sites.get(at)).filter(|call| call.site.unrolls_its_loop()).min_by_key(|call| (call.file, call.span.start)).copied()
    }

    /// `E0416` for `call`, which a loop that is not unrolled runs once in each pass, where a site has one result per solve (§11 rule 12).
    pub(in crate::elaboration) fn refuse_repeated(&mut self, call: Option<SiteCall>) {
        let Some(SiteCall { written, file, span, .. }) = call else {
            self.internal_error("a loop that holds a site of an `analog` block holds no call of one");
            return;
        };
        let name = self.name_of_the_call(written);
        let message = format!("a `{name}` inside a loop that is not unrolled is refused: a site has one result per solve, and the loop would read it once per iteration; give the loop a constant trip count and nothing a `break` leaves (§11 rule 12)");
        self.report(file, Diagnostic::new("E0416", message, span, format!("a `{name}` site in a loop that is not unrolled")));
    }

    /// `E0416` for `call`, which the value of a body `let` holds that a loop of the run reads and that may not be evaluated ahead of the
    /// loop, as for a call written in the loop ([`Self::refuse_repeated`]).
    pub(in crate::elaboration) fn refuse_read_in_a_loop(&mut self, SiteCall { written, file, span, .. }: SiteCall) {
        let name = self.name_of_the_call(written);
        let message = format!("a `let` that holds a call of `{name}` is read inside a loop that is not unrolled, and its value can fault or writes a record, so it is not evaluated ahead of the loop (§11 rule 12)");
        let diagnostic = Diagnostic::new("E0416", message, span, format!("a `{name}` read inside a loop"));
        self.report(file, diagnostic.with_help("bind the call alone to a name, and compute the rest of the value in the loop"));
    }

    /// `P0001` for `call`, which stands in a closure the code calls through its value: the limiter of a `limit`, a kernel of a `convolve`.
    fn refuse_in_function_value(&mut self, call: Option<SiteCall>) {
        let Some(SiteCall { written, file, span, .. }) = call else {
            self.internal_error("a closure that holds a site of an `analog` block holds no call of one");
            return;
        };
        let refused = Refusal::of(ValueForm::SiteCallInFunctionValue).with_detail(self.name_of_the_call(written)).diagnostic(span);
        self.report(file, refused.with_help("bind the call to a name outside the closure and read the name in it"));
    }

    /// The loop `id` an inlined call that leaves early runs its body in: the body runs once, each `break` one way out of it.
    fn walk_loop(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, (id, body): (LoweredExpr, &[LoweredStmt])) {
        let (on, nested) = (arm.on, std::mem::replace(&mut arm.nested, true));
        let site = self.first_site_in(id);
        walk.loops.push(WalkedLoop { site, ..WalkedLoop::default() });
        for statement in body {
            self.walk_statement(scope, walk, arm, *statement);
        }
        let WalkedLoop { exits, declared, .. } = walk.loops.pop().unwrap_or_default();
        if !arm.left {
            self.refuse_repeated(site);
        }
        (arm.on, arm.nested, arm.left) = (on, nested, false);
        // the last exit taken is the innermost choice: what the locals hold is met from the end back
        for exit in exits.into_iter().rev() {
            let taken = ShadowArm { shadows: exit.shadows, declared: declared.clone(), ..ShadowArm::default() };
            let rest = arm.entered(on);
            self.meet(scope, walk, arm, exit.taken, (&taken, &rest));
        }
        if let Some(outer) = walk.loops.last_mut() {
            outer.declared.extend(declared);
        }
    }

    /// After a choice that goes on whichever arm it takes: the code is reached where none of the exits inside it, the ones from
    /// the `first` on, was taken.
    fn pass_exits(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, first: usize) {
        let taken: Vec<u32> = walk.loops.last().map(|walked| walked.exits.iter().skip(first).map(|exit| exit.taken).collect()).unwrap_or_default();
        for exit in taken {
            arm.on = Some(self.reached(scope, walk, arm, exit, false));
        }
    }

    /// Notes that the loop being walked is left where `arm` is reached.
    fn leave_loop(&mut self, walk: &mut ShadowWalk, arm: &ShadowArm) {
        match (walk.loops.last_mut(), arm.on) {
            (Some(walked), Some(taken)) => walked.exits.push(ShadowLoopExit { taken, shadows: arm.shadows.clone() }),
            _ => self.internal_error("a `break` of an `analog` block leaves no loop"),
        }
    }

    /// `arm` goes on as `rest`, the one way through a choice whose other arm left the loop.
    fn go_on(&mut self, arm: &mut ShadowArm, rest: ShadowArm) {
        arm.on = rest.on;
        arm.shadows = rest.shadows;
        arm.writable = rest.writable;
        arm.declared.extend(rest.declared);
    }

    /// What each local holds after a choice on `test`: the shadow both arms agree on, else one that chooses between theirs.
    fn meet(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, test: u32, (taken, other): (&ShadowArm, &ShadowArm)) {
        let written: BTreeSet<u32> = taken.shadows.keys().chain(other.shadows.keys()).copied().collect();
        for local in written {
            if taken.declared.contains(&local) || other.declared.contains(&local) {
                continue;
            }
            let (then, otherwise) = (taken.held(local), other.held(local));
            if then == otherwise {
                arm.shadows.insert(local, then);
                continue;
            }
            let value_type = scope.values.locals[local as usize].value_type.clone();
            let origin = walk.origin.clone();
            let condition = self.emit(Expression::Local(test), ValueType::Bool, origin.clone());
            let then = self.emit(Expression::Local(then), value_type.clone(), origin.clone());
            let otherwise = self.emit(Expression::Local(otherwise), value_type.clone(), origin.clone());
            let value = self.emit(Expression::If { condition, then, otherwise }, value_type, origin);
            let met = self.like_local(scope, local, false);
            walk.ahead.push(self.statement(Statement::Let { local: met, initial_value: value }));
            arm.shadows.insert(local, met);
        }
        arm.writable.clear();
    }

    // ---- the sites ----------------------------------------------------------------------------

    /// Moves the inputs of `site`, marked at `id`, ahead of the statement, and leaves at `id` what the call gives, read by a copy too
    /// where it is `wanted`.
    fn hoist(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, id: LoweredExpr, (call, wanted): (SiteCall, bool)) {
        let site = call.site;
        let Some(kind) = self.state.builder.expression_kind(id).cloned() else { return };
        match kind {
            Expression::Limit { .. } | Expression::Stimulus { .. } => self.hoist_node(scope, walk, arm, id, (site, kind, wanted)),
            Expression::Block { statements, value } => {
                let inputs: Vec<LoweredExpr> = statements.iter().filter_map(|statement| self.state.builder.statement_kind(*statement)).flat_map(Statement::operands).collect();
                self.refuse_delay_time_through_an_arm(scope, call, &inputs);
                let mut kept = Vec::new();
                let inputs = inputs.into_iter().map(|input| self.moved(scope, walk, arm, input, &mut kept)).collect();
                self.give_inputs(scope, walk, arm, site, inputs);
                let read = value.and_then(|value| self.state.builder.expression_kind(value).cloned());
                let left = match (kept.is_empty(), read) {
                    (true, Some(read)) => read,
                    (true, None) => Expression::Unit,
                    (false, _) => Expression::Block { statements: kept, value },
                };
                self.state.builder.replace_expression(id, left);
            }
            _ => self.internal_error("a site is marked at an expression that is no call of one"),
        }
    }

    /// `P0001` for a `delay` with no greatest time whose time reads a value input of a module placed in an arm the solution
    /// chooses: that local is chosen with the arm, and the time is fixed before the run.
    fn refuse_delay_time_through_an_arm(&mut self, scope: &ElaboratorScope, call: SiteCall, inputs: &[LoweredExpr]) {
        let (MarkedSite::Delay(k), Some(time)) = (call.site, inputs.get(1)) else { return };
        if self.state.digital.structure.history_sites.get(HistoryOperator::Delay.site(k)).is_some_and(|site| site.argument(HistoryRole::Maximum).is_some()) {
            return;
        }
        let constants = AnalysisConstants::new(&self.state.builder, &self.state.functions.variants, &scope.values);
        let mut read = vec![*time];
        while let Some(at) = read.pop() {
            let Some(form) = self.state.builder.expression_kind(at) else { continue };
            if let Expression::Local(local) = form {
                if self.state.analog.arm_chosen_inputs.contains(local) {
                    self.report(call.file, Refusal::of(ValueForm::DelayTimeThroughAnArm).diagnostic(call.span).with_help("give the time as a param or a literal"));
                    return;
                }
                read.extend(constants.initializer(*local));
            }
            read.extend(form.operands());
        }
    }

    /// Notes the `locals` that hold the value inputs of a module placed in `arm`, where the solution chooses whether it is reached.
    fn note_arm_chosen_inputs(&mut self, scope: &ElaboratorScope, arm: &ShadowArm, locals: &[u32]) {
        let constants = AnalysisConstants::new(&self.state.builder, &self.state.functions.variants, &scope.values);
        if arm.on.is_some_and(|on| !constants.holds_local(on)) {
            self.state.analog.arm_chosen_inputs.extend(locals);
        }
    }

    /// Gives the table of `site` its `inputs`, in the order its mark holds them.
    fn give_inputs(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &ShadowArm, site: MarkedSite, inputs: Vec<LoweredExpr>) {
        let mut inputs = inputs.into_iter();
        match site {
            MarkedSite::Noise(k) => {
                let density = inputs.next().map(|density| self.input(scope, walk, arm, (density, format!("noise{k}_density")), WhereOff::Zero));
                let table = &mut self.state.digital.structure.noise_sources[k as usize];
                table.density = density.unwrap_or(table.density);
            }
            MarkedSite::Delay(k) => {
                // the greatest time is fixed before the run, and so is a time given no greatest one
                let whole = if self.state.digital.structure.history_sites.get(HistoryOperator::Delay.site(k)).is_some_and(|site| site.argument(HistoryRole::Maximum).is_some()) { WhereOff::Finite } else { WhereOff::Same };
                let input = inputs.next().map(|input| self.input(scope, walk, arm, (input, format!("delay{k}_input")), WhereOff::Finite));
                let time = inputs.next().map(|time| self.input(scope, walk, arm, (time, format!("delay{k}_time")), whole));
                let maximum = inputs.next().map(|maximum| self.input(scope, walk, arm, (maximum, format!("delay{k}_maximum")), WhereOff::Same));
                self.give_history(HistoryOperator::Delay.site(k), [(HistoryRole::Input, input), (HistoryRole::Time, time), (HistoryRole::Maximum, maximum)]);
            }
            MarkedSite::Convolution(k) => self.give_convolution(scope, walk, arm, k, inputs),
            MarkedSite::BoundStep(site) => {
                let Some(step) = inputs.next() else { return };
                // where the call is always reached the statement holds the step itself
                let value = if arm.on.is_none() { step } else { self.input(scope, walk, arm, (step, format!("bound{site}_step")), WhereOff::Finite) };
                let when = arm.on.map(|on| self.read(on, ValueType::Bool, value));
                walk.ahead.push(self.statement(Statement::BoundStep { site, value, when }));
            }
            MarkedSite::Placement(frame) => {
                let locals: Vec<u32> = self.state.structure.frames[frame as usize].placed_inputs.values().copied().collect();
                self.note_arm_chosen_inputs(scope, arm, &locals);
                for (input, local) in inputs.zip(locals) {
                    let name = scope.values.locals[local as usize].name.clone();
                    let off = if self.type_of(input) == ValueType::F64 { WhereOff::Finite } else { WhereOff::Zero };
                    let initial_value = self.input(scope, walk, arm, (input, format!("{name}_input")), off);
                    walk.ahead.push(self.statement(Statement::Let { local, initial_value }));
                }
            }
            MarkedSite::Limit(_) | MarkedSite::Stimulus(_) => self.internal_error("a `limit` or an `ac_stim` is marked at its node"),
        }
    }

    /// Gives the `convolve` site `k` its inputs: the values are bound as any input is, a closure is kept as one.
    fn give_convolution(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &ShadowArm, k: u32, mut inputs: std::vec::IntoIter<LoweredExpr>) {
        let id = HistoryOperator::Convolution.site(k);
        let [has_relative, has_absolute] = [HistoryRole::RelativeTolerance, HistoryRole::AbsoluteTolerance].map(|role| self.state.digital.structure.history_sites.get(id).is_some_and(|site| site.argument(role).is_some()));
        // an arm that is off for the whole analysis asks for no past and no kernel: one that is not finite there is none of its own (§14.14.11)
        let never = arm.on.filter(|on| AnalysisConstants::new(&self.state.builder, &self.state.functions.variants, &scope.values).holds_local(*on));
        let past = if never.is_some() { WhereOff::Zero } else { WhereOff::Finite };
        let input = inputs.next().map(|input| self.input(scope, walk, arm, (input, format!("convolution{k}_input")), past));
        let steady = inputs.next().map(|steady| {
            let off = if never.is_some() { WhereOff::Zero } else { WhereOff::Same };
            self.input(scope, walk, arm, (steady, format!("convolution{k}_steady")), off)
        });
        let second_integral = inputs.next().map(|kernel| self.bare_closure(walk, kernel)).map(|kernel| self.closure_zero_where_off(never, kernel));
        let response = inputs.next().map(|response| self.bare_closure(walk, response)).map(|response| self.closure_zero_where_off(never, response));
        let relative = has_relative.then(|| inputs.next()).flatten().map(|tolerance| self.input(scope, walk, arm, (tolerance, format!("convolution{k}_reltol")), WhereOff::Same));
        let absolute = has_absolute.then(|| inputs.next()).flatten().map(|tolerance| self.input(scope, walk, arm, (tolerance, format!("convolution{k}_abstol")), WhereOff::Same));
        self.give_history(id, [
            (HistoryRole::Input, input),
            (HistoryRole::SecondIntegral, second_integral),
            (HistoryRole::Steady, steady),
            (HistoryRole::Response, response),
            (HistoryRole::RelativeTolerance, relative),
            (HistoryRole::AbsoluteTolerance, absolute),
        ]);
    }

    /// Gives the history site `id` the `arguments` its mark held; one it held none for stays as it is.
    fn give_history<const COUNT: usize>(&mut self, id: HistorySiteId, arguments: [(HistoryRole, Option<LoweredExpr>); COUNT]) {
        let Some(site) = self.state.digital.structure.history_sites.get_mut(id) else { return };
        for (role, argument) in arguments {
            site.set(role, argument.or(site.argument(role)));
        }
    }

    /// The closure `closure` with the copies of the locals it captured (§1.5.14) bound ahead of the statement.
    fn bare_closure(&mut self, walk: &mut ShadowWalk, closure: LoweredExpr) -> LoweredExpr {
        match self.state.builder.expression_kind(closure).cloned() {
            Some(Expression::Block { statements, value: Some(value) }) => {
                walk.ahead.extend(statements);
                value
            }
            _ => closure,
        }
    }

    /// `closure` giving the zero of its type where `on`, when there is one, does not hold.
    fn closure_zero_where_off(&mut self, on: Option<u32>, closure: LoweredExpr) -> LoweredExpr {
        let (Some(on), Some(Expression::Closure { params, body })) = (on, self.state.builder.expression_kind(closure).cloned()) else { return closure };
        let body = self.zero_where_off(on, body);
        self.like(closure, Expression::Closure { params, body })
    }

    /// Hoists the `limit` or the `ac_stim` whose node is marked at `id`. Read once at the top of the block it stays where it is;
    /// below it, or where its value is `wanted` ahead of the statement too (the condition of an `if`), the node is bound to a local.
    fn hoist_node(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, id: LoweredExpr, (site, kind, wanted): (MarkedSite, Expression, bool)) {
        let mut kept = Vec::new();
        let operands: Vec<LoweredExpr> = kind.operands().into_iter().map(|operand| self.moved(scope, walk, arm, operand, &mut kept)).collect();
        if !(arm.nested || wanted) && kept.is_empty() {
            return;
        }
        let (name, limited) = match site {
            MarkedSite::Limit(k) => (scope.analog.limits[k as usize].name.clone(), Some(k)),
            MarkedSite::Stimulus(k) => (scope.analog.stimuli[k as usize].name.clone(), None),
            _ => {
                self.internal_error("a site is marked at an expression that is no call of one");
                return;
            }
        };
        // the limiter, the second operand of a `limit`, is a function: it is kept as one
        let operands: Vec<LoweredExpr> = operands.into_iter().enumerate().map(|(index, operand)| if arm.on.is_none() || (limited.is_some() && index == 1) { operand } else { self.input(scope, walk, arm, (operand, format!("{name}_input{index}")), WhereOff::Finite) }).collect();
        let Some(node) = kind.with_operands(&operands) else { return };
        let value_type = self.type_of(id);
        let node = self.like(id, node);
        let local = self.new_local(scope, name, value_type.clone(), false);
        walk.ahead.push(self.statement(Statement::Let { local, initial_value: node }));
        scope.values.local_initializers.insert(local, node);
        if let (Some(k), Some(on)) = (limited, arm.on) {
            let enabled = self.read(on, ValueType::Bool, id);
            scope.analog.limits[k as usize].enabled = Some(enabled);
        }
        let left = if kept.is_empty() {
            Expression::Local(local)
        } else {
            let value = self.read(local, value_type, id);
            Expression::Block { statements: kept, value: Some(value) }
        };
        self.state.builder.replace_expression(id, left);
    }

    /// The input `input` of a site as it is read ahead of the statement: the expression itself, over the shadows. One that writes a
    /// local of the block stays where it is, in `kept`, and the site reads a copy.
    fn moved(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, input: LoweredExpr, kept: &mut Vec<LoweredStmt>) -> LoweredExpr {
        if !SiteUses::writes_in(&self.state.builder, input).is_empty() {
            let outer = std::mem::replace(&mut arm.nested, true);
            let copy = self.walk_value(scope, walk, arm, input, true);
            arm.nested = outer;
            kept.push(self.statement(Statement::Expression(input)));
            return copy.unwrap_or(input);
        }
        if walk.uses.reaches_site(input) {
            // the sites the input holds are hoisted, and what the walk shadowed on the way to them is theirs alone
            let mut inner = arm.entered(arm.on);
            inner.nested = arm.nested;
            self.walk_value(scope, walk, &mut inner, input, false);
        }
        self.read_shadows(input, &arm.shadows);
        input
    }

    /// Makes every read of a shadowed local under `id` a read of its shadow.
    fn read_shadows(&mut self, id: LoweredExpr, shadows: &BTreeMap<u32, u32>) {
        if shadows.is_empty() {
            return;
        }
        for at in SiteUses::expressions_in(&self.state.builder, id) {
            if let Some(Expression::Local(local)) = self.state.builder.expression_kind(at)
                && let Some(shadow) = shadows.get(local).copied()
            {
                self.state.builder.replace_expression(at, Expression::Local(shadow));
            }
        }
    }

    /// What the table of a site reads for the input `input`: the input itself where it reads no local and its call is always
    /// reached, else the local `name` it is bound to ahead of the statement.
    fn input(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &ShadowArm, (input, name): (LoweredExpr, String), off: WhereOff) -> LoweredExpr {
        let value_type = self.type_of(input);
        let origin = self.state.values.expression_origins[input.index()].clone();
        let value = match arm.on.filter(|_| off != WhereOff::Same) {
            None if SiteUses::is_closed(&self.state.builder, input) => return input,
            None => input,
            Some(on) if off == WhereOff::Zero || self.state.builder.expression_can_fault(walk.free, input) => self.zero_where_off(on, input),
            Some(on) => {
                let raw = self.new_local(scope, format!("{name}$raw"), value_type.clone(), false);
                walk.ahead.push(self.statement(Statement::Let { local: raw, initial_value: input }));
                let condition = self.emit(Expression::Local(on), ValueType::Bool, origin.clone());
                let then = self.emit(Expression::Local(raw), value_type.clone(), origin.clone());
                let receiver = self.emit(Expression::Local(raw), value_type.clone(), origin.clone());
                let otherwise = self.emit(Expression::Method { method: ValueMethod::FiniteOrZero, receiver, arguments: Vec::new() }, value_type.clone(), origin.clone());
                self.emit(Expression::If { condition, then, otherwise }, value_type.clone(), origin.clone())
            }
        };
        let local = self.new_local(scope, name, value_type.clone(), false);
        walk.ahead.push(self.statement(Statement::Let { local, initial_value: value }));
        self.emit(Expression::Local(local), value_type, origin)
    }

    // ---- the shadows --------------------------------------------------------------------------

    /// Shadows the write of `value` to the whole of `local`.
    fn shadow(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, local: u32, value: LoweredExpr) {
        let value = self.guarded(walk, arm, value);
        let shadow = self.like_local(scope, local, false);
        walk.ahead.push(self.statement(Statement::Let { local: shadow, initial_value: value }));
        arm.shadows.insert(local, shadow);
        self.state.statistics.shadow_statements += 1;
    }

    /// Shadows the assignment of `value` to `place`, its indexes already read as `indexes`.
    fn shadow_assignment(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, (place, indexes): (&Place, &[LoweredExpr]), operator: Option<BinaryOp>, value: LoweredExpr) {
        let origin = self.state.values.expression_origins[value.index()].clone();
        if place.path.is_empty() {
            let value = match operator {
                None => value,
                Some(operator) => {
                    let value_type = scope.values.locals[place.local as usize].value_type.clone();
                    let left = self.emit(Expression::Local(arm.held(place.local)), value_type.clone(), origin.clone());
                    self.emit(Expression::Binary { operator, left, right: value }, value_type, origin)
                }
            };
            return self.shadow(scope, walk, arm, place.local, value);
        }
        let mut indexes = indexes.iter().copied();
        let path: Option<Vec<Projection>> = place.path.iter().map(|step| match step {
            Projection::Field(field) => Some(Projection::Field(*field)),
            Projection::Index(_) => indexes.next().map(Projection::Index),
        }).collect();
        let Some(path) = path else { return };
        let local = self.own(scope, walk, arm, place.local);
        let statement = self.statement(Statement::Assign { place: Place { local, path }, operator, value });
        self.push_where_on(walk, arm, statement);
        self.state.statistics.shadow_statements += 1;
    }

    /// The shadow of `local` that `arm` may write in place: one it made, or a new one that starts from what the local holds.
    fn own(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &mut ShadowArm, local: u32) -> u32 {
        let held = arm.held(local);
        if arm.writable.contains(&held) {
            return held;
        }
        let value_type = scope.values.locals[local as usize].value_type.clone();
        let origin = walk.origin.clone();
        let value = self.emit(Expression::Local(held), value_type, origin);
        let own = self.like_local(scope, local, true);
        walk.ahead.push(self.statement(Statement::Let { local: own, initial_value: value }));
        arm.shadows.insert(local, own);
        arm.writable.insert(own);
        own
    }

    /// Binds `value` to a new local `name` ahead of the statement.
    fn hold(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &ShadowArm, name: &str, value: LoweredExpr) -> u32 {
        let value = self.guarded(walk, arm, value);
        let name = format!("{name}{}", scope.values.locals.len());
        let value_type = self.type_of(value);
        let local = self.new_local(scope, name, value_type, false);
        walk.ahead.push(self.statement(Statement::Let { local, initial_value: value }));
        scope.values.local_initializers.insert(local, value);
        local
    }

    /// The local that says the arm of `test` that is taken when it `holds` is reached from `arm`.
    fn reached(&mut self, scope: &mut ElaboratorScope, walk: &mut ShadowWalk, arm: &ShadowArm, test: u32, holds: bool) -> u32 {
        if holds && arm.on.is_none() {
            return test;
        }
        let origin = walk.origin.clone();
        let read = self.emit(Expression::Local(test), ValueType::Bool, origin.clone());
        let taken = if holds { read } else { self.emit(Expression::Unary { operator: UnaryOp::Not, expression: read }, ValueType::Bool, origin.clone()) };
        let value = match arm.on {
            None => taken,
            Some(on) => {
                let left = self.emit(Expression::Local(on), ValueType::Bool, origin.clone());
                self.emit(Expression::Binary { operator: BinaryOp::And, left, right: taken }, ValueType::Bool, origin)
            }
        };
        let local = self.new_local(scope, format!("on${}", scope.values.locals.len()), ValueType::Bool, false);
        walk.ahead.push(self.statement(Statement::Let { local, initial_value: value }));
        scope.values.local_initializers.insert(local, value);
        local
    }

    /// `value`, computed only where `arm` is reached when it can fault, the zero of its type elsewhere.
    fn guarded(&mut self, walk: &mut ShadowWalk, arm: &ShadowArm, value: LoweredExpr) -> LoweredExpr {
        match arm.on {
            Some(on) if self.state.builder.expression_can_fault(walk.free, value) => self.zero_where_off(on, value),
            _ => value,
        }
    }

    /// `if on { value } else { zero }`.
    fn zero_where_off(&mut self, on: u32, value: LoweredExpr) -> LoweredExpr {
        let value_type = self.type_of(value);
        let origin = self.state.values.expression_origins[value.index()].clone();
        let Some(otherwise) = self.values().zero(&value_type, origin.clone()) else {
            self.internal_error("a value an `analog` block computes under a condition has a type with no zero");
            return value;
        };
        let condition = self.emit(Expression::Local(on), ValueType::Bool, origin.clone());
        self.emit(Expression::If { condition, then: value, otherwise }, value_type, origin)
    }

    /// Puts `statement` ahead of the one walked, run only where `arm` is reached when it can fault.
    fn push_where_on(&mut self, walk: &mut ShadowWalk, arm: &ShadowArm, statement: LoweredStmt) {
        let guarded = match arm.on {
            Some(on) if self.state.builder.statement_can_fault(walk.free, statement) => {
                let origin = walk.origin.clone();
                let condition = self.emit(Expression::Local(on), ValueType::Bool, origin.clone());
                let then = self.emit(Expression::Block { statements: vec![statement], value: None }, ValueType::Unit, origin.clone());
                let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
                let whole = self.emit(Expression::If { condition, then, otherwise }, ValueType::Unit, origin);
                self.statement(Statement::Expression(whole))
            }
            _ => statement,
        };
        walk.ahead.push(guarded);
    }

    // ---- copies -------------------------------------------------------------------------------

    /// A copy of `id` over the shadows of `arm`.
    fn copied(&mut self, scope: &mut ElaboratorScope, walk: &ShadowWalk, arm: &ShadowArm, id: LoweredExpr) -> LoweredExpr {
        let mut code = CopiedCode::of_input(&arm.shadows, walk.uses.needed());
        let copy = self.copy_expression(scope, &mut code, id);
        let statements = code.statements;
        self.state.statistics.shadow_statements += statements;
        copy
    }

    /// The copy of the expression `id` in `code`.
    fn copy_expression(&mut self, scope: &mut ElaboratorScope, code: &mut CopiedCode, id: LoweredExpr) -> LoweredExpr {
        crate::stack::Stack::deep(|| {
            let Some(kind) = self.state.builder.expression_kind(id).cloned() else { return id };
            let form = match kind {
                Expression::Local(local) => Expression::Local(code.place(local)),
                Expression::Block { statements, value } => {
                    let statements = self.copy_statements(scope, code, &statements);
                    let value = value.map(|value| self.copy_expression(scope, code, value));
                    Expression::Block { statements, value }
                }
                Expression::Loop { body } => Expression::Loop { body: self.copy_statements(scope, code, &body) },
                Expression::While { condition, body } => {
                    let condition = self.copy_expression(scope, code, condition);
                    Expression::While { condition, body: self.copy_statements(scope, code, &body) }
                }
                Expression::ForRange { local, low, high, inclusive, reverse, body } => {
                    let (low, high) = (self.copy_expression(scope, code, low), self.copy_expression(scope, code, high));
                    let local = self.copy_local(scope, code, local);
                    Expression::ForRange { local, low, high, inclusive, reverse, body: self.copy_statements(scope, code, &body) }
                }
                Expression::Closure { params, body } => {
                    let params = params.into_iter().map(|param| self.copy_local(scope, code, param)).collect();
                    Expression::Closure { params, body: self.copy_expression(scope, code, body) }
                }
                kind => {
                    let operands: Vec<LoweredExpr> = kind.operands().into_iter().map(|operand| self.copy_expression(scope, code, operand)).collect();
                    kind.with_operands(&operands).unwrap_or(kind)
                }
            };
            self.like(id, form)
        })
    }

    /// The copies in `code` of the statements among `statements` that compute what an input reads: a contribution, a record and
    /// a step bound are written once, where they stand. In a copy of the records, or of one value, they are what computes it, and what
    /// holds a part of that, evaluated for it alone.
    pub(super) fn copy_statements(&mut self, scope: &mut ElaboratorScope, code: &mut CopiedCode, statements: &[LoweredStmt]) -> Vec<LoweredStmt> {
        let mut copies = Vec::new();
        for id in statements {
            let Some(statement) = self.state.builder.statement_kind(*id).cloned().filter(|_| code.takes(*id)) else { continue };
            let copy = match statement {
                Statement::Let { local, initial_value } if code.writes(local) => {
                    let initial_value = self.copy_expression(scope, code, initial_value);
                    code.statements += 1;
                    Statement::Let { local: self.copy_local(scope, code, local), initial_value }
                }
                Statement::Assign { place, operator, value } if code.writes(place.local) => {
                    let value = self.copy_expression(scope, code, value);
                    let path = place.path.iter().map(|step| match step {
                        Projection::Field(field) => Projection::Field(*field),
                        Projection::Index(index) => Projection::Index(self.copy_expression(scope, code, *index)),
                    }).collect();
                    code.statements += 1;
                    Statement::Assign { place: Place { local: code.place(place.local), path }, operator, value }
                }
                Statement::Expression(expression) => Statement::Expression(self.copy_expression(scope, code, expression)),
                mut record @ Statement::Trace { .. } if code.records() => {
                    for field in record.operands_mut() {
                        *field = self.copy_expression(scope, code, *field);
                    }
                    record
                }
                other if matches!(code.part, CopiedPart::Records(_)) => {
                    for operand in other.operands().into_iter().filter(|operand| self.holds_taken(code, *operand)).collect::<Vec<_>>() {
                        let copy = self.copy_expression(scope, code, operand);
                        copies.push(self.evaluated(scope, copy));
                    }
                    continue;
                }
                _ => continue,
            };
            copies.push(self.statement(copy));
        }
        copies
    }

    /// Whether a statement `code` takes stands in the expression `id`.
    fn holds_taken(&self, code: &CopiedCode, id: LoweredExpr) -> bool {
        let inside = SiteUses::expressions_in(&self.state.builder, id);
        inside.into_iter().filter_map(|at| self.state.builder.expression_kind(at)).flat_map(Expression::statements).any(|statement| code.takes(*statement))
    }

    /// A new place for `local`, which the copied code binds.
    fn copy_local(&mut self, scope: &mut ElaboratorScope, code: &mut CopiedCode, local: u32) -> u32 {
        let mutable = scope.values.locals[local as usize].mutable;
        let copy = self.like_local(scope, local, mutable);
        code.bound.insert(local, copy);
        copy
    }

    // ---- locals and nodes ---------------------------------------------------------------------

    /// A new local with the name and the type of `local`.
    pub(super) fn like_local(&mut self, scope: &mut ElaboratorScope, local: u32, mutable: bool) -> u32 {
        let Local { name, value_type, .. } = scope.values.locals[local as usize].clone();
        self.new_local(scope, name, value_type, mutable)
    }

    /// A new local.
    pub(super) fn new_local(&mut self, scope: &mut ElaboratorScope, name: String, value_type: ValueType, mutable: bool) -> u32 {
        scope.values.locals.push(Local { name, value_type, mutable });
        scope.values.locals.len() as u32 - 1
    }

    /// `form` with the type and the origin of `id`.
    pub(super) fn like(&mut self, id: LoweredExpr, form: Expression) -> LoweredExpr {
        let value_type = self.type_of(id);
        let origin = self.state.values.expression_origins[id.index()].clone();
        self.emit(form, value_type, origin)
    }

    /// A read of `local` at the origin of `at`.
    fn read(&mut self, local: u32, value_type: ValueType, at: LoweredExpr) -> LoweredExpr {
        let origin = self.state.values.expression_origins[at.index()].clone();
        self.emit(Expression::Local(local), value_type, origin)
    }

    /// `()` at the origin of `id` where a value is `wanted`.
    fn unit_where(&mut self, id: LoweredExpr, wanted: bool) -> Option<LoweredExpr> {
        let origin = self.state.values.expression_origins[id.index()].clone();
        wanted.then(|| self.emit(Expression::Unit, ValueType::Unit, origin))
    }

    /// Whether `id` is `()`.
    fn is_unit(&self, id: LoweredExpr) -> bool {
        matches!(self.state.builder.expression_kind(id), Some(Expression::Unit))
    }
}

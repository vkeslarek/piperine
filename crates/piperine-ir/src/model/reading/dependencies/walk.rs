//! One abstract walk of a body: its tasks, its scopes and the loop that runs them. The forms the
//! walk gives a meaning to live in the files below, one concern each.

use std::collections::{HashMap, HashSet};

use super::{Class, Sources, SourceValue};
use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{BinaryOp, Expression, Ir, Operator};

mod calls;
mod control;
mod expressions;
mod finish;
mod roots;
mod statements;

use control::{ClosureExitFrame, DependencyLoopFrame};

/// The locals of one owner (a body's `analog` block or a function), bound as the walk passes
/// their `let`s, and the values of the expressions already walked in it.
///
/// The memo makes a shared expression id cost one walk, not one per path. It is valid while the
/// locals keep their values: a rebinding to a different value clears it. Every side effect of a
/// walk (a site's or a branch's sources joined, a local bound) is idempotent, so skipping the
/// repeat walk of a memoized expression loses none.
pub(super) struct WalkScope {
    owner: String,
    in_body: bool,
    locals: Vec<Option<SourceValue>>,
    memo: HashMap<ExpressionId, SourceValue>,
    /// The join of what the `return`s of this function carry; `None` for a body.
    returned: Option<SourceValue>,
    /// How many conditions of `DependencyWalk::enclosing` held when this owner's walk began: a `return`
    /// or an assignment reads only the conditions inside the owner.
    enclosed_from: usize,
    /// What the `let`s of the blocks being walked were initialized from, innermost block last: a `let` no later code reads
    /// is still evaluated where the block runs, so what it reads belongs to the block's value.
    bound: Vec<Sources>,
}

impl WalkScope {
    /// A scope of `owner`, with `locals` unbound locals; `in_body` when the owner is a body.
    fn new(owner: String, in_body: bool, locals: usize) -> Self {
        WalkScope { owner, in_body, locals: vec![None; locals], memo: HashMap::new(), returned: None, enclosed_from: 0, bound: Vec::new() }
    }
}

/// One step of the iterative walk. Expressions leave their value on the value stack.
pub(super) enum Task {
    /// Evaluate an expression: its value is pushed.
    Expression(ExpressionId),
    /// The operands of an expression are on the value stack: combine them.
    Finish(ExpressionId),
    /// Walk a statement and its operands.
    Statement(StatementId),
    /// A `let` has evaluated its init (on the stack): bind the local.
    Bind(u32, ExpressionId),
    /// An expression statement's value is not used.
    Discard,
    /// An addend's value (on the stack) is contributed to a branch.
    Addend { branch: u32, operator: Operator, at: ExpressionId },
    /// The step of a `bound_step` site (its value on the stack).
    Cap(u32),
    /// A field of a trace site (its value on the stack).
    Trace(u32),
    /// The condition of the `if` `0` is on the value stack: keep it for its arms.
    Hold(ExpressionId),
    /// The walk enters an arm of the `if` `0`: its condition encloses what the arm contributes.
    Enter(ExpressionId),
    /// The walk leaves the arm it entered last.
    Leave,
    /// A closure's parameters are bound before its body is walked.
    BindParams(ExpressionId),
    /// The arm `arm` of the dispatch `at` begins (the dispatched value held): its environment locals are bound to that value.
    BindEnvironment {
        /// The dispatch.
        at: ExpressionId,
        /// The arm, by its variant.
        arm: usize,
    },
    /// The arm walked last ends, its body's value on the stack: the value joins what its `return`s carried.
    CloseArm,
    /// A block begins: what its `let`s are initialized from is collected from here (`BlockEnd`).
    BlockStart,
    /// A block ends, its value on the stack when `valued`: the value also reads what the `let`s of the block read, and the
    /// enclosing block, if any, reads it too.
    BlockEnd { valued: bool },
    /// A block or a closure ends: the locals it bound go out of scope.
    Restore(Vec<Option<SourceValue>>),
    /// A callee's body has been walked (its value on the stack): leave its scope.
    Return { at: ExpressionId, function: FunctionId, arguments: Vec<SourceValue> },
    /// The value of an assignment is on the stack: join it into the local.
    Assign { local: u32, operator: Option<BinaryOp>, at: ExpressionId, indices: usize },
    /// The bounds of a `for` range are on the stack: the loop variable and the trip count.
    LoopBounds(ExpressionId),
    /// The condition of a `while` is on the stack: it decides the trip count.
    LoopCondition(ExpressionId),
    /// A pass over the body of loop `0` ended (`before` holds the locals it began with), or the
    /// loop has just begun (`before` is `None`): walk again while a local changed, else finish.
    LoopPass { id: ExpressionId, before: Option<Vec<Option<SourceValue>>> },
    /// A `break` or `continue` (its value on the stack when `valued`) leaves the innermost loop.
    Escape { at: ExpressionId, valued: bool },
    /// A `return` (its value on the stack when `valued`) joins the function's result.
    Yield { at: ExpressionId, valued: bool },
}

/// What one statement of the `analog` block writes beyond its locals: the branches it contributes to (with whether the
/// addend is direct) and the trace sites it records.
#[derive(Default)]
pub(super) struct StatementWrites {
    /// The branches contributed to, each with whether the addend is direct (not under `ddt`).
    contributed: std::collections::BTreeSet<(u32, bool)>,
    /// The trace sites recorded.
    traced: std::collections::BTreeSet<u32>,
}

/// One abstract walk of a body, and of the functions it calls. The walk is iterative (an
/// explicit task stack and value stack), so nesting depth costs no native stack.
pub(super) struct DependencyWalk<'a> {
    ir: &'a Ir,
    /// The functions being walked, innermost last: a call of one of them is a recursion.
    calls: Vec<FunctionId>,
    /// The owners being walked, innermost (the current one) last.
    scopes: Vec<WalkScope>,
    /// The value of each callee body already walked, by function and argument values. A
    /// function reads only its arguments and what it reads itself, and its walk has no side
    /// effect on a checked IR (sites and contributions live in bodies), so equal arguments give
    /// an equal value: a call chain costs one walk per distinct signature, not one per path.
    returns: HashMap<(FunctionId, Vec<SourceValue>), SourceValue>,
    values: Vec<SourceValue>,
    flow: Vec<Sources>,
    charge: Vec<Sources>,
    affine: Vec<bool>,
    limits: Vec<Sources>,
    /// Per `limit` site: what its input alone reads, what a function evaluated at a solution reads in its place.
    limit_inputs: Vec<Sources>,
    stimuli: Vec<Sources>,
    /// While a reaction is walked: the sources of every expression it evaluates.
    reads: Option<Sources>,
    /// While a statement of the `analog` block is walked: what the values it computes read, each `let`, assignment,
    /// discarded value and condition inside it (a site's own input is the site's, not the statement's).
    evaluated: Option<Sources>,
    /// How many `limit` and `ac_stim` sites enclose the expression being walked: their inputs are the site's own reads,
    /// evaluated by the site's function, not by the statement around it.
    site_depth: usize,
    /// The branches and the trace sites the statement of the `analog` block being walked writes.
    written: StatementWrites,
    /// The step of each `bound_step` site, grown as sites are met.
    caps: Vec<Sources>,
    /// What each trace site writes, by site.
    traces: Vec<Sources>,
    /// What the statements of the `analog` block that hold a `panic` read.
    faults: Sources,
    /// The condition of each `if` whose arms are being walked, by the `if`'s expression id.
    held: HashMap<ExpressionId, SourceValue>,
    /// The conditions of the arms enclosing the statement being walked, outermost first: what a
    /// nested contribution reads beyond its own addends (analog-structure, mechanism 1).
    enclosing: Vec<SourceValue>,
    /// The loops being walked, innermost last.
    frames: Vec<DependencyLoopFrame>,
    /// The closures whose bodies are being walked, innermost last: a `return` inside one joins the closure's value.
    closures: Vec<ClosureExitFrame>,
    /// The functions a recursive call met while their own body was being walked: each is walked
    /// again until its result holds still.
    recursing: HashSet<FunctionId>,
    /// The result of each function in `recursing` so far (absent until the first walk ends).
    approximate: HashMap<FunctionId, SourceValue>,
}

impl<'a> DependencyWalk<'a> {
    /// The current owner's scope.
    fn scope(&mut self) -> &mut WalkScope {
        match self.scopes.last_mut() {
            Some(scope) => scope,
            None => panic!("the dependency walk has no scope"),
        }
    }

    /// The value on top of the value stack.
    fn pop(&mut self) -> SourceValue {
        match self.values.pop() {
            Some(value) => value,
            None => panic!("the dependency walk lost a value"),
        }
    }

    /// The last `n` values, in evaluation order.
    fn pop_count(&mut self, n: usize) -> Vec<SourceValue> {
        let at = self.values.len().saturating_sub(n);
        self.values.split_off(at)
    }

    /// Panics naming the owner and the origin of `id`: a form the walk cannot give a meaning to.
    fn refuse(&self, id: ExpressionId, what: &str) -> ! {
        let o = &self.ir.expressions[id.index()].origin;
        let owner = self.scopes.last().map_or("<no owner>", |s| s.owner.as_str());
        panic!("{owner}: {what} at {}:{}:{} (run Ir::check first)", o.file, o.line, o.column)
    }

    /// Runs the walk from `root` to its end.
    fn run(&mut self, root: Task) {
        let mut stack = vec![root];
        let mut next = Vec::new();
        while let Some(task) = stack.pop() {
            match task {
                Task::Expression(id) => self.expression(id, &mut next),
                Task::Finish(id) => self.finish(id, &mut next),
                Task::Statement(id) => self.statement(id, &mut next),
                Task::BlockStart => self.scope().bound.push(Sources::default()),
                Task::BlockEnd { valued } => self.end_block(valued),
                Task::Bind(local, at) => self.bind_value(local, at),
                Task::Discard => {
                    let value = self.pop();
                    self.evaluate(&value.sources);
                }
                Task::Hold(at) => self.hold(at),
                Task::Enter(at) => match self.held.get(&at).cloned() {
                    Some(condition) => self.enclosing.push(condition),
                    None => self.refuse(at, "an arm of an `if` entered before its condition"),
                },
                Task::Leave => {
                    self.enclosing.pop();
                }
                Task::Addend { branch, operator, at } => self.contribute(branch, operator, at),
                Task::Trace(site) => self.trace(site),
                Task::Cap(site) => self.grow_cap(site),
                Task::BindParams(id) => self.bind_closure_parameters(id),
                Task::BindEnvironment { at, arm } => self.bind_arm_environment(at, arm),
                Task::CloseArm => {
                    let body = self.pop();
                    let value = self.close_closure(body);
                    self.values.push(value);
                }
                Task::Restore(outside) => self.restore(outside),
                Task::Return { at, function, arguments: args } => self.leave_call(at, function, args, &mut next),
                Task::Assign { local, operator: op, at, indices } => self.assign(local, op, at, indices),
                Task::LoopBounds(id) => self.loop_bounds(id),
                Task::LoopCondition(id) => self.loop_condition(id),
                Task::LoopPass { id, before } => self.loop_pass(id, before, &mut next),
                Task::Escape { at, valued } => self.escape(at, valued),
                Task::Yield { at, valued } => self.yield_value(at, valued),
            }
            // `next` holds the follow-up tasks in evaluation order.
            stack.extend(next.drain(..).rev());
        }
    }

    /// A `let` has evaluated its init (on the stack): `local` is bound to it, and the block being walked reads what it reads.
    fn bind_value(&mut self, local: u32, at: ExpressionId) {
        let value = self.pop();
        self.evaluate(&value.sources);
        if let Some(bound) = self.scope().bound.last_mut() {
            bound.join(&value.sources);
        }
        self.bind(local, value, at);
    }

    /// The condition of the `if` `at` is on the value stack: it is kept for its arms.
    fn hold(&mut self, at: ExpressionId) {
        let condition = self.values.last().cloned();
        match condition {
            Some(condition) => {
                self.evaluate(&condition.sources);
                self.held.insert(at, condition);
            }
            None => self.refuse(at, "an `if` lost its condition"),
        }
    }

    /// A field of the trace site `site` (its value on the stack) joins what the site writes.
    fn trace(&mut self, site: u32) {
        self.written.traced.insert(site);
        let value = self.pop();
        if let Some(slot) = self.traces.get_mut(site as usize) {
            slot.join(&value.sources);
        }
    }

    /// `sources` are read by a value the statement of the `analog` block being walked computes.
    fn evaluate(&mut self, sources: &Sources) {
        if self.site_depth > 0 {
            return;
        }
        if let Some(evaluated) = &mut self.evaluated {
            evaluated.join(sources);
        }
    }

    /// A block ends: its value reads what its `let`s read, and so does the block around it.
    fn end_block(&mut self, valued: bool) {
        let Some(bound) = self.scope().bound.pop() else { return };
        if let Some(outer) = self.scope().bound.last_mut() {
            outer.join(&bound);
        }
        if valued {
            if let Some(value) = self.values.last_mut() {
                value.sources.join(&bound);
            }
        }
    }

    /// Binds `local` to `value` in the current scope; a rebinding to a different value clears the memo.
    fn bind(&mut self, local: u32, value: SourceValue, at: ExpressionId) {
        let scope = self.scope();
        match scope.locals.get_mut(local as usize) {
            Some(slot) => {
                if slot.as_ref().is_some_and(|old| *old != value) {
                    scope.memo.clear();
                }
                *slot = Some(value);
            }
            None => self.refuse(at, &format!("local {local} out of range")),
        }
    }

    /// `value` is the value of `id`: memoized in the current scope and pushed; while a reaction is
    /// walked, its sources are among the reaction's reads.
    fn done(&mut self, id: ExpressionId, value: SourceValue) {
        if let Some(reads) = &mut self.reads {
            reads.join(&value.sources);
        }
        // A form that assigns is walked on every visit: a memoized value would hide its effect.
        if !DependencyWalk::assigns(&self.ir.expressions[id.index()].kind) {
            self.scope().memo.insert(id, value.clone());
        }
        self.values.push(value);
    }

    /// An addend's value (on the stack) is contributed to `branch`: under a condition it also reads
    /// what the condition reads, and a condition that is not `Constant` in the potentials makes the
    /// sum piecewise, so no longer affine (a switch branch).
    fn contribute(&mut self, branch: u32, operator: Operator, at: ExpressionId) {
        let mut value = self.pop();
        let b = branch as usize;
        if b >= self.flow.len() {
            self.refuse(at, &format!("contribution to branch {branch}, out of range"));
        }
        for condition in &self.enclosing {
            value.sources.join(&condition.sources);
            if condition.class != Class::Constant {
                value.class = Class::Nonlinear;
            }
        }
        match operator {
            Operator::Direct => {
                self.flow[b].join(&value.sources);
                if value.class == Class::Nonlinear {
                    self.affine[b] = false;
                }
            }
            Operator::Ddt => self.charge[b].join(&value.sources),
        }
        self.note_contribution(branch, operator);
    }

    /// The step of a `bound_step` site (its value on the stack) joins the site's sources.
    fn grow_cap(&mut self, site: u32) {
        let value = self.pop();
        if self.caps.len() <= site as usize {
            self.caps.resize(site as usize + 1, Sources::default());
        }
        self.caps[site as usize].join(&value.sources);
    }

    /// An arm of the dispatch `at` begins: each local of its environment holds a field of the dispatched value, which reads what
    /// that value reads; its `return`s are the arm's own, as a closure's are.
    fn bind_arm_environment(&mut self, at: ExpressionId, arm: usize) {
        let Some(held) = self.held.get(&at).cloned() else {
            self.refuse(at, "an arm of a dispatch entered before its value");
        };
        self.open_closure();
        if let Expression::Dispatch { arms, .. } = &self.ir.expressions[at.index()].kind {
            for &local in arms.get(arm).map_or(&[][..], |arm| arm.environment.as_slice()) {
                self.bind(local, SourceValue::of(held.sources.clone(), Class::Nonlinear), at);
            }
        }
    }

    /// A closure's parameters are supplied at run time (the limiter's `new` and `old`): they carry
    /// no static source and are an iterate of a potential.
    fn bind_closure_parameters(&mut self, id: ExpressionId) {
        if let Expression::Closure { params, .. } = &self.ir.expressions[id.index()].kind {
            for &p in params {
                self.bind(p, SourceValue::of(Sources::default(), Class::Affine), id);
            }
        }
    }
}

//! The dependency walk over mutation, loops, exits and recursion: the methods of [`DependencyWalk`] that give an assignment, a loop, a `break`, a `return`
//! and a recursive call their abstract value.
//! The lattice stays finite, so every fixed point here ends:
//! - an **assignment** joins the assigned value (and the conditions it sits under) into the
//!   local's, so a local only grows;
//! - a **loop** body is walked again from the locals the last pass left until no local changes,
//!   so a read late in the body sees an assignment made later in it on the next iteration; the
//!   bounds of a range, the condition of a `while` and the conditions a `break` or `continue`
//!   sits under then reach every local the loop assigned and every branch it contributes to, since
//!   they decide how often it ran: when one reads a potential, each of them is no longer affine
//!   (a `break` under `v(a) > 1` makes what follows it a switch, as an `if` around it would);
//! - a **recursive call** reads the function's result so far, and the walk of the function that
//!   began the recursion repeats until that result holds still (§3 rule 12).

use std::collections::BTreeSet;

use super::{Class, Task, SourceValue, DependencyWalk};
use crate::ids::{ExpressionId, FunctionId};
use crate::model::{BinaryOp, Expression, Operator};

/// One closure whose body is being walked: its `return`s are its own exits (§1.5.15), and what they carry joins its value.
pub(super) struct ClosureExitFrame {
    /// The depth of the walk's `scopes` the closure sits at: a `return` walked at another depth leaves a function the closure calls.
    depth: usize,
    /// How many of the walk's `enclosing` conditions held when the closure began: a `return` reads only the conditions inside it.
    outer_conditions: usize,
    /// The join of what the closure's `return`s carry.
    returned: Option<SourceValue>,
}

/// One loop being walked: what decides its trip count and which locals its body assigns.
pub(super) struct DependencyLoopFrame {
    /// The loop expression this frame walks.
    id: ExpressionId,
    /// The depth of the walk's `scopes` the loop sits at: an assignment names a local of this owner
    /// only when it is walked at the same depth.
    depth: usize,
    /// How many of the walk's `enclosing` conditions held when the loop began: an exit reads only
    /// the conditions it sits under inside the loop.
    outer_conditions: usize,
    /// Whether the bounds of its range or its condition are being walked: an exit there leaves the loop around it.
    at_its_head: bool,
    /// What decides how many times the body runs, and so whether the code after an exit runs: the
    /// bounds of a range, the condition of a `while`, and the conditions a `break` or a `continue`
    /// sits under. Its class is not `Constant` when one of them reads a potential.
    exits: SourceValue,
    /// The join of the values the loop's `break`s carry.
    broken: Option<SourceValue>,
    /// The value of a range's variable: its bounds joined.
    variable: SourceValue,
    /// The locals of the loop's owner that the body assigns.
    assigned: BTreeSet<u32>,
    /// The branches the body contributes to, with the operator of each addend.
    contributed: BTreeSet<(u32, bool)>,
}

impl DependencyLoopFrame {
    /// The frame of loop `id`, entered at scope depth `depth` under `outer_conditions` conditions.
    fn new(id: ExpressionId, depth: usize, outer_conditions: usize) -> Self {
        DependencyLoopFrame { id, depth, outer_conditions, at_its_head: false, exits: SourceValue::constant(), broken: None, variable: SourceValue::constant(), assigned: BTreeSet::new(), contributed: BTreeSet::new() }
    }
}

impl<'a> DependencyWalk<'a> {
    /// Whether a form's walk assigns a local, directly or in a part: its value is not memoized,
    /// since a memoized value would hide the assignment on the next visit.
    pub(super) fn assigns(kind: &Expression) -> bool {
        match kind {
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::If { .. } => true,
            Expression::Block { statements, .. } => !statements.is_empty(),
            _ => false,
        }
    }

    /// A block, a loop pass or a closure ends: the locals it bound (`outside` holds none of them)
    /// go out of scope, while a local bound before it keeps what the code assigned to it.
    pub(super) fn restore(&mut self, outside: Vec<Option<SourceValue>>) {
        let scope = self.scope();
        let kept: Vec<Option<SourceValue>> = scope.locals.iter().zip(outside).map(|(now, before)| before.and(now.clone())).collect();
        if scope.locals != kept {
            scope.memo.clear();
            scope.locals = kept;
        }
    }

    /// `local = value` or `local op= value` at `at`, the value on the stack: the local's value
    /// joins the assigned one, and the conditions the assignment sits under inside this owner.
    /// A place with projections (`s.f`, `a[i]`) writes part of the local: the old value stays joined
    /// in, and what the index expressions (`indices` of them, above the value on the stack, or under it for an `op=`) read
    /// joins the assigned value, for they choose which part changes.
    pub(super) fn assign(&mut self, local: u32, op: Option<BinaryOp>, at: ExpressionId, indices: usize) {
        // the operands stand on the stack in the order they are evaluated ([`Statement::operands`])
        let (chosen, mut assigned) = if op.is_some() {
            let assigned = self.pop();
            (self.pop_count(indices), assigned)
        } else {
            let chosen = self.pop_count(indices);
            (chosen, self.pop())
        };
        for index in &chosen {
            assigned.sources.join(&index.sources);
            if index.class != Class::Constant {
                assigned.class = Class::Nonlinear;
            }
        }
        let old = match self.scope().locals.get(local as usize) {
            Some(Some(value)) => value.clone(),
            Some(None) => self.refuse(at, &format!("local {local} assigned before its `let`")),
            None => self.refuse(at, &format!("local {local} out of range")),
        };
        self.evaluate(&assigned.sources);
        // the statement that writes the local is run with those that wrote it before (§1.5.12), so the function that runs
        // it reads what they read, whether `op=` reads the old value or the assignment replaces it
        self.evaluate(&old.sources);
        let mut value = match op {
            None => assigned,
            Some(op) => DependencyWalk::binary(op, old.clone(), assigned),
        };
        value.join(&old);
        let from = self.scope().enclosed_from;
        let conditions = self.enclosing.get(from..).unwrap_or_default().to_vec();
        value.under(&conditions);
        let depth = self.scopes.len();
        for frame in self.frames.iter_mut().filter(|frame| frame.depth == depth) {
            frame.assigned.insert(local);
        }
        self.bind(local, value, at);
    }

    /// The loop `id` begins: its frame opens, a range's bounds are walked, then the first pass.
    pub(super) fn begin_loop(&mut self, id: ExpressionId, next: &mut Vec<Task>) {
        self.frames.push(DependencyLoopFrame::new(id, self.scopes.len(), self.enclosing.len()));
        if let Expression::ForRange { low, high, .. } = &self.ir.expressions[id.index()].kind {
            next.extend([Task::Expression(*low), Task::Expression(*high), Task::LoopBounds(id)]);
            self.frame(id).at_its_head = true;
        }
        next.push(Task::LoopPass { id, before: None });
    }

    /// The frame of loop `id`; it is open while the loop's body is walked.
    fn frame(&mut self, id: ExpressionId) -> &mut DependencyLoopFrame {
        match self.frames.iter().rposition(|frame| frame.id == id) {
            Some(position) => &mut self.frames[position],
            None => self.refuse(id, "a loop walked without its frame"),
        }
    }

    /// The bounds of the range of loop `id` are on the stack: they decide the trip count and are
    /// the value of its variable.
    pub(super) fn loop_bounds(&mut self, id: ExpressionId) {
        let high = self.pop();
        let low = self.pop();
        let variable = SourceValue::nonlinear([&low, &high]);
        self.evaluate(&variable.sources);
        let frame = self.frame(id);
        frame.at_its_head = false;
        frame.exits.join(&variable);
        frame.variable = variable;
    }

    /// The condition of the `while` `id` is on the stack: it decides the trip count.
    pub(super) fn loop_condition(&mut self, id: ExpressionId) {
        let condition = self.pop();
        self.evaluate(&condition.sources);
        let frame = self.frame(id);
        frame.at_its_head = false;
        frame.exits.join(&condition);
    }

    /// A pass over the body of `id` ended with the locals `before` held at its start (`None`
    /// before the first): walk the body again while a local changed, else the loop is over.
    pub(super) fn loop_pass(&mut self, id: ExpressionId, before: Option<Vec<Option<SourceValue>>>, next: &mut Vec<Task>) {
        match before {
            Some(before) if self.scope().locals == before => self.end_loop(id),
            _ => self.start_pass(id, next),
        }
    }

    /// Schedules one more pass over the body of `id`, from the locals as they stand.
    fn start_pass(&mut self, id: ExpressionId, next: &mut Vec<Task>) {
        let before = self.scope().locals.clone();
        // A value memoized in the last pass read the locals as that pass left them.
        self.scope().memo.clear();
        let ir = self.ir;
        let kind = &ir.expressions[id.index()].kind;
        match kind {
            Expression::ForRange { local, .. } => {
                let variable = self.frame(id).variable.clone();
                self.bind(*local, variable, id);
            }
            Expression::While { condition: cond, .. } => {
                next.extend([Task::Expression(*cond), Task::LoopCondition(id)]);
                self.frame(id).at_its_head = true;
            }
            _ => {}
        }
        next.extend(kind.statements().iter().map(|&statement| Task::Statement(statement)));
        next.extend([Task::Restore(before.clone()), Task::LoopPass { id, before: Some(before) }]);
    }

    /// No local changed in the last pass: the frame closes. What decided the trip count reaches
    /// every local the body assigned, every branch it contributed to and the loop's own value,
    /// which also joins its `break`s: each is read under the exits, as under an `if`.
    fn end_loop(&mut self, id: ExpressionId) {
        let frame = match self.frames.pop() {
            Some(frame) if frame.id == id => frame,
            _ => self.refuse(id, "a loop closed out of order"),
        };
        let exits = [frame.exits];
        for &local in &frame.assigned {
            // A local the body bound itself went out of scope with the pass: nothing outside reads it.
            let Some(Some(mut value)) = self.scope().locals.get(local as usize).cloned() else { continue };
            value.under(&exits);
            self.bind(local, value, id);
        }
        for &(branch, direct) in &frame.contributed {
            self.contribute_under(branch, direct, &exits[0]);
        }
        let mut value = frame.broken.unwrap_or_else(SourceValue::constant);
        value.under(&exits);
        self.done(id, value);
    }

    /// A contribution to `branch` (`direct`, or under `ddt`) sat in a loop body whose trip count
    /// `exits` decide: the branch reads what they read, and a direct sum is no longer affine when
    /// they read a potential.
    fn contribute_under(&mut self, branch: u32, direct: bool, exits: &SourceValue) {
        let b = branch as usize;
        if direct {
            self.flow[b].join(&exits.sources);
            if exits.class != Class::Constant {
                self.affine[b] = false;
            }
        } else {
            self.charge[b].join(&exits.sources);
        }
    }

    /// A contribution to `branch` with `operator` was walked: every open loop of this owner records
    /// it, an outer loop too, since it runs the contribution as often as its inner loops do.
    pub(super) fn note_contribution(&mut self, branch: u32, operator: Operator) {
        let depth = self.scopes.len();
        let direct = matches!(operator, Operator::Direct);
        self.written.contributed.insert((branch, direct));
        for frame in self.frames.iter_mut().filter(|frame| frame.depth == depth) {
            frame.contributed.insert((branch, direct));
        }
    }

    /// A `break` or `continue` at `at` (its value on the stack when `valued`) leaves the innermost
    /// loop of this owner: the conditions it sits under decide the trip count, and a value joins
    /// the loop's. The expression itself yields nothing (it never completes).
    pub(super) fn escape(&mut self, at: ExpressionId, valued: bool) {
        let value = valued.then(|| self.pop());
        let depth = self.scopes.len();
        let Some(position) = self.frames.iter().rposition(|frame| frame.depth == depth && !frame.at_its_head) else {
            self.refuse(at, "a `break` or `continue` outside a loop");
        };
        let from = self.frames[position].outer_conditions;
        let conditions: Vec<SourceValue> = self.enclosing.get(from..).unwrap_or_default().to_vec();
        let frame = &mut self.frames[position];
        for condition in &conditions {
            frame.exits.join(condition);
        }
        if let Some(value) = value {
            match &mut frame.broken {
                Some(broken) => broken.join(&value),
                None => frame.broken = Some(value),
            }
        }
        self.values.push(SourceValue::constant());
    }

    /// A `return` at `at` (its value on the stack when `valued`) joins the function's result,
    /// read under the conditions it sits under inside the function.
    pub(super) fn yield_value(&mut self, at: ExpressionId, valued: bool) {
        let mut value = if valued { self.pop() } else { SourceValue::constant() };
        // a `return` inside a closure leaves the closure: it joins the closure's value, read under the conditions inside it
        let depth = self.scopes.len();
        if let Some(frame) = self.closures.last_mut().filter(|frame| frame.depth == depth) {
            value.under(self.enclosing.get(frame.outer_conditions..).unwrap_or_default());
            match &mut frame.returned {
                Some(returned) => returned.join(&value),
                None => frame.returned = Some(value),
            }
            self.values.push(SourceValue::constant());
            return;
        }
        let from = self.scope().enclosed_from;
        let conditions = self.enclosing.get(from..).unwrap_or_default().to_vec();
        value.under(&conditions);
        if self.scope().in_body {
            self.refuse(at, "`return` outside a function");
        }
        let scope = self.scope();
        match &mut scope.returned {
            Some(returned) => returned.join(&value),
            None => scope.returned = Some(value),
        }
        self.values.push(SourceValue::constant());
    }

    /// A closure's body begins: its `return`s join its value until `close_closure`.
    pub(super) fn open_closure(&mut self) {
        let frame = ClosureExitFrame { depth: self.scopes.len(), outer_conditions: self.enclosing.len(), returned: None };
        self.closures.push(frame);
    }

    /// The closure whose body was walked last ends: `body`, its body's value, joined with what its `return`s carried.
    pub(super) fn close_closure(&mut self, mut body: SourceValue) -> SourceValue {
        if let Some(returned) = self.closures.pop().and_then(|frame| frame.returned) {
            body.join(&returned);
        }
        body
    }

    /// The walk of `function`'s body, called at `at` with `args`, ended (its value on the stack):
    /// the result is that value joined with what its `return`s carried. A recursion inside it read
    /// an approximation, so while the result still grows the body is walked again; a result that
    /// holds still is final (§3 rule 12: the lattice is finite and the join monotone).
    pub(super) fn leave_call(&mut self, at: ExpressionId, function: FunctionId, args: Vec<SourceValue>, next: &mut Vec<Task>) {
        let mut result = self.pop();
        if let Some(returned) = self.scopes.pop().and_then(|scope| scope.returned) {
            result.join(&returned);
        }
        self.calls.pop();
        if self.recursing.contains(&function) {
            let known = self.approximate.get(&function).cloned().unwrap_or_else(SourceValue::constant);
            let mut grown = known.clone();
            grown.join(&result);
            if grown != known {
                self.approximate.insert(function, grown);
                self.start_call(at, function, args, next);
                return;
            }
            self.recursing.remove(&function);
            self.approximate.remove(&function);
            result = grown;
        }
        self.called(at, &args, &result);
        // A result read while an approximation was in use may be too small: it is not kept.
        if self.recursing.is_empty() {
            self.returns.insert((function, args), result);
        }
    }
}

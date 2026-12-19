//! The code pass of the type check: every root of code in the IR (a param's `where`, a placement's
//! param value, the `analog` block, a drive, an event, a guarded `limit`, a primitive's value input, a
//! reaction, a function body) is walked once, with the owner that bounds it, and the functions the
//! `analog` blocks reach are checked for recursion.

use std::collections::BTreeSet;

use super::walk::{CodeWalk, Owner, WalkPosition, WalkStep};
use super::{ClassCheck, TypeCheck};
use crate::ids::{ExpressionId, FunctionId};
use crate::model::{BodyData, CarrierRole, ChildValue, ConvolutionSite, EventSource, Expression, Local, ObservableScope, Projection, ValueType};

impl TypeCheck<'_> {
    /// Walks the code of every body, then of every function, then checks the recursion `analog`
    /// reaches.
    pub(super) fn code(&mut self) {
        let ir = self.reader.ir;
        // The functions the `analog` blocks call, directly.
        let mut analog_calls: BTreeSet<FunctionId> = BTreeSet::new();
        for body in &ir.bodies {
            self.body_code(body, &mut analog_calls);
        }
        let mut graph: Vec<BTreeSet<FunctionId>> = Vec::new();
        for function in &ir.functions {
            let mut walk = CodeWalk::new(Owner::of_function(function), function.params.len());
            self.require_type(&walk, function.body, &function.return_type);
            self.walk_from(&mut walk, WalkStep::Expression(function.body, WalkPosition::top()));
            graph.push(walk.calls);
        }
        self.recursion(&graph, &analog_calls);
    }

    /// The code of one body, position by position; the functions its `analog` block calls join
    /// `analog_calls`.
    fn body_code(&mut self, body: &BodyData, analog_calls: &mut BTreeSet<FunctionId>) {
        let ir = self.reader.ir;
        for param in &body.params {
            let Some(check) = param.check else { continue };
            let mut walk = CodeWalk::new(Owner::of_body(ir, body, false, format!("body {} param {}", body.name, param.name)), 0);
            self.require_type(&walk, check, &ValueType::Bool);
            self.walk_from(&mut walk, WalkStep::Expression(check, WalkPosition::top()));
        }
        self.child_param_values(body);
        if let Some(analog) = &body.analog {
            let mut walk = CodeWalk::new(Owner::of_body(ir, body, true, format!("body {}", body.name)), 0);
            for &statement in analog {
                self.walk_from(&mut walk, WalkStep::Statement(statement, WalkPosition::top(), true));
            }
            self.site_claims(&walk);
            analog_calls.extend(walk.calls);
        }
        self.observables(body);
        self.drives(body);
        self.events(body);
        self.primitive_inputs(body);
        for (k, reaction) in body.reactions.iter().enumerate() {
            let mut owner = Owner::of_body(ir, body, false, format!("body {} reaction {k}", body.name));
            owner.locals = reaction.locals.iter().map(|l| l.value_type.clone()).collect();
            owner.mutable = reaction.locals.iter().map(|l| l.mutable).collect();
            owner.reaction = true;
            let mut walk = CodeWalk::new(owner, 0);
            for &statement in &reaction.statements {
                self.walk_from(&mut walk, WalkStep::Statement(statement, WalkPosition::top(), false));
            }
        }
    }

    /// The observables of a body: the expression of each is well formed where the host reads it (at the accepted
    /// solution), has a type a `Repr` can hold, and an `analog` one reads one local of the body.
    /// One walk serves every observable of a kind (an `analog` one, one of the body), so an expression two observables share
    /// is checked once.
    fn observables(&mut self, body: &BodyData) {
        let ir = self.reader.ir;
        let mut walks: [Option<CodeWalk>; 2] = [None, None];
        for observable in &body.observables {
            let item = format!("body {} observable {}", body.name, observable.name);
            let Some(data) = ir.expressions.get(observable.expression.index()) else { continue };
            let analog = observable.scope == ObservableScope::Analog;
            let reads_locals = analog && body.analog.is_some();
            let walk = walks[usize::from(reads_locals)].get_or_insert_with(|| {
                let mut owner = Owner::of_body(ir, body, reads_locals, item.clone());
                owner.value_input = true;
                CodeWalk::new(owner, body.locals.len())
            });
            walk.owner.item = item.clone();
            if analog && !self.reads_locals_only(&data.kind) {
                self.findings.report(item.clone(), observable.origin.clone(), "an `analog` observable reads a local of the body, or the pair of locals an `Option` is held by".to_string());
            }
            if matches!(data.value_type, ValueType::Unit | ValueType::Fn(..)) {
                self.findings.report(item, observable.origin.clone(), format!("a value of type {} has no `Repr`", data.value_type));
            }
            self.walk_from(walk, WalkStep::Expression(observable.expression, WalkPosition::top()));
        }
    }

    /// Whether `kind` is one local, or the `OptionPack` of two locals (the flag and the payload an `Option` `let` is held by).
    fn reads_locals_only(&self, kind: &Expression) -> bool {
        let is_local = |id: &crate::ids::ExpressionId| self.reader.ir.expressions.get(id.index()).is_some_and(|data| matches!(data.kind, Expression::Local(_)));
        match kind {
            Expression::Local(_) => true,
            Expression::OptionPack { is, value } => is_local(is) && is_local(value),
            _ => false,
        }
    }

    /// The param values a body gives its children: each has the param's type and reads only the
    /// parent's params.
    fn child_param_values(&mut self, body: &BodyData) {
        let ir = self.reader.ir;
        for (ci, list) in body.child_params.iter().enumerate() {
            let Some(child) = body.children.get(ci) else { continue };
            let callee = ir.bodies.get(child.body.index());
            for (p, value) in list {
                let ChildValue::Expression(e) = value else { continue };
                let Some(param) = callee.and_then(|b| b.params.get(*p as usize)) else { continue };
                let item = format!("body {} child {} param {}", body.name, child.name, param.name);
                let mut walk = CodeWalk::new(Owner::of_body(ir, body, false, item.clone()), 0);
                self.require_type(&walk, *e, &param.value_type);
                self.walk_from(&mut walk, WalkStep::Expression(*e, WalkPosition::top()));
                ClassCheck { reader: self.reader, findings: &mut *self.findings }.parent_reads(&item, *e);
            }
        }
    }

    /// The drives of a body: the value has the type the target writes, the delay is an `f64`.
    fn drives(&mut self, body: &BodyData) {
        let ir = self.reader.ir;
        for drive in &body.drives {
            let name = body.carriers.get(drive.carrier as usize).map_or("<bad carrier>", |c| c.name.as_str());
            let mut walk = CodeWalk::new(Owner::of_body(ir, body, false, format!("body {} drive {name}", body.name)), 0);
            if let Some(c) = body.carriers.get(drive.carrier as usize) {
                let held = match &c.role {
                    CarrierRole::Resolved { driven, .. } => driven.as_ref(),
                    _ => Some(&c.value_type),
                };
                match held {
                    // a resolved carrier the body does not drive has no driven type: a drive of it is one the body does not hold
                    None => self.findings.report(walk.owner.item.clone(), drive.origin.clone(), format!("drive of resolved carrier {name}, which the body does not drive (no driven type)")),
                    Some(held) => {
                        if let Some(written) = self.drive_type(&walk, &drive.origin, drive.carrier, held, drive.element, &drive.path) {
                            self.carried(&walk, drive.value, &written, "the value of a drive");
                        }
                    }
                }
            }
            for step in &drive.path {
                if let Projection::Index(index) = step {
                    self.walk_from(&mut walk, WalkStep::Expression(*index, WalkPosition::top()));
                }
            }
            self.walk_from(&mut walk, WalkStep::Expression(drive.value, WalkPosition::top()));
            if let Some(after) = drive.after {
                self.carried(&walk, after, &ValueType::F64, "the delay of a drive");
                self.walk_from(&mut walk, WalkStep::Expression(after, WalkPosition::top()));
            }
        }
    }

    /// The events of a body: the expressions of its source, and its guard, a `bool`.
    fn events(&mut self, body: &BodyData) {
        let ir = self.reader.ir;
        for (k, event) in body.events.iter().enumerate() {
            let mut guarded = Owner::of_body(ir, body, false, format!("body {} event {k}", body.name));
            guarded.event = Some(k as u32);
            let mut walk = CodeWalk::new(guarded, 0);
            match event.source {
                EventSource::Cross { expression: e, ttol, etol } => {
                    for id in [e].into_iter().chain(ttol).chain(etol) {
                        self.walk_from(&mut walk, WalkStep::Expression(id, WalkPosition::top()));
                    }
                }
                EventSource::At(e) => self.walk_from(&mut walk, WalkStep::Expression(e, WalkPosition::top())),
                EventSource::ElementChanged { carrier, element } => {
                    self.element_event(&format!("body {} event {k}", body.name), &event.origin, body, carrier, element)
                }
                EventSource::Changed(_) | EventSource::ParamChanged(_) | EventSource::Settle => {}
            }
            if let Some(guard) = event.guard {
                self.carried(&walk, guard, &ValueType::Bool, "the guard of an event");
                self.walk_from(&mut walk, WalkStep::Expression(guard, WalkPosition::top()));
            }
        }
    }

    /// What the primitives of a body evaluate on their own: a `limit`'s `enabled` (a `bool`), a
    /// derivative's state and `abstol`, a delay's input, time and maximum, a noise density (`f64`s).
    fn primitive_inputs(&mut self, body: &BodyData) {
        let ir = self.reader.ir;
        for (k, site) in body.limits.iter().enumerate() {
            let Some(enabled) = site.enabled else { continue };
            let mut walk = CodeWalk::new(Owner::of_body(ir, body, false, format!("body {} limit {k}", body.name)), 0);
            self.require_type(&walk, enabled, &ValueType::Bool);
            self.walk_from(&mut walk, WalkStep::Expression(enabled, WalkPosition::top()));
        }
        for (k, site) in body.derivatives.iter().enumerate() {
            let roots: Vec<ExpressionId> = [site.state].into_iter().chain(site.abstol).collect();
            self.value_input(body, format!("body {} derivative {k}", body.name), &roots);
        }
        for (k, site) in body.delays.iter().enumerate() {
            let roots: Vec<ExpressionId> = [site.input, site.time].into_iter().chain(site.maximum).collect();
            self.value_input_over(body, format!("body {} delay {k}", body.name), &roots, &site.locals);
        }
        for (k, site) in body.last_accepted.iter().enumerate() {
            self.value_input(body, format!("body {} last_accepted {k}", body.name), &[site.input]);
        }
        for (k, source) in body.noise_sources.iter().enumerate() {
            self.value_input(body, format!("body {} noise source {k}", body.name), &[source.density]);
        }
        for (k, site) in body.convolutions.iter().enumerate() {
            let roots: Vec<ExpressionId> = [site.input, site.steady].into_iter().chain(site.relative_tolerance).chain(site.absolute_tolerance).collect();
            let item = format!("body {} convolution {k}", body.name);
            self.value_input_over(body, item.clone(), &roots, &site.locals);
            self.kernel_closures(body, item, site);
        }
    }

    /// The two closures of convolution site `site` of `body`, named `item`: walked as one owner's code over the
    /// site's own locals, with no type of their own required here (their call sites in the backends give the lag
    /// and the frequency).
    fn kernel_closures(&mut self, body: &BodyData, item: String, site: &ConvolutionSite) {
        let mut owner = Owner { value_input: true, ..Owner::of_body(self.reader.ir, body, false, item) };
        owner.locals = site.locals.iter().map(|l| l.value_type.clone()).collect();
        owner.mutable = site.locals.iter().map(|l| l.mutable).collect();
        let mut walk = CodeWalk::new(owner, 0);
        for root in [site.second_integral, site.response] {
            self.walk_from(&mut walk, WalkStep::Expression(root, WalkPosition::top()));
        }
    }

    /// The `f64` values of one primitive of `body`, named `item`, walked as one owner's code that
    /// may read an `ac_stim` site.
    fn value_input(&mut self, body: &BodyData, item: String, roots: &[ExpressionId]) {
        let owner = Owner { value_input: true, ..Owner::of_body(self.reader.ir, body, false, item) };
        self.walk_value_roots(owner, roots);
    }

    /// As `value_input`, over the site's own table of `locals` in place of the body's.
    fn value_input_over(&mut self, body: &BodyData, item: String, roots: &[ExpressionId], locals: &[Local]) {
        let mut owner = Owner { value_input: true, ..Owner::of_body(self.reader.ir, body, false, item) };
        owner.locals = locals.iter().map(|l| l.value_type.clone()).collect();
        owner.mutable = locals.iter().map(|l| l.mutable).collect();
        self.walk_value_roots(owner, roots);
    }

    /// The `f64` roots walked as one owner's code.
    fn walk_value_roots(&mut self, owner: Owner, roots: &[ExpressionId]) {
        let mut walk = CodeWalk::new(owner, 0);
        for &root in roots {
            self.require_type(&walk, root, &ValueType::F64);
            self.walk_from(&mut walk, WalkStep::Expression(root, WalkPosition::top()));
        }
    }

    /// Every function that reaches itself through calls and is reached from an `analog` body
    /// (`analog_calls`, the functions that code calls, directly). Recursion elsewhere is allowed
    /// (§3 rule 12): the elaborator unrolls the recursion `analog` reaches, since a solve needs
    /// a bounded contribution.
    fn recursion(&mut self, graph: &[BTreeSet<FunctionId>], analog_calls: &BTreeSet<FunctionId>) {
        let reaches = |from: Vec<usize>| -> BTreeSet<usize> {
            let mut seen: BTreeSet<usize> = BTreeSet::new();
            let mut stack = from;
            while let Some(f) = stack.pop() {
                if f < graph.len() && seen.insert(f) {
                    stack.extend(graph[f].iter().map(|g| g.index()));
                }
            }
            seen
        };
        let from_analog = reaches(analog_calls.iter().map(|f| f.index()).collect());
        for (i, function) in self.reader.ir.functions.iter().enumerate() {
            let recursive = reaches(graph[i].iter().map(|f| f.index()).collect()).contains(&i);
            if recursive && from_analog.contains(&i) {
                self.findings.report(
                    format!("function {}", function.name),
                    function.origin.clone(),
                    format!("function {} calls itself, directly or through other functions, and `analog` reaches it (§3 rule 12)", function.name),
                );
            }
        }
    }

    /// Each `limit` and `ac_stim` site of the walked `analog` block is one expression: any number of parents read
    /// the one node, but two distinct nodes of one site are ill-formed (the transpiler prints one value per site).
    fn site_claims(&mut self, walk: &CodeWalk) {
        for (kind, users) in [("limit", &walk.limit_users), ("ac_stim", &walk.stimulus_users)] {
            for (i, set) in users.iter().enumerate() {
                if set.len() > 1 {
                    self.findings.report(walk.owner.item.clone(), walk.owner.origin.clone(), format!("{kind} site {i} is claimed by {} distinct expressions, one is allowed", set.len()));
                }
            }
        }
    }

    /// Runs the walk from `root` to its end.
    pub(super) fn walk_from(&mut self, walk: &mut CodeWalk, root: WalkStep) {
        let mut stack = vec![root];
        while let Some(step) = stack.pop() {
            match step {
                WalkStep::Exit(id) => {
                    walk.on_stack.remove(&id);
                }
                WalkStep::Bind(local) => {
                    if let Some(slot) = walk.bound.get_mut(local as usize) {
                        *slot = true;
                    }
                    walk.intern_scope();
                }
                WalkStep::Restore(bound) => {
                    walk.bound = bound;
                    walk.intern_scope();
                }
                WalkStep::Statement(id, position, top) => self.statement(walk, id, position, top),
                WalkStep::Expression(id, position) => self.expression(walk, id, position),
            }
            // `pending` holds the follow-up steps in evaluation order.
            stack.extend(walk.pending.drain(..).rev());
        }
    }
}

//! The code pass of the type check: every root of code in the IR (a param's `where`, its live default, a placement's
//! param value, the `analog` block, a drive, an event, a guarded `limit`, a primitive's value input, a
//! reaction, a function body) is walked once, with the owner that bounds it. A function may call
//! itself wherever it is reached from, `analog` included (§3 rule 12): it makes no structure.

use super::walk::{CodeWalk, Owner, WalkPosition, WalkStep};
use super::{ClassCheck, TypeCheck};
use crate::ids::ExpressionId;
use crate::model::{BodyData, CarrierRole, ChildValue, ConvolutionSite, EventSource, Expression, Local, ObservableScope, Projection, ValueType};

/// The locals the inputs of a site read.
#[derive(Clone, Copy)]
struct SiteLocals<'a> {
    /// The site's own table; empty when its inputs read the body's.
    own: &'a [Local],
    /// Which of the body's locals are bound where the `analog` block ends.
    block: &'a [bool],
}

impl TypeCheck<'_> {
    /// Walks the code of every body, then of every function.
    pub(super) fn code(&mut self) {
        let ir = self.reader.ir;
        for body in &ir.bodies {
            self.body_code(body);
        }
        for function in &ir.functions {
            let mut walk = CodeWalk::new(Owner::of_function(function), function.params.len());
            self.require_type(&walk, function.body, &function.return_type);
            self.walk_from(&mut walk, WalkStep::Expression(function.body, WalkPosition::top()));
        }
    }

    /// The code of one body, position by position.
    fn body_code(&mut self, body: &BodyData) {
        let ir = self.reader.ir;
        for param in &body.params {
            let Some(check) = param.check else { continue };
            let mut walk = CodeWalk::new(Owner::of_body(ir, body, false, format!("body {} param {}", body.name, param.name)), 0);
            self.require_type(&walk, check, &ValueType::Bool);
            self.walk_from(&mut walk, WalkStep::Expression(check, WalkPosition::top()));
        }
        self.live_defaults(body);
        self.child_param_values(body);
        let mut block_locals = vec![false; body.locals.len()];
        if let Some(analog) = &body.analog {
            let mut walk = CodeWalk::new(Owner::of_body(ir, body, true, format!("body {}", body.name)), 0);
            for &statement in analog {
                self.walk_from(&mut walk, WalkStep::Statement(statement, WalkPosition::top(), true));
            }
            self.site_claims(&walk);
            block_locals = walk.bound;
        }
        self.observables(body, &block_locals);
        self.drives(body);
        self.events(body);
        self.primitive_inputs(body, &block_locals);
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
    /// Those of the body, its explicit nodes included, read what the `analog` block bound (`block_locals`) and what the statements run for them bind; one walk
    /// serves every observable of a kind (an `analog` one, one of the body).
    fn observables(&mut self, body: &BodyData, block_locals: &[bool]) {
        let ir = self.reader.ir;
        let mut owner = Owner::of_body(ir, body, false, format!("body {} observation", body.name));
        owner.value_input = true;
        let mut of_body = CodeWalk::at_block_end(owner, block_locals);
        for &statement in &body.observation {
            self.walk_from(&mut of_body, WalkStep::Statement(statement, WalkPosition::top(), true));
        }
        let mut of_analog: Option<CodeWalk> = None;
        for observable in &body.observables {
            let item = format!("body {} observable {}", body.name, observable.name);
            let Some(data) = ir.expressions.get(observable.expression.index()) else { continue };
            let analog = observable.scope == ObservableScope::Analog;
            let walk = if analog {
                of_analog.get_or_insert_with(|| {
                    let mut owner = Owner::of_body(ir, body, body.analog.is_some(), item.clone());
                    owner.value_input = true;
                    CodeWalk::new(owner, body.locals.len())
                })
            } else {
                &mut of_body
            };
            walk.owner.item = item.clone();
            if analog && !self.reads_locals_only(&data.kind) {
                self.findings.report(item.clone(), observable.origin.clone(), "an `analog` observable reads a local of the body".to_string());
            }
            if matches!(data.value_type, ValueType::Unit | ValueType::Fn(..)) {
                self.findings.report(item, observable.origin.clone(), format!("a value of type {} has no `Repr`", data.value_type));
            }
            self.walk_from(walk, WalkStep::Expression(observable.expression, WalkPosition::top()));
        }
    }

    /// Whether `kind` is one local.
    fn reads_locals_only(&self, kind: &Expression) -> bool {
        matches!(kind, Expression::Local(_))
    }

    /// The live defaults of a body: each has its param's type and reads only the params before it.
    fn live_defaults(&mut self, body: &BodyData) {
        let ir = self.reader.ir;
        for default in &body.live_defaults {
            let Some(param) = body.params.get(default.param as usize) else { continue };
            let item = format!("body {} default of param {}", body.name, param.name);
            let mut walk = CodeWalk::new(Owner::of_body(ir, body, false, item.clone()), 0);
            self.require_type(&walk, default.expression, &param.value_type);
            self.walk_from(&mut walk, WalkStep::Expression(default.expression, WalkPosition::top()));
            ClassCheck { reader: self.reader, findings: &mut *self.findings }.default_reads(&item, body, default);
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
            let mut owner = Owner::of_body(ir, body, false, format!("body {} drive {name}", body.name));
            owner.locals = body.locals_of_drives().iter().map(|l| l.value_type.clone()).collect();
            owner.mutable = body.locals_of_drives().iter().map(|l| l.mutable).collect();
            let mut walk = CodeWalk::new(owner, 0);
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
            guarded.locals = body.locals_of_drives().iter().map(|l| l.value_type.clone()).collect();
            guarded.mutable = body.locals_of_drives().iter().map(|l| l.mutable).collect();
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
    /// derivative's state and `abstol`, a delay's input, time and maximum, a noise density (`f64`s). Each is read where
    /// the `analog` block ends: it may read the locals `block_locals` marks, those a top-level `let` of the block binds.
    fn primitive_inputs(&mut self, body: &BodyData, block_locals: &[bool]) {
        let ir = self.reader.ir;
        for (k, site) in body.limits.iter().enumerate() {
            let Some(enabled) = site.enabled else { continue };
            let mut walk = CodeWalk::at_block_end(Owner::of_body(ir, body, false, format!("body {} limit {k}", body.name)), block_locals);
            self.require_type(&walk, enabled, &ValueType::Bool);
            self.walk_from(&mut walk, WalkStep::Expression(enabled, WalkPosition::top()));
        }
        for (k, site) in body.derivatives.iter().enumerate() {
            let roots: Vec<ExpressionId> = [site.state].into_iter().chain(site.abstol).collect();
            self.value_input(body, format!("body {} derivative {k}", body.name), &roots, block_locals);
        }
        for (k, site) in body.delays.iter().enumerate() {
            let roots: Vec<ExpressionId> = [site.input, site.time].into_iter().chain(site.maximum).collect();
            self.value_input_over(body, format!("body {} delay {k}", body.name), &roots, SiteLocals { own: &site.locals, block: block_locals });
        }
        for (k, site) in body.last_accepted.iter().enumerate() {
            self.value_input(body, format!("body {} last_accepted {k}", body.name), &[site.input], block_locals);
        }
        for (k, source) in body.noise_sources.iter().enumerate() {
            self.value_input(body, format!("body {} noise source {k}", body.name), &[source.density], block_locals);
        }
        for (k, site) in body.convolutions.iter().enumerate() {
            let roots: Vec<ExpressionId> = [site.input, site.steady].into_iter().chain(site.relative_tolerance).chain(site.absolute_tolerance).collect();
            let item = format!("body {} convolution {k}", body.name);
            self.value_input_over(body, item.clone(), &roots, SiteLocals { own: &site.locals, block: block_locals });
            self.kernel_closures(body, item, site, block_locals);
        }
    }

    /// The two closures of convolution site `site` of `body`, named `item`: walked as one owner's code over the
    /// site's locals, with no type of their own required here (their call sites in the backends give the lag
    /// and the frequency).
    fn kernel_closures(&mut self, body: &BodyData, item: String, site: &ConvolutionSite, block_locals: &[bool]) {
        let mut walk = self.site_walk(body, item, SiteLocals { own: &site.locals, block: block_locals });
        for root in [site.second_integral, site.response] {
            self.walk_from(&mut walk, WalkStep::Expression(root, WalkPosition::top()));
        }
    }

    /// The `f64` values of one primitive of `body`, named `item`, walked as one owner's code that
    /// may read an `ac_stim` site and the locals `block_locals` marks.
    fn value_input(&mut self, body: &BodyData, item: String, roots: &[ExpressionId], block_locals: &[bool]) {
        self.value_input_over(body, item, roots, SiteLocals { own: &[], block: block_locals });
    }

    /// The walk of the inputs of the site of `body` named `item`, over `locals`.
    fn site_walk(&self, body: &BodyData, item: String, locals: SiteLocals<'_>) -> CodeWalk {
        let mut owner = Owner { value_input: true, ..Owner::of_body(self.reader.ir, body, false, item) };
        if locals.own.is_empty() {
            return CodeWalk::at_block_end(owner, locals.block);
        }
        owner.locals = locals.own.iter().map(|l| l.value_type.clone()).collect();
        owner.mutable = locals.own.iter().map(|l| l.mutable).collect();
        CodeWalk::new(owner, 0)
    }

    /// As `value_input`, over the site's own table of locals when it has one.
    fn value_input_over(&mut self, body: &BodyData, item: String, roots: &[ExpressionId], locals: SiteLocals<'_>) {
        let mut walk = self.site_walk(body, item, locals);
        for &root in roots {
            self.require_type(&walk, root, &ValueType::F64);
            self.walk_from(&mut walk, WalkStep::Expression(root, WalkPosition::top()));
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

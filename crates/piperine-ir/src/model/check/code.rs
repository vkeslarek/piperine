//! The code pass of the type check: every root of code in the IR (a param's `where`, its live default, a placement's
//! param value, the `analog` block, a drive, an event, a guarded `limit`, a primitive's value input, a
//! reaction, a function body) is walked once, with the owner that bounds it. A function may call
//! itself wherever it is reached from, `analog` included (§3 rule 12): it makes no structure.

use crate::differentiate::{BodyPartials, PartialCode};
use super::walk::{BodyOwners, CodeWalk, LocalTable, Owner, WalkPosition, WalkStep};
use super::{ClassCheck, TypeCheck};
use crate::model::{BodyData, CarrierRole, ChildValue, EventSource, Expression, HistorySite, HistorySiteId, Local, ObservableScope, ParamStructure, Projection, ValueType};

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
        let owners = BodyOwners::of(self.reader.ir, body);
        for param in &body.params {
            if param.structure == ParamStructure::Variant && !matches!(param.value_type, ValueType::Enum(_)) {
                let item = format!("body {} param {}", body.name, param.name);
                self.findings.report(item, param.origin.clone(), "structural by the variant it holds, and its type is no enum".to_string());
            }
            let Some(check) = param.check else { continue };
            let mut walk = CodeWalk::new(owners.owner(false, format!("body {} param {}", body.name, param.name)), 0);
            self.require_type(&walk, check, &ValueType::Bool);
            self.walk_from(&mut walk, WalkStep::Expression(check, WalkPosition::top()));
        }
        self.live_defaults(&owners);
        self.child_param_values(&owners);
        let mut block_locals = vec![false; body.locals.len()];
        if let Some(analog) = &body.analog {
            let mut walk = CodeWalk::new(owners.owner(true, format!("body {}", body.name)), 0);
            for &statement in analog {
                self.walk_from(&mut walk, WalkStep::Statement(statement, WalkPosition::top(), true));
            }
            self.site_claims(&walk);
            block_locals = walk.bound.slots();
        }
        self.partials_code(&owners);
        self.observables(&owners, &block_locals);
        self.drives(&owners);
        self.events(&owners);
        self.primitive_inputs(&owners, &block_locals);
        for (k, reaction) in body.reactions.iter().enumerate() {
            let mut owner = owners.owner(false, format!("body {} reaction {k}", body.name));
            owner.locals = LocalTable::of(&reaction.locals);
            owner.reaction = true;
            let mut walk = CodeWalk::new(owner, 0);
            for &statement in &reaction.statements {
                self.walk_from(&mut walk, WalkStep::Statement(statement, WalkPosition::top(), false));
            }
        }
    }

    /// The written partials of a body are code of its `analog` block over their own locals; every entry is the value of a
    /// root by a read, and its tangent is a float of that code.
    fn partials_code(&mut self, owners: &BodyOwners<'_>) {
        let body = owners.body;
        let Some(BodyPartials::Written { terms, explicit_node_values }) = &body.partials else { return };
        for code in std::iter::once(terms).chain(explicit_node_values) {
            self.partial_code(owners, code);
        }
    }

    /// One of the written codes of a body: its statements over its own locals, and its tables.
    fn partial_code(&mut self, owners: &BodyOwners<'_>, code: &PartialCode) {
        let body = owners.body;
        let item = format!("body {} partials", body.name);
        let mut owner = owners.owner(true, item.clone());
        owner.locals = LocalTable::of(&code.locals);
        owner.value_input = true;
        let mut walk = CodeWalk::new(owner, 0);
        for &statement in &code.statements {
            self.walk_from(&mut walk, WalkStep::Statement(statement, WalkPosition::top(), true));
        }
        for (root, tangents) in &code.partials {
            if !code.roots.contains_key(root) {
                self.findings.report(item.clone(), body.origin.clone(), format!("a partial of e{}, which is no root", root.0));
            }
            for (column, tangent) in tangents {
                if !self.reader.ir.expressions.get(tangent.index()).is_some_and(|data| data.value_type.is_float()) {
                    self.findings.report(item.clone(), body.origin.clone(), format!("the partial of e{} by {column} is not a float", root.0));
                }
            }
        }
    }

    /// The observables of a body: the expression of each is well formed where the host reads it (at the accepted
    /// solution), has a type a `Repr` can hold, and an `analog` one reads one local of the body.
    /// Those of the body, its explicit nodes included, read what the `analog` block bound (`block_locals`) and what the statements run for them bind; one walk
    /// serves every observable of a kind (an `analog` one, one of the body).
    fn observables(&mut self, owners: &BodyOwners<'_>, block_locals: &[bool]) {
        let ir = self.reader.ir;
        let body = owners.body;
        let mut owner = owners.owner(false, format!("body {} observation", body.name));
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
                    let mut owner = owners.owner(body.analog.is_some(), item.clone());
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
    fn live_defaults(&mut self, owners: &BodyOwners<'_>) {
        let body = owners.body;
        for default in &body.live_defaults {
            let Some(param) = body.params.get(default.param as usize) else { continue };
            let item = format!("body {} default of param {}", body.name, param.name);
            let mut walk = CodeWalk::new(owners.derived_owner(item.clone()), 0);
            self.require_type(&walk, default.expression, &param.value_type);
            self.walk_from(&mut walk, WalkStep::Expression(default.expression, WalkPosition::top()));
            ClassCheck { reader: self.reader, findings: &mut *self.findings }.default_reads(&item, body, default);
        }
    }

    /// The param values a body gives its children: each has the param's type and reads only the
    /// parent's params.
    fn child_param_values(&mut self, owners: &BodyOwners<'_>) {
        let ir = self.reader.ir;
        let body = owners.body;
        for (ci, list) in body.child_params.iter().enumerate() {
            let Some(child) = body.children.get(ci) else { continue };
            let callee = ir.bodies.get(child.body.index());
            for (p, value) in list {
                let ChildValue::Expression(e) = value else { continue };
                let Some(param) = callee.and_then(|b| b.params.get(*p as usize)) else { continue };
                let item = format!("body {} child {} param {}", body.name, child.name, param.name);
                let mut walk = CodeWalk::new(owners.derived_owner(item.clone()), 0);
                self.require_type(&walk, *e, &param.value_type);
                self.walk_from(&mut walk, WalkStep::Expression(*e, WalkPosition::top()));
                ClassCheck { reader: self.reader, findings: &mut *self.findings }.parent_reads(&item, *e);
            }
        }
    }

    /// The drives of a body: the value has the type the target writes, the delay is an `f64`.
    fn drives(&mut self, owners: &BodyOwners<'_>) {
        let body = owners.body;
        for drive in &body.drives {
            let name = body.carriers.get(drive.carrier as usize).map_or("<bad carrier>", |c| c.name.as_str());
            let mut walk = CodeWalk::new(owners.drive_owner(format!("body {} drive {name}", body.name)), 0);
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
    fn events(&mut self, owners: &BodyOwners<'_>) {
        let body = owners.body;
        for (k, event) in body.events.iter().enumerate() {
            let mut guarded = owners.drive_owner(format!("body {} event {k}", body.name));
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

    /// What the primitives of a body evaluate on their own: a `limit`'s `enabled` (a `bool`), the
    /// arguments of a history site, a noise density (an `f64`). Each is read where
    /// the `analog` block ends: it may read the locals `block_locals` marks, those a top-level `let` of the block binds.
    fn primitive_inputs(&mut self, owners: &BodyOwners<'_>, block_locals: &[bool]) {
        let body = owners.body;
        for (k, site) in body.limits.iter().enumerate() {
            let Some(enabled) = site.enabled else { continue };
            let mut walk = CodeWalk::at_block_end(owners.owner(false, format!("body {} limit {k}", body.name)), block_locals);
            self.require_type(&walk, enabled, &ValueType::Bool);
            self.walk_from(&mut walk, WalkStep::Expression(enabled, WalkPosition::top()));
        }
        for (id, site) in body.history_sites.iter() {
            self.history_arguments(owners, id, site, block_locals);
        }
        for (k, source) in body.noise_sources.iter().enumerate() {
            let mut walk = self.input_walk(owners, format!("body {} noise source {k}", body.name), &[], block_locals);
            self.require_type(&walk, source.density, &ValueType::F64);
            self.walk_from(&mut walk, WalkStep::Expression(source.density, WalkPosition::top()));
        }
    }

    /// The arguments of the history site `id` of the body: each one its operator requires is there, and all are walked as one
    /// owner's code over the site's locals. A closure has no type of its own required here (its call sites in the backends give the
    /// lag and the frequency); every other argument is an `f64`.
    fn history_arguments(&mut self, owners: &BodyOwners<'_>, id: HistorySiteId, site: &HistorySite, block_locals: &[bool]) {
        let item = format!("body {} {} {}", owners.body.name, id.operator.name(), id.index);
        for (role, _) in id.operator.roles().iter().filter(|(role, is_required)| *is_required && site.argument(*role).is_none()) {
            self.findings.report(item.clone(), site.origin.clone(), format!("a {} site has no `{}`", id.operator.name(), role.name()));
        }
        for (role, _) in site.arguments().filter(|(role, _)| !id.operator.roles().iter().any(|(taken, _)| taken == role)) {
            self.findings.report(item.clone(), site.origin.clone(), format!("a {} site takes no `{}`", id.operator.name(), role.name()));
        }
        let mut walk = self.input_walk(owners, item, &site.locals, block_locals);
        for (role, argument) in site.arguments() {
            if !role.is_function() {
                self.require_type(&walk, argument, &ValueType::F64);
            }
            self.walk_from(&mut walk, WalkStep::Expression(argument, WalkPosition::top()));
        }
    }

    /// The walk of what a primitive of the body, named `item`, evaluates on its own: one owner's code that may read an `ac_stim`
    /// site, over the primitive's locals `own` when it has any, else over those the `analog` block binds (`block_locals`).
    fn input_walk(&self, owners: &BodyOwners<'_>, item: String, own: &[Local], block_locals: &[bool]) -> CodeWalk {
        let mut owner = Owner { value_input: true, ..owners.owner(false, item) };
        if own.is_empty() {
            return CodeWalk::at_block_end(owner, block_locals);
        }
        owner.locals = LocalTable::of(own);
        CodeWalk::new(owner, 0)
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
                    walk.bound.bind(local);
                }
                WalkStep::Restore(bound) => walk.bound.restore(bound),
                WalkStep::Statement(id, position, top) => self.statement(walk, id, position, top),
                WalkStep::Expression(id, position) => self.expression(walk, id, position),
            }
            // `pending` holds the follow-up steps in evaluation order.
            stack.extend(walk.pending.drain(..).rev());
        }
    }
}

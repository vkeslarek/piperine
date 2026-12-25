//! The roots of a body's walk: its param checks, drives, events, sites and reactions, and the
//! analog block. Each root is walked in a scope of its own, the analog block in one scope.

use super::{WalkScope, Task, DependencyWalk};
use crate::ids::{ExpressionId, StatementId};
use crate::model::{BodyData, EventSource, Ir, Statement};

use super::super::{BodyDependencies, Sources};

/// The sources of the drives of a body: each value, and each `after` delay.
struct DriveSources {
    values: Vec<Sources>,
    afters: Vec<Sources>,
}

/// The sources of the events of a body: what each guard, `cross`, `at` and tolerance reads.
struct EventRoots {
    guards: Vec<Sources>,
    time_tolerances: Vec<Sources>,
    error_tolerances: Vec<Sources>,
    crosses: Vec<Sources>,
    times: Vec<Sources>,
}

/// The sources of the inputs of a body's sites, each read where the `analog` block ends: a read of a local is what the
/// block bound it to, with what the statements that wrote it only ran with it kept apart (`SourceSets::ran`).
struct SiteInputSources {
    derivative_states: Vec<Sources>,
    derivative_abstols: Vec<Sources>,
    delay_inputs: Vec<Sources>,
    delay_times: Vec<Sources>,
    delay_maxima: Vec<Sources>,
    convolutions: Vec<[Sources; 6]>,
    last_accepted_inputs: Vec<Sources>,
    noise_densities: Vec<Sources>,
}

impl<'a> DependencyWalk<'a> {
    /// The dependency walk of `data`: one entry per branch, site, param, drive, event and reaction.
    pub(in crate::model::reading::dependencies) fn body(ir: &'a Ir, data: &'a BodyData) -> BodyDependencies {
        let mut walk = DependencyWalk::empty(ir, data);
        let owner = format!("body {}", data.name);
        let checks = walk.param_checks(data, &owner);
        let drives = walk.drive_sources(data, &owner);
        let events = walk.event_sources(data, &owner);
        let reactions = walk.reaction_sources(data, &owner);
        walk.analog_block(data, &owner);
        walk.limit_conditions(data);
        let inputs = walk.site_inputs(data, &owner);
        let observables = walk.observable_sources(data);
        let [flow_partials, charge_partials, limit_partials] = walk.flatten_runs();
        let noise_densities = inputs.noise_densities.into_iter().map(|density| walk.at_solution(density)).collect();
        let observables = observables.into_iter().map(|value| walk.at_solution(value)).collect();
        let flowing = |values: &[Sources]| values.iter().map(Sources::flowing).collect();
        let [derivative_partials, delay_partials, last_accepted_partials] = [flowing(&inputs.derivative_states), flowing(&inputs.delay_inputs), flowing(&inputs.last_accepted_inputs)];
        let convolution_partials = inputs.convolutions.iter().map(|[input, ..]| input.flowing()).collect();
        BodyDependencies {
            flow_partials,
            charge_partials,
            limit_partials,
            derivative_partials,
            delay_partials,
            convolution_partials,
            last_accepted_partials,
            flow: walk.flow,
            charge: walk.charge,
            affine: walk.affine,
            limits: walk.limits,
            stimuli: walk.stimuli,
            checks,
            drives: drives.values,
            drive_afters: drives.afters,
            guards: events.guards,
            crosses: events.crosses,
            times: events.times,
            reactions,
            caps: walk.caps,
            ttols: events.time_tolerances,
            etols: events.error_tolerances,
            derivative_states: inputs.derivative_states.into_iter().map(Sources::flattened).collect(),
            derivative_abstols: inputs.derivative_abstols.into_iter().map(Sources::flattened).collect(),
            delay_inputs: inputs.delay_inputs.into_iter().map(Sources::flattened).collect(),
            delay_times: inputs.delay_times.into_iter().map(Sources::flattened).collect(),
            delay_maxima: inputs.delay_maxima.into_iter().map(Sources::flattened).collect(),
            convolutions: inputs.convolutions.into_iter().map(|parts| parts.map(Sources::flattened)).collect(),
            last_accepted_inputs: inputs.last_accepted_inputs.into_iter().map(Sources::flattened).collect(),
            noise_densities,
            traces: walk.traces,
            faults: walk.faults.flattened(),
            observables,
        }
    }

    /// Once the `analog` block is walked: the flow, charge and `limit` sums as they flow (the reads of their partials), then
    /// every sum the block writes with what runs with it joined in (`Sources::flattened`), what its function reads.
    fn flatten_runs(&mut self) -> [Vec<Sources>; 3] {
        let flowing = |values: &[Sources]| values.iter().map(Sources::flowing).collect();
        let partials = [flowing(&self.flow), flowing(&self.charge), flowing(&self.limits)];
        for values in [&mut self.flow, &mut self.charge, &mut self.limits, &mut self.stimuli, &mut self.caps, &mut self.traces] {
            *values = std::mem::take(values).into_iter().map(Sources::flattened).collect();
        }
        partials
    }

    /// A walk with no scope yet, its per-branch and per-site tables sized for `data`.
    fn empty(ir: &'a Ir, data: &BodyData) -> Self {
        let branches = data.branches.len();
        DependencyWalk {
            ir,
            calls: Vec::new(),
            scopes: Vec::new(),
            returns: std::collections::HashMap::new(),
            values: Vec::new(),
            flow: vec![Sources::default(); branches],
            charge: vec![Sources::default(); branches],
            affine: vec![true; branches],
            limits: vec![Sources::default(); data.limits.len()],
            limit_inputs: vec![Sources::default(); data.limits.len()],
            stimuli: vec![Sources::default(); data.stimuli.len()],
            reads: None,
            evaluated: None,
            site_depth: 0,
            written: super::StatementWrites::default(),
            caps: Vec::new(),
            traces: vec![Sources::default(); data.traces.len()],
            faults: Sources::default(),
            held: std::collections::HashMap::new(),
            enclosing: Vec::new(),
            frames: Vec::new(),
            closures: Vec::new(),
            recursing: std::collections::HashSet::new(),
            approximate: std::collections::HashMap::new(),
        }
    }

    /// The sources `root` reads, walked in a fresh scope of `data`'s body; none for an absent root.
    fn root_sources(&mut self, data: &BodyData, owner: &str, root: Option<ExpressionId>) -> Sources {
        match root {
            Some(expression) => {
                self.scopes = vec![WalkScope::new(owner.to_string(), true, data.locals.len())];
                self.run(Task::Expression(expression));
                self.pop().sources
            }
            None => Sources::default(),
        }
    }

    /// What the value `root` of a drive or an event reads, its locals a table of `locals` of its own. The code runs whole, so it
    /// reads what a step its value does not use reads too: a `let` no one reads, an assignment to a name nothing returns.
    fn closure_sources(&mut self, owner: &str, root: ExpressionId, locals: usize) -> Sources {
        self.scopes = vec![WalkScope::new(owner.to_string(), true, locals)];
        self.reads = Some(Sources::default());
        self.run(Task::Expression(root));
        let mut sources = self.pop().sources;
        sources.join(&self.reads.take().unwrap_or_default());
        sources
    }

    /// What `root` reads where the `analog` block ended (`analog_block` leaves its scope open): a read of a local of the
    /// block is what the block last bound it to.
    fn block_end_sources(&mut self, root: ExpressionId) -> Sources {
        self.run(Task::Expression(root));
        self.pop().sources
    }

    /// What the input `root` of a site reads: over the site's own table of `locals` when it has one, else where the
    /// `analog` block ended.
    fn site_sources(&mut self, owner: &str, root: ExpressionId, locals: usize) -> Sources {
        if locals == 0 {
            return self.block_end_sources(root);
        }
        let block = std::mem::replace(&mut self.scopes, vec![WalkScope::new(owner.to_string(), true, locals)]);
        self.run(Task::Expression(root));
        self.scopes = block;
        self.pop().sources
    }

    /// What the inputs of every derivative, delay, convolution and last-accepted site and of every noise source read.
    fn site_inputs(&mut self, data: &BodyData, owner: &str) -> SiteInputSources {
        let optional = |walk: &mut Self, root: Option<ExpressionId>, locals: usize| root.map_or_else(Sources::default, |root| walk.site_sources(owner, root, locals));
        SiteInputSources {
            derivative_states: data.derivatives.iter().map(|site| self.block_end_sources(site.state)).collect(),
            derivative_abstols: data.derivatives.iter().map(|site| optional(self, site.abstol, 0)).collect(),
            delay_inputs: data.delays.iter().map(|site| self.site_sources(owner, site.input, site.locals.len())).collect(),
            delay_times: data.delays.iter().map(|site| self.site_sources(owner, site.time, site.locals.len())).collect(),
            delay_maxima: data.delays.iter().map(|site| optional(self, site.maximum, site.locals.len())).collect(),
            convolutions: self.convolution_sources(data, owner),
            last_accepted_inputs: data.last_accepted.iter().map(|site| self.block_end_sources(site.input)).collect(),
            noise_densities: data.noise_sources.iter().map(|source| self.block_end_sources(source.density)).collect(),
        }
    }

    /// `sources` as a function evaluated at a solution reads them: it reads a `limit` as its input (§14.7.4), so each
    /// `limit` site gives way to what flows into its input, itself read at the solution.
    fn at_solution(&self, sources: Sources) -> Sources {
        let mut settled = sources.flattened();
        let mut open: Vec<u32> = std::mem::take(&mut settled.limits).into_iter().collect();
        let mut read: std::collections::BTreeSet<u32> = open.iter().copied().collect();
        while let Some(site) = open.pop() {
            let mut input = self.limit_inputs[site as usize].clone().flattened();
            open.extend(std::mem::take(&mut input.limits).into_iter().filter(|inner| read.insert(*inner)));
            settled.join(&input);
        }
        settled
    }

    /// What each param's `where` check reads.
    fn param_checks(&mut self, data: &BodyData, owner: &str) -> Vec<Sources> {
        data.params.iter().map(|param| self.root_sources(data, owner, param.check)).collect()
    }

    /// What each drive's value and `after` delay read.
    fn drive_sources(&mut self, data: &BodyData, owner: &str) -> DriveSources {
        let mut drives = DriveSources { values: Vec::with_capacity(data.drives.len()), afters: Vec::with_capacity(data.drives.len()) };
        let locals = data.locals_of_drives().len();
        for drive in &data.drives {
            drives.values.push(self.closure_sources(owner, drive.value, locals));
            drives.afters.push(drive.after.map_or_else(Sources::default, |after| self.closure_sources(owner, after, locals)));
        }
        drives
    }

    /// What each event's `cross`, tolerances, `at` and guard read.
    fn event_sources(&mut self, data: &BodyData, owner: &str) -> EventRoots {
        let count = data.events.len();
        let locals = data.locals_of_drives().len();
        let mut read = |root: Option<ExpressionId>| root.map_or_else(Sources::default, |root| self.closure_sources(owner, root, locals));
        let mut events = EventRoots { guards: Vec::with_capacity(count), time_tolerances: Vec::with_capacity(count), error_tolerances: Vec::with_capacity(count), crosses: Vec::with_capacity(count), times: Vec::with_capacity(count) };
        for event in &data.events {
            let cross = match event.source {
                EventSource::Cross { expression: e, .. } => Some(e),
                EventSource::Changed(_) | EventSource::At(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => None,
            };
            events.crosses.push(read(cross));
            let ttol = match event.source {
                EventSource::Cross { ttol, .. } => ttol,
                EventSource::Changed(_) | EventSource::At(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => None,
            };
            events.time_tolerances.push(read(ttol));
            let etol = match event.source {
                EventSource::Cross { etol, .. } => etol,
                EventSource::Changed(_) | EventSource::At(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => None,
            };
            events.error_tolerances.push(read(etol));
            let at = match event.source {
                EventSource::At(e) => Some(e),
                EventSource::Changed(_) | EventSource::Cross { .. } | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => None,
            };
            events.times.push(read(at));
            events.guards.push(read(event.guard));
        }
        events
    }

    /// What each convolution site reads: its input, second integral, steady gain, response and two tolerances.
    fn convolution_sources(&mut self, data: &BodyData, owner: &str) -> Vec<[Sources; 6]> {
        data.convolutions
            .iter()
            .map(|c| {
                let [relative, absolute] = [c.relative_tolerance, c.absolute_tolerance].map(|root| root.map_or_else(Sources::default, |root| self.block_end_sources(root)));
                let [input, second_integral, steady, response] = [c.input, c.second_integral, c.steady, c.response].map(|root| self.site_sources(owner, root, c.locals.len()));
                [input, second_integral, steady, response, relative, absolute]
            })
            .collect()
    }

    /// Every source of every expression each reaction's statements evaluate.
    fn reaction_sources(&mut self, data: &BodyData, owner: &str) -> Vec<Sources> {
        let mut reactions = Vec::with_capacity(data.reactions.len());
        for reaction in &data.reactions {
            self.scopes = vec![WalkScope::new(owner.to_string(), true, reaction.locals.len())];
            self.reads = Some(Sources::default());
            for &statement in &reaction.statements {
                self.run(Task::Statement(statement));
            }
            reactions.push(self.reads.take().unwrap_or_default());
        }
        reactions
    }

    /// What enables a `limit` under a condition is read by its site, as its input is.
    fn limit_conditions(&mut self, data: &BodyData) {
        for (i, site) in data.limits.iter().enumerate() {
            let Some(enabled) = site.enabled else { continue };
            let sources = self.block_end_sources(enabled);
            self.limits[i].join(&sources);
        }
    }

    /// What each observable `let` reads, where the statements run for them after the `analog` block end. No sum and no fault of the
    /// block is theirs.
    fn observable_sources(&mut self, data: &BodyData) -> Vec<Sources> {
        for &statement in &data.observation {
            self.evaluated = Some(Sources::default());
            self.run(Task::Statement(statement));
            let evaluated = self.evaluated.take().unwrap_or_default();
            self.reach_writes(statement, evaluated);
        }
        data.observables.iter().map(|observable| self.block_end_sources(observable.expression)).collect()
    }

    /// The statements of the `analog` block, walked in one scope. The device code runs a statement whole when it needs
    /// anything the statement writes (a loop, an `if` or a block that assigns a local read later is kept as one), so the
    /// function that computes anything the statement writes reads what the statement reads anywhere (`reach_writes`).
    /// The scope stays open for what is read where the block ends: a site's input, a `limit`'s condition, an observable;
    /// a body with no block opens an empty one.
    fn analog_block(&mut self, data: &BodyData, owner: &str) {
        self.scopes = vec![WalkScope::new(owner.to_string(), true, data.locals.len())];
        if let Some(analog) = &data.analog {
            for &statement in analog {
                self.evaluated = Some(Sources::default());
                self.written = super::StatementWrites::default();
                self.run(Task::Statement(statement));
                let evaluated = self.evaluated.take().unwrap_or_default();
                if self.ir.statement_can_fault(statement) {
                    self.faults.join(&evaluated);
                }
                self.reach_writes(statement, evaluated);
            }
        }
    }

    /// What the top-level statement `statement` read, `evaluated`, runs with what it wrote: its locals' values (a read that
    /// does not move a value leaves its class as it is), its branches' sums and its trace sites (`Sources::run_with`). What
    /// flows into each of them is what the walk joined there, path by path and arm by arm; the statement's other reads are
    /// read by the function that computes them, never a partial.
    fn reach_writes(&mut self, statement: StatementId, evaluated: Sources) {
        let statement = &self.ir.statements[statement.index()];
        let mut written = self.ir.locals_written_by(statement);
        if let Statement::Let { local, .. } = statement {
            written.push(*local);
        }
        for local in written {
            let Some(Some(mut value)) = self.scope().locals.get(local as usize).cloned() else { continue };
            value.sources.run_with(&evaluated);
            self.scope().locals[local as usize] = Some(value);
            self.scope().memo.clear();
        }
        let writes = std::mem::take(&mut self.written);
        for (branch, direct) in writes.contributed {
            let sums = if direct { &mut self.flow } else { &mut self.charge };
            if let Some(sum) = sums.get_mut(branch as usize) {
                sum.run_with(&evaluated);
            }
        }
        for site in writes.traced {
            if let Some(slot) = self.traces.get_mut(site as usize) {
                slot.run_with(&evaluated);
            }
        }
    }
}


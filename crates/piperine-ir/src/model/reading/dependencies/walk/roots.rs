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
struct EventSources {
    guards: Vec<Sources>,
    time_tolerances: Vec<Sources>,
    error_tolerances: Vec<Sources>,
    crosses: Vec<Sources>,
    times: Vec<Sources>,
}

impl<'a> DependencyWalk<'a> {
    /// The dependency walk of `data`: one entry per branch, site, param, drive, event and reaction.
    pub(in crate::model::reading::dependencies) fn body(ir: &'a Ir, data: &'a BodyData) -> BodyDependencies {
        let mut walk = DependencyWalk::empty(ir, data);
        let owner = format!("body {}", data.name);
        let checks = walk.param_checks(data, &owner);
        let drives = walk.drive_sources(data, &owner);
        let events = walk.event_sources(data, &owner);
        let derivative_states: Vec<Sources> = data.derivatives.iter().map(|d| walk.root_sources(data, &owner, Some(d.state))).collect();
        let derivative_abstols: Vec<Sources> = data.derivatives.iter().map(|d| walk.root_sources(data, &owner, d.abstol)).collect();
        // a delay's expressions read the site's own locals
        let delay_inputs: Vec<Sources> = data.delays.iter().map(|d| walk.closure_sources(&owner, d.input, d.locals.len())).collect();
        let delay_times: Vec<Sources> = data.delays.iter().map(|d| walk.closure_sources(&owner, d.time, d.locals.len())).collect();
        let delay_maxima: Vec<Sources> = data.delays.iter().map(|d| d.maximum.map_or_else(Sources::default, |m| walk.closure_sources(&owner, m, d.locals.len()))).collect();
        let convolutions = walk.convolution_sources(data, &owner);
        let last_accepted_inputs: Vec<Sources> = data.last_accepted.iter().map(|site| walk.root_sources(data, &owner, Some(site.input))).collect();
        let noise_densities: Vec<Sources> = data.noise_sources.iter().map(|n| walk.root_sources(data, &owner, Some(n.density))).collect();
        let reactions = walk.reaction_sources(data, &owner);
        walk.limit_conditions(data, &owner);
        walk.analog_block(data, owner.clone());
        let observables = walk.observable_sources(data, &owner).into_iter().map(Sources::flattened).collect();
        let [flow_partials, charge_partials, limit_partials] = walk.flatten_runs();
        BodyDependencies {
            flow_partials,
            charge_partials,
            limit_partials,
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
            derivative_states,
            derivative_abstols,
            delay_inputs,
            delay_times,
            delay_maxima,
            convolutions,
            last_accepted_inputs,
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

    /// What `root` reads, its locals a table of `locals` of its own (a convolution site's, the drives' of a body).
    fn closure_sources(&mut self, owner: &str, root: ExpressionId, locals: usize) -> Sources {
        self.scopes = vec![WalkScope::new(owner.to_string(), true, locals)];
        self.run(Task::Expression(root));
        self.pop().sources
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
    fn event_sources(&mut self, data: &BodyData, owner: &str) -> EventSources {
        let count = data.events.len();
        let mut events = EventSources { guards: Vec::with_capacity(count), time_tolerances: Vec::with_capacity(count), error_tolerances: Vec::with_capacity(count), crosses: Vec::with_capacity(count), times: Vec::with_capacity(count) };
        for event in &data.events {
            let cross = match event.source {
                EventSource::Cross { expression: e, .. } => Some(e),
                EventSource::Changed(_) | EventSource::At(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => None,
            };
            events.crosses.push(self.root_sources(data, owner, cross));
            let ttol = match event.source {
                EventSource::Cross { ttol, .. } => ttol,
                EventSource::Changed(_) | EventSource::At(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => None,
            };
            events.time_tolerances.push(self.root_sources(data, owner, ttol));
            let etol = match event.source {
                EventSource::Cross { etol, .. } => etol,
                EventSource::Changed(_) | EventSource::At(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => None,
            };
            events.error_tolerances.push(self.root_sources(data, owner, etol));
            let at = match event.source {
                EventSource::At(e) => Some(e),
                EventSource::Changed(_) | EventSource::Cross { .. } | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => None,
            };
            events.times.push(self.root_sources(data, owner, at));
            events.guards.push(self.root_sources(data, owner, event.guard));
        }
        events
    }

    /// What each convolution site reads: its input, second integral, steady gain, response and two tolerances.
    fn convolution_sources(&mut self, data: &BodyData, owner: &str) -> Vec<[Sources; 6]> {
        data.convolutions
            .iter()
            .map(|c| {
                let [relative, absolute] = [c.relative_tolerance, c.absolute_tolerance].map(|root| self.root_sources(data, owner, root));
                // the input, the steady gain and the closures read the site's own locals
                let [input, second_integral, steady, response] = [c.input, c.second_integral, c.steady, c.response].map(|root| self.closure_sources(owner, root, c.locals.len()));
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
    fn limit_conditions(&mut self, data: &BodyData, owner: &str) {
        for (i, site) in data.limits.iter().enumerate() {
            let Some(enabled) = site.enabled else { continue };
            let sources = self.root_sources(data, owner, Some(enabled));
            self.limits[i].join(&sources);
        }
    }

    /// What each observable `let` reads: its expression walked where the `analog` block ended, so a read of a local of
    /// the block is what the block last bound it to; in a fresh scope when the body has no block.
    fn observable_sources(&mut self, data: &BodyData, owner: &str) -> Vec<Sources> {
        if data.analog.is_none() {
            self.scopes = vec![WalkScope::new(owner.to_string(), true, data.locals.len())];
        }
        data.observables
            .iter()
            .map(|observable| {
                self.run(Task::Expression(observable.expression));
                self.pop().sources
            })
            .collect()
    }

    /// The statements of the `analog` block, walked in one scope. The device code runs a statement whole when it needs
    /// anything the statement writes (a loop, an `if` or a block that assigns a local read later is kept as one), so the
    /// function that computes anything the statement writes reads what the statement reads anywhere (`reach_writes`).
    fn analog_block(&mut self, data: &BodyData, owner: String) {
        if let Some(analog) = &data.analog {
            self.scopes = vec![WalkScope::new(owner, true, data.locals.len())];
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
        let written: Vec<u32> = match &self.ir.statements[statement.index()] {
            Statement::Let { local, .. } => vec![*local],
            Statement::Assign { place, .. } => vec![place.local],
            Statement::Expression(expression) => self.ir.written_locals(*expression),
            _ => Vec::new(),
        };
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


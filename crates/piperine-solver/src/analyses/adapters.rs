//! The two adapters that let `Protocol` drive the real sub-solvers
//! (`solver-abi-integration`, design "The two adapters"). Each converts and
//! forwards: `DigitalSolverAdapter` is the digital side over
//! `piperine_digital_solver::engine::Digital`, `EquilibriumSide` the
//! analog side of an operating point over the DC driver and the device
//! assembly. Neither holds a rule of its own.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::device::AssemblySnapshot;
use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};
use piperine_digital_solver::advance::AdvanceStep;
use piperine_digital_solver::landing::{DigitalLandingCause as DigitalLandingCause, TimePointRule};
use piperine_digital_solver::engine::{
    EngineCheckpoint, EngineDigital, EngineHorizon as DigitalHorizon, Mark as DigitalMark, EngineMode, EngineShadow as DigitalShadow,
};
use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::observe::{ObservedEvent, WatchSet};
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::tick::{TickResolution, DigitalTick as DigitalTick};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::limits::DigitalLimits;

use crate::protocol::{
    AcceptedSolution, AdvanceOutcome, AnalogSide, AttemptOutcome, DeliveredChange, DigitalSide, InstantDelivery, SideHorizon, HostContext, InstantMode, SideLandingCause,
    SideObservation, SideObservations, ObservationKind, SideOrigin, InstantOutcome, ProposalBound, Protocol, Restart, ShadowOutcome, Sink, SinkInterest, StepObserver, StepView, Tick, Waiter,
    AnalogCopySlot, EventNetId, NetId,
};
use crate::analyses::dc::DcSolver;
use crate::analyses::transient::{DeviceMark, DeviceRun, TransientSolver};
use crate::circuit::bind::{BindBound, NameMap};
use crate::circuit::result::{ReentryState, TransientStep};

impl From<DigitalLandingCause> for SideLandingCause {
    /// The seam's copy of the digital engine's cause, variant for variant.
    fn from(cause: DigitalLandingCause) -> SideLandingCause {
        match cause {
            DigitalLandingCause::AnalogReadChanged => SideLandingCause::AnalogReadChanged,
            DigitalLandingCause::ContinuousRead => SideLandingCause::ContinuousRead,
            DigitalLandingCause::DeclaredReach => SideLandingCause::DeclaredReach,
            DigitalLandingCause::Irreversible => SideLandingCause::Irreversible,
            DigitalLandingCause::HostWaiter => SideLandingCause::HostWaiter,
        }
    }
}




/// The discrete side's settled state at the top of a transient step: the
/// engine's checkpoint and every net's bytes, which the analog side attaches
/// to the step accepted before it (each step is a full circuit state).
pub(crate) type Settled = Rc<RefCell<Option<(EngineCheckpoint, Vec<Vec<u8>>)>>>;

/// The discrete side: the digital engine, with the slot map of bind.
pub(crate) struct DigitalSolverAdapter {
    digital: EngineDigital,
    /// The analog copy's slots of each net an analog function reads (an array net's windows have one each).
    net_slots: HashMap<DigitalNetId, Vec<AnalogCopySlot>>,
    /// The net behind each slot.
    slot_nets: Vec<DigitalNetId>,
    /// The elements `(first, length)` of its array net each slot holds; `None` for a whole net.
    slot_windows: Vec<Option<(u32, u32)>>,
    /// Where each slot's bytes lie in the bytes the engine hands the analog side for its net (`Digital::read_analog`): the range of
    /// the window's elements among the net's windows, `None` for a net that is no array (all of its bytes).
    slot_ranges: Vec<Option<Range<usize>>>,
    /// The bytes of each slot as the analog copy holds them: bind seeded the
    /// copy with each net's `init`, so a boundary is a slot whose bytes differ
    /// from it (the engine's own store starts at zero).
    copy: Vec<Vec<u8>>,
    /// Host commits made at the start of the analysis (its kind's global).
    on_start: Vec<(DigitalNetId, Vec<u8>)>,
    /// Where each mark also leaves the settled state (a transient's steps).
    settled: Option<Settled>,
    /// The engine was rewound since the last mark: the next mark finds the state the last one
    /// copied, which the step already carries, so it is not copied again.
    rewound: bool,
    /// The microstep bound of the engine, named when an instant does not go quiet.
    microsteps: usize,
    /// The nets the host wrote since the point before this one, with the values they held (`BindBound::host_changes`),
    /// when this analysis continues a sweep.
    changes: Vec<(DigitalNetId, Vec<u8>)>,
    /// Why the run is refused, when the sink asked to read what a fused circuit does not observe: `start` reports it.
    refusal: Option<String>,
}

impl DigitalSolverAdapter {
    /// An instant that does not go quiet (`E0501`) as the owner reports it, naming
    /// the bound it ran into: the engine's own text names the nets and the tick, not the bound.
    pub(crate) fn instant_error(e: DigitalError, microsteps: usize) -> AnalogError {
        match e {
            DigitalError::NotQuiet { .. } => AnalogError::simple(SolverDomain::Digital, format!("{e} (the bound is {microsteps} microsteps)")),
            other => DigitalSolverAdapter::digital_error(other),
        }
    }

    /// A digital failure as the owner reports it (the text keeps every typed field).
    pub(crate) fn digital_error(e: DigitalError) -> AnalogError {
        if let DigitalError::Unsettled { tick, drives, .. } = e {
            return AnalogError::Unsettled { domain: SolverDomain::Digital, tick, drives };
        }
        AnalogError::simple(SolverDomain::Digital, e.to_string())
    }

    /// A `Digital` over an empty plan: what `Bound` holds while a run owns the real one.
    pub(crate) fn empty_digital(seconds_per_tick: f64) -> Result<EngineDigital> {
        let plan = DigitalPlan::bind(Vec::new(), Vec::new(), TickResolution { seconds_per_tick }).map_err(DigitalSolverAdapter::digital_error)?;
        Ok(EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default()))
    }

    /// The discrete side of `digital` for the analysis whose linkage is `analysis` (`AnalysisDc`,
    /// `AnalysisTransient`, `AnalysisAc` or `AnalysisNoise`).
    pub(crate) fn new(digital: EngineDigital, bound: &BindBound, analysis: LinkageKind) -> Result<DigitalSolverAdapter> {
        let names: &NameMap = &bound.names;
        let written = |net: DigitalNetId| {
            bound
                .host_writes
                .iter()
                .rev()
                .chain(bound.temperature.iter())
                .find(|(n, _)| *n == net)
                .map(|(_, b)| b.clone())
        };
        let copy = names
            .slot_nets
            .iter()
            .enumerate()
            .map(|(slot, n)| {
                let spec = &digital.plan().nets[n.0 as usize];
                let whole = written(*n).unwrap_or_else(|| spec.initial_value.clone());
                NameMap::window_bytes(&spec.name, names.slot_windows[slot], &whole, spec.size)
            })
            .collect::<Result<Vec<_>>>()?;
        let mut net_slots: HashMap<DigitalNetId, Vec<AnalogCopySlot>> = HashMap::new();
        for (slot, net) in names.slot_nets.iter().enumerate() {
            net_slots.entry(*net).or_default().push(AnalogCopySlot(slot as u32));
        }
        let on_start = bound
            .analyses
            .iter()
            .filter(|(g, _, _)| *g == analysis)
            .map(|(_, n, b)| (*n, b.clone()))
            .chain(bound.temperature.iter().cloned())
            .chain(bound.host_writes.iter().cloned())
            .collect();
        let mut slot_ranges: Vec<Option<Range<usize>>> = vec![None; names.slot_nets.len()];
        for (net, spec) in digital.plan().nets.iter().enumerate().filter(|(_, spec)| spec.count > 0) {
            let mut base = 0usize;
            for (slot, _, length) in names.array_slots(DigitalNetId(net as u32), spec.count) {
                let bytes = length as usize * spec.size as usize;
                slot_ranges[slot.position()] = Some(base..base + bytes);
                base += bytes;
            }
        }
        Ok(DigitalSolverAdapter { digital, net_slots, slot_nets: names.slot_nets.clone(), slot_windows: names.slot_windows.clone(), slot_ranges, copy, on_start, settled: None, rewound: false, microsteps: bound.microsteps, changes: Vec::new(), refusal: None })
    }

    /// This side as the next point of a sweep: the engine holds what the point before left, `changes` are the nets the
    /// host wrote since, with the values they held, and the analog copy holds what the engine's nets read now.
    pub(crate) fn continuing(mut self, changes: Vec<(DigitalNetId, Vec<u8>)>) -> Result<DigitalSolverAdapter> {
        if self.digital.is_running() {
            for slot in 0..self.slot_nets.len() {
                let whole = self.digital.read_analog(self.slot_nets[slot]);
                self.copy[slot] = self.slot_of_bytes(slot, &whole)?;
            }
        }
        self.changes = changes;
        Ok(self)
    }

    /// Each mark also leaves the settled state in `settled`.
    pub(crate) fn record_settled(&mut self, settled: Settled) {
        self.settled = Some(settled);
    }

    /// The engine, back to its owner.
    pub(crate) fn into_digital(self) -> EngineDigital {
        self.digital
    }

    /// The bytes of `slot` within `net_bytes`, the bytes the engine handed the analog side for its net: an internal error naming the
    /// net and the window when they lie outside them.
    fn slot_of_bytes(&self, slot: usize, net_bytes: &[u8]) -> Result<Vec<u8>> {
        let net = self.slot_nets[slot];
        match &self.slot_ranges[slot] {
            None => Ok(net_bytes.to_vec()),
            Some(range) => net_bytes.get(range.clone()).map(<[u8]>::to_vec).ok_or_else(|| {
                let window = self.slot_windows[slot].map_or_else(|| "the whole net".to_string(), |(first, length)| format!("elements {first}..{}", first + length));
                AnalogError::simple(
                    SolverDomain::Digital,
                    format!("internal error: the analog copy's window ({window}) of net `{}` lies outside the {} bytes the engine delivered", self.digital.net_name(net), net_bytes.len()),
                )
            }),
        }
    }

    /// The engine's checkpoint and every net's bytes in it.
    pub(crate) fn state(&self) -> (EngineCheckpoint, Vec<Vec<u8>>) {
        let nets = (0..self.digital.plan().nets.len()).map(|i| self.digital.read_analog(DigitalNetId(i as u32))).collect();
        (self.digital.checkpoint(), nets)
    }

    /// Puts the engine back to a captured checkpoint whose nets hold `nets`;
    /// the analog copy then holds what they hold: returns each slot's bytes.
    pub(crate) fn resume(&mut self, checkpoint: &EngineCheckpoint, nets: &[Vec<u8>]) -> Result<Vec<(AnalogCopySlot, Vec<u8>)>> {
        self.digital.restore(checkpoint);
        let mut slots = Vec::with_capacity(self.slot_nets.len());
        for slot in 0..self.slot_nets.len() {
            let bytes = self.slot_of_bytes(slot, &nets[self.slot_nets[slot].0 as usize])?;
            self.copy[slot].clone_from(&bytes);
            slots.push((AnalogCopySlot(slot as u32), bytes));
        }
        Ok(slots)
    }

    /// The nets of `nets` whose bytes differ from the analog side's copy, as the boundary slots
    /// they are; the copy takes the new bytes, as the analog side will once they are delivered.
    fn changed_slots(&mut self, nets: Vec<(DigitalNetId, Vec<u8>)>) -> Result<Vec<DeliveredChange>> {
        let mut boundary = Vec::new();
        for (net, whole) in nets {
            for slot in self.net_slots[&net].clone() {
                let bytes = self.slot_of_bytes(slot.position(), &whole)?;
                if self.copy[slot.position()] != bytes {
                    self.copy[slot.position()].clone_from(&bytes);
                    boundary.push(DeliveredChange { slot, bytes });
                }
            }
        }
        Ok(boundary)
    }

    /// The values an instant passed through (`EngineOutcome::passing`) as the slots they are. The copy
    /// does not take them: they reach the analog side for the zero-width solve only.
    /// An array net gives one per window an analog function reads.
    fn passing_slots(&self, nets: Vec<(DigitalNetId, Vec<u8>)>) -> Result<Vec<DeliveredChange>> {
        let mut passing = Vec::new();
        for (net, whole) in nets {
            for slot in &self.net_slots[&net] {
                passing.push(DeliveredChange { slot: *slot, bytes: self.slot_of_bytes(slot.position(), &whole)? });
            }
        }
        Ok(passing)
    }

    /// Adds to `boundary` each slot that `passing` moves away from the copy and the instant left
    /// where it began (a pulse): after the zero-width solve, the analog side takes the copy's bytes back.
    fn restore_passed(&self, passing: &[DeliveredChange], boundary: &mut Vec<DeliveredChange>) {
        for passed in passing {
            let kept = &self.copy[passed.slot.position()];
            if passed.bytes != *kept && !boundary.iter().any(|b| b.slot == passed.slot) {
                boundary.push(DeliveredChange { slot: passed.slot, bytes: kept.clone() });
            }
        }
    }
}

impl DigitalSide for DigitalSolverAdapter {
    type Mark = DigitalMark;

    fn start(&mut self, at: Tick) -> Result<()> {
        if let Some(refusal) = &self.refusal {
            return Err(AnalogError::simple(SolverDomain::Digital, refusal.clone()));
        }
        self.digital.start_at(DigitalTick(at)).map_err(DigitalSolverAdapter::digital_error)?;
        for (net, bytes) in &self.on_start {
            // A param bound before the run holds that value from the start: it is no change (§5.3.1).
            if self.digital.plan().nets[net.0 as usize].param {
                self.digital.seed_param(*net, bytes);
            } else {
                // a value the host gave before the run is the carrier's initial value (§5.3, D8)
                self.digital.expect_initial(*net);
                self.digital.host_commit(*net, 0, bytes, DigitalTick(at)).map_err(DigitalSolverAdapter::digital_error)?;
            }
        }
        match self.digital.failed_check_at_start().map_err(DigitalSolverAdapter::digital_error)? {
            Some(check) => Err(AnalogError::simple(SolverDomain::Digital, format!("E0317: the where condition {check} is false for the params the run starts with"))),
            None => Ok(()),
        }
    }

    /// The next point of a sweep (§16.1 rules 1 and 2): nothing starts again; what the host changed for the point is
    /// committed at microstep 0 of `at`. A side whose engine never started (the write made the circuit anew) starts.
    fn continue_point(&mut self, at: Tick) -> Result<()> {
        if !self.digital.is_running() {
            return self.start(at);
        }
        for (net, before) in std::mem::take(&mut self.changes) {
            let Some((_, bytes)) = self.on_start.iter().rev().find(|(n, _)| *n == net) else { continue };
            // a param the engine was seeded with when the host wrote it holds its old value again, so that the commit
            // is the change it is (`changed()`, and the definitions that read it)
            if self.digital.plan().nets[net.0 as usize].param {
                self.digital.seed_param(net, &before);
            }
            self.digital.host_commit(net, 0, bytes, DigitalTick(at)).map_err(DigitalSolverAdapter::digital_error)?;
        }
        Ok(())
    }

    fn settle_definitions(&mut self, at: Tick, limit: SideHorizon) -> Result<Vec<DeliveredChange>> {
        let limit = DigitalHorizon { stop: DigitalTick(limit.stop), crossing: DigitalTick(limit.crossing) };
        let mode = EngineMode { is_static: true, settle: false };
        let changed = self.digital.settle_definitions(DigitalTick(at), limit, mode).map_err(DigitalSolverAdapter::digital_error)?;
        self.changed_slots(changed)
    }

    fn next_due(&self) -> Option<Tick> {
        self.digital.next_due().map(|t| t.0)
    }

    fn advance(&mut self, to: Tick, delivery: &mut dyn InstantDelivery) -> Result<AdvanceOutcome> {
        loop {
            let microsteps = self.microsteps;
            match self.digital.advance_instant(DigitalTick(to)).map_err(|e| DigitalSolverAdapter::instant_error(e, microsteps))? {
                AdvanceStep::Ran(tick) => delivery.instant_finished(tick.0, &mut |out| self.drain(out)),
                AdvanceStep::Reached => return Ok(AdvanceOutcome::Reached),
                AdvanceStep::Landing { tick, cause } => return Ok(AdvanceOutcome::Landing { tick: tick.0, cause: cause.into() }),
                AdvanceStep::Final(tick) => return Ok(AdvanceOutcome::Final(tick.0)),
            }
        }
    }

    fn fire(&mut self, net: EventNetId, at: Tick) -> Result<()> {
        self.digital.fire(DigitalNetId(net.0), DigitalTick(at)).map_err(DigitalSolverAdapter::digital_error)
    }

    fn reopen(&mut self, at: Tick, next_microstep: bool) {
        self.digital.reopen(DigitalTick(at), next_microstep);
    }

    fn is_idle_at(&self, at: Tick) -> bool {
        self.digital.is_idle_at(DigitalTick(at))
    }

    fn pass_instant(&mut self, at: Tick) {
        self.digital.pass_instant(DigitalTick(at));
    }

    fn run_instant(&mut self, at: Tick, samples: &[f64], limit: SideHorizon, mode: InstantMode) -> Result<InstantOutcome> {
        let limit = DigitalHorizon { stop: DigitalTick(limit.stop), crossing: DigitalTick(limit.crossing) };
        let mode = EngineMode { is_static: mode.is_static, settle: mode.settle };
        let microsteps = self.microsteps;
        let out = self.digital.run_instant(DigitalTick(at), samples, limit, mode).map_err(|e| DigitalSolverAdapter::instant_error(e, microsteps))?;
        // read against the copy as it stood before the instant, so it is taken first
        let passing = self.passing_slots(out.passing)?;
        let mut boundary = self.changed_slots(out.boundary)?;
        self.restore_passed(&passing, &mut boundary);
        let host_events = out.host_events.iter().map(|n| EventNetId(n.0)).collect();
        let settle_boundary = self.changed_slots(out.settle_boundary)?;
        Ok(InstantOutcome { boundary, host_param_write: out.host_param_write, finish: out.finish, host_events, settle_boundary, passing })
    }

    fn land_settle_commits(&mut self, tick: Tick) {
        self.digital.land_settle_commits(DigitalTick(tick));
    }

    fn drop_settle_commits(&mut self) {
        self.digital.drop_settle_commits();
    }

    /// The engine's journal mark: no net is copied. The full copy and every net's bytes are
    /// taken only where a re-entry state is recorded (`settled`), once per accepted step: the
    /// retry of a rejected attempt starts from the state its rewind restored, which the first
    /// attempt's copy already holds.
    fn mark(&mut self) -> DigitalMark {
        if let Some(settled) = &self.settled
            && !self.rewound
        {
            let nets = (0..self.digital.plan().nets.len()).map(|i| self.digital.read_analog(DigitalNetId(i as u32))).collect();
            *settled.borrow_mut() = Some((self.digital.checkpoint(), nets));
        }
        self.rewound = false;
        self.digital.mark()
    }

    fn restore(&mut self, mark: &DigitalMark) {
        self.digital.rewind(mark);
        self.rewound = true;
    }

    fn release(&mut self, mark: DigitalMark) {
        self.digital.release(mark);
    }

    fn shadow(&self, net: NetId, offset: u32, bytes: &[u8]) -> Result<ShadowOutcome> {
        Ok(match self.digital.shadow(DigitalNetId(net.0), offset, bytes).map_err(DigitalSolverAdapter::digital_error)? {
            DigitalShadow::Accept => ShadowOutcome::Accept,
            DigitalShadow::Refused { check } => ShadowOutcome::Refused { check },
            DigitalShadow::Reshape { instance } => ShadowOutcome::Reshape { instance },
        })
    }

    fn host_commit(&mut self, net: NetId, offset: u32, bytes: &[u8], at: Tick) -> Result<()> {
        self.digital.host_commit(DigitalNetId(net.0), offset, bytes, DigitalTick(at)).map_err(DigitalSolverAdapter::digital_error)
    }

    fn net(&self, id: NetId) -> Option<&[u8]> {
        ((id.0 as usize) < self.digital.plan().nets.len()).then(|| self.digital.read(DigitalNetId(id.0)))
    }

    fn net_bytes(&self, id: NetId) -> Option<std::borrow::Cow<'_, [u8]>> {
        let spec = self.digital.plan().nets.get(id.0 as usize)?;
        if spec.count == 0 {
            return self.net(id).map(std::borrow::Cow::Borrowed);
        }
        // an array net: every element, an element never committed at its initial value
        let mut bytes = Vec::with_capacity(spec.count as usize * spec.size as usize);
        for element in 0..spec.count {
            bytes.extend_from_slice(self.digital.read_element(DigitalNetId(id.0), element));
        }
        Some(std::borrow::Cow::Owned(bytes))
    }

    fn net_name(&self, slot: AnalogCopySlot) -> String {
        self.digital.net_name(self.slot_nets[slot.position()])
    }

    fn wait(&mut self, net: EventNetId) {
        self.digital.wait(DigitalNetId(net.0));
    }

    fn watch(&mut self, interest: &SinkInterest) {
        let watch = match interest {
            SinkInterest::Everything if self.digital.plan().holds_units() => {
                self.refusal = Some(
                    "a sink that reads everything is refused on a fused circuit: the commits of a fused member are not observed as the unfused run observes them; \
                     run with fusion set to Members (`RequestOptions::fusion`), or give the sink a selected interest"
                        .to_string(),
                );
                WatchSet::everything()
            }
            SinkInterest::Everything => WatchSet::everything(),
            SinkInterest::Selected { nets, streams, commits, .. } => WatchSet::selecting(self.digital.plan().observation_names(), nets, streams, *commits),
        };
        self.digital.watch(watch);
    }

    fn drain(&mut self, out: &mut SideObservations) {
        let seconds_per_tick = self.digital.plan().resolution.seconds_per_tick;
        let names = std::sync::Arc::clone(self.digital.plan().observation_names());
        self.digital.drain_each(|plan, event| {
            let mut o = out.reused();
            let mut bytes = o.take_bytes();
            names.write_name(&event, &mut o.path);
            let (at, kind) = match event {
                ObservedEvent::Change { at, bytes: changed, .. } => {
                    bytes.extend_from_slice(changed);
                    (at.0, ObservationKind::Change { bytes })
                }
                // a firing is a crossing when its net is a crossing's
                ObservedEvent::Fire { net, at } if plan.nets[net.0 as usize].crossing => (at.0, ObservationKind::Crossing),
                ObservedEvent::Fire { at, .. } => (at.0, ObservationKind::Change { bytes }),
                ObservedEvent::Commit { reaction, statement, made, due, .. } => {
                    let due = due.map_or(Tick::MAX, |d| d.0.0);
                    (made.0, ObservationKind::Commit { reaction, statement, made: made.0.0, due, bytes })
                }
                ObservedEvent::Record { reaction, statement, at, bytes: recorded, .. } => {
                    bytes.extend_from_slice(recorded);
                    (at.0, ObservationKind::Record { site: Some((reaction, statement)), bytes })
                }
            };
            o.analysis = Default::default();
            o.time = at.0 as f64 * seconds_per_tick;
            o.kind = kind;
            out.push(o);
        });
    }
}




/// The analog side of an operating point: the DC driver's plan and the assembly.
pub(crate) struct EquilibriumSide<'s, 'c> {
    pub(crate) dc: &'s mut DcSolver<'c>,
    /// The last equilibrium solution.
    pub(crate) solution: Option<ndarray::Array1<f64>>,
}

impl EquilibriumSide<'_, '_> {
    /// The bound device assembly used by the equilibrium driver.
    fn bound(&mut self) -> &mut BindBound {
        &mut self.dc.system.circuit.abi
    }
}

impl AnalogSide for EquilibriumSide<'_, '_> {
    type Mark = AssemblySnapshot;

    fn has_unknowns(&self) -> bool {
        self.dc.system.circuit.netlist().max_index().is_some()
    }

    fn propose(&mut self, _now: f64, _stop: f64, _next_due: Option<f64>) -> f64 {
        unreachable!("an operating point takes no step")
    }

    fn deliver(&mut self, boundary: &[DeliveredChange], _restart: Restart) {
        let bound = self.bound();
        for b in boundary {
            bound.analog.set_discrete(b.slot.0, &b.bytes);
        }
    }

    fn attempt(&mut self, _to: f64, _landing: bool) -> Result<AttemptOutcome> {
        unreachable!("an operating point takes no step")
    }

    fn accept(&mut self) -> Result<AcceptedSolution> {
        unreachable!("an operating point takes no step")
    }

    fn zero_width(&mut self) -> Result<Option<AcceptedSolution>> {
        unreachable!("an operating point reads no passed value (an equilibrium holds no state)")
    }

    fn equilibrium(&mut self) -> Result<AcceptedSolution> {
        let x = self.dc.equilibrium(self.solution.is_none())?;
        let amb = self.dc.system.ambient();
        let (acc, _cap) = self.bound().accepted(x.as_slice().expect("a contiguous solution"), amb)?;
        self.solution = Some(x);
        Ok(acc)
    }

    fn mark(&self) -> AssemblySnapshot {
        self.dc.system.circuit.abi.analog.snapshot()
    }

    fn restore(&mut self, mark: &AssemblySnapshot) {
        self.bound().analog.restore(mark);
    }

    fn drain_traces(&mut self, out: &mut Vec<SideObservation>) {
        self.bound().drain_traces(0.0, out);
    }
}

/// The analog side of a transient: the transient driver and the assembly.
pub(crate) struct TransientSide<'s, 'a> {
    pub(crate) tran: &'s mut TransientSolver<'a>,
    pub(crate) run: DeviceRun,
    /// The discrete side's state at the top of each step.
    pub(crate) settled: Settled,
}

impl TransientSide<'_, '_> {
    /// After the operating point: the history rows and the recorded start.
    pub(crate) fn begin(&mut self) -> Result<()> {
        self.tran.device_begin(&mut self.run)
    }

    /// Instead of the operating point: the captured step's solution and
    /// histories; returns the continuous values reactions read there.
    pub(crate) fn resume(&mut self, step: &TransientStep, state: &ReentryState) -> Result<Vec<f64>> {
        self.tran.device_resume(&mut self.run, step, state)
    }

    /// The recorded start carries the state a later run re-enters from.
    pub(crate) fn mark_start(&mut self, digital: EngineCheckpoint, nets: Vec<Vec<u8>>) {
        self.tran.device_mark_start(&mut self.run, digital, nets);
    }
}

impl AnalogSide for TransientSide<'_, '_> {
    type Mark = DeviceMark;

    fn has_unknowns(&self) -> bool {
        self.tran.device_has_unknowns()
    }

    /// The step's end; the stop's tick (`stop`) when the step ends at the stop, which may be exact and lie just
    /// before that tick (§15): the protocol floors a proposal, and would take the tick below it.
    fn propose(&mut self, _now: f64, stop: f64, next_due: Option<f64>) -> f64 {
        let end = self.tran.device_propose(&mut self.run, next_due);
        if end == self.run.stop() { stop } else { end }
    }

    fn proposal_bound(&self) -> ProposalBound {
        self.run.proposal_bound()
    }

    fn deliver(&mut self, boundary: &[DeliveredChange], restart: Restart) {
        self.tran.device_deliver(&mut self.run, boundary, restart);
    }

    fn attempt(&mut self, to: f64, landing: bool) -> Result<AttemptOutcome> {
        // Nothing has moved since the protocol's mark: the step accepted last
        // takes the settled state as its re-entry state.
        if let Some((digital, nets)) = self.settled.borrow_mut().take() {
            self.tran.device_capture(&mut self.run, digital, nets);
        }
        self.tran.device_attempt(&mut self.run, to, landing)
    }

    fn accept(&mut self) -> Result<AcceptedSolution> {
        self.tran.device_accept(&mut self.run)
    }

    fn zero_width(&mut self) -> Result<Option<AcceptedSolution>> {
        self.tran.device_zero_width(&mut self.run)
    }

    fn equilibrium(&mut self) -> Result<AcceptedSolution> {
        let (x, amb) = self.tran.device_op_round(&mut self.run)?;
        let (acc, cap) = self.tran.device_bound().accepted(x.as_slice().expect("a contiguous solution"), amb)?;
        self.run.set_cap(cap);
        Ok(acc)
    }

    fn mark(&self) -> DeviceMark {
        self.tran.device_mark()
    }

    fn restore(&mut self, mark: &DeviceMark) {
        self.tran.device_restore(mark);
    }

    fn rebase(&mut self, origin: SideOrigin) {
        self.run.rebase(origin);
    }

    fn retake(&mut self, mark: &DeviceMark) {
        self.tran.device_revoke_acceptance(&mut self.run);
        self.tran.device_restore(mark);
    }

    fn drain_traces(&mut self, out: &mut Vec<SideObservation>) {
        let time = self.run.attempted();
        self.tran.device_bound().drain_traces(time, out);
    }

    fn solution(&self) -> &[f64] {
        self.tran.device_solution()
    }

    fn operating_point_variable(&self, instance: &str, name: &str) -> Option<&[u8]> {
        self.tran.device_variable(instance, name)
    }

    fn term_value(&self, instance: &str, term: &str) -> Option<f64> {
        self.tran.device_flow(instance, term)
    }

    fn step_time(&self) -> Option<f64> {
        self.has_unknowns().then(|| self.run.accepted_time())
    }
}

/// The host's one sink where the solver keeps it, behind a cell every run of the solver writes through.
/// The sink's own lifetime is not part of the trait, so what an analysis borrows may be shorter than it.
pub(crate) trait SinkCell {
    /// Hands the sink an observation.
    fn observe(&self, o: &SideObservation);

    /// What the sink reads.
    fn interest(&self) -> SinkInterest;
}

impl SinkCell for RefCell<Box<dyn Sink + '_>> {
    fn observe(&self, o: &SideObservation) {
        self.borrow_mut().observe(o);
    }

    fn interest(&self) -> SinkInterest {
        self.borrow().interest()
    }
}

/// The host's sink seen by a transient that an analysis runs only to reach its operating point: what is observed at
/// the start time, the operating point's, reaches the sink, and what comes after it does not.
pub(crate) struct AtStartSink<'s>(pub(crate) &'s dyn SinkCell);

impl SinkCell for AtStartSink<'_> {
    fn observe(&self, o: &SideObservation) {
        if o.time == 0.0 {
            self.0.observe(o);
        }
    }

    fn interest(&self) -> SinkInterest {
        self.0.interest()
    }
}

/// The host's sink and waiters (`Solver::with_sink`, `Solver::on_event`),
/// lent to every analysis a solver runs and forwarded to each run's protocol.
#[derive(Clone, Default)]
pub(crate) struct HostHooks<'s> {
    /// The solver's sink, borrowed for as long as the analysis.
    pub(crate) sink: Option<&'s dyn SinkCell>,
    /// Waiters by event net name.
    pub(crate) waiters: Vec<(String, Rc<RefCell<Waiter>>)>,
    /// The host's observer of accepted steps (a transient's).
    pub(crate) observer: Option<Rc<RefCell<Box<dyn StepObserver>>>>,
}

/// The solver's sink as one run's protocol owns it.
struct SharedSink<'s>(&'s dyn SinkCell);

impl Sink for SharedSink<'_> {
    fn observe(&mut self, o: &SideObservation) {
        self.0.observe(o);
    }

    fn interest(&self) -> SinkInterest {
        self.0.interest()
    }
}

/// An observer every run shares.
struct SharedObserver(Rc<RefCell<Box<dyn StepObserver>>>);

impl StepObserver for SharedObserver {
    fn step(&mut self, step: &StepView<'_>) {
        self.0.borrow_mut().step(step);
    }
}

impl<'s> HostHooks<'s> {
    /// The hooks of one analysis: the waiters and the observer of `kept`, and the solver's `sink` borrowed.
    pub(crate) fn lend<'o>(kept: &HostHooks<'static>, sink: &'s Option<RefCell<Box<dyn Sink + 'o>>>) -> HostHooks<'s> {
        let mut hooks: HostHooks<'s> = kept.clone();
        hooks.sink = sink.as_ref().map(|cell| cell as &dyn SinkCell);
        hooks
    }

    /// The net of each waiter, by name.
    pub(crate) fn nets(&self, bound: &BindBound) -> Result<Vec<EventNetId>> {
        self.waiters
            .iter()
            .map(|(name, _)| {
                bound.names.nets.get(&format!("net:{name}")).map(|n| EventNetId(n.0)).ok_or_else(|| {
                    AnalogError::simple(SolverDomain::Digital, format!("a host waiter names no event net `{name}`"))
                })
            })
            .collect()
    }

    /// Installs the sink and the waiters (on `nets`, from `nets`) on a run's protocol.
    pub(crate) fn install<D: DigitalSide, A: AnalogSide>(
        &self,
        mut p: Protocol<'s, D, A>,
        nets: &[EventNetId],
    ) -> Protocol<'s, D, A> {
        if let Some(sink) = self.sink {
            p = p.with_sink(Box::new(SharedSink(sink)));
        }
        if let Some(observer) = &self.observer {
            p = p.with_step_observer(Box::new(SharedObserver(Rc::clone(observer))));
        }
        for ((_, waiter), net) in self.waiters.iter().zip(nets) {
            let waiter = Rc::clone(waiter);
            p.on_event(*net, Box::new(move |cx: &mut HostContext<'_>| (waiter.borrow_mut())(cx)));
        }
        p
    }
}

//! The discrete side of the protocol over the digital engine: `DigitalSolverAdapter` converts and forwards, and keeps the
//! analog copy's slot map.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};
use piperine_digital_solver::advance::AdvanceStep;
use piperine_digital_solver::engine::{
    EngineCheckpoint, EngineDigital, EngineHorizon as DigitalHorizon, EngineMode, EngineShadow as DigitalShadow, Mark as DigitalMark,
};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::host_watch::{HostWatch, WatchCondition};
use piperine_digital_solver::landing::{DigitalLandingCause, TimePointRule};
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::observe::{ObservedEvent, WatchSet};
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

use crate::circuit::bind::{BindBound, NameMap};
use crate::circuit::forceable::{BoundForce, ForceableNode};
use crate::protocol::{
    AdvanceOutcome, AnalogCopySlot, CancelFlags, DeliveredChange, DigitalSide, DigitalWaits, DigitalWatchCondition, EventNetId, HostPlace, HostStop, HostWork, ClosedCrossings, InstantDelivery, InstantMode, InstantOutcome, NetId, ObservationKind, ShadowOutcome,
    SideHorizon, SideLandingCause, SideObservations, SinkInterest, Tick,
};

impl From<DigitalLandingCause> for SideLandingCause {
    /// The seam's copy of the digital engine's cause, variant for variant.
    fn from(cause: DigitalLandingCause) -> SideLandingCause {
        match cause {
            DigitalLandingCause::AnalogReadChanged => SideLandingCause::AnalogReadChanged,
            DigitalLandingCause::ContinuousRead => SideLandingCause::ContinuousRead,
            DigitalLandingCause::DeclaredReach => SideLandingCause::DeclaredReach,
            DigitalLandingCause::Irreversible => SideLandingCause::Irreversible,
            DigitalLandingCause::HostWaiter => SideLandingCause::HostWaiter,
            DigitalLandingCause::HostStop => SideLandingCause::HostStop,
            DigitalLandingCause::HostCancel => SideLandingCause::HostCancel,
            DigitalLandingCause::Observed => SideLandingCause::Observed,
        }
    }
}

/// The discrete side's settled state at the top of a transient step: the
/// engine's checkpoint and every net's bytes, which the analog side attaches
/// to the step accepted before it (each step is a full circuit state).
pub(crate) type Settled = Arc<Mutex<Option<(EngineCheckpoint, Vec<Vec<u8>>)>>>;

/// The discrete side: the digital engine, with the slot map of bind.
pub(crate) struct DigitalSolverAdapter {
    digital: EngineDigital,
    /// The analog copy's slots of each net an analog function reads (an array net's windows have one each).
    net_slots: HashMap<DigitalNetId, Vec<AnalogCopySlot>>,
    /// The net behind each slot.
    slot_nets: Vec<DigitalNetId>,
    /// The first net of the nodes the host may hold (`NameMap::forces`), the last nets of the plan; past every net when
    /// there is none. A sink reads the force or the release of one as its node's, and no change of it.
    first_force_net: DigitalNetId,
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
        if let DigitalError::HostWrite { net, reason } = &e
            && let Some(node) = ForceableNode::held_by(net)
        {
            return AnalogError::simple(SolverDomain::Digital, format!("node `{node}`: {reason}"));
        }
        AnalogError::simple(SolverDomain::Digital, e.to_string())
    }

    /// A `Digital` over an empty plan: what `Bound` holds while a run owns the real one.
    pub(crate) fn empty_digital(seconds_per_tick: f64) -> Result<EngineDigital> {
        let plan = DigitalPlan::bind(Vec::new(), Vec::new(), TickResolution { seconds_per_tick }).map_err(DigitalSolverAdapter::digital_error)?;
        Ok(EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default()))
    }

    /// The discrete side of `digital` for the analysis whose linkages are `analyses` (`AnalysisDc`,
    /// `AnalysisTransient`, `AnalysisAc` or `AnalysisNoise`, and `AnalysisDcSweep` beside `AnalysisDc` at a point of a DC
    /// sweep): each of their globals holds at the start.
    pub(crate) fn new(digital: EngineDigital, bound: &BindBound, analyses: &[LinkageKind]) -> Result<DigitalSolverAdapter> {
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
                match written(*n).or_else(|| bound.analysis_value(*n, &spec.initial_value, analyses)) {
                    Some(whole) => NameMap::window_bytes(&spec.name, names.slot_windows[slot], &whole, spec.size),
                    None => names.initial_slot_bytes(slot as u32, spec),
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let mut net_slots: HashMap<DigitalNetId, Vec<AnalogCopySlot>> = HashMap::new();
        for (slot, net) in names.slot_nets.iter().enumerate() {
            net_slots.entry(*net).or_default().push(AnalogCopySlot(slot as u32));
        }
        let on_start = bound
            .analyses
            .iter()
            .filter(|(g, _, _)| analyses.contains(g))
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
        let first_force_net = names.forces.first().map_or(DigitalNetId(u32::MAX), |force| force.net);
        Ok(DigitalSolverAdapter { digital, net_slots, slot_nets: names.slot_nets.clone(), first_force_net, slot_windows: names.slot_windows.clone(), slot_ranges, copy, on_start, settled: None, rewound: false, microsteps: bound.microsteps, changes: Vec::new(), refusal: None })
    }

    /// This side as the next point of a sweep: the engine holds what the point before left, `changes` are the nets the
    /// host wrote since, with the values they held, and the analog copy holds what the engine's nets read now. So does the
    /// assembly of `bound`, which the settle phase of the point before did not reach (§16.1 rule 4).
    pub(crate) fn continuing(mut self, bound: &mut BindBound, changes: Vec<(DigitalNetId, Vec<u8>)>) -> Result<DigitalSolverAdapter> {
        if self.digital.is_running() {
            for slot in 0..self.slot_nets.len() {
                let whole = self.digital.read_analog(self.slot_nets[slot]);
                self.copy[slot] = self.slot_of_bytes(slot, &whole)?;
                if bound.analog.discrete(slot as u32) != self.copy[slot].as_slice() {
                    bound.analog.set_discrete(slot as u32, &self.copy[slot]);
                }
            }
        }
        self.changes = changes;
        Ok(self)
    }

    /// Each mark also leaves the settled state in `settled`.
    pub(crate) fn record_settled(&mut self, settled: Settled) {
        self.settled = Some(settled);
    }

    /// The engine, for an analysis at the instant a paused run is at, which sets its state aside here and puts it back.
    /// The analog copy is not told: it holds what it held.
    pub(crate) fn engine_mut(&mut self) -> &mut EngineDigital {
        &mut self.digital
    }

    /// Every slot of the analog copy with the bytes the engine's nets hold for it now. They differ from the copy where a
    /// settle commit was delivered ahead of the time point it lands at (§15 S2).
    pub(crate) fn current_slots(&self) -> Result<Vec<(AnalogCopySlot, Vec<u8>)>> {
        let slots = self.slot_nets.iter().enumerate();
        slots.map(|(slot, net)| Ok((AnalogCopySlot(slot as u32), self.slot_of_bytes(slot, &self.digital.read_analog(*net))?))).collect()
    }

    /// The plan the engine runs.
    pub(crate) fn plan(&self) -> &DigitalPlan {
        self.digital.plan()
    }

    /// Puts the engine in `bound` and what `bound` holds here: called twice, around a question only a bound circuit with
    /// its engine answers.
    pub(crate) fn swap_engine(&mut self, bound: &mut BindBound) {
        std::mem::swap(&mut self.digital, &mut bound.digital);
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

    /// The engine, for a host that reads its plan or checks a write against it while the run is paused.
    pub(crate) fn engine(&self) -> &EngineDigital {
        &self.digital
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
        self.digital.observe_again();
        for (net, bytes) in &self.on_start {
            // A param bound before the run holds that value from the start: it is no change (§5.3.1).
            if self.digital.plan().nets[net.0 as usize].param {
                self.digital.seed_param(*net, bytes);
            } else if *net >= self.first_force_net {
                self.digital.host_force(*net, None, bytes, DigitalTick(at)).map_err(DigitalSolverAdapter::digital_error)?;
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

    fn closed_crossings(&mut self, start: &DigitalMark, end: Tick) -> ClosedCrossings {
        let closed = self.digital.closed_crossings(start, DigitalTick(end));
        let events = |nets: Vec<DigitalNetId>| nets.into_iter().map(|net| EventNetId(net.0)).collect();
        ClosedCrossings { over_the_step: events(closed.over_the_step), at_the_end: events(closed.at_the_end) }
    }

    fn take_observed(&mut self) -> Result<Vec<DeliveredChange>> {
        let changed = self.digital.take_observed();
        self.changed_slots(changed)
    }

    fn heed_cancel(&mut self, flags: Option<CancelFlags>) {
        self.digital.heed_cancel(flags.map(|flags| flags.shared()));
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
        let host_stop = out.host_stop.map(|stop| HostStop { fired: stop.fired, microstep: stop.microstep });
        Ok(InstantOutcome { boundary, host_param_write: out.host_param_write, finish: out.finish, host_events, settle_boundary, passing, host_stop })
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
            *settled.lock().unwrap_or_else(PoisonError::into_inner) = Some((self.digital.checkpoint(), nets));
        }
        self.rewound = false;
        self.digital.mark()
    }

    fn restore(&mut self, mark: &DigitalMark) {
        self.digital.rewind(mark);
        self.digital.observe_again();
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
        self.net_window(id, 0, usize::try_from(spec.count.checked_mul(u64::from(spec.size))?).ok()?)
    }

    fn net_window(&self, id: NetId, offset: u64, length: usize) -> Option<std::borrow::Cow<'_, [u8]>> {
        self.digital.read_window(DigitalNetId(id.0), offset, length)
    }

    fn net_name(&self, slot: AnalogCopySlot) -> String {
        self.digital.net_name(self.slot_nets[slot.position()])
    }

    fn wait(&mut self, net: EventNetId) {
        self.digital.wait(DigitalNetId(net.0));
    }

    fn watch_host(&mut self, waits: &DigitalWaits) {
        let watches = waits
            .watches
            .iter()
            .map(|(index, watch)| {
                let condition = match &watch.condition {
                    DigitalWatchCondition::Change => WatchCondition::Change,
                    DigitalWatchCondition::Rise => WatchCondition::Rise,
                    DigitalWatchCondition::Fall => WatchCondition::Fall,
                    DigitalWatchCondition::Equals(bytes) => WatchCondition::Equals(bytes.clone()),
                    DigitalWatchCondition::Record => WatchCondition::Record,
                };
                (*index, HostWatch { place: (DigitalNetId(watch.place.net.0), watch.place.element), condition })
            })
            .collect();
        self.digital.watch_host(watches, waits.stop.map(DigitalTick));
        self.digital.watch_forces(waits.forces.clone());
    }

    fn stop_first_microstep(&mut self, tick: Tick) {
        self.digital.stop_first_microstep(DigitalTick(tick));
    }

    fn check_host(&self, work: &HostWork, at: Tick) -> Result<()> {
        let checked = match work {
            HostWork::Commit { net, bytes } => self.digital.commit_target(DigitalNetId(net.0), 0, bytes.len()).map(|_| ()),
            HostWork::Force { place, bytes } => self.digital.check_force(DigitalNetId(place.net.0), place.element, bytes.len()),
            HostWork::Release { place } => self.digital.check_release(DigitalNetId(place.net.0), place.element, DigitalTick(at)),
        };
        checked.map_err(DigitalSolverAdapter::digital_error)
    }

    fn force(&mut self, place: HostPlace, bytes: &[u8], at: Tick) -> Result<()> {
        self.digital.host_force(DigitalNetId(place.net.0), place.element, bytes, DigitalTick(at)).map_err(DigitalSolverAdapter::digital_error)
    }

    fn release_force(&mut self, place: HostPlace, at: Tick) -> Result<()> {
        self.digital.host_release(DigitalNetId(place.net.0), place.element, DigitalTick(at)).map_err(DigitalSolverAdapter::digital_error)
    }

    fn last_microstep(&self) -> u32 {
        self.digital.last_microstep()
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
            SinkInterest::Selected { nets, streams, commits, .. } => {
                WatchSet::selecting(self.digital.plan().observation_names(), nets, streams, *commits)
            }
        };
        self.digital.watch(watch);
    }

    fn drain(&mut self, out: &mut SideObservations) {
        let seconds_per_tick = self.digital.plan().resolution.seconds_per_tick;
        let names = Arc::clone(self.digital.plan().observation_names());
        let first_force_net = self.first_force_net;
        self.digital.drain_each(|plan, event| {
            // the force or the release that made it is observed on its own
            if matches!(&event, ObservedEvent::Change { net, .. } if *net >= first_force_net) {
                return;
            }
            let mut o = out.reused();
            let mut bytes = o.take_bytes();
            names.write_name(&event, &mut o.path);
            let (instant, kind) = match event {
                ObservedEvent::Change { at, bytes: changed, .. } => {
                    bytes.extend_from_slice(changed);
                    (at, ObservationKind::Change { bytes })
                }
                // a firing is a crossing when its net is a crossing's
                ObservedEvent::Fire { net, at } if plan.nets[net.0 as usize].crossing => (at, ObservationKind::Crossing),
                ObservedEvent::Fire { at, .. } => (at, ObservationKind::Change { bytes }),
                ObservedEvent::Commit { reaction, statement, made, due, .. } => {
                    let due = due.map_or(Tick::MAX, |d| d.0.0);
                    (made, ObservationKind::Commit { reaction, statement, made: made.0.0, due, bytes })
                }
                ObservedEvent::Record { reaction, statement, at, bytes: recorded, .. } => {
                    bytes.extend_from_slice(recorded);
                    (at, ObservationKind::Record { site: Some((reaction, statement)), bytes })
                }
                ObservedEvent::Force { net, at, bytes: forced, .. } => {
                    BoundForce::rename(&mut o.path);
                    bytes.extend_from_slice(if net >= first_force_net { BoundForce::voltage(forced) } else { forced });
                    (at, ObservationKind::Force { bytes })
                }
                ObservedEvent::Release { at, .. } => {
                    BoundForce::rename(&mut o.path);
                    (at, ObservationKind::Release)
                }
            };
            o.analysis = Default::default();
            o.time = instant.0 .0 as f64 * seconds_per_tick;
            o.microstep = instant.1;
            o.kind = kind;
            out.push(o);
        });
    }
}

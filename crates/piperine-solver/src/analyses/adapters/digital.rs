//! The discrete side of the protocol over the digital engine: `DigitalSolverAdapter` converts and forwards, and keeps the
//! analog copy's slot map.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};
use piperine_digital_solver::shared_bytes::SharedBytes;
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
use piperine_digital_solver::tangent::doubt::ImmediateStatement;
use piperine_digital_solver::tangent::rounding::{RoundedCall, RoundedSite};
use piperine_digital_solver::tangent::{CarrierTangents, ParamSeeds, RecordPlace, RecordTangent, SampleTangents, RealTangent, TangentCause, TangentSeed};
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

use crate::analyses::gradient::{GradientRequest, ImmediateSite, ParamTangent, RoundedPlace};
use crate::circuit::bind::{BindBound, NameMap};
use crate::circuit::forceable::{BoundForce, ForceableNode};
use crate::protocol::{
    AdvanceOutcome, AnalogCopySlot, CancelFlags, ClosedCrossings, DeliveredChange, DigitalSide, DigitalWaits, DigitalWatchCondition, EventNetId,
    HostPlace, HostStop, HostWork, InstantDelivery, InstantMode, InstantMotion, InstantOutcome, MissingGradient, MissingReasons, Motion, NetId,
    ObservationKind, RecordMotion, ShadowOutcome, SideHorizon, SideLandingCause, SideObservations, SinkInterest, SlotMotion, Tick,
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
    copy: Vec<SharedBytes>,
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
    /// Why derivatives of the run are missing; `None` in a run asked for none.
    reasons: Option<MissingReasons>,
    /// The tick of the instant the look-ahead was running when it failed.
    failed_instant: Option<Tick>,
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
                if let Some(initial) = &spec.block {
                    // the engine's own copy of these bytes, when it holds them
                    let bytes = Self::block_bytes(digital.plan(), *n, &bound.host_writes);
                    let held = digital.read_block(*n).filter(|held| ***held == *bytes).unwrap_or(initial);
                    return Ok(if **held == *bytes { held.clone() } else { SharedBytes::from(bytes) });
                }
                match written(*n).or_else(|| bound.analysis_value(*n, &spec.initial_value, analyses)) {
                    Some(whole) => NameMap::window_bytes(&spec.name, names.slot_windows[slot], &whole, spec.size).map(SharedBytes::from),
                    None => names.initial_slot_bytes(slot as u32, spec).map(SharedBytes::from),
                }
            })
            .collect::<Result<Vec<SharedBytes>>>()?;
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
        let (slot_nets, slot_windows) = (names.slot_nets.clone(), names.slot_windows.clone());
        Ok(DigitalSolverAdapter { digital, net_slots, slot_nets, first_force_net, slot_windows, slot_ranges, copy, on_start, settled: None, rewound: false, microsteps: bound.microsteps, changes: Vec::new(), refusal: None, reasons: None, failed_instant: None })
    }

    /// What the copy of slot `slot` holds for `bytes`: of a param net the engine's own copy of them, when it holds those.
    fn held_copy(&self, slot: usize, bytes: Vec<u8>) -> SharedBytes {
        match self.digital.read_block(self.slot_nets[slot]) {
            Some(held) if **held == *bytes => held.clone(),
            _ => SharedBytes::from(bytes),
        }
    }

    /// The bytes the param net `net` starts an analysis with: its initial ones with each write of the host's to a param
    /// of it over them, in the order made.
    fn block_bytes(plan: &DigitalPlan, net: DigitalNetId, writes: &[(DigitalNetId, Vec<u8>)]) -> Vec<u8> {
        let mut bytes = plan.nets[net.0 as usize].initial().to_vec();
        for (written, value) in writes {
            let (held, offset, size) = plan.place_of(*written);
            if held == net && written.is_param_field() {
                bytes[offset as usize..(offset + size) as usize].copy_from_slice(value);
            }
        }
        bytes
    }

    /// This side as the next point of a sweep: the engine holds what the point before left, `changes` are the nets the
    /// host wrote since, with the values they held, and the analog copy holds what the engine's nets read now. So does the
    /// assembly of `bound`, which the settle phase of the point before did not reach (§16.1 rule 4).
    pub(crate) fn continuing(mut self, bound: &mut BindBound, changes: Vec<(DigitalNetId, Vec<u8>)>) -> Result<DigitalSolverAdapter> {
        if self.digital.is_running() {
            for slot in 0..self.slot_nets.len() {
                let whole = self.digital.read_analog(self.slot_nets[slot]);
                self.copy[slot] = self.held_copy(slot, self.slot_of_bytes(slot, &whole)?);
                if *bound.analog.discrete(slot as u32) != *self.copy[slot] {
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

    /// The engine, back to its owner, which carries no derivative any more.
    pub(crate) fn into_digital(mut self) -> EngineDigital {
        self.digital.drop_tangents();
        self.digital
    }

    /// The engine, back to its owner between two points of a sweep: the derivatives of its carriers go on to the next.
    pub(crate) fn into_digital_between_points(self) -> EngineDigital {
        self.digital
    }

    /// Makes the engine carry the derivatives of `request`, whose missing ones are for `reasons`. `later_point` is one of a sweep
    /// that carried them at the point before: only the params move otherwise there.
    pub(crate) fn carry_gradients(&mut self, names: &NameMap, request: &GradientRequest, reasons: &MissingReasons, later_point: bool) -> Result<()> {
        let seeds = request.params.iter().map(|param| Ok(ParamSeeds { nets: param.moves.iter().map(|moved| self.seed(names, moved)).collect::<Result<_>>()? })).collect::<Result<Vec<_>>>()?;
        self.reasons = Some(reasons.clone());
        let carried = match self.digital.tangents_mut().filter(|_| later_point) {
            Some(tangents) => tangents.reseed(&seeds),
            None => {
                let rounded = self.rounded_sites(names, request, reasons)?;
                let tangents = CarrierTangents::new(&seeds).with_rounded(rounded, Self::described(names, request));
                self.digital.carry_tangents(tangents.with_immediate(Self::immediate(names, request)?))
            }
        };
        carried.map_err(DigitalSolverAdapter::digital_error)
    }

    /// The reads of `request` that a cast rounds on the discrete side, each with the number of its reason in `reasons`.
    fn rounded_sites(&self, names: &NameMap, request: &GradientRequest, reasons: &MissingReasons) -> Result<Vec<RoundedSite>> {
        let mut sites = Vec::new();
        for rounded in &request.rounded {
            let (call, read, write, delay) = match rounded.place {
                RoundedPlace::Reaction { reaction, read, write, delay } => (RoundedCall::Reaction(reaction), read, write, delay),
                RoundedPlace::Definition { function, read, write } => (RoundedCall::Function(function), read, write, false),
                RoundedPlace::Pin(_) | RoundedPlace::Probes | RoundedPlace::Time | RoundedPlace::Variable(_) => continue,
            };
            let Some(instance) = names.instances.iter().position(|path| *path == rounded.label) else {
                return Err(AnalogError::simple(SolverDomain::Sensitivity, format!("internal error: the circuit has no instance `{}`, whose read a cast rounds", rounded.label)));
            };
            sites.push(RoundedSite { instance: instance as u32, call, read, write, delay, cause: TangentCause::Given(reasons.number(rounded.reason())) });
        }
        Ok(sites)
    }

    /// The commits of `request` that no call delays.
    fn immediate(names: &NameMap, request: &GradientRequest) -> Result<Vec<ImmediateStatement>> {
        let positions: HashMap<&str, u32> = names.instances.iter().map(String::as_str).zip(0u32..).collect();
        let place = |site: &ImmediateSite| {
            let instance = positions.get(site.label.as_str()).copied().ok_or_else(|| {
                AnalogError::simple(SolverDomain::Sensitivity, format!("internal error: the circuit has no instance `{}`, whose commit is never delayed", site.label))
            })?;
            Ok(ImmediateStatement { instance, reaction: site.reaction, statement: site.write })
        };
        request.immediate.iter().map(place).collect()
    }

    /// The positions of the instances whose code the host of `request` looked through.
    fn described(names: &NameMap, request: &GradientRequest) -> Vec<u32> {
        let described: HashSet<&str> = request.described.iter().map(String::as_str).collect();
        (0u32..).zip(&names.instances).filter(|(_, path)| described.contains(path.as_str())).map(|(position, _)| position).collect()
    }

    /// The real of a param net that `moved` is.
    fn seed(&self, names: &NameMap, moved: &ParamTangent) -> Result<TangentSeed> {
        let ParamTangent { label, param, leaf, value } = moved;
        let Some(id) = names.param(label, param) else {
            return Err(AnalogError::simple(SolverDomain::Sensitivity, format!("the circuit has no param `{label}.{param}` to differentiate by")));
        };
        // of a param in a param net, the real is at its place in that net
        let (net, offset, _) = self.digital.plan().place_of(id);
        Ok(TangentSeed { net, leaf: offset + *leaf, value: *value })
    }

    /// The motion `tangent` is for the owner, whose reasons are `reasons`.
    fn motion(plan: &DigitalPlan, reasons: &MissingReasons, tangent: RealTangent) -> Motion {
        let cause = match tangent {
            RealTangent::Known(value) => return Ok(value),
            RealTangent::Missing(cause) => cause,
        };
        let instance = match cause {
            TangentCause::Given(reason) => return Err(reason),
            TangentCause::CommitsChange { instance, .. } | TangentCause::OrderChanges { instance, .. } | TangentCause::OutputChanges { instance, .. } => instance,
            TangentCause::CalledOnce { .. } | TangentCause::NoSlope { .. } | TangentCause::Narrow { .. } | TangentCause::InVariant { .. } => {
                let why = cause.no_derivative(plan).unwrap_or_else(|| format!("{cause:?}"));
                return Err(reasons.number(MissingGradient::NoDerivative { why }));
            }
        };
        let event = plan.instances.get(instance as usize).map_or_else(|| format!("instance {instance}"), |instance| instance.path.clone());
        Err(reasons.number(MissingGradient::EventAppears { event }))
    }

    /// The tangent the engine is given for `motion`.
    fn tangent(motion: &Motion) -> RealTangent {
        match motion {
            Ok(value) => RealTangent::Known(*value),
            Err(reason) => RealTangent::Missing(TangentCause::Given(*reason)),
        }
    }

    /// Where the real at byte `leaf` of the net of `slot` is in the slot's own bytes; `None` when the slot is a window without it.
    fn slot_leaf(&self, slot: AnalogCopySlot, leaf: u32) -> Option<u32> {
        let Some((first, length)) = self.slot_windows[slot.position()] else { return Some(leaf) };
        let size = self.digital.plan().nets[self.slot_nets[slot.position()].0 as usize].size;
        leaf.checked_sub(first * size).filter(|leaf| *leaf < length * size)
    }

    /// The derivatives of the records the engine made since the last drain, by record.
    fn record_motions(&mut self) -> HashMap<RecordPlace, Vec<RecordMotion>> {
        let Some(reasons) = &self.reasons else { return HashMap::new() };
        let made: Vec<RecordTangent> = self.digital.tangents_mut().map(|tangents| tangents.records().collect()).unwrap_or_default();
        let mut motions: HashMap<RecordPlace, Vec<RecordMotion>> = HashMap::new();
        for RecordTangent { record, param, leaf, value } in made {
            let value = DigitalSolverAdapter::motion(self.digital.plan(), reasons, value);
            let value = value.map_err(|reason| reasons.reason(reason).unwrap_or(MissingGradient::EventAppears { event: format!("reason {reason}") }));
            motions.entry(record).or_default().push(RecordMotion { param, leaf, value });
        }
        motions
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
            self.copy[slot] = self.held_copy(slot, bytes.clone());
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
                if *self.copy[slot.position()] != *bytes {
                    self.copy[slot.position()] = self.held_copy(slot.position(), bytes.clone());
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
            if *passed.bytes != **kept && !boundary.iter().any(|b| b.slot == passed.slot) {
                boundary.push(DeliveredChange { slot: passed.slot, bytes: kept.to_vec() });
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
            if self.digital.plan().is_param(*net) {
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
            if self.digital.plan().is_param(net) {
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

    fn due_motion(&self) -> Option<Vec<Motion>> {
        let (reasons, tangents) = (self.reasons.as_ref()?, self.digital.tangents()?);
        let motion = |param: usize| Some(DigitalSolverAdapter::motion(self.digital.plan(), reasons, tangents.due(param)?));
        (0..tangents.params()).map(motion).collect()
    }

    fn give_motion(&mut self, motion: &InstantMotion) -> Result<()> {
        let Some(tangents) = self.digital.tangents_mut() else { return Ok(()) };
        tangents.give_samples(SampleTangents {
            scales: motion.scales.clone(),
            time: motion.time.iter().map(DigitalSolverAdapter::tangent).collect(),
            samples: motion.samples.iter().map(|samples| samples.iter().map(DigitalSolverAdapter::tangent).collect()).collect(),
            tolerances: motion.tolerances.clone(),
        });
        for uncertain in &motion.uncertain {
            let lost = self.digital.lose_writes(DigitalNetId(uncertain.event.0), uncertain.param, TangentCause::Given(uncertain.reason));
            lost.map_err(DigitalSolverAdapter::digital_error)?;
        }
        Ok(())
    }

    fn slot_motions(&self, passed: bool) -> Result<Vec<Vec<SlotMotion>>> {
        let (Some(reasons), Some(tangents)) = (&self.reasons, self.digital.tangents()) else { return Ok(Vec::new()) };
        let nets: std::collections::BTreeSet<DigitalNetId> = self.slot_nets.iter().copied().collect();
        let mut motions = vec![Vec::new(); tangents.params()];
        for (param, moving) in motions.iter_mut().enumerate() {
            for net in &nets {
                let reals = if passed { tangents.passed(param, *net) } else { tangents.handed(param, *net) };
                for (leaf, tangent) in reals.map_err(DigitalSolverAdapter::digital_error)? {
                    let value = DigitalSolverAdapter::motion(self.digital.plan(), reasons, tangent);
                    let slots = self.net_slots[net].iter().filter_map(|slot| Some((*slot, self.slot_leaf(*slot, leaf)?)));
                    moving.extend(slots.map(|(slot, leaf)| SlotMotion { slot, leaf, value }));
                }
            }
        }
        Ok(motions)
    }

    fn real_motion(&self, param: usize, net: NetId, leaf: u32) -> Option<Motion> {
        let (reasons, tangents) = (self.reasons.as_ref()?, self.digital.tangents()?);
        let (net, offset, _) = self.digital.plan().place_of(DigitalNetId(net.0));
        Some(DigitalSolverAdapter::motion(self.digital.plan(), reasons, tangents.carrier(param, net, offset + leaf)))
    }

    fn advance(&mut self, to: Tick, delivery: &mut dyn InstantDelivery) -> Result<AdvanceOutcome> {
        loop {
            let (microsteps, due) = (self.microsteps, self.digital.next_due());
            let step = self.digital.advance_instant(DigitalTick(to)).map_err(|e| {
                self.failed_instant = due.map(|tick| tick.0);
                DigitalSolverAdapter::instant_error(e, microsteps)
            })?;
            match step {
                AdvanceStep::Ran(tick) => delivery.instant_finished(tick.0, &mut |out| self.drain(out)),
                AdvanceStep::Reached => return Ok(AdvanceOutcome::Reached),
                AdvanceStep::Landing { tick, cause } => return Ok(AdvanceOutcome::Landing { tick: tick.0, cause: cause.into() }),
                AdvanceStep::Final(tick) => return Ok(AdvanceOutcome::Final(tick.0)),
            }
        }
    }

    fn failed_instant(&self) -> Option<Tick> {
        self.failed_instant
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
        let settle_boundary = self.changed_slots(out.settle_boundary)?;
        let host_stop = out.host_stop.map(|stop| HostStop { fired: stop.fired, microstep: stop.microstep });
        Ok(InstantOutcome { boundary, host_param_write: out.host_param_write, finish: out.finish, settle_boundary, settle_continues: out.settle_continues, passing, host_stop })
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
        let id = DigitalNetId(id.0);
        let held = self.digital.plan().param_blocks().param(id).is_some() || (id.0 as usize) < self.digital.plan().nets.len();
        held.then(|| self.digital.read(id))
    }

    fn net_bytes(&self, id: NetId) -> Option<std::borrow::Cow<'_, [u8]>> {
        let spec = self.digital.plan().nets.get(id.0 as usize);
        let Some(spec) = spec.filter(|spec| spec.count > 0) else {
            return self.net(id).map(std::borrow::Cow::Borrowed);
        };
        // an array net: every element, an element never committed at its initial value
        self.net_window(id, 0, usize::try_from(spec.count.checked_mul(u64::from(spec.size))?).ok()?)
    }

    fn net_window(&self, id: NetId, offset: u64, length: usize) -> Option<std::borrow::Cow<'_, [u8]>> {
        self.digital.read_window(DigitalNetId(id.0), offset, length)
    }

    fn net_name(&self, slot: AnalogCopySlot) -> String {
        self.digital.net_name(self.slot_nets[slot.position()])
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
        let mut motions = self.record_motions();
        // how many records each statement made at one instant so far, for a run that carries derivatives
        let mut records: HashMap<RecordPlace, u32> = HashMap::new();
        self.digital.drain_each(|plan, event| {
            // the force or the release that made it is observed on its own
            if matches!(&event, ObservedEvent::Change { net, .. } if *net >= first_force_net && !net.is_param_field()) {
                return;
            }
            let mut record = None;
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
                ObservedEvent::Record { instance, reaction, statement, at, bytes: recorded, .. } => {
                    if !motions.is_empty() {
                        let first = RecordPlace { instance, reaction, statement, made: at, earlier: 0 };
                        let earlier = records.entry(first).or_default();
                        record = Some(RecordPlace { earlier: *earlier, ..first });
                        *earlier += 1;
                    }
                    bytes.extend_from_slice(recorded);
                    (at, ObservationKind::Record { site: Some((reaction, statement)), bytes })
                }
                ObservedEvent::Force { net, at, bytes: forced, .. } => {
                    BoundForce::rename(&mut o.path);
                    bytes.extend_from_slice(if net >= first_force_net && !net.is_param_field() { BoundForce::voltage(forced) } else { forced });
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
            if let Some(motions) = record.and_then(|record| motions.remove(&record)) {
                out.push_motions(motions);
            }
        });
    }
}

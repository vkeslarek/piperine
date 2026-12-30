//! One solve's evaluation (design `device::assembly`, ABI §9.1, §9.5): the
//! assembly keeps, per analog function, the bytes it last read and the
//! outputs and partials it returned. A function whose read bytes are
//! unchanged is not called and its outputs are reused (F3). The discrete pins
//! analog functions read are the assembly's own byte slots, written by
//! `set_discrete` (ABI Annex D). A non-finite value or seeded partial that the
//! solve reads fails it, naming instance, cell and origin (A4).

mod corners;
mod crossing_motion;
mod outputs;
mod reached;
mod tangent;
mod analysis_mark;

use std::collections::BTreeSet;
use std::sync::Arc;
use super::equal_slots::EqualSlots;
use num_complex::Complex64;
use rayon::ThreadPool;
use rayon::prelude::*;
use piperine_abi::caller::ReadFrame;
use piperine_abi::shape::index::EventPinIndex;
use piperine_abi::shape::specification::{SmallSignalSourceKind, TermOperator};

use super::cell::RealCell;
use super::ddt::{DdtStamp, History, DdtStage, JumpPosition};
use super::convolution::{CompactionTolerances, ConvolutionStamp, ConvolutionStep, Convolved};
use super::delay::{DelayStamp, Delayed, RestBound};
use super::history_period::PeriodRepeat;
use super::dependence::TranscendentalEntry;
use super::differentiation::{DerivativeClassification, HostReads};
use super::flow::FlowStamp;
use super::limit::{LimitState, Limits};
use super::slot_view::SlotView;
use super::small_signal::{ComplexStamps, NoiseColumn, SmallSignal, StimulusColumn, TermLinearization};
use super::workers::{PassTime, Workers};
use super::watch::{RestTolerances, RunWarning, VariableValue, WatchAccepted, TraceRecord, Watched, Watches};
use super::plan::{AmbientRead, AnalogPlan, DeviceInstancePlan, DevicePlanSource, FnPlan, KernelRole, TermPlan};
use super::read_table::ReadTable;
use crate::error::{AnalogError, RunCode, SolverDomain};
use crate::math::integration::DdtState;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use crate::math::linear::{Stamp, StampList};
use crate::netlist::AnalogReference;
use crate::terms::last_accepted::{LastAccepted, LastAcceptedStamp};

/// The coordinates of one solve (ABI §7.1, ambient inputs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolveEnvironment {
    /// The time of the solve; 0 where time does not exist.
    pub time: f64,
    /// The sweep point's frequency, else 0.
    pub frequency: f64,
    /// What a device reads as `STATIC`: true at an equilibrium, and at the solves the host makes of a held point.
    pub is_static: bool,
    /// The solve is an equilibrium: the solver keeps no history of time from it. It differs from `is_static` only where
    /// the devices must read `STATIC` and the solver must not treat the solve as an equilibrium, or the reverse.
    pub equilibrium: bool,
    /// The continuation variables; at rest (the session `gmin`, 1.0) in the
    /// last solve of a sequence.
    pub gmin: f64,
    /// Forced-source scale, equal to one at full strength.
    pub source_scale: f64,
}

/// What the solver holds for one limit (ABI §7.1, §6).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct AssemblyHeld {
    /// `VALUE`: for a `LIMIT`, the iterate `x̂` held for this iteration.
    pub value: f64,
    /// For a `LIMIT`, the `PROPOSED` value `x` of this iteration.
    pub proposed: f64,
    /// For a `LIMIT`, from `x̂` to the input with no limit anywhere: `x − x̂`, plus what the limits `x` reads are away from
    /// theirs, by the partial against each.
    pub distance: f64,
    /// `LAST`: the value held.
    pub last: f64,
    /// `AGE`: 0 none held, 1 from the last accepted solution, 2 from the
    /// previous iteration.
    pub age: u8,
}

/// The last call of one function.
#[derive(Clone, Debug)]
pub(crate) struct FnState {
    /// The bytes of every read, concatenated (`FnPlan::reads`): between two calls, those of the last one. The frame holds
    /// the pointer to each too, laid down with the instance.
    read: ReadFrame,
    /// The revision of the discrete slots its reads of them hold; 0 before they are first packed.
    packed_revision: u64,
    /// Whether `out` and `jac` hold a call's results.
    valid: bool,
    /// The partials that call asked for: a call for the values alone leaves `jacobian` zero.
    given: Partials,
    /// Whether a request for values alone came since the last one for partials.
    asked_values: bool,
    /// Whether the first request for partials after the last one for values alone found the same bytes: the next request
    /// for values alone then asks for the partials too.
    reused: bool,
    /// The message of the panic of the last call, of a function that only observes (`FnPlan::observes`).
    pub panicked: Option<String>,
    /// One buffer per write, by write position.
    pub out: Vec<Vec<u8>>,
    /// One entry per declared partial.
    pub jacobian: Vec<f64>,
}

impl FnState {
    /// Whether the outputs and the seeded partials are those of a call that read `bytes`.
    pub fn answers(&self, bytes: &[u8]) -> bool {
        self.valid && self.given != Partials::None && self.read.bytes() == bytes
    }

    /// The `F64` at byte 0 of write `w`.
    pub fn f64(&self, w: usize) -> f64 {
        RealCell::read(&self.out[w])
    }

    /// Calls function `f` of `inst` unless its read bytes are those of its last call (F3) and that call gave what `asked` asks;
    /// whether it was called on new bytes and gave its results. Its `TRACE` buffers start each call empty (A5). The panic of a function that only
    /// observes is kept in `panicked` and is no error (§21 rule 6).
    pub fn call(&mut self, inst: &DeviceInstancePlan, f: &FnPlan, ctx: &AssemblyReads<'_>, asked: Partials) -> Result<bool, AnalogError> {
        let changed = ctx.refresh(&f.reads, self.read.bytes_mut(), &mut self.packed_revision);
        // a call for values alone is worth it only where the partials it leaves out are not asked for on the same bytes next
        match asked {
            Partials::None => self.asked_values = true,
            Partials::Seeded | Partials::WithNoise if std::mem::take(&mut self.asked_values) => self.reused = self.valid && !changed,
            Partials::Seeded | Partials::WithNoise => {}
        }
        let holds = self.valid && self.given >= asked;
        if (holds || self.panicked.is_some()) && !changed {
            return Ok(false);
        }
        // the same bytes give the same writes and traces (ABI §8.4, purity): such a call only adds the partials
        let again = self.valid && !changed;
        for (slot, _) in &f.traces {
            self.out[*slot].fill(0);
        }
        self.jacobian.fill(0.0);
        (self.valid, self.panicked) = (false, None);
        self.given = if asked == Partials::None && self.reused { Partials::Seeded } else { asked };
        let wanted = match self.given {
            Partials::None => &f.no_partials_asked,
            Partials::Seeded => &f.seed,
            Partials::WithNoise => &f.seed_with_noise,
        };
        if let Err(e) = inst.handle.evaluate_frame(&self.read, &mut self.out, wanted, &mut self.jacobian) {
            self.panicked = e.panic().filter(|_| f.observes).map(str::to_string);
            if self.panicked.is_none() {
                return Err(AnalogError::device(format!("instance `{}`: function `{}` ({}): {e}", inst.path, f.name, f.origin)));
            }
        }
        self.valid = self.panicked.is_none();
        Ok(self.valid && !again)
    }
}

/// Which partials a call of a function asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Partials {
    /// None: the values alone are read.
    None,
    /// Those a Newton solve seeds (`FnPlan::seed`).
    Seeded,
    /// Those of a noise analysis: the partials against noise responses too (`FnPlan::seed_with_noise`).
    WithNoise,
}

impl Partials {
    /// These, with those against noise responses where a noise analysis runs and any is asked.
    fn with_noise_where(self, noise_analysis: bool) -> Partials {
        match self {
            Partials::Seeded if noise_analysis => Partials::WithNoise,
            other => other,
        }
    }
}

/// The mutable side of one instance.
#[derive(Clone, Debug)]
pub(crate) struct InstanceState {
    pub functions: Vec<FnState>,
    /// Per limit, by limit index.
    pub held: Vec<AssemblyHeld>,
    /// Per limit, one slope of its unlimited input per column of its plan.
    pub limit_slopes: Vec<Vec<f64>>,
    /// Per term; used by `DDT` terms only.
    pub ddt: Vec<History>,
    /// Per term; used by `DELAY` terms only.
    pub delay: Vec<Delayed>,
    /// Per term; used by `CONVOLUTION` terms only.
    pub convolution: Vec<Convolved>,
    /// Per term; used by `LAST_ACCEPTED` terms only.
    pub last_accepted: Vec<LastAccepted>,
    /// Per term, its output at the last converged solution (`TermPlan::keeps_output`); 0 for any other.
    pub outputs: Vec<f64>,
    /// The crossings' and operating-point variables' values at the last accepted solution.
    pub watched: Watched,
}

impl InstanceState {
    /// A4: every term value, limit iterate and seeded partial a Newton solve
    /// reads is finite, and the strengths the sweep `need` names.
    fn check_finite(&self, inst: &DeviceInstancePlan, need: Need) -> Result<(), AnalogError> {
        self.check_finite_terms(inst, need, self.partials_finite())?;
        self.check_finite_limits(inst)?;
        if need.response {
            self.check_finite_responses(inst, need.unlinked)?;
        }
        self.check_finite_sources(inst, need)
    }

    /// The E0507 error of a value that is not finite: `cell` of `inst`, authored at `origin`.
    fn not_finite(inst: &DeviceInstancePlan, cell: String, origin: &str, value: f64) -> Result<(), AnalogError> {
        Err(AnalogError::run(
            RunCode::E0507,
            SolverDomain::Device,
            format!(
                "instance `{}`: {cell} ({origin}) is not finite: {value} (ABI §9.5; §17.1 rule 4: a \
                 contribution or stamp shall not be NaN or infinity)",
                inst.path
            ),
        ))
    }

    /// Whether every partial any function last wrote is finite: a sweep over the values alone, without a look at which
    /// term reads which.
    fn partials_finite(&self) -> bool {
        self.functions.iter().all(|function| function.jacobian.iter().fold(true, |finite, partial| finite & partial.is_finite()))
    }

    /// A4 over the terms the evaluation reads: each value, its delay and the partials it stamps are finite. With
    /// `partials_finite` there is no partial to look for.
    fn check_finite_terms(&self, inst: &DeviceInstancePlan, need: Need, partials_finite: bool) -> Result<(), AnalogError> {
        for t in inst.terms.iter().filter(|t| need.terms.holds(t.operator) && (need.unlinked || !t.unlinked) && !t.keeps_output()) {
            let Some((fi, w)) = t.value else { continue };
            let fs = &self.functions[fi];
            let v = fs.f64(w);
            if !v.is_finite() {
                return Self::not_finite(inst, format!("term `{}`", t.name), &t.origin, v);
            }
            if let Some((tf, tw)) = t.delay {
                let td = self.functions[tf].f64(tw);
                if !td.is_finite() {
                    return Self::not_finite(inst, format!("term `{}`.TIME", t.name), &t.origin, td);
                }
            }
            if let Some(gain) = self.steady_gain(t) {
                if !gain.is_finite() {
                    return Self::not_finite(inst, format!("the steady gain of term `{}`", t.name), &t.origin, gain);
                }
            }
            if partials_finite || t.operator == TermOperator::LastAccepted {
                // the solver ignores the partials a `LAST_ACCEPTED` term's function declares (ABI §6.1.2)
                continue;
            }
            for p in t.direct.iter().map(|(p, _)| p).chain(t.via.iter().map(|(p, _)| p)) {
                if !fs.jacobian[*p].is_finite() {
                    let f = &inst.functions[fi];
                    return Self::not_finite(inst, format!("partial {p} of term `{}` in function `{}`", t.name, f.name), &t.origin, fs.jacobian[*p]);
                }
            }
        }
        Ok(())
    }

    /// The steady gain of a `CONVOLUTION` term from its writer's last call; `None` for any other term.
    pub(crate) fn steady_gain(&self, t: &TermPlan) -> Option<f64> {
        let (f, w) = t.kernel.steady_gain.filter(|_| t.operator == TermOperator::Convolution)?;
        Some(self.functions[f].f64(w))
    }

    /// The frequency response of a `CONVOLUTION` term from its writer's last call, as `(real,
    /// imaginary)`; `None` for any other term.
    pub(crate) fn response(&self, t: &TermPlan) -> Option<(f64, f64)> {
        let (f, w) = t.kernel.response.filter(|_| t.operator == TermOperator::Convolution)?;
        let bytes = &self.functions[f].out[w];
        Some((RealCell::read(bytes), RealCell::read(bytes.get(RealCell::WIDTH..).unwrap_or_default())))
    }

    /// A4 over the responses a small-signal sweep reads: both parts of each `CONVOLUTION` term's, those that name no pin only where
    /// `unlinked`.
    fn check_finite_responses(&self, inst: &DeviceInstancePlan, unlinked: bool) -> Result<(), AnalogError> {
        for t in inst.terms.iter().filter(|t| unlinked || !t.unlinked) {
            let Some((real, imaginary)) = self.response(t) else { continue };
            for value in [real, imaginary] {
                if !value.is_finite() {
                    return Self::not_finite(inst, format!("the frequency response of term `{}`", t.name), &t.origin, value);
                }
            }
        }
        Ok(())
    }

    /// The history part of `CONVOLUTION` term `ti` in a transient solve at `now`, computed once per time:
    /// its kernel function is called at the lag to each sample and at the step (ABI Annex D). A kernel
    /// value that is not finite fails the solve naming the term (E0507). `reads` gives everything but the
    /// limits' held values, which are this instance's.
    fn convolution_step(&mut self, inst: &DeviceInstancePlan, ti: usize, jump: bool, reads: &AssemblyReads<'_>) -> Result<ConvolutionStep, AnalogError> {
        let t = &inst.terms[ti];
        let gain = self.steady_gain(t).unwrap_or(f64::NAN);
        let Some((kf, kw)) = t.kernel.second_integral else {
            return Err(AnalogError::device_entry(&inst.path, "term", &t.name, &t.origin, "no function writes its kernel value (ABI §7.3, condition 5)".into()));
        };
        let jump = self.convolution[ti].jumps_at(reads.ambient.time, jump);
        let InstanceState { functions, convolution, held, .. } = self;
        let held: &[AssemblyHeld] = held;
        convolution[ti].step(reads.ambient.time, gain, jump, |lag| {
            let at = AssemblyReads { lag, held, ..*reads };
            functions[kf].call(inst, &inst.functions[kf], &at, Partials::Seeded)?;
            let value = functions[kf].f64(kw);
            if value.is_finite() {
                Ok(value)
            } else {
                Self::not_finite(inst, format!("the kernel value of term `{}` at lag {lag}", t.name), &t.origin, value).map(|()| value)
            }
        })
    }

    /// A4 over the limits: the proposed and limited iterates and the partials of the proposed one are finite.
    fn check_finite_limits(&self, inst: &DeviceInstancePlan) -> Result<(), AnalogError> {
        for x in &inst.limits {
            for (what, at) in [("PROPOSED", x.proposed), ("LIMITED", x.limited)] {
                let Some((fi, w)) = at else { continue };
                let v = self.functions[fi].f64(w);
                if !v.is_finite() {
                    return Self::not_finite(inst, format!("input `{}`.{what}", x.name), &x.origin, v);
                }
            }
            if let Some((fi, _)) = x.proposed {
                let against_sources = x.sources.iter().map(|(p, _)| p);
                for p in x.partial.iter().map(|(p, _)| p).chain(x.chain.iter().map(|link| &link.partial)).chain(against_sources) {
                    let v = self.functions[fi].jacobian[*p];
                    if !v.is_finite() {
                        return Self::not_finite(inst, format!("partial {p} of input `{}`.PROPOSED", x.name), &x.origin, v);
                    }
                }
            }
        }
        Ok(())
    }

    /// A4 over the strengths, only where the sweep reads them: a stimulus's real part at byte 0 and
    /// imaginary part at byte 8 of its one write, a noise density at byte 0.
    fn check_finite_sources(&self, inst: &DeviceInstancePlan, need: Need) -> Result<(), AnalogError> {
        for x in &inst.sources {
            let Some((fi, w)) = x.strength else { continue };
            let parts: &[(&str, usize)] = match x.kind {
                SmallSignalSourceKind::Stimulus if need.stimulus => &[("RE", 0), ("IM", RealCell::WIDTH)],
                SmallSignalSourceKind::Noise if need.noise => &[("PSD", 0)],
                _ => &[],
            };
            for (what, offset) in parts {
                let v = RealCell::read(self.functions[fi].out[w].get(*offset..).unwrap_or_default());
                if !v.is_finite() {
                    return Self::not_finite(inst, format!("input `{}`.{what}", x.name), &x.origin, v);
                }
            }
        }
        Ok(())
    }
}

/// A `CROSS` watch that went from `≤ 0` at the last accepted solution to `> 0` at a solution
/// not yet accepted (`Assembly::rising`).
#[derive(Clone, Debug, PartialEq)]
pub struct Rising {
    /// The instance index in bind order.
    pub instance: usize,
    /// The crossing's index in its instance's crossing table.
    pub watch: usize,
    /// Watch value at the last accepted solution.
    pub before: f64,
    /// Watch value at the current, not yet accepted solution.
    pub now: f64,
    /// Time tolerance from the `ttol` pin, or `None` for the default.
    pub ttol: Option<f64>,
    /// Expression tolerance from the `etol` pin, or `None` for the default.
    pub etol: Option<f64>,
}

/// A crossing of the circuit: which it is, the event pin it fires and its name.
#[derive(Clone, Debug, PartialEq)]
pub struct CrossingPlace {
    /// The instance and the crossing's index in its table, as [`Rising`] names a watch.
    pub watch: (usize, usize),
    /// The event pin of the instance it fires.
    pub event: EventPinIndex,
    /// `<instance path>.<crossing>`: what a report names.
    pub path: String,
}

/// What a rejected step must undo (ABI Annex D): every term history and
/// every limit's held state.
#[derive(Clone, Debug, PartialEq)]
pub struct AssemblySnapshot {
    ddt: Vec<Vec<History>>,
    held: Vec<Vec<AssemblyHeld>>,
    delay: Vec<Vec<Delayed>>,
    convolution: Vec<Vec<Convolved>>,
    last_accepted: Vec<Vec<LastAccepted>>,
    outputs: Vec<Vec<f64>>,
    watched: Vec<Watched>,
}

impl AssemblySnapshot {
    /// Takes the jumps of the convolutions' inputs that the solves of `assembly` since this snapshot found: a derivative of those
    /// solves, computed from here, steps the histories they stepped.
    pub fn take_input_jumps(&mut self, assembly: &Assembly) {
        for (kept, state) in self.convolution.iter_mut().zip(&assembly.state) {
            kept.iter_mut().zip(&state.convolution).for_each(|(kept, solved)| kept.take_jumps(solved));
        }
    }
}

/// The device assembly of one circuit: its plan, the discrete slots its
/// functions read, and every function's last call.
#[derive(Debug)]
pub struct Assembly {
    pub(crate) plan: AnalogPlan,
    /// What tells the places this assembly stamps from those of any other.
    pub(super) table_key: u64,
    pub(super) slots: Vec<Arc<[u8]>>,
    /// Which slots hold a param net: equal ones are one copy.
    pub(super) param_slots: Vec<bool>,
    /// The distinct bytes of those slots.
    pub(super) equal: EqualSlots,
    /// Whether the discrete side has written each slot since the assembly was made.
    pub(super) written: Vec<bool>,
    pub(super) previous: Vec<Arc<[u8]>>,
    pub(crate) state: Vec<InstanceState>,
    /// The revision of `slots` and `previous`, which grows whenever `set_discrete` changes them: a function packs its reads of them
    /// again when it holds another one ([`AssemblyReads::refresh`]).
    pub(super) discrete_revision: u64,
    /// `TRACE` records not yet drained; never part of a snapshot (A5).
    pub(super) traces: Vec<TraceRecord>,
    /// The warnings of accepted solutions not yet drained; never part of a snapshot.
    pub(super) warnings: Vec<RunWarning>,
    /// Newton iterations since the last recorded converged solve.
    pub(super) iteration: u64,
    /// Whether a noise analysis is running: every call for partials then asks those against noise responses.
    pub(super) noise_analysis: bool,
    /// The transient stage of the last assembly (`None` after an equilibrium one): the stage the
    /// next converged solve's companion currents belong to.
    pub(super) stage: Option<DdtStage>,
    /// The run's compaction tolerances: those of a `CONVOLUTION` term that names none of its own.
    pub(super) compaction: CompactionTolerances,
    /// The run's tolerances a delayed value is at rest by.
    rest: RestTolerances,
    /// The absolute tolerance Newton holds each unknown to, which measures a change of one that is near 0; empty before a run says it.
    pub(super) tolerances: Vec<f64>,
    /// Whether the last assembly was a stage of a step that reads a jump: what a `CONVOLUTION` term's
    /// history records at acceptance.
    pub(super) jump_read: bool,
    /// The threads the instances are evaluated on.
    pub(super) workers: Workers,
    /// How long one thread takes to evaluate every instance.
    pub(super) pass: PassTime,
    /// The part of each instance in a split solve.
    pub(super) parts: Vec<InstancePart>,
    /// How many solves and evaluations were split over threads.
    pub(super) forks: u64,
}

impl Assembly {
    /// An assembly over `plan`: every slot all zero (P3), no function called.
    pub fn new(plan: AnalogPlan) -> Assembly {
        static KEYS: AtomicU64 = AtomicU64::new(0);
        let table_key = KEYS.fetch_add(1, Ordering::Relaxed);
        let mut slots: Vec<Arc<[u8]>> = plan.slots.iter().map(|n| Arc::from(vec![0; *n])).collect();
        let mut param_slots = vec![false; slots.len()];
        for slot in plan.instances.iter().flat_map(|instance| &instance.functions).filter_map(|function| function.reads.param_slot()) {
            param_slots[slot as usize] = true;
        }
        let mut equal = EqualSlots::default();
        slots.iter_mut().zip(&param_slots).filter(|(_, param)| **param).for_each(|(slot, _)| equal.join(slot));
        let state: Vec<InstanceState> = plan
            .instances
            .iter()
            .map(|inst| InstanceState {
                functions: inst
                    .functions
                    .iter()
                    .map(|f| FnState {
                        read: inst.handle.read_frame(f.function_index),
                        packed_revision: 0,
                        valid: false,
                        given: Partials::None,
                        asked_values: false,
                        reused: false,
                        panicked: None,
                        out: f.write_lengths.iter().map(|n| vec![0; *n]).collect(),
                        jacobian: vec![0.0; f.seed.len()],
                    })
                    .collect(),
                held: vec![AssemblyHeld::default(); inst.limits.len()],
                limit_slopes: inst.limits.iter().map(|limit| vec![0.0; limit.columns.len()]).collect(),
                ddt: vec![History::default(); inst.terms.len()],
                delay: vec![Delayed::default(); inst.terms.len()],
                convolution: vec![Convolved::default(); inst.terms.len()],
                last_accepted: vec![LastAccepted::default(); inst.terms.len()],
                outputs: vec![0.0; inst.terms.len()],
                watched: Watched::of(inst),
            })
            .collect();
        Assembly { written: vec![false; slots.len()], previous: slots.clone(), slots, param_slots, equal, table_key,
            plan, state, discrete_revision: 1, traces: Vec::new(), warnings: Vec::new(), iteration: 0, stage: None, compaction: CompactionTolerances::RUN_DEFAULT, rest: RestTolerances::RUN_DEFAULT, tolerances: Vec::new(), jump_read: false, noise_analysis: false, workers: Workers::alone(), pass: PassTime::default(), parts: Vec::new(), forks: 0 }
    }

    /// Sets the threads the instances are evaluated on.
    pub fn set_workers(&mut self, workers: Workers) {
        self.workers = workers;
    }

    /// How many solves and evaluations were split over threads.
    pub fn forks(&self) -> u64 {
        self.forks
    }

    /// Says whether a noise analysis is running (ABI §7.2): while it is, the matrix holds the partials
    /// against noise responses too, which every other analysis leaves 0.
    pub fn want_noise_partials(&mut self, noise_analysis: bool) {
        self.noise_analysis = noise_analysis;
    }

    /// Sets the run's compaction tolerances, which a `CONVOLUTION` term that names none of its own
    /// uses (ABI §6.1.1, `SESSION_DEFAULT`).
    pub fn set_compaction_tolerances(&mut self, tolerances: CompactionTolerances) {
        self.compaction = tolerances;
    }

    /// Sets the run's tolerances a delayed value is at rest by (§14.6.6).
    pub fn set_rest_tolerances(&mut self, tolerances: RestTolerances) {
        self.rest = tolerances;
    }

    /// Sets the absolute tolerance the run holds each unknown to, by index ([`Tolerances::absolute`](crate::tolerances::Tolerances::absolute)).
    pub fn set_unknown_tolerances(&mut self, tolerances: Vec<f64>) {
        self.tolerances = tolerances;
    }

    /// The absolute tolerance of each of the [`samples`](Self::samples); 0 for ground, and for all before a run says them.
    pub fn sample_tolerances(&self) -> Vec<f64> {
        self.plan.samples.iter().map(|sample| sample.and_then(|unknown| self.tolerances.get(unknown)).copied().unwrap_or(0.0)).collect()
    }

    /// The plan this assembly runs.
    pub fn plan(&self) -> &AnalogPlan {
        &self.plan
    }

    /// Writes discrete slot `slot` (a boundary event). When the bytes differ,
    /// the old ones become its `PREVIOUS` and every function that reads it
    /// runs again in the next solve. Panics when `bytes` is not the slot's size.
    pub fn set_discrete(&mut self, slot: u32, bytes: &[u8]) {
        let s = slot as usize;
        assert_eq!(bytes.len(), self.slots[s].len(), "discrete slot {slot} holds {} bytes", self.slots[s].len());
        self.written[s] = true;
        if *self.slots[s] != *bytes {
            if self.param_slots[s] {
                self.write_param_slot(s, 0, bytes);
            } else {
                std::mem::swap(&mut self.slots[s], &mut self.previous[s]);
                Arc::make_mut(&mut self.slots[s]).copy_from_slice(bytes);
            }
            self.discrete_revision += 1;
        }
    }

    /// [`Assembly::set_discrete`] of the bytes of slot `slot` from `offset` on: one param of a param net. Panics when
    /// they leave the slot.
    pub fn set_discrete_part(&mut self, slot: u32, offset: u32, bytes: &[u8]) {
        let s = slot as usize;
        let range = offset as usize..offset as usize + bytes.len();
        self.written[s] = true;
        if self.slots[s][range.clone()] != *bytes {
            if self.param_slots[s] {
                self.write_param_slot(s, range.start, bytes);
            } else {
                Arc::make_mut(&mut self.previous[s]).copy_from_slice(&self.slots[s]);
                Arc::make_mut(&mut self.slots[s])[range].copy_from_slice(bytes);
            }
            self.discrete_revision += 1;
        }
    }

    /// Writes `bytes` at `at` of the param net in slot `slot`, whose holder gets a whole copy of its own: the other
    /// holders of its bytes keep theirs. No function reads the previous bytes of a param that is in such a net.
    fn write_param_slot(&mut self, slot: usize, at: usize, bytes: &[u8]) {
        let held = &mut self.slots[slot];
        Arc::make_mut(held)[at..at + bytes.len()].copy_from_slice(bytes);
        self.equal.join(held);
        self.previous[slot] = Arc::clone(held);
    }

    /// How many copies of bytes the slots that hold a param net have between them.
    pub fn distinct_param_blocks(&self) -> usize {
        let held = self.slots.iter().zip(&self.param_slots).filter(|(_, param)| **param);
        held.map(|(slot, _)| slot.as_ptr() as usize).collect::<BTreeSet<_>>().len()
    }

    /// The nodes the host holds at a voltage now.
    pub fn forced_nodes(&self) -> impl Iterator<Item = &AnalogReference> {
        self.plan.forces.iter().filter_map(|force| force.held_node(&self.slots))
    }

    /// The bytes discrete slot `slot` holds. Panics when there is no such slot.
    pub fn discrete(&self, slot: u32) -> &[u8] {
        &self.slots[slot as usize]
    }

    /// Evaluates, at iterate `x`, every analog function a Newton solve needs
    /// (those writing terms or limits) whose read bytes changed since its
    /// last call: the functions writing limits first, each after the ones
    /// whose limits it reads, then, with every `x̂` taken, the rest. Then checks every value and
    /// seeded partial the solve reads.
    pub fn evaluate(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<(), AnalogError> {
        self.evaluate_for(x, amb, Need::NEWTON)
    }

    /// [`evaluate`](Self::evaluate) for the outputs `need` names.
    pub(crate) fn evaluate_for(&mut self, x: &[f64], amb: SolveEnvironment, need: Need) -> Result<(), AnalogError> {
        let evaluation = InstanceEvaluation { solution: x, ambient: amb, need, slots: &self.slots, previous: &self.previous, revision: self.discrete_revision, iteration: self.iteration, noise_analysis: self.noise_analysis };
        let Some(threads) = self.workers.threads_for(self.plan.instances.len(), self.pass.of_a_pass()) else {
            let timed = (self.workers.measures_passes() && self.pass.wanted() && need.partials == Partials::Seeded).then(Instant::now);
            for (inst, st) in self.plan.instances.iter().zip(self.state.iter_mut()) {
                evaluation.run(inst, st, &mut self.traces)?;
            }
            if let Some(start) = timed {
                self.pass.take(start.elapsed());
            }
            return Ok(());
        };
        self.forks += 1;
        SplitInstances { threads: &threads, instances: &self.plan.instances, state: &mut self.state, parts: &mut self.parts }
            .run(|inst, st, part| evaluation.run(inst, st, &mut part.traces).map_err(|error| (InstanceStage::Evaluation, error)));
        InstancePart::gather(&mut self.parts, &mut self.traces)
    }

    /// Evaluates every function a tangent reads at the solution `x`: every limit at its unlimited input, as in
    /// [`push_stage`](Self::push_stage), and the watches when `watch`. These calls belong to no iteration of the run, so a trace
    /// they write is no record.
    pub(super) fn evaluate_at_solution(&mut self, x: &[f64], amb: SolveEnvironment, watch: bool) -> Result<(), AnalogError> {
        self.evaluate_unrecorded(x, amb, Need { watch, small_signal: true, ..Need::NEWTON })
    }

    /// [`evaluate_for`](Self::evaluate_for) that records no trace.
    pub(super) fn evaluate_unrecorded(&mut self, x: &[f64], amb: SolveEnvironment, need: Need) -> Result<(), AnalogError> {
        let recorded = self.traces.len();
        let evaluated = self.evaluate_for(x, amb, need);
        self.traces.truncate(recorded);
        evaluated
    }

    /// What the functions of an instance in `state` read at the solution `solution`.
    pub(super) fn reads_at<'a>(&'a self, solution: &'a [f64], ambient: SolveEnvironment, state: &'a InstanceState) -> AssemblyReads<'a> {
        AssemblyReads { solution, ambient, slots: &self.slots, previous: &self.previous, revision: self.discrete_revision, held: &state.held, outputs: &state.outputs, lag: 0.0 }
    }

    /// Why a transient cannot run the circuit, when a differentiating `ddt` reads the derivative another forms
    /// (§17.2 Resolution "a derivative of a derivative"): the report names both, by instance and source position.
    /// `None` in every other circuit. `host` is what the run prints or records.
    pub fn chain_refusal(&self, host: &HostReads) -> Option<String> {
        let chain = DerivativeClassification::chain(&self.plan.instances, &self.plan.samples, host)?;
        let place = |(i, t): (usize, usize)| {
            let instance = &self.plan.instances[i];
            let term = &instance.terms[t];
            let origin = if term.origin.is_empty() { term.name.as_str() } else { term.origin.as_str() };
            format!("the `ddt` at {origin} in `{}`", instance.path)
        };
        let (reader, source) = (place(chain.reader), place(chain.source));
        Some(format!("{reader} differentiates the derivative that {source} forms: a transient does not form a derivative of a derivative; a small-signal analysis does"))
    }

    /// Why a period from the state `start` to the state `end`, and a second one on to `second`, show no periodic steady
    /// state: the first `DELAY` or `CONVOLUTION` term whose history does not repeat, named by instance and source position
    /// (§16.3 rule 4). `None` when every history repeats.
    pub fn past_that_does_not_repeat(&self, [start, end, second]: [&AssemblySnapshot; 3], repeat: &PeriodRepeat) -> Option<String> {
        let slots = SlotView { bytes: &self.slots, written: &self.written };
        self.plan.instances.iter().enumerate().find_map(|(at, instance)| {
            instance.terms.iter().enumerate().find_map(|(position, term)| {
                let (operator, repeats) = match term.operator {
                    TermOperator::Delay => ("delay", start.delay[at][position].repeats([&end.delay[at][position], &second.delay[at][position]], slots.bound_of(term), term.interpolation, repeat)),
                    TermOperator::Convolution => ("convolution", start.convolution[at][position].repeats([&end.convolution[at][position], &second.convolution[at][position]], repeat)),
                    TermOperator::Direct | TermOperator::TimeDerivative | TermOperator::LastAccepted => return None,
                };
                if repeats {
                    return None;
                }
                let origin = if term.origin.is_empty() { term.name.as_str() } else { term.origin.as_str() };
                Some(format!("the {operator} at {origin} in `{}`", instance.path))
            })
        })
    }

    /// Records, for every `LAST_ACCEPTED` term, its value at `x`, the start a transient restarts from, as the value of its
    /// last accepted point: the past of the captured state the restart takes its other histories from belongs to another
    /// solution.
    pub fn keep_last_accepted(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<(), AnalogError> {
        let keeps = |instance: &DeviceInstancePlan| instance.terms.iter().any(|term| term.operator == TermOperator::LastAccepted);
        if !self.plan.instances.iter().any(keeps) {
            return Ok(());
        }
        self.evaluate_unrecorded(x, amb, Need { small_signal: true, partials: Partials::None, ..Need::NEWTON })?;
        self.iteration = 0;
        for (instance, state) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            for (position, term) in instance.terms.iter().enumerate() {
                if term.operator == TermOperator::LastAccepted {
                    let value = Limits::new(instance).linear(term, state).value;
                    state.last_accepted[position].accept(value);
                }
            }
        }
        Ok(())
    }

    /// Writes to `x`, the iterate a transient stage starts from, the output of every `LAST_ACCEPTED` term that is an unknown:
    /// the value the term keeps, which its row solves it to. An iterate that held another one, as the `0` of the operating
    /// point at the first step, would give a model a value of its past that no accepted point had (§14.15.6).
    pub fn seed_last_accepted(&self, x: &mut [f64]) {
        for (instance, state) in self.plan.instances.iter().zip(&self.state) {
            for (term, kept) in instance.terms.iter().zip(&state.last_accepted) {
                if term.operator != TermOperator::LastAccepted {
                    continue;
                }
                let output = [&term.plus, &term.minus].into_iter().flatten().find_map(AnalogReference::index);
                if let Some(value) = output.and_then(|unknown| x.get_mut(unknown)) {
                    *value = kept.contribution(true);
                }
            }
        }
    }

    /// The limits that veto convergence of the iteration just assembled:
    /// those with `|x̂ − x| > 1e-6 + 1e-4·|x|`.
    pub fn limiting_active(&self) -> Vec<LimitState> {
        let mut out = Vec::new();
        for (inst, st) in self.plan.instances.iter().zip(&self.state) {
            Limits::new(inst).vetoes(st, &mut out);
        }
        out
    }

    /// Ends a Newton iteration: every written limit's `LAST` becomes the `x̂`
    /// of the iteration just assembled, with `AGE = 2`.
    pub fn end_iteration(&mut self) {
        self.iteration += 1;
        for (inst, st) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            Limits::new(inst).advance(st, 2);
        }
    }

    /// Makes the next equilibrium solve a sequel of the last accepted solution (the next point of a sweep, Part V §16.1
    /// rule 5): every limit goes on from the value it holds, not from its seed.
    pub fn continue_from_accepted(&mut self) {
        self.state.iter_mut().for_each(Limits::keep);
    }

    /// Accepts the solution `x` at `amb.time`: evaluates there, with the
    /// functions writing `VAR`, `CROSS` and `CAP` watches; every written
    /// limit's `LAST` becomes its `x̂` with `AGE = 1`; every `DELAY` term's
    /// history gains its value, and every `LAST_ACCEPTED` term keeps its value in place
    /// of the one it kept (ABI §6.1.2); the watches report (see `watch`).
    pub fn accept(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<WatchAccepted, AnalogError> {
        if amb.equilibrium {
            self.settle_outputs(x, amb, None)?;
        }
        self.evaluate_for(x, amb, Need::ACCEPT)?;
        self.iteration = 0;
        let mut acc = WatchAccepted { fired: Vec::new(), cap: f64::INFINITY };
        for (index, (inst, st)) in self.plan.instances.iter().zip(self.state.iter_mut()).enumerate() {
            let slots = SlotView { bytes: &self.slots, written: &self.written };
            Watches::new(inst).accept(index, st, &slots, &mut acc, &mut self.warnings)?;
            Limits::new(inst).advance(st, 1);
            for (ti, t) in inst.terms.iter().enumerate() {
                if t.operator == TermOperator::Delay {
                    let v = Limits::new(inst).linear(t, st).value;
                    st.delay[ti].push(amb.time, v, slots.bound_of(t));
                    // §14.6.6: a longer step would read the value inside itself; a value at rest reads the same there
                    let delay = t.delay.map_or(0.0, |(f, w)| st.functions[f].f64(w));
                    if delay > 0.0 && delay < acc.cap && Self::delayed_moves(&mut st.delay[ti], t, amb.time - delay, self.rest, &self.tolerances) {
                        acc.cap = delay;
                    }
                }
                if t.operator == TermOperator::Convolution {
                    let v = Limits::new(inst).linear(t, st).value;
                    let (history, tolerances) = (&mut st.convolution[ti], slots.compaction_of(t, self.compaction));
                    // no solve found whether the value of a term in no equation jumped
                    if self.jump_read && t.keeps_output() {
                        history.find_jump(amb.time, v, tolerances);
                    }
                    let jumped = history.jumps_at(amb.time, self.jump_read);
                    history.accept(amb.time, v, amb.equilibrium, jumped, tolerances);
                }
                if t.operator == TermOperator::LastAccepted {
                    let v = Limits::new(inst).linear(t, st).value;
                    st.last_accepted[ti].accept(v);
                }
            }
        }
        Ok(acc)
    }

    /// Whether the value of the delay term `term`, whose accepted points are `history`, moved since `from` by more than what
    /// counts as rest: `trtol` x `reltol` of how far it went since the analysis began, or of its magnitude where that is less,
    /// plus `reltol` times the tolerance Newton holds it to, which is `reltol` of its magnitude plus the absolute tolerance of
    /// what it reads. `unknowns` are the run's absolute tolerances by index.
    fn delayed_moves(history: &mut Delayed, term: &TermPlan, from: f64, rest: RestTolerances, unknowns: &[f64]) -> bool {
        let read = term.direct.iter().filter_map(|(_, reference)| unknowns.get(reference.index()?).copied());
        let absolute = read.reduce(f64::min).unwrap_or(rest.potential);
        let bound = RestBound { of_travel: rest.truncation * rest.relative, of_magnitude: rest.relative * rest.relative, absolute: rest.relative * absolute };
        history.moves(from, bound)
    }

    /// Evaluates again, at the accepted solution `x` at `amb.time`, the functions that write operating-point variables, on the
    /// discrete values as they stand now: a value only a variable reads changed after the solution was accepted, and no other
    /// function reads it. Nothing else of the solution moves.
    pub fn refresh_variables(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<(), AnalogError> {
        for (inst, st) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            for (function, _) in inst.variables.iter().filter_map(|variable| variable.value) {
                let f = &inst.functions[function];
                let ctx = AssemblyReads { solution: x, ambient: amb, slots: &self.slots, previous: &self.previous, revision: self.discrete_revision, held: &st.held, outputs: &st.outputs, lag: 0.0 };
                st.functions[function].call(inst, f, &ctx, Partials::None)?;
            }
            Watches::new(inst).accept_variables(st, &mut self.warnings);
        }
        Ok(())
    }

    /// Whether a function that writes operating-point variables reads the time, or the output of a term, which moves with it: a value of the host then moves between two changes of
    /// the discrete values.
    pub fn variables_read_time(&self) -> bool {
        let reads_time = |inst: &DeviceInstancePlan| {
            let mut writers = inst.variables.iter().filter_map(|variable| variable.value);
            writers.any(|(function, _)| inst.functions[function].reads.sources().any(|source| matches!(source, DevicePlanSource::Ambient(AmbientRead::Time) | DevicePlanSource::TermOutput(_))))
        };
        self.plan.instances.iter().any(reads_time)
    }

    /// The event pin the crossing `watch` of instance `instance` fires, both as `Rising` numbers them; `None` when there is none.
    pub fn crossing_event(&self, instance: usize, watch: usize) -> Option<EventPinIndex> {
        self.plan.instances.get(instance)?.crossings.get(watch).map(|crossing| crossing.event)
    }

    /// Whether an analog function tells a run something whatever it solves for: a trace, a crossing or a step bound it writes, or the
    /// fault of one that writes nothing and is called for that alone (ABI §7.2).
    pub fn reports(&self) -> bool {
        let is_told = |inst: &DeviceInstancePlan| !inst.step_bounds.is_empty() || !inst.traces.is_empty() || inst.functions.iter().any(|function| function.write_lengths.is_empty());
        self.has_crossings() || self.plan.instances.iter().any(is_told)
    }

    /// Whether a `CROSS` watch is written by an analog function (a transient locates it).
    pub fn has_crossings(&self) -> bool {
        self.plan.instances.iter().any(|inst| inst.crossings.iter().any(|w| w.value.is_some()))
    }

    /// The crossings an analog function writes, in instance and table order: what [`Assembly::crossing_motion`] is asked of.
    pub fn crossings(&self) -> Vec<CrossingPlace> {
        let of_instance = |(instance, plan): (usize, &DeviceInstancePlan)| {
            let written = plan.crossings.iter().enumerate().filter(|(_, crossing)| crossing.value.is_some());
            written.map(|(index, crossing)| CrossingPlace { watch: (instance, index), event: crossing.event, path: format!("{}.{}", plan.path, crossing.name) }).collect::<Vec<_>>()
        };
        self.plan.instances.iter().enumerate().flat_map(of_instance).collect()
    }

    /// The `CROSS` watches that went from `≤ 0` at the last accepted solution to `> 0` at `x`,
    /// evaluated as `accept` evaluates them, with nothing accepted: no watch, limit or history
    /// moves (docs/spec §17.3: the locator reads a step before it is accepted). A tolerance pin
    /// that is not finite and positive is `E0510`.
    pub fn rising(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<Vec<Rising>, AnalogError> {
        self.evaluate_for(x, amb, Need::ACCEPT)?;
        let mut out = Vec::new();
        let slots = SlotView { bytes: &self.slots, written: &self.written };
        for (index, (inst, st)) in self.plan.instances.iter().zip(&self.state).enumerate() {
            let watches = Watches::new(inst);
            for (wi, w) in inst.crossings.iter().enumerate() {
                let Some((fi, write)) = w.value else { continue };
                let now = st.functions[fi].f64(write);
                let Some(before) = st.watched.crossings[wi] else { continue };
                if before <= 0.0 && now > 0.0 && now.is_finite() {
                    out.push(Rising {
                        instance: index,
                        watch: wi,
                        before,
                        now,
                        ttol: watches.tolerance(w, "ttol", w.ttol, &slots)?,
                        etol: watches.tolerance(w, "etol", w.etol, &slots)?,
                    });
                }
            }
        }
        Ok(out)
    }

    /// The bytes of `VAR` watch `name` of instance `path` at the last
    /// accepted solution; `None` for one that has no value there (`variable` says why).
    pub fn var(&self, path: &str, name: &str) -> Option<&[u8]> {
        self.variable(path, name)?.bytes()
    }

    /// What `VAR` watch `name` of instance `path` gave at the last accepted solution.
    pub fn variable(&self, path: &str, name: &str) -> Option<&VariableValue> {
        let i = self.plan.instances.iter().position(|inst| inst.path == path)?;
        let w = self.plan.instances[i].variables.iter().position(|w| w.name == name)?;
        self.state[i].watched.variables[w].as_ref()
    }

    /// The names of the terms and of the `VAR` watches of instance `path`, in
    /// declaration order; `None` for an unknown instance.
    pub fn observable_names(&self, path: &str) -> Option<(Vec<&str>, Vec<&str>)> {
        let inst = self.plan.instances.iter().find(|inst| inst.path == path)?;
        let terms = inst.terms.iter().filter(|t| !t.unlinked).map(|t| t.name.as_str()).collect();
        let vars = inst.variables.iter().map(|w| w.name.as_str()).collect();
        Some((terms, vars))
    }

    /// The value of term `name` of instance `path` at its last evaluation;
    /// `None` for an unknown name, a term with no value or one not yet evaluated.
    pub fn term_value(&self, path: &str, name: &str) -> Option<f64> {
        let i = self.plan.instances.iter().position(|inst| inst.path == path)?;
        let (f, w) = self.plan.instances[i].terms.iter().find(|t| t.name == name)?.value?;
        let state = &self.state[i].functions[f];
        state.valid.then(|| state.f64(w))
    }

    /// The value at the solution `x` of the term at `term`, the positions of its instance and of itself (`term_index`), with
    /// nothing accepted. A term with no value is an error naming it.
    pub fn term_value_at(&mut self, (instance, term): (usize, usize), x: &[f64], ambient: SolveEnvironment) -> Result<f64, AnalogError> {
        self.evaluate_for(x, ambient, Need::ACCEPT.with_term(&self.plan.instances[instance].terms[term]))?;
        let plan = &self.plan.instances[instance];
        let (function, write) = plan.terms[term].value.ok_or_else(|| AnalogError::device(format!("term `{}` of instance `{}` has no value", plan.terms[term].name, plan.path)))?;
        Ok(self.state[instance].functions[function].f64(write))
    }

    /// The flow of term `term` of instance `instance` at the last accepted solution, an equilibrium when
    /// `equilibrium`: what the term adds to its equation there. A `FLOW` term gives its value, linearized through its
    /// limits as the solve reads it; a `DDT` term the companion current of its last stage, and 0 at an equilibrium
    /// ([`term_value`](Self::term_value) gives its argument, the charge). `None` for an unknown name, a term not yet
    /// evaluated, and a term of any other operator: those form a state on a pin of their own, never the flow of a
    /// branch.
    pub fn accepted_flow(&self, instance: &str, term: &str, equilibrium: bool) -> Option<f64> {
        let (index, at) = self.term_index(instance, term).ok()?;
        let (plan, state) = (&self.plan.instances[index], &self.state[index]);
        let term = &plan.terms[at];
        let (writer, _) = term.value?;
        if !state.functions[writer].valid {
            return None;
        }
        match term.operator {
            TermOperator::Direct => Some(Limits::new(plan).linear(term, state).value),
            TermOperator::TimeDerivative if equilibrium => Some(0.0),
            TermOperator::TimeDerivative => Some(state.ddt[at].current_back(1)),
            TermOperator::Delay | TermOperator::LastAccepted | TermOperator::Convolution => None,
        }
    }

    /// Whether term `term` of instance `instance` is a `DDT` term, whose flow is a companion current; `false` for an
    /// unknown name.
    pub fn is_companion_current(&self, instance: &str, term: &str) -> bool {
        self.term_index(instance, term).is_ok_and(|(index, at)| self.plan.instances[index].terms[at].operator == TermOperator::TimeDerivative)
    }

    /// The `(t, x)` samples a `CONVOLUTION` term of instance `path` keeps after compaction, oldest
    /// first; `None` for an unknown instance or a term that is no convolution.
    pub fn convolution_history(&self, path: &str, name: &str) -> Option<&[(f64, f64)]> {
        let i = self.plan.instances.iter().position(|inst| inst.path == path)?;
        let ti = self.plan.instances[i].terms.iter().position(|t| t.name == name && t.operator == TermOperator::Convolution)?;
        Some(self.state[i].convolution[ti].samples())
    }

    /// Every `TRACE` record written since the last drain, in order.
    pub fn drain_traces(&mut self) -> Vec<TraceRecord> {
        std::mem::take(&mut self.traces)
    }

    /// Every warning raised since the last drain, in order.
    pub fn drain_warnings(&mut self) -> Vec<RunWarning> {
        std::mem::take(&mut self.warnings)
    }

    /// The values at `x` of the continuous pins the digital side's reactions
    /// read, in instance, reaction and read order (0 for ground).
    pub fn samples(&self, x: &[f64]) -> Vec<f64> {
        self.plan.samples.iter().map(|s| s.map_or(0.0, |i| x[i])).collect()
    }
}

impl Assembly {
    /// The stamps of an equilibrium solve at iterate `x`: every `FLOW` and
    /// `DELAY` term in its Norton form; a `DDT` or `LAST_ACCEPTED` term adds
    /// nothing (its positions carry 0). The row of a node the host may hold
    /// is stamped in every solve, whether it holds the node or not.
    pub fn assemble_dc(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<Vec<Stamp<AnalogReference, f64>>, AnalogError> {
        let mut out = StampList::default();
        self.assemble_dc_into(x, amb, &mut out)?;
        Ok(out.into_vec())
    }

    /// [`assemble_dc`](Self::assemble_dc) into `out`, which is emptied first and which a caller that iterates keeps.
    pub fn assemble_dc_into(&mut self, x: &[f64], amb: SolveEnvironment, out: &mut StampList<AnalogReference, f64>) -> Result<(), AnalogError> {
        self.assemble(x, amb, None, Need::EQUILIBRIUM, out)
    }

    /// The stamps of the equilibrium linearized at its solution `op`: those of [`assemble_dc`](Self::assemble_dc) with every
    /// limit at `x̂ = x`. After an acceptance `assemble_dc` is the first iterate of a new solve, which a limit starts from its
    /// seed: its matrix is that of the seed and not of the solution.
    pub fn linearize_dc(&mut self, op: &[f64], amb: SolveEnvironment) -> Result<Vec<Stamp<AnalogReference, f64>>, AnalogError> {
        let mut out = StampList::default();
        self.assemble(op, amb, None, Need::LINEARIZATION, &mut out)?;
        Ok(out.into_vec())
    }

    /// The stamps of transient stage `stage` at iterate `x`: `FLOW` terms in
    /// their Norton form, `DDT` terms through the TR-BDF2 companion over
    /// their own history, `DELAY` terms at `amb.time − td` of theirs, `LAST_ACCEPTED`
    /// terms the value they kept at the last acceptance.
    /// Kept for a transient driver that stamps one stage by itself; the assembly tests are its first host.
    pub fn assemble_tran(
        &mut self,
        x: &[f64],
        amb: SolveEnvironment,
        stage: DdtStage,
    ) -> Result<Vec<Stamp<AnalogReference, f64>>, AnalogError> {
        let mut out = StampList::default();
        self.assemble_tran_into(x, amb, stage, &mut out)?;
        Ok(out.into_vec())
    }

    /// [`assemble_tran`](Self::assemble_tran) into `out`, which is emptied first: a caller that
    /// stamps every iteration keeps one buffer, and a stage of the same shape allocates nothing.
    pub fn assemble_tran_into(
        &mut self,
        x: &[f64],
        amb: SolveEnvironment,
        stage: DdtStage,
        out: &mut StampList<AnalogReference, f64>,
    ) -> Result<(), AnalogError> {
        self.assemble(x, amb, Some(stage), Need::NEWTON, out)
    }

    /// Fills `out`, emptied first, with the stamps of an equilibrium solve (`stage` `None`) or of
    /// one transient stage.
    fn assemble(
        &mut self,
        x: &[f64],
        amb: SolveEnvironment,
        stage: Option<DdtStage>,
        need: Need,
        out: &mut StampList<AnalogReference, f64>,
    ) -> Result<(), AnalogError> {
        out.clear();
        // the terms stamp the same places at every solve of this assembly; what the forces stamp depends on what is held
        out.begin_table(self.table_key);
        // the first stamping records the places, in order, on this thread
        match self.workers.threads_for(self.plan.instances.len(), self.pass.of_a_pass()).filter(|_| out.has_recorded_places()) {
            Some(threads) => self.assemble_split(&threads, x, amb, stage, need, out)?,
            None => {
                self.evaluate_for(x, amb, need)?;
                self.begin_stage(stage);
                if stage.is_some() {
                    self.prepare_convolutions(x, amb)?;
                }
                let stamping = self.stamping(x, amb);
                for (inst, st) in self.plan.instances.iter().zip(&self.state) {
                    stamping.terms(inst, st, out)?;
                }
            }
        }
        if !out.end_table() {
            return Err(AnalogError::device("the terms of the assembly stamped other places than at their first stamping".to_string()));
        }
        for force in &self.plan.forces {
            force.stamp(&self.slots, amb.source_scale, out);
        }
        Ok(())
    }

    /// Takes the stage the solve being assembled is of.
    fn begin_stage(&mut self, stage: Option<DdtStage>) {
        self.stage = stage;
        self.jump_read = stage.is_some_and(|stage| stage.jump == JumpPosition::Reads);
    }

    /// What the stamps of one instance are made with, in the stage taken.
    fn stamping<'a>(&'a self, solution: &'a [f64], ambient: SolveEnvironment) -> InstanceStamping<'a> {
        InstanceStamping { solution, ambient, stage: self.stage, jump_read: self.jump_read, slots: SlotView { bytes: &self.slots, written: &self.written } }
    }

    /// The evaluation, the convolution steps and the stamps of each instance on `threads`, each into its own part; then the
    /// parts added in the order of the circuit, so that `out` holds what one thread writes, bit for bit.
    fn assemble_split(
        &mut self,
        threads: &ThreadPool,
        x: &[f64],
        amb: SolveEnvironment,
        stage: Option<DdtStage>,
        need: Need,
        out: &mut StampList<AnalogReference, f64>,
    ) -> Result<(), AnalogError> {
        self.forks += 1;
        self.begin_stage(stage);
        let stamping = InstanceStamping { solution: x, ambient: amb, stage, jump_read: self.jump_read, slots: SlotView { bytes: &self.slots, written: &self.written } };
        let evaluation = InstanceEvaluation { solution: x, ambient: amb, need, slots: &self.slots, previous: &self.previous, revision: self.discrete_revision, iteration: self.iteration, noise_analysis: self.noise_analysis };
        SplitInstances { threads, instances: &self.plan.instances, state: &mut self.state, parts: &mut self.parts }.run(|inst, st, part| {
            evaluation.run(inst, st, &mut part.traces).map_err(|error| (InstanceStage::Evaluation, error))?;
            if stage.is_some() {
                evaluation.convolutions(inst, st, stamping.jump_read).map_err(|error| (InstanceStage::Convolution, error))?;
            }
            part.stamps.begin_part();
            stamping.terms(inst, st, &mut part.stamps).map_err(|error| (InstanceStage::Stamp, error))
        });
        InstancePart::gather(&mut self.parts, &mut self.traces)?;
        self.parts.iter().for_each(|part| out.add_part(&part.stamps));
        Ok(())
    }

    /// Computes, for every `CONVOLUTION` term, the history part of a transient solve at `amb.time`,
    /// once per time, and again when its input is found to jump there (ABI Annex D, "A convolution in a transient step").
    fn prepare_convolutions(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<(), AnalogError> {
        let evaluation = InstanceEvaluation { solution: x, ambient: amb, need: Need::NEWTON, slots: &self.slots, previous: &self.previous, revision: self.discrete_revision, iteration: self.iteration, noise_analysis: self.noise_analysis };
        for (inst, st) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            evaluation.convolutions(inst, st, self.jump_read)?;
        }
        Ok(())
    }

    /// Whether a solve may find that the input of a convolution jumped ([`Self::find_input_jumps`]).
    pub fn has_convolutions(&self) -> bool {
        self.plan.instances.iter().any(|inst| inst.terms.iter().any(|t| t.operator == TermOperator::Convolution && !t.unlinked))
    }

    /// Whether the solve just made at `time`, of a step that reads a jump of the design, found a convolution whose own input jumped, one no
    /// solve at `time` had found before (docs/spec §14.14.6): the solve is then made again, its history stepping there. A history whose input
    /// did not jump is linear across the step, whatever else of the design jumped.
    pub fn find_input_jumps(&mut self, time: f64) -> bool {
        if !self.jump_read {
            return false;
        }
        let slots = SlotView { bytes: &self.slots, written: &self.written };
        let mut found = false;
        for (inst, st) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            for (ti, t) in inst.terms.iter().enumerate().filter(|(_, t)| t.operator == TermOperator::Convolution && !t.unlinked) {
                let value = Limits::new(inst).linear(t, st).value;
                found |= st.convolution[ti].find_jump(time, value, slots.compaction_of(t, self.compaction));
            }
        }
        found
    }

    /// The small-signal system at operating point `op` and sweep frequency
    /// `amb.freq`: the matrix `Σ resp(ω)·∂v` and the stimulus right side
    /// `−Σ w·g·(RE + j·IM)`. Every limit holds `x̂ = x`. A node the host
    /// holds has no small signal.
    pub fn assemble_ac(&mut self, op: &[f64], amb: SolveEnvironment) -> Result<(ComplexStamps, ComplexStamps), AnalogError> {
        self.evaluate_for(op, amb, Need::AC)?;
        let omega = 2.0 * std::f64::consts::PI * amb.frequency;
        let (mut matrix, mut rhs) = (Vec::new(), Vec::new());
        for (inst, st) in self.plan.instances.iter().zip(&self.state) {
            let small_signal = SmallSignal::new(inst, st, omega);
            for t in &inst.terms {
                if let Some(unknown) = &t.defined {
                    matrix.push(Stamp::Matrix(unknown.clone(), unknown.clone(), Complex64::new(1.0, 0.0)));
                }
                small_signal.stamp_term(t, &mut matrix, &mut rhs);
            }
        }
        for force in &self.plan.forces {
            force.stamp_small_signal(&self.slots, &mut matrix);
        }
        Ok((matrix, rhs))
    }

    /// The entries of the small-signal matrix at operating point `op` whose response is no ratio of polynomials in `s`: those of the
    /// `DELAY` and `CONVOLUTION` terms.
    pub fn transcendental_entries(&mut self, op: &[f64], amb: SolveEnvironment) -> Result<Vec<TranscendentalEntry>, AnalogError> {
        self.evaluate_for(op, amb, Need::AC)?;
        let omega = 2.0 * std::f64::consts::PI * amb.frequency;
        let mut entries = Vec::new();
        for (instance, state) in self.plan.instances.iter().zip(&self.state) {
            SmallSignal::new(instance, state, omega).transcendental_entries(&mut entries);
        }
        Ok(entries)
    }

    /// The noise sources at operating point `op` and sweep frequency
    /// `amb.freq`: one column per `NOISE` input, through every term that
    /// reads it, with its density `PSD` (ABI Annex D). Densities are
    /// evaluated here only (A4).
    pub fn noise_sources(&mut self, op: &[f64], amb: SolveEnvironment) -> Result<Vec<NoiseColumn>, AnalogError> {
        self.evaluate_for(op, amb, Need::NOISE)?;
        let omega = 2.0 * std::f64::consts::PI * amb.frequency;
        let mut out = Vec::new();
        for (inst, st) in self.plan.instances.iter().zip(&self.state) {
            SmallSignal::new(inst, st, omega).noise_columns(&mut out);
        }
        Ok(out)
    }

    /// The small-signal stimuli of instance `instance` at `operating_point` and sweep
    /// frequency `ambient.freq`: one column per `STIM` input, through every term that reads it, with
    /// the phase of its phasor. The input-referred noise reads the transfer from them (design
    /// D11). An `instance` that is not in the plan is an error naming it.
    pub fn stimulus_columns(&mut self, operating_point: &[f64], ambient: SolveEnvironment, instance: &str) -> Result<Vec<StimulusColumn>, AnalogError> {
        let index = self.instance_index(instance)?;
        self.evaluate_for(operating_point, ambient, Need::AC)?;
        let omega = 2.0 * std::f64::consts::PI * ambient.frequency;
        let mut out = Vec::new();
        SmallSignal::new(&self.plan.instances[index], &self.state[index], omega).stimulus_columns(&mut out);
        Ok(out)
    }

    /// Term `term` of instance `instance` linearized at `operating_point` and sweep frequency
    /// `ambient.freq`: its partials against the unknowns and against each `NOISE` input, the
    /// operator's response applied. An unknown instance or term is an error naming it.
    pub fn term_linearization(
        &mut self,
        operating_point: &[f64],
        ambient: SolveEnvironment,
        instance: &str,
        term: &str,
    ) -> Result<TermLinearization, AnalogError> {
        let (index, term_index) = self.term_index(instance, term)?;
        let need = Need { small_signal: true, response: true, ..Need::NEWTON }.with_term(&self.plan.instances[index].terms[term_index]);
        self.evaluate_for(operating_point, ambient, need)?;
        self.linearize_outputs(operating_point, ambient)?;
        let omega = 2.0 * std::f64::consts::PI * ambient.frequency;
        let instance_plan = &self.plan.instances[index];
        Ok(SmallSignal::new(instance_plan, &self.state[index], omega).term_linearization(&instance_plan.terms[term_index]))
    }

    /// The small-signal value of term `term` of instance `instance` at `operating_point` and sweep frequency
    /// `ambient.frequency`, where the unknowns have the phasors `solution`: its operator's response applied, and what
    /// its `STIM` inputs drive included. An unknown instance or term is an error naming it.
    pub fn term_phasor(
        &mut self,
        operating_point: &[f64],
        ambient: SolveEnvironment,
        instance: &str,
        term: &str,
        solution: &[Complex64],
    ) -> Result<Complex64, AnalogError> {
        let (index, term_index) = self.term_index(instance, term)?;
        self.evaluate_for(operating_point, ambient, Need::AC.with_term(&self.plan.instances[index].terms[term_index]))?;
        self.linearize_outputs(operating_point, ambient)?;
        let omega = 2.0 * std::f64::consts::PI * ambient.frequency;
        let instance_plan = &self.plan.instances[index];
        Ok(SmallSignal::new(instance_plan, &self.state[index], omega).term_phasor(&instance_plan.terms[term_index], solution))
    }

    /// The positions of the instance at `instance` in the plan and of its term `term`; an unknown one is an error
    /// naming it.
    pub fn term_index(&self, instance: &str, term: &str) -> Result<(usize, usize), AnalogError> {
        let index = self.instance_index(instance)?;
        let found = self.plan.instances[index].terms.iter().position(|t| t.name == term);
        found.map(|at| (index, at)).ok_or_else(|| AnalogError::device(format!("instance `{instance}` has no term `{term}`")))
    }

    /// Whether the plan has the term at `term`, the positions of its instance and of itself.
    pub fn has_term(&self, (instance, term): (usize, usize)) -> bool {
        self.plan.instances.get(instance).is_some_and(|instance| term < instance.terms.len())
    }

    /// The position of the instance at `path` in the plan.
    pub(super) fn instance_index(&self, path: &str) -> Result<usize, AnalogError> {
        self.plan
            .instances
            .iter()
            .position(|inst| inst.path == path)
            .ok_or_else(|| AnalogError::device(format!("no instance `{path}` in the plan")))
    }

    /// Records, for every `DDT` term, its value at the converged solution `x`
    /// as the newest history row: every limit holds `x̂ = x` for it, as in a
    /// small-signal solve, so the row is the term's argument at the solution
    /// and not its limit linearization `q(x̂) + g·(x − x̂)`, which for a
    /// nonlinear `q` and a held `x̂` far from `x` is not `q(x)` at all. Called once per converged solve, where the
    /// Newton state buffer gains its row (a stage, an operating point, an
    /// initial-condition row), so the two stay aligned.
    pub fn push_stage(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<(), AnalogError> {
        // the row is the values at the solution: with every limit at `x̂ = x` no partial enters one
        self.evaluate_for(x, amb, Need { small_signal: true, terms: TermReads::TimeDerivatives, partials: Partials::None, ..Need::NEWTON })?;
        self.iteration = 0;
        let stage = self.stage.take();
        self.settle_outputs(x, amb, stage)?;
        for (inst, st) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            for (ti, t) in inst.terms.iter().enumerate() {
                if t.operator == TermOperator::TimeDerivative {
                    let q = Limits::new(inst).linear(t, st).value;
                    let i = stage.map_or(0.0, |stage| st.ddt[ti].companion_current(stage, q));
                    st.ddt[ti].push(q, i);
                }
            }
        }
        Ok(())
    }

    /// The `DDT` states of the step the last two stages completed: per term, its value at `t_n`,
    /// `t_{n+γ}` and `t_{n+1}` (the three newest history rows), its companion current at `t_n`
    /// and `t_{n+1}`, and its own `abstol` when the instance gave a finite positive one. What the
    /// truncation test measures (§15.2 rule 1, §17.2 Resolution); a row no stage produced reads
    /// 0 for its current.
    pub fn ddt_states(&self) -> Vec<DdtState> {
        let mut out = Vec::new();
        for (inst, st) in self.plan.instances.iter().zip(&self.state) {
            for (ti, t) in inst.terms.iter().enumerate().filter(|(_, t)| t.operator == TermOperator::TimeDerivative && !t.unlinked) {
                let h = &st.ddt[ti];
                let abstol = t.abstol.map(|s| RealCell::read(&self.slots[s]));
                out.push(DdtState {
                    charge: [h.back(3), h.back(2), h.back(1)],
                    current: [h.current_back(3), h.current_back(1)],
                    abstol: abstol.filter(|a| a.is_finite() && *a > 0.0),
                });
            }
        }
        out
    }

    /// The term histories and limit states, to restore when a step is rejected.
    pub fn snapshot(&self) -> AssemblySnapshot {
        AssemblySnapshot {
            ddt: self.state.iter().map(|s| s.ddt.clone()).collect(),
            held: self.state.iter().map(|s| s.held.clone()).collect(),
            delay: self.state.iter().map(|s| s.delay.clone()).collect(),
            convolution: self.state.iter().map(|s| s.convolution.clone()).collect(),
            last_accepted: self.state.iter().map(|s| s.last_accepted.clone()).collect(),
            outputs: self.state.iter().map(|s| s.outputs.clone()).collect(),
            watched: self.state.iter().map(|s| s.watched.clone()).collect(),
        }
    }

    /// [`snapshot`](Self::snapshot) into `kept`, a snapshot of this assembly that nothing restores any more: its buffers are written
    /// over.
    pub fn snapshot_into(&self, kept: &mut AssemblySnapshot) {
        let AssemblySnapshot { ddt, held, delay, convolution, last_accepted, outputs, watched } = kept;
        for (i, state) in self.state.iter().enumerate() {
            ddt[i].clone_from(&state.ddt);
            held[i].clone_from(&state.held);
            delay[i].clone_from(&state.delay);
            convolution[i].clone_from(&state.convolution);
            last_accepted[i].clone_from(&state.last_accepted);
            outputs[i].clone_from(&state.outputs);
            watched[i].clone_from(&state.watched);
        }
    }

    /// Returns every term history and limit state to `snap`.
    pub fn restore(&mut self, snap: &AssemblySnapshot) {
        for (i, st) in self.state.iter_mut().enumerate() {
            st.ddt.clone_from(&snap.ddt[i]);
            st.held.clone_from(&snap.held[i]);
            st.delay.clone_from(&snap.delay[i]);
            st.convolution.clone_from(&snap.convolution[i]);
            st.last_accepted.clone_from(&snap.last_accepted[i]);
            st.outputs.clone_from(&snap.outputs[i]);
            st.watched.clone_from(&snap.watched[i]);
        }
    }
}

/// The evaluation of one instance at a solution: it writes the instance's own state and traces and nothing else, so
/// instances are evaluated on any threads.
struct InstanceEvaluation<'a> {
    solution: &'a [f64],
    ambient: SolveEnvironment,
    need: Need,
    slots: &'a [Arc<[u8]>],
    previous: &'a [Arc<[u8]>],
    revision: u64,
    iteration: u64,
    /// A noise analysis runs: the partials against noise responses are asked too.
    noise_analysis: bool,
}

impl InstanceEvaluation<'_> {
    /// Calls the functions of `inst` the need asks for, those writing limits first, and checks what the solve reads.
    fn run(&self, inst: &DeviceInstancePlan, st: &mut InstanceState, traces: &mut Vec<TraceRecord>) -> Result<(), AnalogError> {
        let limits = Limits::new(inst);
        limits.hold_unwritten(st);
        let rest = (0..inst.functions.len()).filter(|function| !inst.functions[*function].limits && self.need.calls(&inst.functions[*function]));
        for fi in inst.limit_order.iter().copied().chain(rest) {
            let f = &inst.functions[fi];
            let ctx = AssemblyReads { solution: self.solution, ambient: self.ambient, slots: self.slots, previous: self.previous, revision: self.revision, held: &st.held, outputs: &st.outputs, lag: 0.0 };
            if st.functions[fi].call(inst, f, &ctx, self.need.asked_of(inst).with_noise_where(self.noise_analysis))? {
                Watches::new(inst).record_traces(f, &st.functions[fi], self.iteration, traces);
            }
            if f.limits {
                limits.take_iterates(fi, st, self.need.small_signal);
            }
        }
        st.check_finite(inst, self.need)?;
        Ok(())
    }

    /// The history part of each `CONVOLUTION` term of `inst` at this time.
    fn convolutions(&self, inst: &DeviceInstancePlan, st: &mut InstanceState, jump_read: bool) -> Result<(), AnalogError> {
        for ti in (0..inst.terms.len()).filter(|ti| inst.terms[*ti].operator == TermOperator::Convolution && !inst.terms[*ti].unlinked) {
            let reads = AssemblyReads { solution: self.solution, ambient: self.ambient, slots: self.slots, previous: self.previous, revision: self.revision, held: &[], outputs: &[], lag: 0.0 };
            st.convolution_step(inst, ti, jump_read, &reads)?;
        }
        Ok(())
    }
}

/// What the stamps of one instance's terms are made with.
struct InstanceStamping<'a> {
    solution: &'a [f64],
    ambient: SolveEnvironment,
    stage: Option<DdtStage>,
    jump_read: bool,
    slots: SlotView<'a>,
}

impl InstanceStamping<'_> {
    /// Stamps the terms of `inst`, in the order of its plan.
    fn terms(&self, inst: &DeviceInstancePlan, st: &InstanceState, out: &mut StampList<AnalogReference, f64>) -> Result<(), AnalogError> {
        let (x, amb, stage) = (self.solution, self.ambient, self.stage);
        for (ti, t) in inst.terms.iter().enumerate().filter(|(_, t)| !t.keeps_output()) {
            let linear = Limits::new(inst).linear(t, st);
            if let Some(unknown) = &t.defined {
                out.matrix(unknown, unknown, 1.0);
            }
            match (t.operator, stage) {
                (TermOperator::Convolution, Some(_)) => {
                    let history = &st.convolution[ti];
                    let step = history.step_at(amb.time, history.jumps_at(amb.time, self.jump_read)).ok_or_else(|| AnalogError::device(format!("instance `{}`: term `{}`: no convolution step at {}", inst.path, t.name, amb.time)))?;
                    ConvolutionStamp { term: t, linear }.transient(step, x, out);
                }
                (TermOperator::Convolution, None) => {
                    ConvolutionStamp { term: t, linear }.equilibrium(st.steady_gain(t).unwrap_or(f64::NAN), x, out);
                }
                (TermOperator::TimeDerivative, Some(stage)) => DdtStamp { term: t, linear, history: &st.ddt[ti], stage }.stamp(x, out),
                (TermOperator::TimeDerivative, None) => FlowStamp::new(t, linear).zeros(out),
                (TermOperator::LastAccepted, stage) => {
                    LastAcceptedStamp { term: t, linear, kept: &st.last_accepted[ti], transient: stage.is_some() }.stamp(out);
                }
                (TermOperator::Delay, Some(_)) => {
                    let td = t.delay.map_or(0.0, |(f, w)| st.functions[f].f64(w));
                    let delay = DelayStamp {
                        path: &inst.path,
                        term: t,
                        linear,
                        history: &st.delay[ti],
                        interpolation: t.interpolation,
                        now: amb.time,
                        delay: td,
                        max: self.slots.bound_of(t),
                    };
                    delay.stamp(x, out)?;
                }
                _ => FlowStamp::new(t, linear).norton(x, out),
            }
        }
        Ok(())
    }
}

/// What one instance gives to a solve split over threads: its own buffers, kept from solve to solve.
#[derive(Debug, Default)]
pub(super) struct InstancePart {
    stamps: StampList<AnalogReference, f64>,
    traces: Vec<TraceRecord>,
    failed: Option<(InstanceStage, AnalogError)>,
}

impl InstancePart {
    /// Adds the traces of the parts to `traces` and gives the failure a single thread would have met first: every
    /// instance is evaluated before any convolves, and every one convolves before any stamps.
    fn gather(parts: &mut [InstancePart], traces: &mut Vec<TraceRecord>) -> Result<(), AnalogError> {
        let first = parts.iter().enumerate().filter_map(|(index, part)| part.failed.as_ref().map(|(stage, _)| (*stage, index))).min();
        let traced = match first {
            Some((InstanceStage::Evaluation, index)) => index + 1,
            _ => parts.len(),
        };
        for (index, part) in parts.iter_mut().enumerate() {
            if index < traced {
                traces.append(&mut part.traces);
            } else {
                part.traces.clear();
            }
        }
        match first.and_then(|(_, index)| parts[index].failed.take()) {
            Some((_, error)) => Err(error),
            None => Ok(()),
        }
    }
}

/// The part of the work on one instance, in the order one thread does them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum InstanceStage {
    Evaluation,
    Convolution,
    Stamp,
}

/// The instances of one solve, shared out over the threads of a equal.
struct SplitInstances<'a> {
    threads: &'a ThreadPool,
    instances: &'a [DeviceInstancePlan],
    state: &'a mut [InstanceState],
    parts: &'a mut Vec<InstancePart>,
}

impl SplitInstances<'_> {
    /// Runs `job` once for each instance. A thread takes a few instances at a time and then more, the cores being
    /// unequal.
    fn run(self, job: impl Fn(&DeviceInstancePlan, &mut InstanceState, &mut InstancePart) -> Result<(), (InstanceStage, AnalogError)> + Sync) {
        self.parts.resize_with(self.instances.len(), InstancePart::default);
        let chunk = (self.instances.len() / (self.threads.current_num_threads() * 8)).max(1);
        let (instances, state, parts) = (self.instances, self.state, self.parts);
        self.threads.install(|| {
            instances.par_iter().zip(state.par_iter_mut()).zip(parts.par_iter_mut()).with_max_len(chunk).for_each(|((inst, st), part)| {
                part.failed = job(inst, st, part).err();
            });
        });
    }
}

/// Which outputs one evaluation needs beyond the rows of a Newton solve.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Need {
    /// `STIM` strengths (a small-signal sweep).
    pub stimulus: bool,
    /// `NOISE` densities (a noise sweep).
    pub noise: bool,
    /// `VAR`, `CROSS` and `CAP` watches (an accepted solution).
    pub watch: bool,
    /// A small-signal linearization: every limit holds `x̂ = x`.
    pub small_signal: bool,
    /// The frequency responses of `CONVOLUTION` terms (a small-signal sweep).
    pub response: bool,
    /// The terms whose values it reads.
    pub terms: TermReads,
    /// The unlinked terms (`TermPlan::unlinked`): one is evaluated where it is asked for alone.
    pub unlinked: bool,
    /// The partials it reads.
    pub partials: Partials,
}

/// The terms an evaluation reads the values of: only they are checked to be finite (ABI §9.5).
#[derive(Clone, Copy, Debug)]
pub(crate) enum TermReads {
    /// Every term.
    All,
    /// All but the `DDT` terms: an iteration of an equilibrium stamps 0 for them.
    Equilibrium,
    /// The `DDT` terms alone: the row a converged solve leaves in their histories. The solve has checked the others, and the
    /// row at the start of a transient follows the acceptance of its operating point, where `now() - last_accepted(now())` is 0.
    TimeDerivatives,
}

impl TermReads {
    /// Whether a term of `operator` is read.
    fn holds(self, operator: TermOperator) -> bool {
        match self {
            TermReads::All => true,
            TermReads::Equilibrium => operator != TermOperator::TimeDerivative,
            TermReads::TimeDerivatives => operator == TermOperator::TimeDerivative,
        }
    }
}

impl Need {
    /// The partials the calls for `instance` ask for. A need that reads values alone still reads the partials through which a
    /// limit's distance moves a value a history keeps ([`Limits::linear`]), but for a small-signal solve, whose distances are 0.
    fn asked_of(self, instance: &DeviceInstancePlan) -> Partials {
        if self.partials == Partials::None && !self.small_signal && instance.history_through {
            Partials::Seeded
        } else {
            self.partials
        }
    }

    /// Whether a solve with this need calls `function`.
    fn calls(self, function: &FnPlan) -> bool {
        !function.output && self.calls_in_solve(function)
    }

    /// [`calls`](Self::calls) of a function that writes nothing of a term whose output is kept beside the solve.
    fn calls_in_solve(self, function: &FnPlan) -> bool {
        function.rows
            || function.kernel == KernelRole::SteadyGain
            || (self.response && function.kernel == KernelRole::Response)
            || (self.stimulus && function.stimulus)
            || (self.noise && function.noise)
            || (self.watch && function.watch)
            || (self.unlinked && function.unlinked)
    }

    /// This need, and the unlinked terms when `term` is one.
    fn with_term(self, term: &TermPlan) -> Need {
        Need { unlinked: term.unlinked, ..self }
    }

    pub const NEWTON: Need = Need { stimulus: false, noise: false, watch: false, small_signal: false, response: false, terms: TermReads::All, unlinked: false, partials: Partials::Seeded };
    pub const EQUILIBRIUM: Need = Need { terms: TermReads::Equilibrium, ..Need::NEWTON };
    pub const LINEARIZATION: Need = Need { small_signal: true, ..Need::EQUILIBRIUM };
    pub const AC: Need = Need { stimulus: true, small_signal: true, response: true, ..Need::NEWTON };
    pub const NOISE: Need = Need { noise: true, small_signal: true, response: true, partials: Partials::WithNoise, ..Need::NEWTON };
    pub const ACCEPT: Need = Need { watch: true, partials: Partials::None, ..Need::NEWTON };
}

/// Everything a read cell's bytes come from.
pub(crate) struct AssemblyReads<'a> {
    pub solution: &'a [f64],
    pub ambient: SolveEnvironment,
    pub slots: &'a [Arc<[u8]>],
    pub previous: &'a [Arc<[u8]>],
    /// `Assembly::discrete_revision` of `slots` and `previous`.
    pub revision: u64,
    pub held: &'a [AssemblyHeld],
    /// Per term, its output (`TermPlan::keeps_output`).
    pub outputs: &'a [f64],
    /// The lag a kernel function reads (`TERM_KERNEL_LAG`); 0 outside a kernel call.
    pub lag: f64,
}

impl AssemblyReads<'_> {
    /// The bytes of every read of function `f`, one after the other.
    pub fn bytes_of(&self, f: &FnPlan) -> Vec<u8> {
        let mut bytes = vec![0; f.reads.length()];
        for (source, cell) in f.reads.discrete().chain(f.reads.solve()) {
            self.place(source, &mut bytes[cell]);
        }
        bytes
    }

    /// Brings `bytes`, the reads of a function as `reads` places them, up to date: the reads of discrete slots only when
    /// the slots changed since `revision`, which it takes to theirs, and the reads of the solve always. Whether any byte changed.
    fn refresh(&self, reads: &ReadTable, bytes: &mut [u8], revision: &mut u64) -> bool {
        let mut changed = false;
        if *revision != self.revision {
            for (source, cell) in reads.discrete() {
                changed |= self.place(source, &mut bytes[cell]);
            }
            *revision = self.revision;
        }
        for (source, cell) in reads.solve() {
            changed |= self.place(source, &mut bytes[cell]);
        }
        changed
    }

    /// Writes the bytes `source` holds into `cell`, the cell of one read; whether they differ from those it held.
    fn place(&self, source: DevicePlanSource, cell: &mut [u8]) -> bool {
        // a real cell is compared and written as one word, not byte by byte
        let real = |cell: &mut [u8], value: f64| {
            let bytes = value.to_le_bytes();
            match <&mut [u8; 8]>::try_from(&mut *cell) {
                Ok(held) => {
                    let changed = *held != bytes;
                    *held = bytes;
                    changed
                }
                Err(_) => Self::replace(cell, &bytes),
            }
        };
        match source {
            DevicePlanSource::Unknown(i) => real(cell, self.solution[i]),
            DevicePlanSource::Zero => {
                let changed = cell.iter().any(|byte| *byte != 0);
                cell.fill(0);
                changed
            }
            DevicePlanSource::Slot(s) => Self::replace(cell, &self.slots[s]),
            DevicePlanSource::Field { slot, offset, .. } => {
                let held = &self.slots[slot as usize][offset as usize..offset as usize + cell.len()];
                Self::replace(cell, held)
            }
            DevicePlanSource::Previous(s) => Self::replace(cell, &self.previous[s]),
            DevicePlanSource::LimitValue(i) => real(cell, self.held[i].value),
            DevicePlanSource::LimitPrevious(i) => real(cell, self.held[i].last),
            DevicePlanSource::LimitAge(i) => Self::replace(cell, &[self.held[i].age]),
            DevicePlanSource::Ambient(AmbientRead::Equilibrium) => Self::replace(cell, &[u8::from(self.ambient.is_static)]),
            DevicePlanSource::Ambient(AmbientRead::Time) => real(cell, self.ambient.time),
            DevicePlanSource::Ambient(AmbientRead::Frequency) => real(cell, self.ambient.frequency),
            DevicePlanSource::Ambient(AmbientRead::MinimumConductance) => real(cell, self.ambient.gmin),
            DevicePlanSource::Ambient(AmbientRead::SourceScale) => real(cell, self.ambient.source_scale),
            DevicePlanSource::KernelLag => real(cell, self.lag),
            DevicePlanSource::TermOutput(i) => real(cell, self.outputs[i]),
        }
    }

    /// Makes `cell` hold `bytes`; whether it did not already.
    fn replace(cell: &mut [u8], bytes: &[u8]) -> bool {
        if cell == bytes {
            return false;
        }
        cell.copy_from_slice(bytes);
        true
    }
}

//! One solve's evaluation (design `device::assembly`, ABI §9.1, §9.5): the
//! assembly keeps, per analog function, the bytes it last read and the
//! outputs and partials it returned. A function whose read bytes are
//! unchanged is not called and its outputs are reused (F3). The discrete pins
//! analog functions read are the assembly's own byte slots, written by
//! `set_discrete` (ABI Annex D). A non-finite value or seeded partial that the
//! solve reads fails it, naming instance, cell and origin (A4).

mod crossing_motion;
mod outputs;
mod reached;
mod tangent;

use num_complex::Complex64;
use piperine_abi::shape::index::{DiscretePinIndex, EventPinIndex};
use piperine_abi::shape::specification::{SmallSignalSourceKind, TermOperator};

use super::cell::RealCell;
use super::ddt::{DdtStamp, History, DdtStage, JumpPosition};
use super::convolution::{CompactionTolerances, ConvolutionStamp, ConvolutionStep, Convolved};
use super::delay::{DelayStamp, Delayed};
use super::flow::FlowStamp;
use super::limit::{LimitState, Limits};
use super::slot_view::SlotView;
use super::small_signal::{ComplexStamps, NoiseColumn, SmallSignal, StimulusColumn, TermLinearization};
use super::watch::{RunWarning, VariableValue, WatchAccepted, TraceRecord, Watched, Watches};
use super::plan::{AmbientRead, AnalogPlan, DeviceInstancePlan, DevicePlanSource, FnPlan, HeldRead, KernelRole, TermPlan};
use crate::error::{AnalogError, RunCode, SolverDomain};
use crate::math::integration::DdtState;
use crate::math::linear::Stamp;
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
    /// The bytes of every read at the last call, concatenated.
    read: Vec<u8>,
    /// Whether `out` and `jac` hold a call's results.
    valid: bool,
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
        self.valid && self.read == bytes
    }

    /// The `F64` at byte 0 of write `w`.
    pub fn f64(&self, w: usize) -> f64 {
        RealCell::read(&self.out[w])
    }

    /// Calls function `f` of `inst` unless its read bytes are those of its last call (F3);
    /// whether it was called and gave its results. Its `TRACE` buffers start each call empty (A5). The panic of a function that only
    /// observes is kept in `panicked` and is no error (§21 rule 6).
    pub fn call(&mut self, inst: &DeviceInstancePlan, f: &FnPlan, ctx: &AssemblyReads<'_>, scratch: &mut Vec<u8>) -> Result<bool, AnalogError> {
        scratch.clear();
        for (source, len) in &f.reads {
            ctx.push(*source, *len, scratch);
        }
        if (self.valid || self.panicked.is_some()) && self.read == *scratch {
            return Ok(false);
        }
        for (slot, _) in &f.traces {
            self.out[*slot].fill(0);
        }
        self.jacobian.fill(0.0);
        (self.valid, self.panicked) = (false, None);
        if let Err(e) = inst.handle.evaluate_packed(f.function_index, scratch, &mut self.out, &f.seed, &mut self.jacobian) {
            self.panicked = e.panic().filter(|_| f.observes).map(str::to_string);
            if self.panicked.is_none() {
                return Err(AnalogError::device(format!("instance `{}`: function `{}` ({}): {e}", inst.path, f.name, f.origin)));
            }
        }
        self.read.clear();
        self.read.extend_from_slice(scratch);
        self.valid = self.panicked.is_none();
        Ok(self.valid)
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
        self.check_finite_terms(inst, need)?;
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

    /// A4 over the terms the evaluation reads: each value, its delay and the partials it stamps are finite.
    fn check_finite_terms(&self, inst: &DeviceInstancePlan, need: Need) -> Result<(), AnalogError> {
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
            if t.operator == TermOperator::LastAccepted {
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
    fn convolution_step(&mut self, inst: &DeviceInstancePlan, ti: usize, jump: bool, reads: &AssemblyReads<'_>, scratch: &mut Vec<u8>) -> Result<ConvolutionStep, AnalogError> {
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
            functions[kf].call(inst, &inst.functions[kf], &at, scratch)?;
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
    pub(super) slots: Vec<Vec<u8>>,
    /// Whether the discrete side has written each slot since the assembly was made.
    pub(super) written: Vec<bool>,
    pub(super) previous: Vec<Vec<u8>>,
    pub(crate) state: Vec<InstanceState>,
    pub(super) scratch: Vec<u8>,
    /// `TRACE` records not yet drained; never part of a snapshot (A5).
    pub(super) traces: Vec<TraceRecord>,
    /// The warnings of accepted solutions not yet drained; never part of a snapshot.
    pub(super) warnings: Vec<RunWarning>,
    /// Newton iterations since the last recorded converged solve.
    pub(super) iteration: u64,
    /// The transient stage of the last assembly (`None` after an equilibrium one): the stage the
    /// next converged solve's companion currents belong to.
    pub(super) stage: Option<DdtStage>,
    /// The run's compaction tolerances: those of a `CONVOLUTION` term that names none of its own.
    pub(super) compaction: CompactionTolerances,
    /// The absolute tolerance Newton holds each unknown to, which measures a change of one that is near 0; empty before a run says it.
    pub(super) tolerances: Vec<f64>,
    /// Whether the last assembly was a stage of a step that reads a jump: what a `CONVOLUTION` term's
    /// history records at acceptance.
    pub(super) jump_read: bool,
}

impl Assembly {
    /// An assembly over `plan`: every slot all zero (P3), no function called.
    pub fn new(plan: AnalogPlan) -> Assembly {
        let slots: Vec<Vec<u8>> = plan.slots.iter().map(|n| vec![0; *n]).collect();
        let state = plan
            .instances
            .iter()
            .map(|inst| InstanceState {
                functions: inst
                    .functions
                    .iter()
                    .map(|f| FnState {
                        read: Vec::new(),
                        valid: false,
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
        Assembly { written: vec![false; slots.len()], previous: slots.clone(), slots, plan, state, scratch: Vec::new(), traces: Vec::new(), warnings: Vec::new(), iteration: 0, stage: None, compaction: CompactionTolerances::RUN_DEFAULT, tolerances: Vec::new(), jump_read: false }
    }

    /// Sets the run's compaction tolerances, which a `CONVOLUTION` term that names none of its own
    /// uses (ABI §6.1.1, `SESSION_DEFAULT`).
    pub fn set_compaction_tolerances(&mut self, tolerances: CompactionTolerances) {
        self.compaction = tolerances;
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
        if self.slots[s] != bytes {
            std::mem::swap(&mut self.slots[s], &mut self.previous[s]);
            self.slots[s].copy_from_slice(bytes);
        }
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
        for (inst, st) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            let limits = Limits::new(inst);
            limits.hold_unwritten(st);
            let rest = (0..inst.functions.len()).filter(|function| !inst.functions[*function].limits && need.calls(&inst.functions[*function]));
            for fi in inst.limit_order.iter().copied().chain(rest) {
                let f = &inst.functions[fi];
                let ctx = AssemblyReads { solution: x, ambient: amb, slots: &self.slots, previous: &self.previous, held: &st.held, outputs: &st.outputs, lag: 0.0 };
                if st.functions[fi].call(inst, f, &ctx, &mut self.scratch)? {
                    Watches::new(inst).record_traces(f, &st.functions[fi], self.iteration, &mut self.traces);
                }
                if f.limits {
                    limits.take_iterates(fi, st, need.small_signal);
                }
            }
            st.check_finite(inst, need)?;
        }
        Ok(())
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
        AssemblyReads { solution, ambient, slots: &self.slots, previous: &self.previous, held: &state.held, outputs: &state.outputs, lag: 0.0 }
    }

    /// Why a transient cannot run the circuit, when a differentiating `ddt` reads the derivative another forms
    /// (§17.2 Resolution "a derivative of a derivative"): the report names both, by instance and source position.
    /// `None` in every other circuit.
    pub fn chain_refusal(&self) -> Option<String> {
        let chain = self.plan.chain?;
        let place = |(i, t): (usize, usize)| {
            let instance = &self.plan.instances[i];
            let term = &instance.terms[t];
            let origin = if term.origin.is_empty() { term.name.as_str() } else { term.origin.as_str() };
            format!("the `ddt` at {origin} in `{}`", instance.path)
        };
        let (reader, source) = (place(chain.reader), place(chain.source));
        Some(format!("{reader} differentiates the derivative that {source} forms: a transient does not form a derivative of a derivative; a small-signal analysis does"))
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

    /// Evaluates again, at the accepted solution `x` at `amb.time`, the functions that write operating-point variables, on the
    /// discrete values as they stand now: a value only a variable reads changed after the solution was accepted, and no other
    /// function reads it. Nothing else of the solution moves.
    pub fn refresh_variables(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<(), AnalogError> {
        for (inst, st) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            for (function, _) in inst.variables.iter().filter_map(|variable| variable.value) {
                let f = &inst.functions[function];
                let ctx = AssemblyReads { solution: x, ambient: amb, slots: &self.slots, previous: &self.previous, held: &st.held, outputs: &st.outputs, lag: 0.0 };
                st.functions[function].call(inst, f, &ctx, &mut self.scratch)?;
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
            writers.any(|(function, _)| inst.functions[function].reads.iter().any(|(source, _)| matches!(source, DevicePlanSource::Ambient(AmbientRead::Time) | DevicePlanSource::TermOutput(_))))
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
        let mut out = Vec::new();
        self.assemble(x, amb, None, Need::EQUILIBRIUM, &mut out)?;
        Ok(out)
    }

    /// The stamps of the equilibrium linearized at its solution `op`: those of [`assemble_dc`](Self::assemble_dc) with every
    /// limit at `x̂ = x`. After an acceptance `assemble_dc` is the first iterate of a new solve, which a limit starts from its
    /// seed: its matrix is that of the seed and not of the solution.
    pub fn linearize_dc(&mut self, op: &[f64], amb: SolveEnvironment) -> Result<Vec<Stamp<AnalogReference, f64>>, AnalogError> {
        let mut out = Vec::new();
        self.assemble(op, amb, None, Need::LINEARIZATION, &mut out)?;
        Ok(out)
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
        let mut out = Vec::new();
        self.assemble_tran_into(x, amb, stage, &mut out)?;
        Ok(out)
    }

    /// [`assemble_tran`](Self::assemble_tran) into `out`, which is emptied first: a caller that
    /// stamps every iteration keeps one buffer, and a stage of the same shape allocates nothing.
    pub fn assemble_tran_into(
        &mut self,
        x: &[f64],
        amb: SolveEnvironment,
        stage: DdtStage,
        out: &mut Vec<Stamp<AnalogReference, f64>>,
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
        out: &mut Vec<Stamp<AnalogReference, f64>>,
    ) -> Result<(), AnalogError> {
        self.evaluate_for(x, amb, need)?;
        self.stage = stage;
        self.jump_read = stage.is_some_and(|stage| stage.jump == JumpPosition::Reads);
        out.clear();
        if stage.is_some() {
            self.prepare_convolutions(x, amb)?;
        }
        let slots = SlotView { bytes: &self.slots, written: &self.written };
        for (inst, st) in self.plan.instances.iter().zip(&self.state) {
            for (ti, t) in inst.terms.iter().enumerate().filter(|(_, t)| !t.keeps_output()) {
                let linear = Limits::new(inst).linear(t, st);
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
                            max: slots.bound_of(t),
                        };
                        delay.stamp(x, out)?;
                    }
                    _ => FlowStamp::new(t, linear).norton(x, out),
                }
            }
        }
        for force in &self.plan.forces {
            force.stamp(&self.slots, amb.source_scale, out);
        }
        Ok(())
    }

    /// Computes, for every `CONVOLUTION` term, the history part of a transient solve at `amb.time`,
    /// once per time, and again when its input is found to jump there (ABI Annex D, "A convolution in a transient step").
    fn prepare_convolutions(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<(), AnalogError> {
        for (inst, st) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            for ti in (0..inst.terms.len()).filter(|ti| inst.terms[*ti].operator == TermOperator::Convolution && !inst.terms[*ti].unlinked) {
                let reads = AssemblyReads { solution: x, ambient: amb, slots: &self.slots, previous: &self.previous, held: &[], outputs: &[], lag: 0.0 };
                st.convolution_step(inst, ti, self.jump_read, &reads, &mut self.scratch)?;
            }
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
                small_signal.stamp_term(t, &mut matrix, &mut rhs);
            }
        }
        for force in &self.plan.forces {
            force.stamp_small_signal(&self.slots, &mut matrix);
        }
        Ok((matrix, rhs))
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
        self.evaluate_for(x, amb, Need { small_signal: true, terms: TermReads::TimeDerivatives, ..Need::NEWTON })?;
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

    /// `∂F/∂param` of one instance at the equilibrium iterate `x` (ABI Annex D
    /// "Host procedures"): the residual-shaped right-side stamps
    /// `Rhs(plus, Σ g·d)` and `Rhs(minus, −Σ g·d)` of every `FLOW` or `DELAY` term
    /// (at an equilibrium a delayed value is the present one) whose value has a partial `g` against a discrete pin of `wrt`, its own or
    /// through the limits it reads. `wrt` lists
    /// each such pin with `d`, the derivative of its bytes with respect to the
    /// param (1 for the param's own pin, the chained product through discrete
    /// functions for a derived pin). Partials against a param are seeded only
    /// here (never in a Newton solve); a `DDT` or `LAST_ACCEPTED` term adds nothing at
    /// an equilibrium; a `CONVOLUTION` term adds `g·∂x/∂p + ∂g/∂p·x` of its
    /// steady gain `g` and its value `x`. A term with no declared path yields no stamp.
    pub fn param_stamps(
        &mut self,
        instance: usize,
        wrt: &[(DiscretePinIndex, f64)],
        x: &[f64],
        amb: SolveEnvironment,
    ) -> Result<Vec<Stamp<AnalogReference, f64>>, AnalogError> {
        let inst = &self.plan.instances[instance];
        let st = &self.state[instance];
        let ctx = AssemblyReads { solution: x, ambient: amb, slots: &self.slots, previous: &self.previous, held: &st.held, outputs: &st.outputs, lag: 0.0 };
        let pins = ParamPins { listed: wrt };
        let mut scratch: Vec<u8> = Vec::new();
        let d = pins.term_derivatives(inst, st, &ctx, &mut scratch)?;
        let mut out = Vec::new();
        for (ti, t) in inst.terms.iter().enumerate().filter(|(_, t)| !t.unlinked) {
            let g = match t.operator {
                TermOperator::Direct | TermOperator::Delay => d[ti],
                TermOperator::Convolution => pins.convolution_derivative(inst, ti, d[ti], &ctx, &mut scratch)?,
                TermOperator::TimeDerivative | TermOperator::LastAccepted => continue,
            };
            if g == 0.0 {
                continue;
            }
            if let Some(p) = &t.plus {
                out.push(Stamp::RightHandSide(p.clone(), g));
            }
            if let Some(m) = &t.minus {
                out.push(Stamp::RightHandSide(m.clone(), -g));
            }
        }
        Ok(out)
    }

    /// The relative step of every central difference a parameter's derivative takes: the steady gain of a
    /// `CONVOLUTION` term here, and the sensitivity's fallback over a param (`.sens`'s step). A step, not a tolerance.
    pub const RELATIVE_DIFFERENCE_STEP: f64 = piperine_abi::difference::CentralDifference::RELATIVE_STEP;

    /// Whether `param_stamps` of instance `instance` against the pins `wrt` takes a central difference: the instance has
    /// a `CONVOLUTION` term whose steady-gain function reads a listed pin that moves with the param. Its kernel
    /// functions declare no partial (ABI §7.3, condition 4), so such a derivative is not the analytic one, and a host
    /// that reports how each derivative was computed says so.
    pub fn differences_steady_gain(&self, instance: usize, wrt: &[(DiscretePinIndex, f64)]) -> bool {
        let inst = &self.plan.instances[instance];
        let pins = ParamPins { listed: wrt };
        inst.terms.iter().filter(|t| t.operator == TermOperator::Convolution).filter_map(|t| t.kernel.steady_gain).any(|(function, _)| {
            inst.functions[function].discrete_reads.iter().any(|read| pins.derivative(*read).is_some_and(|(_, change)| *change != 0.0))
        })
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

/// The pins of one instance's shape against which a parameter's derivative is known: the
/// discrete pins `wrt` lists, each with `d`, the derivative of its bytes with respect to the
/// param.
struct ParamPins<'a> {
    /// Each such pin with `d`.
    listed: &'a [(DiscretePinIndex, f64)],
}

/// The derivatives of one instance's values against a param, at an iterate.
struct ParamDerivatives {
    /// Of each term's value.
    terms: Vec<f64>,
    /// Of each limit's proposed value, with those of the limits it reads.
    limits: Vec<f64>,
}

impl ParamPins<'_> {
    /// The entry of `listed` for the discrete pin a read reads, when it is one of them.
    fn derivative(&self, read: Option<DiscretePinIndex>) -> Option<&(DiscretePinIndex, f64)> {
        let pin = read?;
        self.listed.iter().find(|(q, _)| *q == pin)
    }

    /// The derivative against the param of what a `CONVOLUTION` term `ti` adds at an equilibrium, `gain · x`:
    /// `gain · dx + dgain · x`, where `dx` is the derivative of its value the declared partials gave. The kernel
    /// functions declare no partial (ABI §7.3, condition 4), so `dgain` is the central difference of the steady
    /// gain function along the listed pins, by `Assembly::RELATIVE_DIFFERENCE_STEP`, the step of the sensitivity's own
    /// fallback.
    fn convolution_derivative(&self, inst: &DeviceInstancePlan, ti: usize, value_derivative: f64, ctx: &AssemblyReads<'_>, scratch: &mut Vec<u8>) -> Result<f64, AnalogError> {
        let t = &inst.terms[ti];
        let (Some((gain_function, gain_write)), Some((value_function, value_write))) = (t.kernel.steady_gain, t.value) else {
            return Err(AnalogError::device_entry(&inst.path, "term", &t.name, &t.origin, "no function writes its steady gain or its value (ABI §7.3, condition 5)".into()));
        };
        let gain_plan = &inst.functions[gain_function];
        let gain = self.written_real(inst, gain_plan, gain_write, ctx, scratch, &[])?;
        let value = self.written_real(inst, &inst.functions[value_function], value_write, ctx, scratch, &[])?;
        let mut shifts = self.listed_reads(gain_plan, ctx, scratch);
        let largest = shifts.iter().map(|(_, _, change)| change.abs()).fold(0.0, f64::max);
        let mut gain_derivative = 0.0;
        if largest > 0.0 {
            let size = shifts.iter().map(|(_, at, _)| at.abs()).fold(1e-12, f64::max);
            let step = Assembly::RELATIVE_DIFFERENCE_STEP * size / largest;
            for shift in &mut shifts {
                shift.2 *= step;
            }
            let plus = self.written_real(inst, gain_plan, gain_write, ctx, scratch, &shifts)?;
            for shift in &mut shifts {
                shift.2 = -shift.2;
            }
            let minus = self.written_real(inst, gain_plan, gain_write, ctx, scratch, &shifts)?;
            gain_derivative = (plus - minus) / (2.0 * step);
        }
        Ok(gain * value_derivative + gain_derivative * value)
    }

    /// For each read of `f` that is a listed pin: `(read position, its present value, the derivative of that pin)`.
    fn listed_reads(&self, f: &FnPlan, ctx: &AssemblyReads<'_>, scratch: &mut Vec<u8>) -> Vec<(usize, f64, f64)> {
        let mut at = 0;
        scratch.clear();
        for (source, len) in &f.reads {
            ctx.push(*source, *len, scratch);
        }
        let mut found = Vec::new();
        for (position, (_, len)) in f.reads.iter().enumerate() {
            let cell = &scratch[at..at + len];
            at += len;
            let listed = f.discrete_reads.get(position).copied().flatten().and_then(|pin| self.derivative(Some(pin)));
            if let (Some((_, change)), true) = (listed, *len == RealCell::WIDTH) {
                found.push((position, RealCell::read(cell), *change));
            }
        }
        found
    }

    /// The real that write `write` of function `f` holds when `f` reads what `ctx` gives, each read of `shifts`
    /// moved by the amount it names: a fresh evaluation, seeding no partial.
    fn written_real(&self, inst: &DeviceInstancePlan, f: &FnPlan, write: usize, ctx: &AssemblyReads<'_>, scratch: &mut Vec<u8>, shifts: &[(usize, f64, f64)]) -> Result<f64, AnalogError> {
        scratch.clear();
        for (source, len) in &f.reads {
            ctx.push(*source, *len, scratch);
        }
        let mut cells: Vec<Vec<u8>> = Vec::with_capacity(f.reads.len());
        let mut at = 0;
        for (_, len) in &f.reads {
            cells.push(scratch[at..at + len].to_vec());
            at += len;
        }
        for (position, present, change) in shifts {
            cells[*position][..RealCell::WIDTH].copy_from_slice(&(present + change).to_le_bytes());
        }
        let input: Vec<&[u8]> = cells.iter().map(Vec::as_slice).collect();
        let mut out: Vec<Vec<u8>> = f.write_lengths.iter().map(|n| vec![0; *n]).collect();
        let mut output: Vec<&mut [u8]> = out.iter_mut().map(Vec::as_mut_slice).collect();
        let (seed, mut jac) = (vec![0u8; f.seed.len()], vec![0.0; f.seed.len()]);
        inst.handle.evaluate(f.function_index, &input, &mut output, &seed, &mut jac).map_err(|e| {
            AnalogError::device(format!("instance `{}`: function `{}` ({}): {e}", inst.path, f.name, f.origin))
        })?;
        Ok(RealCell::read(&out[write]))
    }

    /// The derivative of each term's value: its own partials against the listed pins, and those of the limits it reads by its
    /// partial against each. The partials against the limits are those of the last evaluation.
    fn term_derivatives(&self, inst: &DeviceInstancePlan, st: &InstanceState, ctx: &AssemblyReads<'_>, scratch: &mut Vec<u8>) -> Result<Vec<f64>, AnalogError> {
        let mut d = ParamDerivatives { terms: vec![0.0; inst.terms.len()], limits: vec![0.0; inst.limits.len()] };
        for &function in &inst.limit_order {
            self.add_derivatives(inst, &inst.functions[function], ctx, scratch, &mut d)?;
            for (position, limit) in inst.limits.iter().enumerate() {
                let Some((proposer, _)) = limit.proposed.filter(|(proposer, _)| *proposer == function) else { continue };
                d.limits[position] += limit.chain.iter().map(|link| st.functions[proposer].jacobian[link.partial] * d.limits[link.limit]).sum::<f64>();
            }
        }
        for f in inst.functions.iter().filter(|f| f.rows && !f.limits) {
            self.add_derivatives(inst, f, ctx, scratch, &mut d)?;
        }
        for (derivative, term) in d.terms.iter_mut().zip(&inst.terms) {
            let Some((writer, _)) = term.value else { continue };
            for (partial, held) in &term.via {
                if let HeldRead::Limit(limit) = held {
                    *derivative += st.functions[writer].jacobian[*partial] * d.limits[*limit];
                }
            }
        }
        Ok(d.terms)
    }

    /// Adds to `d`, per term and per limit, `g·d` for every partial `g` of function `f` that a pin of `listed` reaches:
    /// evaluates `f` seeding only those partials. A function none of them reach is not called.
    fn add_derivatives(&self, inst: &DeviceInstancePlan, f: &FnPlan, ctx: &AssemblyReads<'_>, scratch: &mut Vec<u8>, d: &mut ParamDerivatives) -> Result<(), AnalogError> {
        let reads_of_partials = f.partial_reads.iter().map(|read| f.discrete_reads.get(*read).copied().flatten());
        let seed: Vec<u8> = reads_of_partials.clone().map(|read| u8::from(self.derivative(read).is_some())).collect();
        if seed.iter().all(|s| *s == 0) {
            return Ok(());
        }
        scratch.clear();
        for (source, len) in &f.reads {
            ctx.push(*source, *len, scratch);
        }
        let mut at = 0;
        let input: Vec<&[u8]> = f
            .reads
            .iter()
            .map(|(_, len)| {
                let cell = &scratch[at..at + len];
                at += len;
                cell
            })
            .collect();
        let mut out: Vec<Vec<u8>> = f.write_lengths.iter().map(|n| vec![0; *n]).collect();
        let mut output: Vec<&mut [u8]> = out.iter_mut().map(Vec::as_mut_slice).collect();
        let mut jac = vec![0.0; seed.len()];
        inst.handle.evaluate(f.function_index, &input, &mut output, &seed, &mut jac).map_err(|e| {
            AnalogError::device(format!("instance `{}`: function `{}` ({}): {e}", inst.path, f.name, f.origin))
        })?;
        for (pi, read) in reads_of_partials.enumerate() {
            let Some((_, dp)) = self.derivative(read) else { continue };
            if let Some(term) = f.term_partials[pi] {
                d.terms[term] += jac[pi] * dp;
            }
            if let Some(limit) = f.limit_partials[pi] {
                d.limits[limit] += jac[pi] * dp;
            }
        }
        Ok(())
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

    pub const NEWTON: Need = Need { stimulus: false, noise: false, watch: false, small_signal: false, response: false, terms: TermReads::All, unlinked: false };
    pub const EQUILIBRIUM: Need = Need { terms: TermReads::Equilibrium, ..Need::NEWTON };
    pub const LINEARIZATION: Need = Need { small_signal: true, ..Need::EQUILIBRIUM };
    pub const AC: Need = Need { stimulus: true, small_signal: true, response: true, ..Need::NEWTON };
    pub const NOISE: Need = Need { noise: true, small_signal: true, response: true, ..Need::NEWTON };
    pub const ACCEPT: Need = Need { watch: true, ..Need::NEWTON };
}

/// Everything a read cell's bytes come from.
pub(crate) struct AssemblyReads<'a> {
    pub solution: &'a [f64],
    pub ambient: SolveEnvironment,
    pub slots: &'a [Vec<u8>],
    pub previous: &'a [Vec<u8>],
    pub held: &'a [AssemblyHeld],
    /// Per term, its output (`TermPlan::keeps_output`).
    pub outputs: &'a [f64],
    /// The lag a kernel function reads (`TERM_KERNEL_LAG`); 0 outside a kernel call.
    pub lag: f64,
}

impl AssemblyReads<'_> {
    /// The bytes of every read of function `f`, one after the other.
    pub fn bytes_of(&self, f: &FnPlan) -> Vec<u8> {
        let mut bytes = Vec::new();
        for (source, len) in &f.reads {
            self.push(*source, *len, &mut bytes);
        }
        bytes
    }

    /// Appends the bytes of one read of `len` bytes to `buf`.
    fn push(&self, source: DevicePlanSource, len: usize, buf: &mut Vec<u8>) {
        let f = |v: f64| v.to_le_bytes();
        match source {
            DevicePlanSource::Unknown(i) => buf.extend_from_slice(&f(self.solution[i])),
            DevicePlanSource::Zero => buf.resize(buf.len() + len, 0),
            DevicePlanSource::Slot(s) => buf.extend_from_slice(&self.slots[s]),
            DevicePlanSource::Previous(s) => buf.extend_from_slice(&self.previous[s]),
            DevicePlanSource::LimitValue(i) => buf.extend_from_slice(&f(self.held[i].value)),
            DevicePlanSource::LimitPrevious(i) => buf.extend_from_slice(&f(self.held[i].last)),
            DevicePlanSource::LimitAge(i) => buf.push(self.held[i].age),
            DevicePlanSource::Ambient(AmbientRead::Equilibrium) => buf.push(u8::from(self.ambient.is_static)),
            DevicePlanSource::Ambient(AmbientRead::Time) => buf.extend_from_slice(&f(self.ambient.time)),
            DevicePlanSource::Ambient(AmbientRead::Frequency) => buf.extend_from_slice(&f(self.ambient.frequency)),
            DevicePlanSource::Ambient(AmbientRead::MinimumConductance) => buf.extend_from_slice(&f(self.ambient.gmin)),
            DevicePlanSource::Ambient(AmbientRead::SourceScale) => buf.extend_from_slice(&f(self.ambient.source_scale)),
            DevicePlanSource::KernelLag => buf.extend_from_slice(&f(self.lag)),
            DevicePlanSource::TermOutput(i) => buf.extend_from_slice(&f(self.outputs[i])),
        }
    }
}

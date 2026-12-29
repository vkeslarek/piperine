//! Analysis result containers handed back to hosts (waveforms, operating points).
use piperine_digital_solver::param_block::ParamBlocks;
use piperine_analog_solver::device::VariableValue;
use piperine_analog_solver::netlist::{BranchIdentifier, AnalogVariable, NodeIdentifier};
use piperine_digital_solver::net::DigitalNetId;
use crate::circuit::net::CircuitNet;
use crate::protocol::StepStatistics;
use ndarray::Array2;
use num_complex::Complex;
use std::borrow::Cow;
use std::collections::HashMap;
use std::slice::Iter;
use std::sync::Arc;
use crate::analyses::transient::StepKind;

pub use piperine_analog_solver::error::Result;

/// A flow term a host asks an analysis for: the instance path and the term's name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FlowTerm {
    /// The path of the instance.
    pub instance: String,
    /// The name of the term in the instance's shape.
    pub term: String,
}

impl FlowTerm {
    /// The name a result gives the flow: `i(<instance>)`.
    pub fn label(&self) -> String {
        format!("i({})", self.instance)
    }
}

/// One signed part of a current that is the sum of branch currents.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowPart {
    /// Whether the current of the branch is taken off the sum, not added.
    pub negated: bool,
    /// Where the current of the branch is.
    pub source: FlowOrigin,
}

/// Where the current of one branch is read.
#[derive(Debug, Clone, PartialEq)]
pub enum FlowOrigin {
    /// A branch unknown of the solution: a potential or switch branch's private flow pin.
    Unknown(BranchIdentifier),
    /// The sum of terms of an instance: a flow contribution with no unknown of its own.
    Terms {
        /// The path of the instance.
        instance: String,
        /// The names of the terms; those the instance does not have add nothing.
        terms: Vec<String>,
    },
}

/// Per-analysis convergence + performance diagnostics. Accumulated during
/// the solve; returned on the result type. Always-on (counter increments
/// are negligible); `Default::default()` zeroes everything for analyses
/// that haven't been instrumented yet.
#[derive(Debug, Clone, Default)]
pub struct SolverStats {
    // Newton (DC + each transient step's inner loop)
    /// Newton iterations accumulated over the analysis.
    pub newton_iterations: usize,
    /// Whether the analysis converged.
    pub converged: bool,
    // Transient step loop
    /// Number of accepted transient steps.
    pub steps_accepted: usize,
    /// Attempts rejected: `rejected_truncation + rejected_newton`.
    pub steps_rejected: usize,
    /// Attempts rejected by the truncation-error test.
    pub rejected_truncation: usize,
    /// Attempts rejected because Newton did not converge.
    pub rejected_newton: usize,
    /// Accepted steps that read a jump (the first step after a delivery under a restart).
    pub jump_steps: usize,
    /// Attempts of a step that reads a jump that were rejected and retaken smaller.
    pub jump_retakes: usize,
    /// Accepted steps whose size is the analog side's `max_step`.
    pub steps_at_max_step: usize,
    /// Steps retaken at `dt_min` after a larger attempt failed.
    pub min_time_step_floor_hits: usize,
    /// Steps accepted at `dt_min` although they fail the truncation test (nothing smaller is
    /// allowed, and ngspice does not fail those either).
    pub floor_accepts: usize,
    /// Smallest transient step observed, in seconds.
    pub min_time_step: f64,
    /// Largest transient step observed, in seconds.
    pub max_time_step: f64,
    // Homotopy / convergence strategy
    /// Name of the homotopy strategy that converged, if one was used.
    pub homotopy_strategy: Option<String>,
    /// Number of homotopy levels attempted after the initial Newton solve.
    pub homotopy_levels: usize,
    // Timing (nanoseconds)
    /// Time spent assembling systems, in nanoseconds.
    pub assembly_time_nanoseconds: u64,
    /// Time spent solving systems, in nanoseconds.
    pub solve_time_nanoseconds: u64,
    // Fast transient
    /// What a fast transient did not check (§17.2); all zero for a normal run.
    pub fast: FastCounts,
}

/// The truncation error of a step accepted untested.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UntestedError {
    /// The largest error over the `ddt` states, as a multiple of the bound the test would have held it to (`trtol`).
    pub(crate) ratio: f64,
    /// The place of the state with that error among the circuit's `ddt` states; `None` when no state has an error.
    pub(crate) state: Option<usize>,
}

/// What a fast transient accepted without testing, and where it raised a bound. All zero for a normal run.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FastCounts {
    /// Accepted steps no longer than the fast step, whose truncation error was not tested.
    pub untested_steps: usize,
    /// The time those steps cover, in seconds.
    pub untested_time: f64,
    /// The largest truncation error of those steps, as a multiple of the bound (`trtol`).
    pub worst_error: f64,
    /// The place of the `ddt` state of `worst_error` among the circuit's; `None` when no step had an error.
    pub worst_state: Option<usize>,
    /// The time of the step of `worst_error`, in seconds.
    pub worst_time: f64,
    /// Accepted steps taken under a `bound_step` that was raised to the fast step.
    pub raised_bounds: usize,
    /// Accepted steps shorter than the fast step: time points closer to the one before than it.
    pub close_points: usize,
    /// The shortest of those distances, in seconds; 0 when there is none.
    pub closest: f64,
}

impl FastCounts {
    /// Counts the accepted step of `length` seconds that ends at `time`: whether it lies closer than `floor` to the point
    /// before (by more than a `tick`), whether it was under the raised bound `cap`, and the `error` it was not tested for.
    pub(crate) fn count(&mut self, length: f64, floor: f64, tick: f64, cap: f64, time: f64, error: Option<UntestedError>) {
        if length + tick < floor {
            self.closest = if self.close_points == 0 { length } else { self.closest.min(length) };
            self.close_points += 1;
        }
        self.raised_bounds += usize::from(cap < floor);
        if let Some(UntestedError { ratio, state }) = error {
            self.untested_steps += 1;
            self.untested_time += length;
            if ratio > self.worst_error {
                (self.worst_error, self.worst_state, self.worst_time) = (ratio, state, time);
            }
        }
    }
}

/// Solved analog variables and convergence statistics at an operating point.
#[derive(Debug)]
pub struct DcAnalysisResult {
    values: HashMap<Arc<AnalogVariable>, f64>,
    /// Convergence and performance diagnostics for the operating point.
    pub stats: SolverStats,
    /// Whether a reaction's `finish` ended the analysis at this point.
    finished: bool,
}

impl DcAnalysisResult {
    /// Holds the solved analog values with initially empty statistics.
    pub fn new(
        values: HashMap<Arc<AnalogVariable>, f64>,
    ) -> Self {
        Self {
            values,
            stats: SolverStats::default(),
            finished: false,
        }
    }

    /// This point as the one a reaction's `finish` ended the analysis at, when `finished`.
    pub(crate) fn ended_by_finish(mut self, finished: bool) -> Self {
        self.finished = finished;
        self
    }

    /// Whether a reaction's `finish` ended the analysis at this point: no sweep is performed from it (§19 rule 5).
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// The solved value of an analog variable, if present.
    pub fn get(&self, variable: impl Into<Arc<AnalogVariable>>) -> Option<f64> {
        self.values.get(&variable.into()).cloned()
    }

    /// The solved voltage of a node, if present.
    pub fn get_node(&self, node_identifier: &NodeIdentifier) -> Option<f64> {
        self.get(AnalogVariable::Node(node_identifier.clone()))
    }

    /// The solved current of a branch, if present.
    pub fn get_branch(&self, branch_identifier: impl Into<BranchIdentifier>) -> Option<f64> {
        self.get(AnalogVariable::Branch(branch_identifier.into()))
    }

    /// All solved analog values indexed by variable.
    pub fn values(&self) -> &HashMap<Arc<AnalogVariable>, f64> {
        &self.values
    }

    /// Read the solved value by [`CircuitNet`] — the unified naming layer used by
    /// hosts, diagnostics, and result mappers. Returns `None` for any net
    /// the result does not cover (pseudo nets like ground, or unmapped
    /// digital nets — those live on a separate path).
    pub fn get_net(&self, net: &CircuitNet) -> Option<f64> {
        let var = net.analog_variable()?;
        self.values.get(var).copied()
    }
}

/// Recorded transient steps and the run's solver and protocol statistics.
#[derive(Debug, Clone)]
pub struct TransientAnalysisResult {
    values: Vec<TransientStep>,
    /// Convergence and performance diagnostics for the run.
    pub stats: SolverStats,
    statistics: StepStatistics,
}

impl TransientAnalysisResult {
    /// Holds the supplied steps with initially empty statistics.
    pub fn new(values: Vec<TransientStep>) -> Self {
        Self {
            values,
            stats: SolverStats::default(),
            statistics: StepStatistics::default(),
        }
    }

    /// How the protocol's accepted steps ended: landings by cause, crossings, `max_step`, caps,
    /// the stop and the controller's own proposals, and the instants run.
    pub fn statistics(&self) -> &StepStatistics {
        &self.statistics
    }

    /// Replace the default (empty) protocol statistics.
    pub fn set_statistics(&mut self, statistics: StepStatistics) {
        self.statistics = statistics;
    }

    /// Appends a recorded step to the waveform.
    pub fn push(&mut self, step: TransientStep) {
        self.values.push(step)
    }

    /// Gives the first step the flows its last step has of `terms`: over a closed orbit the two are one point, and
    /// the integration behind the last has formed the companion currents its start could not.
    pub(crate) fn close_terms(&mut self, terms: &[FlowTerm]) {
        let Some(last) = self.values.last() else { return };
        let flows: Vec<(FlowTerm, f64)> = terms.iter().filter_map(|term| Some((term.clone(), last.term_value(term)?))).collect();
        if let Some(first) = self.values.first_mut() {
            first.term_values.extend(flows);
        }
    }

    /// The number of recorded steps.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether the waveform contains no recorded steps.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// The step at `index`; panics if the index is outside the waveform.
    pub fn get(&self, index: usize) -> Option<&TransientStep> {
        assert!(index < self.values.len());

        self.values.get(index)
    }

    /// The last recorded step, or `None` for an empty waveform.
    pub fn last(&self) -> Option<&TransientStep> {
        self.values.last()
    }

    /// The step the run ended on; a result with no step is an error of the
    /// transient, not a panic.
    pub fn final_step(&self) -> Result<&TransientStep> {
        self.values.last().ok_or_else(|| {
            piperine_analog_solver::error::AnalogError::simple(
                piperine_analog_solver::error::SolverDomain::Transient,
                "the run recorded no step, so it has no final state",
            )
        })
    }

    /// Visits the recorded steps in their stored order.
    pub fn iter(&self) -> Iter<'_, TransientStep> {
        self.values.iter()
    }
}

/// Analog values and optional digital and device state at a transient time.
#[derive(Debug, Clone)]
pub struct TransientStep {
    time: f64,
    values: HashMap<Arc<AnalogVariable>, f64>,
    /// Opt-in: what each operating-point variable gave at this step, by instance path and name
    /// (`TransientAnalysisOptions::record_operating_point_variables`).
    operating_point_variables: HashMap<(String, String), VariableValue>,
    /// Opt-in: the flow of each term the run records (`TransientAnalysisOptions::record_terms`).
    term_values: HashMap<FlowTerm, f64>,
    /// Every digital net's bytes at this step (after its instant ran), with
    /// the nets' names: lets a transient trace read sequential logic over
    /// time, which an operating point cannot express.
    digital: Option<Arc<DigitalNets>>,
    /// For a circuit of devices, the state a transient re-enters from at this
    /// step: recorded on every accepted step of a run (a full circuit state).
    reentry: Option<Arc<ReentryState>>,
}

/// Every digital net's bytes at one step, by net id, with the nets' names
/// (the bytes are the net's layout: a `BIT` is `[value, known]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigitalNets {
    names: Arc<[String]>,
    /// Whether each net is a record stream's, by net id; empty when the snapshot was not told, and then no net is.
    records: Arc<[bool]>,
    bytes: Vec<Vec<u8>>,
    /// The param nets among them, whose params are read by their own names and ids.
    params: Arc<ParamBlocks>,
}

impl DigitalNets {
    /// `bytes[i]` is the net named `names[i]`.
    ///
    /// # Panics
    /// When the two lengths differ.
    pub fn new(names: Arc<[String]>, bytes: Vec<Vec<u8>>) -> Self {
        assert_eq!(names.len(), bytes.len(), "one name per net");
        Self { names, records: Arc::from([]), bytes, params: Arc::default() }
    }

    /// This snapshot told which nets are a record stream's (`records[i]` for the net `names[i]`): a name that a stream's
    /// net shares with a net of the design is then the design's.
    pub fn with_records(mut self, records: Arc<[bool]>) -> Self {
        self.records = records;
        self
    }

    /// This snapshot told where each param lies in the param nets among its nets.
    pub fn with_params(mut self, params: Arc<ParamBlocks>) -> Self {
        self.params = params;
        self
    }

    /// The number of digital nets in the snapshot.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether the snapshot contains no digital nets.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// The bytes of the net, or of the param of a param net, with id `idx`.
    pub fn get(&self, idx: usize) -> Option<&[u8]> {
        let param = u32::try_from(idx).ok().and_then(|id| self.params.param(DigitalNetId(id)));
        match param {
            Some(place) => self.bytes.get(place.block.net.0 as usize)?.get(place.field.range()),
            None => self.bytes.get(idx).map(Vec::as_slice),
        }
    }

    /// The bytes of the net named `name`: the first net of the name, except that a record stream's net yields to a net of
    /// the design of its name (a stream `q` of the instance `Top` beside the signal `Top.q`), as `NetNames` does.
    pub fn by_name(&self, name: &str) -> Option<&[u8]> {
        self.index_of(name).and_then(|at| self.get(at))
    }

    /// The id of the net [`by_name`](DigitalNets::by_name) reads for `name`.
    fn index_of(&self, name: &str) -> Option<usize> {
        let param = self.params.find_named(name).map(|id| id.0 as usize);
        let mut found = None;
        for (at, candidate) in self.names.iter().enumerate() {
            if candidate != name {
                continue;
            }
            if !self.is_record(at) {
                return Some(at);
            }
            found.get_or_insert(at);
        }
        param.or(found)
    }

    /// Whether the net `at` is a record stream's.
    fn is_record(&self, at: usize) -> bool {
        self.records.get(at).copied().unwrap_or(false)
    }

    /// The nets' names, by net id.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Every net as `(name, bytes)`, by net id.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.names.iter().map(String::as_str).zip(self.bytes.iter().map(Vec::as_slice))
    }

    /// All digital net values in net identifier order.
    pub(crate) fn bytes(&self) -> &[Vec<u8>] {
        &self.bytes
    }
}

/// What a transient of a circuit of devices re-enters from besides the
/// solution (ABI §8.5, Annex D): the discrete engine's checkpoint and every
/// net's bytes in it, the assembly's term histories and limit states, and the
/// step bound of the accepted solution.
#[derive(Debug, Clone)]
pub(crate) struct ReentryState {
    pub(crate) digital: piperine_digital_solver::engine::EngineCheckpoint,
    /// Every net's bytes, by net id.
    pub(crate) nets: Arc<DigitalNets>,
    pub(crate) assembly: piperine_analog_solver::device::AssemblySnapshot,
    pub(crate) cap: f64,
    /// What the analog time loop carries from one step to the next.
    pub(crate) analog: AnalogResume,
}

/// The analog side's resume state: what a run re-entered at a captured step needs, besides the
/// solution, to take every later step the continuous run took. The Newton history the
/// predictor reads, the step size the controller proposed, the previous accepted step, the size of
/// the last accepted step, whether the last step was accepted, what the next step reads (the
/// step after a discontinuity is first order and tested by the jump estimate), whether the last step read a jump, and the controller's memory.
#[derive(Debug, Clone)]
pub(crate) struct AnalogResume {
    newton: piperine_analog_solver::math::circular_array::CircularArrayBuffer2<f64>,
    time_step: f64,
    prev_time_step: f64,
    last_time_step: f64,
    last_step_accepted: bool,
    next_step: StepKind,
    last_read_jump: bool,
    stepper: Option<f64>,
}

impl AnalogResume {
    /// Captures the analog time loop's history and controller state for re-entry.
    pub(crate) fn new(
        newton: piperine_analog_solver::math::circular_array::CircularArrayBuffer2<f64>,
        time_step: f64,
        prev_time_step: f64,
        last_time_step: f64,
        last_step_accepted: bool,
        next_step: StepKind,
        last_read_jump: bool,
        stepper: Option<f64>,
    ) -> Self {
        Self { newton, time_step, prev_time_step, last_time_step, last_step_accepted, next_step, last_read_jump, stepper }
    }

    /// The Newton solution history used by the predictor.
    pub(crate) fn newton(&self) -> &piperine_analog_solver::math::circular_array::CircularArrayBuffer2<f64> {
        &self.newton
    }

    /// The step size proposed by the controller.
    pub(crate) fn time_step(&self) -> f64 {
        self.time_step
    }

    /// The previous accepted step size carried by the time loop.
    pub(crate) fn prev_time_step(&self) -> f64 {
        self.prev_time_step
    }

    /// The size of the last accepted step.
    pub(crate) fn last_time_step(&self) -> f64 {
        self.last_time_step
    }

    /// Whether the last attempted step was accepted.
    pub(crate) fn last_step_accepted(&self) -> bool {
        self.last_step_accepted
    }

    /// What the next step reads: a jump when it must restart after a discontinuity.
    pub(crate) fn next_step(&self) -> StepKind {
        self.next_step
    }

    /// Whether the last accepted step read a jump (the step after it is first order).
    pub(crate) fn last_read_jump(&self) -> bool {
        self.last_read_jump
    }

    /// The step controller's saved memory ([`PiController::memory`](piperine_analog_solver::convergence::PiController::memory)).
    pub(crate) fn stepper(&self) -> Option<f64> {
        self.stepper
    }
}

impl TransientStep {
    /// Records analog values at a time, without the discrete nets.
    pub fn new(time: f64, values: HashMap<Arc<AnalogVariable>, f64>) -> Self {
        Self {
            time,
            values,
            operating_point_variables: HashMap::new(),
            term_values: HashMap::new(),
            digital: None,
            reentry: None,
        }
    }

    /// Attach the step's digital net values.
    /// Kept for a host that builds a step with discrete nets, as the re-entry tests do.
    pub fn with_digital(mut self, digital: DigitalNets) -> Self {
        self.digital = Some(Arc::new(digital));
        self
    }

    /// Every digital net's bytes at this step, or `None` if unrecorded.
    /// Kept for a host that reads the discrete nets of a step (`tests/step_observer.rs`).
    pub fn digital_nets(&self) -> Option<&DigitalNets> {
        self.digital.as_deref()
    }

    /// This step's bytes of the digital net with id `idx`, or `None` if unrecorded.
    pub fn digital(&self, idx: usize) -> Option<&[u8]> {
        self.digital.as_ref()?.get(idx)
    }

    /// This step's bytes of the digital net named `name` as a host prints them, or `None` if unrecorded: of an array net every
    /// element one after another, which [`digital_named`](TransientStep::digital_named) gives only as far as the analog side reads
    /// them.
    pub fn printed_net(&self, name: &str) -> Option<Cow<'_, [u8]>> {
        let nets = self.digital.as_ref()?;
        let at = nets.index_of(name)?;
        let array = self.reentry.as_ref().and_then(|state| state.digital.array_value(DigitalNetId(at as u32)));
        array.map(Cow::Owned).or_else(|| nets.get(at).map(Cow::Borrowed))
    }

    /// This step's bytes of the digital net named `name`, or `None` if unrecorded.
    pub fn digital_named(&self, name: &str) -> Option<&[u8]> {
        self.digital.as_ref()?.by_name(name)
    }

    /// Read the digital net's bytes by [`CircuitNet`]. Returns `None` for analog and
    /// pseudo nets, or for digital nets that were not recorded this step.
    /// Kept for a host that reads one discrete net of a step.
    pub fn digital_net(&self, net: &CircuitNet) -> Option<&[u8]> {
        if !matches!(net.kind(), crate::circuit::net::CircuitNetKind::Digital) {
            return None;
        }
        self.digital(net.dense()?)
    }

    /// The re-entry state of a circuit of devices, when this step carries one.
    pub(crate) fn reentry(&self) -> Option<&Arc<ReentryState>> {
        self.reentry.as_ref()
    }

    /// The re-entry state, and with it the step's digital net values.
    pub(crate) fn set_reentry(&mut self, state: Option<Arc<ReentryState>>) {
        if let Some(state) = &state {
            self.digital = Some(state.nets.clone());
        }
        self.reentry = state;
    }

    /// Attach what the operating-point variables gave at this step, by instance path and name.
    pub fn with_operating_point_variables(mut self, variables: HashMap<(String, String), VariableValue>) -> Self {
        self.operating_point_variables = variables;
        self
    }

    /// The bytes of operating-point variable `name` of instance `instance` at this step; `None` when the run did not
    /// record them, the instance keeps no such variable or it has no value there (`variable_value` says why).
    pub fn operating_point_variable(&self, instance: &str, name: &str) -> Option<&[u8]> {
        self.variable_value(instance, name)?.bytes()
    }

    /// What operating-point variable `name` of instance `instance` gave at this step: its bytes, or the panic of its function.
    pub fn variable_value(&self, instance: &str, name: &str) -> Option<&VariableValue> {
        self.operating_point_variables.get(&(instance.to_string(), name.to_string()))
    }

    /// Attach the flows of the terms the run records.
    pub fn with_term_values(mut self, term_values: HashMap<FlowTerm, f64>) -> Self {
        self.term_values = term_values;
        self
    }

    /// The flow of a term at this step; `None` when the run did not record it.
    pub fn term_value(&self, term: &FlowTerm) -> Option<f64> {
        self.term_values.get(term).copied()
    }

    /// The recorded value of an analog variable, if present.
    pub fn get(&self, variable: impl Into<Arc<AnalogVariable>>) -> Option<f64> {
        self.values.get(&variable.into()).cloned()
    }

    /// The recorded voltage of a node, if present.
    pub fn get_node(&self, node_identifier: &NodeIdentifier) -> Option<f64> {
        self.get(AnalogVariable::Node(node_identifier.clone()))
    }

    /// The recorded current of a branch, if present.
    pub fn get_branch(&self, branch_identifier: impl Into<BranchIdentifier>) -> Option<f64> {
        self.get(AnalogVariable::Branch(branch_identifier.into()))
    }

    /// Read the analog value by [`CircuitNet`] (the unified naming layer). Returns
    /// `None` for digital and pseudo nets.
    pub fn get_net(&self, net: &CircuitNet) -> Option<f64> {
        let var = net.analog_variable()?;
        self.values.get(var).copied()
    }

    /// All recorded analog values indexed by variable.
    pub fn values(&self) -> &HashMap<Arc<AnalogVariable>, f64> {
        &self.values
    }

    /// The time of this step in seconds.
    pub fn time(&self) -> f64 {
        self.time
    }
}

/// Frequency-domain steps and their analysis statistics.
pub struct AcAnalysisResult {
    values: Vec<AcAnalysisStep>,
    /// Per-analysis statistics.
    pub stats: SolverStats,
}

impl AcAnalysisResult {
    /// Holds the supplied frequency steps with initially empty statistics.
    pub fn new(values: Vec<AcAnalysisStep>) -> Self {
        Self {
            values,
            stats: SolverStats::default(),
        }
    }

    /// The number of recorded frequency steps.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether the sweep contains no recorded steps.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// The step at `index`; panics if the index is outside the sweep.
    pub fn get(&self, index: usize) -> Option<&AcAnalysisStep> {
        assert!(index < self.values.len());

        self.values.get(index)
    }

    /// Visits the frequency steps in their stored order.
    pub fn iter(&self) -> Iter<'_, AcAnalysisStep> {
        self.values.iter()
    }
}

/// Complex small-signal values at one frequency.
pub struct AcAnalysisStep {
    /// Frequency of this small-signal solution in hertz.
    pub frequency: f64,
    values: HashMap<Arc<AnalogVariable>, Complex<f64>>,
    /// The phasors of the flow terms the sweep was asked for (`AcSolver::with_terms`).
    term_phasors: HashMap<FlowTerm, Complex<f64>>,
}

impl AcAnalysisStep {
    /// Records complex analog values at the given frequency.
    pub fn new(frequency: f64, values: HashMap<Arc<AnalogVariable>, Complex<f64>>) -> Self {
        Self { frequency, values, term_phasors: HashMap::new() }
    }

    /// This step with the phasors of the flow terms the sweep was asked for.
    pub fn with_term_phasors(mut self, term_phasors: HashMap<FlowTerm, Complex<f64>>) -> Self {
        self.term_phasors = term_phasors;
        self
    }

    /// The phasor of a flow term; `None` for a term the sweep was not asked for.
    pub fn term_phasor(&self, term: &FlowTerm) -> Option<Complex<f64>> {
        self.term_phasors.get(term).copied()
    }

    /// The small-signal value of an analog variable, if present.
    pub fn get(&self, circuit_var: &AnalogVariable) -> Option<&Complex<f64>> {
        self.values.get(circuit_var)
    }

    /// The small-signal current of a branch, if present.
    pub fn get_branch(
        &self,
        branch_identifier: impl Into<BranchIdentifier>,
    ) -> Option<&Complex<f64>> {
        self.get(&AnalogVariable::Branch(branch_identifier.into()))
    }

    /// The small-signal voltage of a node, if present.
    pub fn get_node(&self, node_identifier: &NodeIdentifier) -> Option<&Complex<f64>> {
        self.get(&AnalogVariable::Node(node_identifier.clone()))
    }

    /// Read the small-signal value by [`CircuitNet`]. Returns `None` for digital
    /// and pseudo nets — those have no AC representation here.
    pub fn get_net(&self, net: &CircuitNet) -> Option<&Complex<f64>> {
        let var = net.analog_variable()?;
        self.values.get(var)
    }
}

/// One noise source's output contribution over the frequency sweep.
#[derive(Debug, Clone)]
pub struct NoiseContribution {
    /// Path of the device instance producing the source.
    pub element: String,
    /// Name of the noise source within the device.
    pub source: String,
    /// Integrated squared output contribution over the sweep band.
    pub integrated_squared: f64,
    /// Output power spectral density at each swept frequency.
    pub psd: Vec<f64>,
}

/// Output and optional input-referred noise over a frequency sweep.
pub struct NoiseAnalysisResult {
    /// Sweep frequencies in hertz.
    pub frequencies: Vec<f64>,
    /// Output noise power spectral density at each swept frequency.
    pub out_noise_squared: Vec<f64>,
    /// Integrated output noise calculated from the summed density.
    pub integrated_noise: f64,
    /// The band total of the output noise, V or A RMS, as ngspice's `onoise_total`: the root of
    /// the sum, over the sources, of each source's power-law integral
    /// ([`Integrator::power_law`](piperine_analog_solver::math::integration::Integrator::power_law))
    /// of its density at the output. ngspice integrates source by source (`Nintegrate` in
    /// `DIOnoise`, `N_INTEG`), and the sum of those is not the integral of the sum.
    pub output_total: f64,
    /// With an input instance: the output density referred to the input, `out_noise_sq / |H_in|²`
    /// at each frequency (A²/Hz or V²/Hz of the input's own quantity).
    pub input_noise_squared: Option<Vec<f64>>,
    /// With an input instance: the band total of the input-referred noise, `inoise_total`, by the
    /// same per-source power-law rule as [`output_total`](Self::output_total).
    pub input_total: Option<f64>,
    /// Per-source output noise contributions.
    pub contributions: Vec<NoiseContribution>,
}

impl NoiseAnalysisResult {
    /// The individual noise source contributions to the output.
    pub fn contributions(&self) -> &[NoiseContribution] {
        &self.contributions
    }
}

/// Transfer Function analysis result.
///
/// Contains the three fundamental transfer function parameters calculated at the DC operating point.
#[derive(Clone, Debug)]
pub struct TransferFunctionAnalysisResult {
    /// Transfer function gain (dOutput/dInput).
    ///
    /// Units depend on input and output types:
    /// - **V→V:** Dimensionless (voltage gain)
    /// - **V→I:** Siemens (transconductance, g_m)
    /// - **I→V:** Ohms (transresistance, r_m)
    /// - **I→I:** Dimensionless (current gain, β)
    pub gain: f64,

    /// Input resistance seen by the source (Ohms).
    ///
    /// For voltage source: `R_in = V_source / I_source`
    /// For current source: `R_in = V_across / I_source`
    ///
    /// Represents the effective load on the input source.
    pub input_resistance: f64,

    /// Output resistance at the output terminals (Ohms).
    ///
    /// Thévenin equivalent resistance looking back into the circuit from the output.
    /// Calculated by applying a test perturbation at the output.
    pub output_resistance: f64,

    /// Type of transfer function for clarity and unit interpretation.
    pub tf_type: TransferType,
}

/// Classification of transfer function type based on input/output variables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferType {
    /// Voltage input → Voltage output (dimensionless gain)
    VoltageGain,

    /// Voltage input → Current output (Siemens, transconductance)
    Transconductance,

    /// Current input → Voltage output (Ohms, transresistance)
    Transresistance,

    /// Current input → Current output (dimensionless gain)
    CurrentGain,
}

/// Pole-zero analysis (`.pz`) result: the finite poles and zeros of the
/// linearized input→output transfer function, in rad/s — see
/// [`PoleZeroSolver`](crate::analyses::pz::PoleZeroSolver).
#[derive(Debug, Clone, Default)]
pub struct PoleZeroResult {
    /// Finite transfer-function poles in radians per second.
    pub poles: Vec<Complex<f64>>,
    /// Finite transfer-function zeros in radians per second.
    pub zeros: Vec<Complex<f64>>,
}

/// N-port scattering-parameter analysis (`.sp`) result: the `S` matrix at
/// every swept frequency, in port order — see
/// [`SpSolver`](crate::analyses::sp::SpSolver).
#[derive(Debug, Clone, Default)]
pub struct SpResult {
    /// Sweep frequencies in hertz, in scattering matrix order.
    pub frequencies: Vec<f64>,
    /// `s[k]` is the `n_ports × n_ports` matrix at `frequencies[k]`,
    /// `s[k][[i, j]] = S_ij` (port `i` response / port `j` excitation).
    pub scattering: Vec<Array2<Complex<f64>>>,
    /// Reference impedance of each port, indexed by port position (not
    /// necessarily the declared `num`).
    pub reference_impedance: Vec<f64>,
    /// Number of ports in each scattering matrix.
    pub port_count: usize,
}

impl std::fmt::Display for TransferType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransferType::VoltageGain => write!(f, "Voltage Gain (V/V)"),
            TransferType::Transconductance => write!(f, "Transconductance (I/V, S)"),
            TransferType::Transresistance => write!(f, "Transresistance (V/I, Ω)"),
            TransferType::CurrentGain => write!(f, "Current Gain (I/I)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::DigitalNets;

    /// The nets of a design that holds the signal `Top.q` and, from its instance `Top`, a record stream `q`: two nets of one name.
    struct SameName;

    impl SameName {
        /// The snapshot, with the record stream's net first (its id is the smaller).
        fn nets() -> DigitalNets {
            let names: Arc<[String]> = Arc::from(["Top.q".to_string(), "Top.q".to_string()]);
            DigitalNets::new(names, vec![vec![1], vec![2]]).with_records(Arc::from([true, false]))
        }
    }

    #[test]
    fn a_name_two_nets_share_is_the_design_net_not_the_record_stream() {
        assert_eq!(SameName::nets().by_name("Top.q"), Some([2u8].as_slice()));
    }

    #[test]
    fn a_snapshot_not_told_the_record_streams_takes_the_first_net_of_the_name() {
        let names: Arc<[String]> = Arc::from(["Top.q".to_string(), "Top.q".to_string()]);
        assert_eq!(DigitalNets::new(names, vec![vec![1], vec![2]]).by_name("Top.q"), Some([1u8].as_slice()));
    }
}

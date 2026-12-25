//! Transient (`.tran`) — the options, the nodes held through the operating point
//! and the adaptive TR-BDF2 driver over the device assembly: Milne-LTE accept
//! gate, PI timestep control, and live scheduled parameter sets, the time loop
//! itself run by the owner protocol.
//!
//! There is no per-analysis `TransientContext`: MD-03 is superseded
//! (p6-cleanup-architecture D2). The step tunables stay on
//! [`TransientAnalysisOptions`], and the shared
//! [`AnalysisContext`](crate::analyses::AnalysisContext) carries what every analysis shares.
//!
//! One file per responsibility: `options` (what a run asks for), `system` (the stage's nonlinear
//! system), `scheduled_sets` (the host's timed writes), `step_control` (the
//! step, its error test and the next step's size), `attempt` (the analog side the protocol calls),
//! `host_crossing` (the crossings a host waits for), `live` (a run that lives between two calls of its host),
//! `solver_parts` (what the solver keeps between two of them), `record_waits` (the records a host waits for);
//! this file holds the solver, its setup and `solve`'s stages.

mod attempt;
mod host_crossing;
mod live;
mod options;
mod record_waits;
mod scheduled_sets;
mod step_control;
mod stop;
mod solver_parts;
mod system;

pub(crate) use attempt::{DeviceMark, DeviceRun};
pub(crate) use live::RunParts;
pub use live::{ActAt, HostHands, HostWait, LiveAction, LiveInstant, LiveOptions, LiveReason, LiveStop, LiveTransient, Until};
pub use options::{ExactStop, Keep, Reentry, TransientAnalysisOptions};
pub use stop::StopTick;
pub use scheduled_sets::ScheduledSet;
pub use system::TransientSystem;

use piperine_analog_solver::device::{CompactionTolerances, JumpPosition, VariableValue};
use piperine_analog_solver::netlist::AnalogReference;
use crate::analyses::AnalysisContext;
use crate::analyses::gradient::ForwardSensitivity;
use crate::circuit::instance::CircuitInstance;
use piperine_analog_solver::math::integration::TrBdf2Phase;
use piperine_analog_solver::math::initial_value::InitialValue;
use piperine_analog_solver::math::newton_raphson::NewtonRaphsonSolver;
use piperine_analog_solver::device::SolveEnvironment;
use crate::prelude::{TransientAnalysisResult, TransientStep};
use std::collections::HashMap;

use piperine_analog_solver::error::{AnalogError, SolverDomain};

use crate::analyses::adapters::{DigitalSolverAdapter, Settled, TransientSide};
use crate::circuit::result::{ReentryState, Result};
use crate::protocol::{Ended, NetId, Protocol, ProtocolOptions, StepStatistics};

use scheduled_sets::{HostCommits, ScheduledWrite};
use step_control::TimeLoop;
pub(crate) use step_control::StepKind;

#[cfg(test)]
mod step_tests {
    use super::*;
    use crate::circuit::net::CircuitNet;
    use piperine_analog_solver::netlist::{AnalogReference, AnalogVariable, NodeIdentifier};
    use std::sync::Arc;

    #[test]
    fn transient_step_lookup_by_net_returns_analog_and_digital_values() {
        let var: Arc<AnalogVariable> = Arc::new(AnalogVariable::Node(NodeIdentifier::Anonymous(0)));
        let mut values = HashMap::new();
        values.insert(var.clone(), 1.25);
        let names: Arc<[String]> = vec!["d0".to_string(), "top.clk".to_string()].into();
        let digital = crate::circuit::result::DigitalNets::new(names, vec![vec![1, 1], vec![0, 1]]);
        let step = TransientStep::new(0.0, values).with_digital(digital);

        let analog_net: CircuitNet = (&AnalogReference::new(var.clone(), 0)).into();
        assert_eq!(step.get_net(&analog_net), Some(1.25));

        let digital_net = CircuitNet::digital(1, "top.clk");
        assert_eq!(step.digital_net(&digital_net), Some(&[0u8, 1][..]));
        assert_eq!(step.digital_net(&CircuitNet::digital(0, "d0")), Some(&[1u8, 1][..]));
        assert_eq!(step.digital_named("top.clk"), Some(&[0u8, 1][..]));
        // A digital net carries no analog value.
        assert_eq!(step.get_net(&digital_net), None);

        // Wrong kind returns None — analog_net is not a digital net.
        assert_eq!(step.digital_net(&analog_net), None);

        // Digital net past the recorded snapshot returns None.
        assert_eq!(step.digital_net(&CircuitNet::digital(99, "x")), None);
        assert_eq!(step.digital_named("x"), None);
    }
}

/// The transient solver: the stage system and its Newton solver, the options and the convergence
/// plan, the initial conditions and the host's scheduled writes; [`solve`](Self::solve) runs it.
pub struct TransientSolver<'a> {
    pub system: TransientSystem<'a>,
    pub solver: NewtonRaphsonSolver<AnalogReference, f64>,
    pub options: TransientAnalysisOptions,
    /// User-supplied initial node voltages (host `run_tran` `ic`
    /// `TranConfig.ic`), pushed after the DC operating point so the t=0
    /// state reflects them. Milestone-1: a seed (the companion model's
    /// first step may show a transient); full enforced-hold is deferred.
    initial_conditions: Vec<InitialValue<AnalogReference, f64>>,
    /// Convergence plan owning the timestep strategy. The transient
    /// driver delegates `propose_time_step`/`reject_time_step` to `plan.stepper()` — the
    /// plan is the single strategy owner across analyses (Newton +
    /// Homotopy + Stepper).
    plan: piperine_analog_solver::convergence::ConvergencePlan,
    /// Convergence tunables for this analysis (MD-04). Defaults on
    /// construction; hosts override before [`solve`](Self::solve).
    pub policy: piperine_analog_solver::tolerances::Policy,
    /// Host-scheduled live parameter writes, in scheduling order:
    /// last write wins per param.
    sets: Vec<ScheduledSet>,
    /// Host-scheduled writes of a value to a discrete net, in scheduling order.
    net_writes: Vec<ScheduledWrite>,
    /// Full-state re-entry point (PSS shooting enabler): when set, the run
    /// starts from this captured step instead of a DC operating point.
    reentry_state: Option<TransientStep>,
    /// Whether the assembly's terms were last evaluated at the last accepted solution: not so at the start of a run
    /// re-entered from a captured step, whose terms hold the last evaluation of an earlier run.
    terms_evaluated: bool,
    /// The derivatives the run carries; `None` in a run asked for none.
    gradients: Option<ForwardSensitivity>,
    /// The host's sink and waiters, for a circuit of devices.
    pub(crate) host: crate::analyses::adapters::HostHooks<'a>,
}

impl<'a> TransientSolver<'a> {
    /// A transient solver over `circuit` with the default convergence plan.
    pub fn new(
        circuit: &'a mut CircuitInstance,
        options: TransientAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<Self> {
        Self::with_plan(circuit, options, context, piperine_analog_solver::convergence::ConvergencePlan::default())
    }

    /// Build a transient solver with an explicit convergence plan:
    /// the plan's stepper owns the timestep strategy; the driver delegates
    /// `propose_time_step`/`reject_time_step` to it.
    pub fn with_plan(
        circuit: &'a mut CircuitInstance,
        options: TransientAnalysisOptions,
        context: AnalysisContext,
        plan: piperine_analog_solver::convergence::ConvergencePlan,
    ) -> crate::circuit::result::Result<Self> {
        AnalysisContext::initialize_global();
        circuit.setup_all(&context)?;
        if options.keep == Keep::Last && (options.record_device_state || !options.probe_selection.requests.is_empty()) {
            return Err(piperine_analog_solver::error::AnalogError::simple(
                piperine_analog_solver::error::SolverDomain::Transient,
                "`Keep::Last` keeps one step and cannot record device state: drop `record_device_state` \
                 and the `probe_selection`, or keep every step",
            ));
        }
        Self::validate_probe_selection(circuit, &options.probe_selection)?;
        for asked in &options.record_terms {
            circuit.abi.analog.term_index(&asked.instance, &asked.term)?;
        }

        let gshunt = context.tolerances.gshunt;
        let policy = context.policy.clone();
        let request = options.gradients.clone();
        let gradients = request.map(|request| ForwardSensitivity::new(request, circuit, gshunt, options.ttol)).transpose()?;
        let size = circuit.netlist().max_index().map(|i| i + 1).unwrap_or(0);

        let mut system = TransientSystem {
            circuit,
            context,
            time: options.start_time,
            phase: TrBdf2Phase::Trapezoidal,
            time_step: options.time_step,
            prev_time_step: 0.0,
            jump: JumpPosition::None,
            last_read_jump: false,
            tfinal: options.stop_time,
            callback_error: None,
        };
        let bound = &system.circuit.abi;
        let mut tolerances = system.context.tolerances.clone();
        bound.tighten(&mut tolerances);
        let compaction = CompactionTolerances { relative: tolerances.reltol, absolute: tolerances.abstol };
        system.circuit.abi.analog.set_compaction_tolerances(compaction);
        let absolute = tolerances.absolute(system.circuit.netlist());
        system.circuit.abi.analog.set_unknown_tolerances(absolute);
        system.context.tolerances = tolerances;

        let solver = match NewtonRaphsonSolver::new(&mut system, size, 4) {
            Ok(solver) => solver,
            Err(error) => return Err(system.circuit.name_error(error)),
        };

        Ok(Self {
            system,
            solver,
            options,
            initial_conditions: Vec::new(),
            plan,
            policy,
            sets: Vec::new(),
            net_writes: Vec::new(),
            reentry_state: None,
            terms_evaluated: false,
            gradients,
            host: Default::default(),
        })
    }

    /// What the run carries of the derivatives; `None` in a run asked for none.
    pub fn gradients(&self) -> Option<&ForwardSensitivity> {
        self.gradients.as_ref()
    }

    /// Replace the convergence plan. The host plugs in a plan with a
    /// custom stepper; the driver delegates rejection/proposal to it.
    /// Kept for a host that sets the convergence plan of a transient (`tests/stepper_fold.rs`).
    pub fn set_plan(&mut self, plan: piperine_analog_solver::convergence::ConvergencePlan) {
        self.plan = plan;
    }

    /// The flag that stops this run: the options' own, or else the context's.
    fn cancel_flag(&self) -> Option<crate::protocol::CancelFlags> {
        self.options.cancel.clone().or_else(|| self.system.context.cancel.clone())
    }

    /// Validate the `ProbeSelection` against the assembled circuit at setup
    /// time. Each `(instance path, observable name)` request must
    /// name an instance that exists and a term or `VAR` watch of its shape —
    /// otherwise fail loud with a named error before the run starts, not
    /// silently record nothing.
    fn validate_probe_selection(
        circuit: &CircuitInstance,
        selection: &crate::circuit::introspect::ProbeSelection,
    ) -> crate::circuit::result::Result<()> {
        let bound = &circuit.abi;
        for (label, observable) in &selection.requests {
            let Some((terms, vars)) = bound.analog.observable_names(label) else {
                return Err(piperine_analog_solver::error::AnalogError::simple(
                    piperine_analog_solver::error::SolverDomain::Device,
                    format!("device `{label}` not found"),
                ));
            };
            if !terms.contains(&observable.as_str()) && !vars.contains(&observable.as_str()) {
                return Err(piperine_analog_solver::error::AnalogError::simple(
                    piperine_analog_solver::error::SolverDomain::Device,
                    format!("device `{label}` has no observable `{observable}`"),
                ));
            }
        }
        Ok(())
    }

    /// Read-only access to the convergence plan (e.g., for tests asserting
    /// which strategy is wired).
    pub fn plan(&self) -> &piperine_analog_solver::convergence::ConvergencePlan {
        &self.plan
    }

    /// Start the integration from a previously captured step — analog
    /// solution and digital snapshot — instead of a DC operating point
    /// (full-state re-entry, the PSS shooting seam). Pair with
    /// [`TransientAnalysisOptions::with_start`] so the clock continues from
    /// the capture time; user/device initial conditions are ignored (the
    /// captured state *is* the initial condition).
    pub fn with_initial_state(&mut self, state: &TransientStep) {
        self.reentry_state = Some(state.clone());
    }

    /// Seed the transient's t=0 state with user initial node voltages
    /// (the host session's `ic`). Applied after the DC operating
    /// point in `compute_initial_conditions`.
    pub fn apply_initial_conditions(&mut self, ivs: Vec<InitialValue<AnalogReference, f64>>) {
        self.initial_conditions = ivs;
    }

    /// Pushes one row of initial values onto the Newton history and, for a
    /// circuit of devices, the same row onto every `DDT` term's history, so
    /// the two stay aligned (the equilibrium rows count as `STATIC`).
    fn push_initial(&mut self, ivs: Vec<InitialValue<AnalogReference, f64>>) -> crate::circuit::result::Result<()> {
        self.solver.push_initial_conditions(ivs);
        let x = self.solver.current_guess().map(|g| g.to_vec()).unwrap_or_default();
        let amb = SolveEnvironment { time: self.options.start_time, is_static: true, equilibrium: true, ..self.system.ambient() };
        let bound = &mut self.system.circuit.abi;
        bound.analog.push_stage(&x, amb)?;
        Ok(())
    }

    /// The circuit's held nodes and the potential each is held at (a continuous pin's `init`, ABI §4), as initial values.
    fn held_values(&self) -> Vec<InitialValue<AnalogReference, f64>> {
        self.system.circuit.abi.initial_holds().into_iter().map(|hold| InitialValue { reference: hold.reference, value: hold.value }).collect()
    }

    /// Record an accepted step's snapshot when it falls inside the
    /// `record_from` window. Runtime banks committed by the digital settle
    /// (idt/operator state) post-date the in-step snapshot — re-attach so
    /// the recorded state matches this point. Device-state recording is
    /// gated by either `record_device_state` (full-bank shorthand) or a
    /// non-empty `probe_selection` (selective recording —).
    fn record_step(&self, steps: &mut Vec<TransientStep>, t_next: f64, snapshot: TransientStep) {
        if self.options.keep == Keep::Every && t_next >= self.options.record_from {
            let snapshot = if self.options.record_device_state
                || !self.options.probe_selection.requests.is_empty()
            {
                snapshot.with_device_state(self.collect_device_banks())
            } else {
                snapshot
            };
            steps.push(snapshot);
        }
    }

    /// Assemble the run result: the recorded steps plus the statistics
    /// accumulated by the Newton solver and the time loop.
    fn finish_run(&self, st: &TimeLoop, steps: Vec<TransientStep>) -> TransientAnalysisResult {
        let mut result = TransientAnalysisResult::new(steps);
        result.stats = st.counts(&self.solver);
        result
    }

    /// The step a converged attempt carries: empty under `Keep::Last`, where nothing is kept
    /// per step and the one kept step is built after the loop.
    fn snapshot(&self, time: f64) -> TransientStep {
        if self.options.keep == Keep::Last {
            return TransientStep::new(time, HashMap::new());
        }
        self.full_snapshot(time)
    }

    /// The step at `time`: every unknown's value, with the recorded device state when the options ask for it.
    fn full_snapshot(&self, time: f64) -> TransientStep {
        let mut values = HashMap::new();
        let netlist = self.system.circuit.netlist();
        // A circuit of devices with no unknown has no solution row.
        if let Some(latest_state) = self.solver.current_guess() {
            for reference in netlist.all_references() {
                if let Some(idx) = reference.index() {
                    values.insert(reference.variable().clone(), latest_state[idx]);
                }
            }
        }

        let step = TransientStep::new(time, values);
        if !self.options.record_device_state
            && self.options.probe_selection.requests.is_empty()
        {
            return step;
        }
        step.with_device_state(self.collect_device_banks())
    }

    /// The last of `steps`, when it is the step at `time`, with the operating-point variables of the solution just accepted
    /// (ABI §6.5: `operating_point` runs at acceptance, after the step's snapshot is taken), when the options ask for them.
    pub(super) fn keep_variables(&self, steps: &mut Vec<TransientStep>, time: f64) {
        if !self.options.record_operating_point_variables || steps.last().is_none_or(|step| step.time() != time) {
            return;
        }
        if let Some(step) = steps.pop() {
            steps.push(step.with_operating_point_variables(self.collect_variables()));
        }
    }

    /// The last of `steps`, when it is the step at `time`, with the flows at the solution just accepted of the terms the
    /// options ask for.
    pub(super) fn keep_terms(&self, steps: &mut Vec<TransientStep>, time: f64) {
        if self.options.record_terms.is_empty() || steps.last().is_none_or(|step| step.time() != time) {
            return;
        }
        if let Some(step) = steps.pop() {
            let asked = self.options.record_terms.iter();
            let flows = asked.filter_map(|asked| Some((asked.clone(), self.device_flow(&asked.instance, &asked.term)?))).collect();
            steps.push(step.with_term_values(flows));
        }
    }

    /// What every operating-point variable of every instance gave at the last accepted solution, by instance path
    /// and name (ABI §6.5).
    fn collect_variables(&self) -> HashMap<(String, String), VariableValue> {
        let bound = &self.system.circuit.abi;
        let mut variables = HashMap::new();
        for path in &bound.names.instances {
            let Some((_, names)) = bound.analog.observable_names(path) else { continue };
            for name in names {
                if let Some(value) = bound.analog.variable(path, name) {
                    variables.insert((path.clone(), name.to_string()), value.clone());
                }
            }
        }
        variables
    }

    /// The recorded device state: the terms' values and the `VAR` watches'
    /// values of every instance (`record_device_state`), or only those the
    /// `probe_selection` requested. Empty `probe_selection` +
    /// `record_device_state = false` records nothing.
    fn collect_device_banks(&self) -> HashMap<String, (Vec<f64>, Vec<f64>)> {
        let bound = &self.system.circuit.abi;
        Self::collect_instance_banks(bound, &self.options.probe_selection)
    }

    /// The recorded `(terms, VARs)` of each device instance: the terms' last
    /// values and the `VAR` watches' accepted values, all of them when the
    /// selection is empty (`record_device_state`), else the requested ones.
    fn collect_instance_banks(
        bound: &crate::circuit::bind::BindBound,
        selection: &crate::circuit::introspect::ProbeSelection,
    ) -> HashMap<String, (Vec<f64>, Vec<f64>)> {
        let mut device_state = HashMap::new();
        let selective = !selection.requests.is_empty();
        for path in &bound.names.instances {
            if selective && !selection.requests.iter().any(|(d, _)| d == path) {
                continue;
            }
            let Some((terms, vars)) = bound.analog.observable_names(path) else { continue };
            let wanted = |name: &str| !selective || selection.contains(path, name);
            let state: Vec<f64> =
                terms.iter().filter(|n| wanted(n)).filter_map(|n| bound.analog.term_value(path, n)).collect();
            let vars: Vec<f64> = vars
                .iter()
                .filter(|n| wanted(n))
                .filter_map(|n| bound.analog.var(path, n))
                .filter_map(|b| b.get(..8).and_then(|b| b.try_into().ok()).map(f64::from_le_bytes))
                .collect();
            if selective || !state.is_empty() || !vars.is_empty() {
                device_state.insert(path.clone(), (state, vars));
            }
        }
        device_state
    }

}

/// The protocol a transient of devices runs: the discrete side and this solver's analog side.
type TransientProtocol<'h, 's, 'a> = Protocol<'h, DigitalSolverAdapter, TransientSide<'s, 'a>>;

/// Where a run starts: a captured step and the state of the instances it carries (a re-entry), or
/// nothing (an operating point at the start time); and the host writes made since the capture,
/// written again at the re-entry.
struct RunStart {
    /// The captured step and the state of the instances it carries, or nothing.
    resume: Option<(TransientStep, std::sync::Arc<ReentryState>)>,
    /// The `(net, bytes)` of each host write the captured state does not hold.
    rewrites: Vec<(NetId, Vec<u8>)>,
}

impl RunStart {
    /// Enters the run at `start`: the operating point and the analog side's beginning, or the
    /// re-entry with its rewrites; then the start's marks and its observed step.
    fn enter(&self, protocol: &mut TransientProtocol<'_, '_, '_>, start: f64) -> Result<()> {
        match &self.resume {
            None => {
                protocol.begin_at(start);
                protocol.operating_point().and_then(|_| protocol.analog_mut().begin())?;
                protocol.view_point()?;
            }
            Some((step, state)) => {
                let samples = protocol.analog_mut().resume(step, state)?;
                protocol.resume_at_tick(start, state.digital.now().0, samples);
                for (net, bytes) in &self.rewrites {
                    if let crate::protocol::SetOutcome::Refused { reason } = protocol.set(*net, 0, bytes, None)? {
                        return Err(AnalogError::simple(
                            SolverDomain::Transient,
                            format!("a host write made since the capture is refused at the re-entry: {reason}"),
                        ));
                    }
                }
            }
        }
        let (digital, nets) = protocol.discrete().state();
        protocol.analog_mut().mark_start(digital, nets);
        protocol.observe_step(start);
        Ok(())
    }
}

/// What the protocol hands back when a run ends: its outcome, its statistics, the analog side's run.
struct RunEnd {
    /// How the run ended, or its failure.
    outcome: Result<Ended>,
    /// What the steps of the run came to.
    statistics: StepStatistics,
    /// The time the protocol ended at.
    time: f64,
    /// The analog side's run.
    run: DeviceRun,
}

impl TransientSolver<'_> {
    /// The analysis globals of this run.
    const ANALYSES: [piperine_abi::shape::specification::LinkageKind; 1] = [piperine_abi::shape::specification::LinkageKind::AnalysisTransient];

    /// A transient of a circuit of devices, through the protocol (ABI §8.5, Annex D,
    /// §10): the operating point with every continuous `init` held, then the
    /// step loop. The digital engine leaves the circuit for the run and comes
    /// back after it, whatever the outcome.
    pub fn solve(&mut self) -> Result<TransientAnalysisResult> {
        let prepared = self.prepare()?;
        let end = self.run_protocol(prepared);
        self.finish_solve(end)
    }

    /// What comes before the first solve of a run: its refusals, its times on the tick grid, the host's scheduled writes
    /// in their nets' layouts and the two sides, with the digital engine taken out of the circuit.
    fn prepare(&mut self) -> Result<PreparedRun> {
        self.refuse_chain()?;
        self.refuse_gradients()?;
        // the steps first: the default largest step is known by the stop as given
        self.round_steps()?;
        self.round_stop_time()?;
        let resume = self.reentry_point()?;
        let commits = self.scheduled_commits()?;
        self.check_reentry_binding(&resume)?;
        let (side, run, settled, start) = self.sides(resume)?;
        Ok(PreparedRun { side, analog: TransientRun { run, settled }, start, commits })
    }

    /// How the protocol of `run` maps time and bounds its loops.
    fn protocol_options(&self, run: &DeviceRun) -> ProtocolOptions {
        ProtocolOptions { max_rounds: self.system.context.max_rounds, ..ProtocolOptions::new(run.sample_point) }
    }

    /// The stop of the run on its tick grid: after [`TransientSolver::solve`], the stop the run ended at.
    pub fn stop(&self) -> StopTick {
        StopTick::new(self.options.stop_time, self.system.circuit.abi.digital.plan().resolution)
    }

    /// Rounds the stop time to the tick grid by rule T2 of §15, before the run starts, so that the last step ends on
    /// the instant of the stop tick; `E0502` when it is not a representable count of ticks. A stop of zero ticks after
    /// the start is refused. An exact stop ([`TransientAnalysisOptions::exact_stop`]) is left as given.
    fn round_stop_time(&mut self) -> Result<()> {
        let resolution = self.system.circuit.abi.digital.plan().resolution;
        let (start, stop) = (self.options.start_time, self.options.stop_time);
        let Ok(tick) = resolution.tick_of(stop) else {
            return Err(AnalogError::run(
                piperine_analog_solver::error::RunCode::E0502,
                SolverDomain::Transient,
                format!("the stop time {stop:e} s is outside the range of the tick count"),
            ));
        };
        if self.options.exact_stop.is_some() {
            return Ok(());
        }
        if self.reentry_state.is_none() && stop > start && resolution.tick_of(start).is_ok_and(|start| tick <= start) {
            let spt = resolution.seconds_per_tick;
            return Err(AnalogError::simple(
                SolverDomain::Transient,
                format!("the stop {stop:e} s is zero ticks of {spt:e} s after t = {start:e} s: no step reaches it"),
            ));
        }
        let rounded = TransientAnalysisOptions::grid_time(stop, resolution.seconds_per_tick);
        if rounded != stop && rounded > start {
            self.options.stop_time = rounded;
            self.system.tfinal = rounded;
        }
        Ok(())
    }

    /// Rounds the largest step to the nearest tick, and a first step that is the largest with it (§15 T2). A written
    /// largest step of zero ticks is refused; the default, the stop over 100, is never under one tick. The default
    /// smallest step follows a largest step under it (a resolution finer than 1 fs).
    fn round_steps(&mut self) -> Result<()> {
        let resolution = self.system.circuit.abi.digital.plan().resolution;
        let given = self.options.max_time_step;
        let largest = StopTick::largest_step(given, self.options.writes_max_time_step(), resolution)?;
        if self.options.time_step.to_bits() == given.to_bits() {
            self.options.time_step = largest;
        }
        self.options.max_time_step = largest;
        if self.options.min_time_step == TransientAnalysisOptions::SMALLEST_STEP {
            self.options.min_time_step = largest.min(TransientAnalysisOptions::SMALLEST_STEP);
        }
        Ok(())
    }

    /// Refuses, before the operating point, a circuit in which a differentiating `ddt` reads the derivative of
    /// another (§17.2 Resolution "a derivative of a derivative"): `E0512`, naming both.
    fn refuse_chain(&self) -> Result<()> {
        match self.system.circuit.abi.analog.chain_refusal() {
            Some(detail) => Err(AnalogError::run(piperine_analog_solver::error::RunCode::E0512, SolverDomain::Transient, detail)),
            None => Ok(()),
        }
    }

    /// Refuses derivatives a run cannot carry: from a captured step, which holds none, and of a param the host gives another value
    /// within the run, which has no one derivative.
    fn refuse_gradients(&self) -> Result<()> {
        let Some(gradients) = &self.gradients else { return Ok(()) };
        let refused = |what: String| Err(ForwardSensitivity::refused(what));
        if self.reentry_state.is_some() {
            return refused("a transient that goes on from a captured step has no gradients: the step holds none of the derivatives it was reached with".to_string());
        }
        let written = |label: &str, param: &str| self.sets.iter().any(|set| set.label == label && set.param == param);
        match gradients.request().params.iter().find(|param| param.moves.iter().any(|moved| written(&moved.label, &moved.param))) {
            Some(param) => refused(format!("the gradients with respect to `{}` are refused: a write scheduled in the run gives it another value", param.name)),
            None => Ok(()),
        }
    }

    /// The captured step a re-entry starts from and the state it carries; `None` for a run from an
    /// operating point, whose start time must be a finite time at or after 0.
    fn reentry_point(&mut self) -> Result<Option<(TransientStep, std::sync::Arc<ReentryState>)>> {
        match self.reentry_state.take() {
            None if !self.options.start_time.is_finite() || self.options.start_time < 0.0 => Err(AnalogError::simple(
                SolverDomain::Transient,
                format!(
                    "the start time {:e} s is not a finite time at or after 0; a transient starts at a \
                     time `t >= 0` with an operating point there",
                    self.options.start_time
                ),
            )),
            None => Ok(None),
            Some(step) => {
                let Some(state) = step.reentry().cloned() else {
                    return Err(AnalogError::simple(
                        SolverDomain::Transient,
                        format!(
                            "the step at {:e} s carries no state of the device instances: \
                             re-enter from a step a transient of this circuit recorded",
                            step.time()
                        ),
                    ));
                };
                Ok(Some((step, state)))
            }
        }
    }

    /// A captured step belongs to this binding of the circuit: its nets are the digital plan's.
    fn check_reentry_binding(&self, resume: &Option<(TransientStep, std::sync::Arc<ReentryState>)>) -> Result<()> {
        let bound = &self.system.circuit.abi;
        if let Some((_, state)) = resume
            && state.nets.names() != bound.digital.plan().nets.iter().map(|n| n.name.clone()).collect::<Vec<_>>()
        {
            return Err(AnalogError::simple(
                SolverDomain::Transient,
                "the captured step belongs to another binding of this circuit (it was re-bound since)",
            ));
        }
        Ok(())
    }

    /// The two sides of the protocol: the digital engine taken out of the circuit for the run (at
    /// rest, at the captured state on a re-entry), and the analog side's run state; with where the
    /// run starts.
    fn sides(&mut self, resume: Option<(TransientStep, std::sync::Arc<ReentryState>)>) -> Result<(DigitalSolverAdapter, DeviceRun, Settled, RunStart)> {
        let bound = &mut self.system.circuit.abi;
        let spt = bound.digital.plan().resolution.seconds_per_tick;
        bound.enter_analyses(&TransientSolver::ANALYSES);
        let mut digital = std::mem::replace(&mut bound.digital, DigitalSolverAdapter::empty_digital(spt)?);
        // Reactions and discrete functions read the continuation values at rest: every
        // instant runs after the last solve of its sequence (ABI §7.1).
        digital.set_continuation(self.system.context.tolerances.gmin, 1.0);
        let net_names: std::sync::Arc<[String]> = digital.plan().nets.iter().map(|n| n.name.clone()).collect();
        let net_records: std::sync::Arc<[bool]> = digital.plan().nets.iter().map(|n| n.record).collect();
        let mut side = DigitalSolverAdapter::new(digital, bound, &TransientSolver::ANALYSES)?;
        if let Some(gradients) = &self.gradients
            && let Err(refused) = side.carry_gradients(&bound.names, gradients.request(), gradients.reasons(), false)
        {
            bound.digital = side.into_digital();
            return Err(refused);
        }
        let settled = Settled::default();
        if self.options.reenters_every_step() {
            side.record_settled(settled.clone());
        }
        // A host write made since the capture is written again at the re-entry.
        let mut rewrites = Vec::new();
        if let Some((_, state)) = &resume {
            for (slot, bytes) in side.resume(&state.digital, state.nets.bytes())? {
                bound.analog.set_discrete(slot.0, &bytes);
            }
            for (net, bytes) in &bound.host_writes {
                if state.nets.get(net.0 as usize) != Some(bytes.as_slice()) {
                    rewrites.push((NetId(net.0), bytes.clone()));
                }
            }
        }
        let locates = bound.analog.has_crossings();
        let mut run = DeviceRun::new(&self.options, spt, net_names, locates);
        run.net_records = net_records;
        if let Some((_, state)) = &resume {
            run.time_loop.stop_instant = self.stop().instant_time(state.digital.now(), self.options.exact_stop);
        }
        Ok((side, run, settled, RunStart { resume, rewrites }))
    }

    /// Runs the protocol of `prepared` from its start to the stop time, the scheduled writes committed after the
    /// start; the digital engine comes back to the circuit whatever the outcome.
    fn run_protocol(&mut self, prepared: PreparedRun) -> RunEnd {
        let PreparedRun { side, analog, start, commits } = prepared;
        // the protocol runs to the stop's tick; the analog side ends the step to it at the stop itself (§15)
        let (begin, stop) = (self.options.start_time, analog.run.time_loop.stop_instant);
        let hooks = self.host.clone();
        let nets = hooks.nets(&self.system.circuit.abi);
        let TransientRun { run, settled } = analog;
        let options = self.protocol_options(&run);
        let run_gradients = self.gradients.as_ref().map(ForwardSensitivity::run_gradients);
        let cancel = self.cancel_flag();
        let protocol = Protocol::new(side, TransientSide { tran: self, run, settled }, options).with_gradients(run_gradients);
        let mut protocol = hooks.install(protocol, nets.as_deref().unwrap_or(&[]));
        if let Some(flag) = cancel {
            protocol = protocol.with_cancel(flag);
        }
        let outcome = nets
            .and_then(|_| start.enter(&mut protocol, begin))
            .and_then(|_| commits.commit(&mut protocol))
            .and_then(|_| protocol.transient(stop));
        let statistics = protocol.statistics().clone();
        let time = protocol.now();
        let (side, analog) = protocol.into_sides();
        let run = analog.run;
        self.system.circuit.abi.digital = side.into_digital();
        RunEnd { outcome, statistics, time, run }
    }

    /// Keeps the step a run ended at, where the analog side has not: the one step of `Keep::Last`, and the end of a circuit with
    /// no unknown, which takes no analog step. Without it the start would be the last step of such a run, and so carry the
    /// discrete state of its end. Such an end holds no flow of a term: no function was evaluated there, and what an earlier evaluation
    /// left is of another time. `time` is where the protocol ended.
    fn keep_end(&mut self, run: &mut DeviceRun, time: f64) {
        let time = if self.device_has_unknowns() {
            run.time_loop.origin + run.time_loop.current_time
        } else if self.stop().reaches(time, run.time_loop.stop_instant) {
            // §15: a run ends at the stop itself, not at the product of its tick
            self.stop().seconds()
        } else {
            time
        };
        if self.options.keep == Keep::Last {
            run.steps.push(self.full_snapshot(time));
            if self.device_has_unknowns() {
                self.keep_terms(&mut run.steps, time);
            }
        } else if !self.device_has_unknowns() && time > self.options.start_time {
            let step = self.snapshot(time);
            self.record_step(&mut run.steps, time, step);
            self.keep_variables(&mut run.steps, time);
        }
    }

    /// The result of a run that ended: its error named, or its steps with the last carrying the
    /// state a later run re-enters from (under `Keep::Last`, the one step kept, from the final
    /// solution), and the statistics.
    fn finish_solve(&mut self, end: RunEnd) -> Result<TransientAnalysisResult> {
        let RunEnd { outcome, statistics, time, mut run } = end;
        outcome.map_err(|error| self.system.circuit.name_error(error))?;
        self.keep_end(&mut run, time);
        let bound = &self.system.circuit.abi;
        let nets = (0..bound.digital.plan().nets.len())
            .map(|i| bound.digital.read_analog(piperine_digital_solver::net::DigitalNetId(i as u32)))
            .collect();
        let state = ReentryState {
            digital: bound.digital.checkpoint(),
            nets: std::sync::Arc::new(crate::circuit::result::DigitalNets::new(run.net_names.clone(), nets).with_records(run.net_records.clone())),
            assembly: bound.analog.snapshot(),
            cap: run.cap,
            analog: self.analog_resume(&run),
        };
        if let Some(last) = run.steps.last_mut() {
            last.set_reentry(Some(std::sync::Arc::new(state)));
        }
        let mut result = self.finish_run(&run.time_loop, run.steps);
        result.set_statistics(statistics);
        Ok(result)
    }
}

/// A run before its first solve.
struct PreparedRun {
    /// The discrete side.
    side: DigitalSolverAdapter,
    /// The analog side's state.
    analog: TransientRun,
    /// Where the run starts.
    start: RunStart,
    /// The host's scheduled writes that come after the start.
    commits: HostCommits,
}

/// The analog side's state a run hands the protocol: its run and the discrete side's settled state.
struct TransientRun {
    /// The analog side's run.
    run: DeviceRun,
    /// The discrete side's settled state.
    settled: Settled,
}

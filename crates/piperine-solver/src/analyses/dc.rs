//! DC operating point (`.op`): the Newton driver (`DcSystem`/`DcSolver`) over
//! the device assembly, with gmin/source-stepping homotopy escalation, and the
//! operating point of a mixed design through the owner protocol.
use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::device::{AssemblySnapshot, LimitState, SolveEnvironment};
use piperine_analog_solver::netlist::AnalogReference;
use piperine_analog_solver::convergence::{ConvergencePlan, HomotopyDriver};
use crate::analyses::AnalysisContext;
use piperine_analog_solver::tolerances::Policy;
use crate::circuit::instance::CircuitInstance;
use piperine_analog_solver::math::circular_array::CircularArrayBuffer2;
use piperine_analog_solver::math::initial_value::InitialValue;
use piperine_analog_solver::math::linear::Stamp;
use piperine_analog_solver::math::newton_raphson::{NewtonRaphsonSolver, NonLinearSystem};
use crate::prelude::DcAnalysisResult;

use ndarray::ArrayView1;
use std::collections::HashMap;

// ── driver ───────────────────────────────────────────────────────────────

/// Non-linear system representation for DC analysis.
///
/// This structure implements the [`NonLinearSystem`] trait to enable Newton-Raphson
/// iteration for DC operating point calculation. It manages circuit state updates,
/// convergence checking, damping, and Safe Operating Area (SOA) violation detection.
pub struct DcSystem<'a> {
    pub circuit: &'a mut CircuitInstance,
    pub context: AnalysisContext,
    /// Extra node-to-ground conductance for **gmin stepping** (SPICE homotopy):
    /// 0 in normal operation, ramped large → 0 by `GminStepping::converge`
    /// so each intermediate problem is diagonally dominant. Owned here, not in
    /// the shared immutable `Context`.
    pub gmin_extra: f64,
    /// Forced-source scale for **source stepping** (SPICE homotopy): 1.0 in
    /// normal operation, ramped 0 → 1 by `SourceStepping::converge`.
    /// Read by the devices as the `SOURCE_SCALE` ambient input.
    pub source_scale: f64,
    /// UIC hold clamps (ngspice `CKTsetIC`): stamped only by the transient
    /// driver's internal t=0 solve — empty for a standalone DC analysis.
    pub uic_clamps: Vec<crate::analyses::transient::UicClamp>,
    /// The `TIME` ambient input of the solve: 0 for a DC analysis, the start time for the
    /// operating point of a transient that starts later.
    pub time: f64,
}

impl<'a> NonLinearSystem<AnalogReference, f64> for DcSystem<'a> {
    /// Assembles the system matrix and RHS vector for DC analysis from the
    /// device assembly. Called by the Newton-Raphson solver at each iteration.
    fn assemble(
        &mut self,
        state: &CircularArrayBuffer2<f64>,
    ) -> crate::circuit::result::Result<Vec<Stamp<AnalogReference, f64>>> {
        self.assemble_device(state)
    }

    fn pattern(&mut self, state: &CircularArrayBuffer2<f64>) -> crate::circuit::result::Result<Vec<Stamp<AnalogReference, f64>>> {
        let amb = self.ambient();
        let mut stamps = self.circuit.abi.analog.pattern(&vec![0.0; state.size()], amb, None)?;
        self.push_solver_stamps(&mut stamps);
        Ok(stamps)
    }

    fn netlist(&self) -> &piperine_analog_solver::netlist::AnalogNetlist {
        self.circuit.netlist()
    }

    fn static_solve(&self) -> bool {
        true
    }

    fn limiting_report(&self) -> Vec<LimitState> {
        self.circuit.abi.analog.limiting_active()
    }

    /// Every Newton iteration but the first ends here: each limit's `LAST`
    /// becomes the `x̂` of the iteration just assembled (ABI §6.2).
    fn before_iter_callback(&mut self, _state: &CircularArrayBuffer2<f64>, iteration_number: usize) {
        if iteration_number > 0 {
            self.circuit.abi.analog.end_iteration();
        }
    }

    /// Called after successful convergence.
    fn convergence_success_callback(
        &mut self,
        _state: &CircularArrayBuffer2<f64>,
        _: &ArrayView1<f64>,
    ) {
        // The converged iteration ends like the others.
        let bound = &mut self.circuit.abi;
        bound.analog.end_iteration();
    }
}

impl DcSystem<'_> {
    /// The stamps of an equilibrium solve of a circuit of devices (ABI Annex D):
    /// the assembly's `FLOW`/`DELAY` rows at the iterate, with the homotopy's
    /// continuation values as the `GMIN` and `SOURCE_SCALE` ambient inputs,
    /// then the solver's own shunts and the hold clamps. There is no stamp
    /// cache: a function whose reads did not change is not called (F3).
    fn assemble_device(
        &mut self,
        state: &CircularArrayBuffer2<f64>,
    ) -> crate::circuit::result::Result<Vec<Stamp<AnalogReference, f64>>> {
        let x: Vec<f64> = match state.latest() {
            Some(row) => row.to_vec(),
            None => vec![0.0; state.size()],
        };
        let amb = self.ambient();
        let bound = &mut self.circuit.abi;
        let mut all_stamps = bound.analog.assemble_dc(&x, amb)?;
        if let Some(err) = piperine_analog_solver::stamp_validation::StampValidation::non_finite_error("devices", &all_stamps) {
            return Err(err);
        }
        self.push_solver_stamps(&mut all_stamps);
        Ok(all_stamps)
    }

    /// The coordinates of an equilibrium solve (ABI §7.1): `STATIC`, with
    /// the homotopy's continuation values as `GMIN` and `SOURCE_SCALE`.
    pub(crate) fn ambient(&self) -> SolveEnvironment {
        SolveEnvironment {
            time: self.time,
            frequency: 0.0,
            is_static: true,
            gmin: self.context.tolerances.gmin + self.gmin_extra,
            source_scale: self.source_scale,
        }
    }

    /// What the solver adds to every circuit: the gmin-stepping shunt, the
    /// user's `gshunt` and the hold clamps.
    fn push_solver_stamps(&self, all_stamps: &mut Vec<Stamp<AnalogReference, f64>>) {
        if self.gmin_extra > 0.0 {
            let g = self.gmin_extra;
            for r in self.circuit.netlist().all_references() {
                if r.variable().is_node() && !r.variable().is_ground() {
                    all_stamps.push(Stamp::Matrix(r.clone(), r.clone(), g));
                }
            }
        }
        let gshunt = self.context.tolerances.gshunt;
        if gshunt > 0.0 {
            for r in self.circuit.netlist().all_references() {
                if r.variable().is_node() && !r.variable().is_ground() {
                    all_stamps.push(Stamp::Matrix(r.clone(), r.clone(), gshunt));
                }
            }
        }
        for clamp in &self.uic_clamps {
            clamp.stamp(all_stamps);
        }
    }
}

/// Solves circuit operating points using Newton iteration and convergence strategies.
pub struct DcSolver<'a> {
    /// The Newton system of the operating point: the circuit, its context and the homotopy scales.
    pub system: DcSystem<'a>,
    /// The Newton iteration that solves the system.
    pub solver: NewtonRaphsonSolver<AnalogReference, f64>,
    /// Convergence tunables for this analysis (MD-04). Defaults on
    /// construction; hosts override before [`solve`](Self::solve).
    pub policy: Policy,
    /// How many plain-Newton attempts the convergence plan drove (1 = no
    /// homotopy). `SolverStats::homotopy_levels` is this minus the first.
    newton_calls: usize,
    /// The first value that was not finite in the attempts of the plan that runs.
    first_non_finite: Option<piperine_analog_solver::error::RunError>,
    /// One-deep checkpoint, taken before each homotopy attempt and
    /// restored on strategy fallthrough: the assembly's term histories and
    /// limit states start clean on the next retry.
    assembly_checkpoint: Option<AssemblySnapshot>,
    /// The convergence plan: its Newton strategy iterates every solve of this driver, and its
    /// homotopies escalate the first equilibrium. Shared so the plan can run with the driver as
    /// its [`HomotopyDriver`].
    plan: std::sync::Arc<ConvergencePlan>,
    /// The homotopy that converged the first equilibrium of a circuit of devices.
    homotopy_strategy: Option<&'static str>,
    /// The host's sink and waiters, for a circuit of devices.
    pub(crate) host: crate::analyses::adapters::HostHooks,
    /// The analysis linkage (`AnalysisDc`, `AnalysisTransient`, `AnalysisAc` or `AnalysisNoise`) the operating
    /// point's digital side carries: the analysis the operating point is for.
    analysis: LinkageKind,
    /// Another point of a sweep follows this one, so the settle commits it holds are kept for it
    /// (§15 S6); otherwise `solve` drops them.
    more_points: bool,
    /// The solve is a point of a DC sweep, so `ANALYSIS_DC_SWEEP` holds beside `ANALYSIS_DC` (§11.1.1).
    sweep_point: bool,
    /// Another point of a sweep came before this one: the discrete side goes on from the state it left (§16.1 rule 2).
    after_point: bool,
    /// The solution of the point before this one, until the first solve starts from it (§16.1 rule 5).
    previous_point: Option<Vec<f64>>,
}

impl<'a> DcSolver<'a> {
    /// Prepares the circuit and Newton system for operating-point analysis.
    pub fn new(circuit: &'a mut CircuitInstance, mut context: AnalysisContext) -> crate::circuit::result::Result<Self> {
        AnalysisContext::initialize_global();
        let bound = &circuit.abi;
        bound.tighten(&mut context.tolerances);
        circuit.setup_all(&context)?;
        let netlist = circuit.netlist();
        let size = netlist.max_index().map(|i| i + 1).unwrap_or(0);

        let nodeset = Self::start_values(circuit, &context);
        let mut system = DcSystem {
            circuit,
            context,
            gmin_extra: 0.0,
            source_scale: 1.0,
            time: 0.0,
            uic_clamps: Vec::new(),
        };

        let solver = match NewtonRaphsonSolver::new(&mut system, size, 1) {
            Ok(solver) => solver,
            Err(error) => return Err(system.circuit.name_error(error)),
        };

        let mut dc = Self {
            system,
            solver,
            policy: Policy::default(),
            newton_calls: 0,
            first_non_finite: None,
            assembly_checkpoint: None,
            plan: std::sync::Arc::new(ConvergencePlan::default()),
            homotopy_strategy: None,
            host: Default::default(),
            analysis: LinkageKind::AnalysisDc,
            more_points: false,
            sweep_point: false,
            after_point: false,
            previous_point: None,
        };
        // every analysis that takes an operating point of its own builds this solver, so the
        // context's nodeset reaches them all (ac, transient, tf, pz, sens, pss)
        dc.apply_initial_conditions(nodeset);
        Ok(dc)
    }

    /// The first Newton iterate of an operating point of `circuit` (Part V §16 step 3): the host's
    /// nodeset, and for each node it names no value of, the node's own `= value` (`Bound::holds`);
    /// a node with neither starts from zero.
    fn start_values(circuit: &CircuitInstance, context: &AnalysisContext) -> Vec<InitialValue<AnalogReference, f64>> {
        let mut start = context.nodeset.clone();
        let bound = &circuit.abi;
        for hold in &bound.holds {
            if !start.iter().any(|given| given.reference == hold.reference) {
                start.push(InitialValue { reference: hold.reference.clone(), value: hold.value });
            }
        }
        start
    }

    /// The operating point of another analysis (`AnalysisAc` or `AnalysisNoise`): the same solve,
    /// its digital side carrying the caller's analysis global instead of `DC` (§11.1.1).
    pub fn under(circuit: &'a mut CircuitInstance, context: AnalysisContext, analysis: LinkageKind) -> crate::circuit::result::Result<Self> {
        let mut dc = Self::new(circuit, context)?;
        dc.analysis = analysis;
        Ok(dc)
    }

    /// Whether another point of a sweep follows this solve (§15 S6): the settle commits this
    /// point's reactions made then land at the next point's first instant instead of being dropped.
    pub fn followed_by_another_point(mut self, more_points: bool) -> Self {
        self.more_points = more_points;
        self
    }

    /// The solve as a point of a DC sweep (§11.1.1): the session net of linkage `ANALYSIS_DC_SWEEP` holds in it beside
    /// that of `ANALYSIS_DC`, so `is_operating_point()` is false here and true at an operating point alone.
    pub fn as_a_sweep_point(mut self) -> Self {
        self.sweep_point = true;
        self
    }

    /// Whether another point of a sweep came before this solve (§16.1 rule 2): the discrete side then does not start
    /// again, and commits only what the host changed since that point, and Newton starts from that point's solution (rule 5).
    pub fn after_another_point(mut self, after_point: bool) -> Self {
        self.after_point = after_point;
        self
    }

    /// Replace the convergence plan: its Newton strategy and homotopies drive every solve.
    pub fn with_plan(mut self, plan: ConvergencePlan) -> Self {
        self.plan = std::sync::Arc::new(plan);
        self
    }

    /// The convergence plan back from a driver that was lent it through [`with_plan`](Self::with_plan):
    /// the transient hands its own plan to the driver of its operating point and takes it back.
    pub(crate) fn into_plan(self) -> ConvergencePlan {
        std::sync::Arc::try_unwrap(self.plan).unwrap_or_else(|_| unreachable!("the plan is shared only while a solve runs"))
    }

    /// Seed the DC Newton initial guess with node-voltage hints (the host
    /// §5.1 `OpConfig.nodeset`). Applied before [`solve`](Self::solve); the
    /// solver still converges to the operating point — this only changes the
    /// starting guess, useful for nonlinear circuits with multiple solutions.
    pub fn apply_initial_conditions(&mut self, ivs: Vec<InitialValue<AnalogReference, f64>>) {
        if !ivs.is_empty() {
            self.solver.push_initial_conditions(ivs);
        }
    }

    /// One equilibrium solve of a circuit of devices: the first runs the
    /// convergence plan (plain Newton, then the homotopies), unless Newton
    /// converges from the previous sweep point (§16.1 rule 5); a later round
    /// re-solves from the last solution with the plan's Newton strategy.
    pub(crate) fn equilibrium(&mut self, first: bool) -> crate::circuit::result::Result<ndarray::Array1<f64>> {
        if first {
            if let Some(solution) = self.from_previous_point() {
                return Ok(solution);
            }
            let plan = std::sync::Arc::clone(&self.plan);
            let trace = self.policy.trace.clone();
            self.first_non_finite = None;
            // A plan that does not converge reports the first value that was not finite, which names its instance and
            // term; with none, its last failure.
            let outcome = plan.solve_traced(self, trace).map_err(|last| self.first_non_finite.take().map_or(last, piperine_analog_solver::error::AnalogError::Run))?;
            self.homotopy_strategy = outcome.strategy;
            return Ok(outcome.solution);
        }
        self.newton_from_latest()
    }

    /// One Newton solve from the newest row of the solver's history, with the plan's Newton strategy.
    fn newton_from_latest(&mut self) -> crate::circuit::result::Result<ndarray::Array1<f64>> {
        let policy = self.policy.clone();
        let tolerances = self.system.context.tolerances.clone();
        self.solver.solve_with_strategy(&mut self.system, self.plan.newton(), &tolerances, &policy)
    }

    /// The solution Newton reaches from that of the sweep point before this one (§16.1 rule 5), where the limits still
    /// hold what that point accepted. `None` when no point came before or Newton does not converge from it: the history
    /// and the devices are then as they were, and the first solve goes on as at a first point.
    fn from_previous_point(&mut self) -> Option<ndarray::Array1<f64>> {
        let previous = ndarray::Array1::from(self.previous_point.take()?);
        let rows = self.solver.state_snapshot();
        let devices = self.system.circuit.abi.analog.snapshot();
        let mut start = rows.clone();
        start.push(&previous.view());
        self.solver.restore_state(start);
        self.system.circuit.abi.analog.continue_from_accepted();
        match self.newton_from_latest() {
            Ok(solution) => Some(solution),
            Err(_) => {
                self.solver.restore_state(rows);
                self.system.circuit.abi.analog.restore(&devices);
                None
            }
        }
    }

    /// The operating point of a circuit of devices, through the protocol
    /// (ABI Annex D): the digital engine leaves the circuit for the run and
    /// comes back after it, whatever the outcome.
    pub fn solve(&mut self) -> crate::circuit::result::Result<DcAnalysisResult> {
        use crate::analyses::adapters::{DigitalSolverAdapter, EquilibriumSide};
        use crate::protocol::{Protocol, ProtocolOptions};
        self.solver.reset_iteration_counter();
        self.newton_calls = 0;
        let more_points = self.more_points;
        let bound = &mut self.system.circuit.abi;
        let spt = bound.digital.plan().resolution.seconds_per_tick;
        let analyses: &[LinkageKind] = if self.sweep_point { &[self.analysis, LinkageKind::AnalysisDcSweep] } else { &[self.analysis] };
        bound.enter_analyses(analyses);
        let mut digital = std::mem::replace(&mut bound.digital, DigitalSolverAdapter::empty_digital(spt)?);
        // Reactions and discrete functions read the continuation values at rest: every
        // instant runs after the last solve of its sequence (ABI §7.1).
        digital.set_continuation(self.system.context.tolerances.gmin, 1.0);
        let changes = std::mem::take(&mut bound.host_changes);
        self.previous_point = bound.sweep_solution.take().filter(|_| self.after_point);
        let after_point = self.after_point;
        let mut side = DigitalSolverAdapter::new(digital, bound, analyses)?;
        if after_point {
            side = side.continuing(changes)?;
        }
        let hooks = self.host.clone();
        let nets = hooks.nets(bound);
        let options = ProtocolOptions { max_rounds: self.system.context.max_rounds, ..ProtocolOptions::new(spt) };
        let mut protocol = Protocol::new(side, EquilibriumSide { dc: self, solution: None }, options);
        if after_point {
            protocol = protocol.continue_sweep();
        }
        let mut protocol = hooks.install(protocol, nets.as_deref().unwrap_or(&[]));
        let ran = nets.and_then(|_| protocol.operating_point());
        if !more_points {
            protocol.end_sweep();
        }
        let (side, analog) = protocol.into_sides();
        let solution = analog.solution;
        let bound = &mut self.system.circuit.abi;
        bound.digital = side.into_digital();
        if ran.is_ok() && more_points {
            bound.sweep_solution = solution.as_ref().map(|solution| solution.to_vec());
        }
        ran.map_err(|error| self.system.circuit.name_error(error))?;
        // A design with no continuous pin runs its instants with no solve.
        let mut values = HashMap::new();
        if let Some(solution) = solution {
            for reference in self.system.circuit.netlist().all_references() {
                if let Some(i) = reference.index() {
                    values.insert(reference.variable().clone(), solution[i]);
                }
            }
        }
        let mut result = DcAnalysisResult::new(values);
        result.stats.newton_iterations = self.solver.total_iterations();
        result.stats.converged = true;
        result.stats.homotopy_strategy = self.homotopy_strategy.map(str::to_string);
        result.stats.homotopy_levels = self.newton_calls.saturating_sub(1);
        result.stats.assembly_time_nanoseconds = self.solver.assembly_time_nanoseconds();
        result.stats.solve_time_nanoseconds = self.solver.solve_time_nanoseconds();
        Ok(result)
    }

}

impl HomotopyDriver for DcSolver<'_> {
    /// One attempt of the plan. One that fails leaves the iterate and the limits as they were before it, so the next
    /// starts from the last solution reached (or from the first guess) and never from where this one ran to.
    fn newton(&mut self) -> crate::circuit::result::Result<ndarray::Array1<f64>> {
        use piperine_analog_solver::error::{AnalogError, RunCode};
        self.newton_calls += 1;
        let rows = self.solver.state_snapshot();
        let devices = self.system.circuit.abi.analog.snapshot();
        self.newton_from_latest().inspect_err(|error| {
            self.solver.restore_state(rows);
            self.system.circuit.abi.analog.restore(&devices);
            if let AnalogError::Run(run) = error
                && self.first_non_finite.is_none()
                && run.code == RunCode::E0507
            {
                self.first_non_finite = Some(run.clone());
            }
        })
    }

    fn set_gmin_extra(&mut self, g: f64) {
        self.system.gmin_extra = g;
    }

    fn set_source_scale(&mut self, s: f64) {
        self.system.source_scale = s;
    }

    fn gmin_floor(&self) -> f64 {
        self.system.context.tolerances.gmin.max(1e-12)
    }

    fn checkpoint_devices(&mut self) {
        let bound = &self.system.circuit.abi;
        self.assembly_checkpoint = Some(bound.analog.snapshot());
    }

    fn restore_devices(&mut self) {
        if let Some(snapshot) = &self.assembly_checkpoint {
            self.system.circuit.abi.analog.restore(snapshot);
        }
    }
}

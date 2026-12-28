//! DC operating point (`.op`): the Newton driver (`DcSystem`/`DcSolver`) over
//! the device assembly, with gmin/source-stepping homotopy escalation, and the
//! operating point of a mixed design through the owner protocol.
use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::device::{AssemblySnapshot, LimitState, SolveEnvironment};
use piperine_analog_solver::netlist::AnalogReference;
use piperine_analog_solver::convergence::HomotopyDriver;
use piperine_analog_solver::tolerances::UnknownTolerances;
use crate::analyses::AnalysisContext;
use crate::analyses::gradient::{ForwardSensitivity, GradientRequest, SolvedEquilibrium};
use crate::analyses::given_start::GivenStart;
use crate::analyses::held_nodes::HeldNodes;
use crate::circuit::instance::CircuitInstance;
use piperine_analog_solver::math::circular_array::CircularArrayBuffer2;
use piperine_analog_solver::math::initial_value::InitialValue;
use piperine_analog_solver::math::linear::{Stamp, StampList};
use piperine_analog_solver::math::newton_raphson::{NewtonRaphsonSolver, NonLinearSystem};
use crate::prelude::DcAnalysisResult;
use crate::protocol::{DeliveredChange, GradientView, InstantMotion, Motion, SlotMotion, StepObserver, StepView, TangentSolve, Tick};

use ndarray::ArrayView1;
use std::cell::RefCell;
use std::collections::HashMap;

// ── driver ───────────────────────────────────────────────────────────────

/// A conductance from a node to ground that an analysis adds to its own operating point: the termination of a port of
/// a scattering run, which is no device of the circuit.
#[derive(Debug, Clone)]
pub(crate) struct PortTermination {
    /// The node the conductance goes from.
    pub(crate) node: AnalogReference,
    /// The conductance in siemens.
    pub(crate) conductance: f64,
}

impl PortTermination {
    /// Adds the conductance to `stamps`.
    fn stamp(&self, stamps: &mut StampList<AnalogReference, f64>) {
        stamps.matrix(&self.node, &self.node, self.conductance);
    }
}

/// What the solves of an operating point depend on from the first: its place in time, and what the pattern of its matrix holds beside
/// the devices.
struct SolveStart {
    /// The `TIME` the devices read.
    time: f64,
    /// Whether the devices read `STATIC` as true.
    is_static: bool,
    /// The nodes held through every solve.
    held: HeldNodes,
    /// The terminations of a scattering run's ports.
    port_terminations: Vec<PortTermination>,
}

/// The host's observer of solved points where an analysis at an instant keeps it, behind a cell. Its own lifetime is
/// not part of the trait, as for the sink (`SinkCell`).
pub(crate) trait PointObserver {
    /// Hands the observer a solved point.
    fn observe(&self, point: &StepView<'_>);
}

impl PointObserver for RefCell<Box<dyn StepObserver + '_>> {
    fn observe(&self, point: &StepView<'_>) {
        self.borrow_mut().step(point);
    }
}

/// The observer of an analysis at an instant as one run's protocol owns it.
struct LentObserver<'p>(&'p dyn PointObserver);

impl StepObserver for LentObserver<'_> {
    fn step(&mut self, step: &StepView<'_>) {
        self.0.observe(step);
    }
}

/// Which analysis globals hold while an analysis runs (§11.1.1): the one rule for an analysis run alone and for one at the
/// last instant of a transient, so that `analysis(kind)` answers the same in both. `is_static()`, and `is_operating_point()`
/// with it, is the solve's own flag, false at a last instant (§16.4 rule 2).
#[derive(Clone, Copy, Debug)]
pub(crate) struct AnalysisGlobals {
    /// The linkage of the analysis: `AnalysisDc`, `AnalysisTransient`, `AnalysisAc` or `AnalysisNoise`.
    analysis: LinkageKind,
    /// The solve is a point of a DC sweep, so `ANALYSIS_DC_SWEEP` holds beside `ANALYSIS_DC`.
    sweep_point: bool,
}

impl AnalysisGlobals {
    /// The globals of the analysis of `analysis`, no point of a sweep.
    pub(crate) fn of(analysis: LinkageKind) -> AnalysisGlobals {
        AnalysisGlobals { analysis, sweep_point: false }
    }

    /// The globals of a point of a DC sweep.
    pub(crate) fn of_a_sweep_point() -> AnalysisGlobals {
        AnalysisGlobals { analysis: LinkageKind::AnalysisDc, sweep_point: true }
    }

    /// The linkages of the globals that hold.
    pub(crate) fn linkages(self) -> Vec<LinkageKind> {
        std::iter::once(self.analysis).chain(self.sweep_point.then_some(LinkageKind::AnalysisDcSweep)).collect()
    }
}

/// The last instant of a transient, where an analysis without time is run (§16.4 rule 2).
#[derive(Clone, Copy)]
pub(crate) struct InstantPoint<'p> {
    /// Its time, seconds: what `now()` reads.
    pub(crate) time: f64,
    /// Its tick, the one the discrete side is at.
    pub(crate) tick: Tick,
    /// The transient's solution there, by unknown index.
    pub(crate) solution: &'p [f64],
    /// The analysis globals that hold in the analysis run there.
    pub(crate) globals: AnalysisGlobals,
}

impl InstantPoint<'_> {
    /// The solution as the solved point a small-signal analysis of `circuit` is linearized around.
    pub(crate) fn solved(&self, circuit: &CircuitInstance) -> DcAnalysisResult {
        let references = circuit.netlist().all_references().into_iter();
        let value = |reference: &AnalogReference| Some((reference.variable().clone(), *self.solution.get(reference.index()?)?));
        DcAnalysisResult::new(references.filter_map(value).collect())
    }
}

/// Non-linear system representation for DC analysis.
///
/// This structure implements the [`NonLinearSystem`] trait to enable Newton-Raphson
/// iteration for DC operating point calculation. It manages circuit state updates,
/// convergence checking, damping, and Safe Operating Area (SOA) violation detection.
pub struct DcSystem<'a> {
    pub circuit: &'a mut CircuitInstance,
    pub context: AnalysisContext,
    /// Extra node-to-ground conductance for **gmin stepping** (SPICE homotopy):
    /// 0 in normal operation, ramped large → 0 by `gmin_stepping`
    /// so each intermediate problem is diagonally dominant. Owned here, not in
    /// the shared immutable `Context`.
    pub gmin_extra: f64,
    /// Forced-source scale for **source stepping** (SPICE homotopy): 1.0 in
    /// normal operation, ramped 0 → 1 by `source_stepping`.
    /// Read by the devices as the `SOURCE_SCALE` ambient input.
    pub source_scale: f64,
    /// The nodes held at their initial value: those of the circuit in the operating point of a transient, none in any other
    /// analysis (§16, H1 and H3).
    pub held: HeldNodes,
    /// The start values given for the nodes, which the first solve settles the circuit around (§16 step 3).
    pub(crate) start: GivenStart,
    /// The terminations of a scattering run's ports; empty for every other analysis.
    pub(crate) port_terminations: Vec<PortTermination>,
    /// The `TIME` ambient input of the solve: 0 for a DC analysis, the start time for the
    /// operating point of a transient that starts later, the instant for one at a transient's last instant.
    pub time: f64,
    /// Whether the devices read `STATIC` as true: in every operating point but one at a transient's last instant,
    /// which is an equilibrium for the solver alone (§16.4).
    pub(crate) is_static: bool,
}

impl<'a> NonLinearSystem<AnalogReference, f64> for DcSystem<'a> {
    /// Assembles the system matrix and RHS vector for DC analysis from the
    /// device assembly. Called by the Newton-Raphson solver at each iteration.
    fn assemble(
        &mut self,
        state: &CircularArrayBuffer2<f64>,
    ) -> crate::circuit::result::Result<Vec<Stamp<AnalogReference, f64>>> {
        let mut stamps = StampList::default();
        self.assemble_device(state, &mut stamps)?;
        Ok(stamps.into_vec())
    }

    fn assemble_into(&mut self, state: &CircularArrayBuffer2<f64>, out: &mut StampList<AnalogReference, f64>) -> crate::circuit::result::Result<()> {
        self.assemble_device(state, out)
    }

    /// The positions the devices declare and those of what the solver adds: no device is called before the discrete side
    /// starts, which gives the discrete pins its functions write (the values params alone give among them).
    fn positions(&mut self, _state: &CircularArrayBuffer2<f64>) -> crate::circuit::result::Result<Vec<(AnalogReference, AnalogReference)>> {
        let mut positions = self.circuit.abi.analog.plan().pattern();
        let mut added = StampList::default();
        self.push_solver_stamps(&mut added);
        positions.extend(added.into_vec().into_iter().filter_map(|stamp| match stamp {
            Stamp::Matrix(row, column, _) => Some((row, column)),
            Stamp::RightHandSide(..) => None,
        }));
        positions.extend(self.start.positions());
        Ok(positions)
    }

    fn netlist(&self) -> &piperine_analog_solver::netlist::AnalogNetlist {
        self.circuit.netlist()
    }

    fn defined_unknowns(&self) -> std::sync::Arc<std::collections::BTreeSet<usize>> {
        self.circuit.abi.analog.plan().outputs()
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
    /// Fills `out` with the stamps of an equilibrium solve of a circuit of devices (ABI Annex D):
    /// the assembly's `FLOW`/`DELAY` rows at the iterate, with the homotopy's
    /// continuation values as the `GMIN` and `SOURCE_SCALE` ambient inputs,
    /// then the solver's own shunts and the held nodes. There is no stamp
    /// cache: a function whose reads did not change is not called (F3).
    fn assemble_device(
        &mut self,
        state: &CircularArrayBuffer2<f64>,
        out: &mut StampList<AnalogReference, f64>,
    ) -> crate::circuit::result::Result<()> {
        let x: Vec<f64> = match state.latest() {
            Some(row) => row.to_vec(),
            None => vec![0.0; state.size()],
        };
        let amb = self.ambient();
        let bound = &mut self.circuit.abi;
        bound.analog.assemble_dc_into(&x, amb, out)?;
        if !out.all_finite()
            && let Some(err) = piperine_analog_solver::stamp_validation::StampValidation::non_finite_error("devices", &out.to_vec())
        {
            return Err(err);
        }
        self.push_solver_stamps(out);
        Ok(())
    }

    /// The coordinates of an equilibrium solve (ABI §7.1): `STATIC` but at a transient's last instant, with
    /// the homotopy's continuation values as `GMIN` and `SOURCE_SCALE`.
    pub(crate) fn ambient(&self) -> SolveEnvironment {
        SolveEnvironment {
            time: self.time,
            frequency: 0.0,
            is_static: self.is_static,
            equilibrium: true,
            gmin: self.context.tolerances.gmin + self.gmin_extra,
            source_scale: self.source_scale,
        }
    }

    /// What the solver adds to every circuit: the gmin-stepping shunt, the
    /// user's `gshunt`, the start values while they are held, the held nodes and the port terminations.
    fn push_solver_stamps(&mut self, all_stamps: &mut StampList<AnalogReference, f64>) {
        if self.gmin_extra > 0.0 {
            let g = self.gmin_extra;
            for r in self.circuit.netlist().all_references() {
                if r.variable().is_node() && !r.variable().is_ground() {
                    all_stamps.matrix(r, r, g);
                }
            }
        }
        let gshunt = self.context.tolerances.gshunt;
        if gshunt > 0.0 {
            for r in self.circuit.netlist().all_references() {
                if r.variable().is_node() && !r.variable().is_ground() {
                    all_stamps.matrix(r, r, gshunt);
                }
            }
        }
        for termination in &self.port_terminations {
            termination.stamp(all_stamps);
        }
        self.start.stamp(all_stamps);
        // last: a hold takes the whole row of its node, whatever else was put in it
        self.held.hold(all_stamps);
    }
}

/// Solves circuit operating points using Newton iteration and convergence strategies.
pub struct DcSolver<'a> {
    /// The Newton system of the operating point: the circuit, its context and the homotopy scales.
    pub system: DcSystem<'a>,
    /// The Newton iteration that solves the system.
    pub solver: NewtonRaphsonSolver<AnalogReference, f64>,
    /// The tolerances of the analysis by unknown, made once.
    unknown_tolerances: UnknownTolerances,
    /// How many plain-Newton attempts the operating point drove (1 = no
    /// homotopy). `SolverStats::homotopy_levels` is this minus the first.
    newton_calls: usize,
    /// The first value that was not finite in the attempts of the escalation that runs.
    first_non_finite: Option<piperine_analog_solver::error::RunError>,
    /// One-deep checkpoint, taken before each homotopy attempt and
    /// restored on strategy fallthrough: the assembly's term histories and
    /// limit states start clean on the next retry.
    assembly_checkpoint: Option<AssemblySnapshot>,
    /// The homotopy that converged the first equilibrium of a circuit of devices.
    homotopy_strategy: Option<&'static str>,
    /// The host's sink, for a circuit of devices.
    pub(crate) host: crate::analyses::adapters::HostHooks<'a>,
    /// The analysis globals the operating point's digital side carries: those of the analysis it is for.
    globals: AnalysisGlobals,
    /// Another point of a sweep follows this one, so the settle commits it holds are kept for it
    /// (§15 S6); otherwise `solve` drops them.
    more_points: bool,
    /// Another point of a sweep came before this one: the discrete side goes on from the state it left (§16.1 rule 2).
    after_point: bool,
    /// The solution of the point before this one, until the first solve starts from it (§16.1 rule 5).
    previous_point: Option<Vec<f64>>,
    /// Whether the model wrote `finish` in the last solve, which ends a sweep at its point (§19 rule 5).
    finished: bool,
    /// The tick of the transient's last instant the operating point is solved at, and who sees it solved; `None` for
    /// one that starts from initial values or follows a sweep point.
    instant: Option<(Tick, &'a dyn PointObserver)>,
    /// The derivatives carried beside the solution; `None` in an operating point asked for none.
    gradients: Option<ForwardSensitivity>,
    /// The derivatives of the point solved last.
    solved_gradients: Option<GradientView>,
}

impl<'a> DcSolver<'a> {
    /// Prepares the circuit and Newton system for operating-point analysis.
    pub fn new(circuit: &'a mut CircuitInstance, context: AnalysisContext) -> crate::circuit::result::Result<Self> {
        Self::holding(circuit, context, HeldNodes::default())
    }

    /// [`Self::new`] with the nodes of `held` held through every solve: the operating point of a transient (§16, H1).
    pub(crate) fn holding(circuit: &'a mut CircuitInstance, context: AnalysisContext, held: HeldNodes) -> crate::circuit::result::Result<Self> {
        Self::starting(circuit, context, SolveStart { time: 0.0, is_static: true, held, port_terminations: Vec::new() })
    }

    /// As [`new`](Self::new), with the conductances `port_terminations` in every solve. They are given here and not
    /// set later because the pattern of the matrix is read from the system as it is built.
    pub(crate) fn terminated(
        circuit: &'a mut CircuitInstance,
        context: AnalysisContext,
        port_terminations: Vec<PortTermination>,
    ) -> crate::circuit::result::Result<Self> {
        Self::starting(circuit, context, SolveStart { time: 0.0, is_static: true, held: HeldNodes::default(), port_terminations })
    }

    /// The operating point at `point`, the last instant of a transient (§16.4 rule 2): one more instant there. The
    /// discrete side goes on from the state it holds and commits only what the host changed since, `now()` is the
    /// instant, the devices and the reactions read `STATIC` as false, and Newton starts from the transient's solution, or
    /// from that of the sweep point before; when it fails from the latter it starts from the transient's, and the
    /// homotopies come last, as in any operating point. `observer` receives the point once it is
    /// solved. The digital engine of `circuit` must be the transient's own, its state set aside.
    pub(crate) fn at_instant(
        circuit: &'a mut CircuitInstance,
        context: AnalysisContext,
        point: InstantPoint<'_>,
        observer: &'a dyn PointObserver,
    ) -> crate::circuit::result::Result<Self> {
        let start = SolveStart { time: point.time, is_static: false, held: HeldNodes::default(), port_terminations: Vec::new() };
        let mut dc = Self::starting(circuit, context, start)?;
        let references = dc.system.circuit.netlist().all_references().into_iter();
        let value = |reference: &AnalogReference| Some(InitialValue { reference: reference.clone(), value: *point.solution.get(reference.index()?)? });
        let start = references.filter_map(value).collect();
        dc.apply_initial_conditions(start);
        dc.system.start = GivenStart::default();
        dc.globals = point.globals;
        dc.after_point = true;
        dc.instant = Some((point.tick, observer));
        Ok(dc)
    }

    /// The driver of an operating point whose first solve reads what `start` says.
    fn starting(circuit: &'a mut CircuitInstance, mut context: AnalysisContext, start: SolveStart) -> crate::circuit::result::Result<Self> {
        let SolveStart { time, is_static, held, port_terminations } = start;
        AnalysisContext::initialize_global();
        let bound = &circuit.abi;
        bound.tighten(&mut context.tolerances);
        circuit.setup_all(&context)?;
        let netlist = circuit.netlist();
        let size = netlist.max_index().map(|i| i + 1).unwrap_or(0);

        let start_values = Self::start_values(circuit, &context);
        let start = GivenStart::new(&start_values, &held.rows());
        let unknown_tolerances = context.tolerances.of_unknowns(netlist);
        let mut system = DcSystem {
            circuit,
            context,
            gmin_extra: 0.0,
            source_scale: 1.0,
            time,
            is_static,
            held,
            start,
            port_terminations,
        };

        let solver = match NewtonRaphsonSolver::new(&mut system, size, 1) {
            Ok(solver) => solver,
            Err(error) => return Err(system.circuit.name_error(error)),
        };

        let mut dc = Self {
            system,
            solver,
            unknown_tolerances,
            newton_calls: 0,
            first_non_finite: None,
            assembly_checkpoint: None,
            homotopy_strategy: None,
            host: Default::default(),
            globals: AnalysisGlobals::of(LinkageKind::AnalysisDc),
            more_points: false,
            finished: false,
            after_point: false,
            previous_point: None,
            instant: None,
            gradients: None,
            solved_gradients: None,
        };
        // every analysis that takes an operating point of its own builds this solver, so the
        // context's nodeset reaches them all (ac, transient, tf, pz, sens, pss)
        dc.apply_initial_conditions(start_values);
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
        dc.globals = AnalysisGlobals::of(analysis);
        Ok(dc)
    }

    /// This solve with its digital side carrying `analysis`, as [`under`](Self::under) does, for a solver built another way.
    pub(crate) fn linked_as(mut self, analysis: LinkageKind) -> Self {
        self.globals = AnalysisGlobals::of(analysis);
        self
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
        self.globals = AnalysisGlobals::of_a_sweep_point();
        self
    }

    /// Whether another point of a sweep came before this solve (§16.1 rule 2): the discrete side then does not start
    /// again, and commits only what the host changed since that point, and Newton starts from that point's solution (rule 5).
    pub fn after_another_point(mut self, after_point: bool) -> Self {
        self.after_point = after_point;
        self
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
    /// escalation ([`HomotopyDriver::operating_point`]), unless Newton
    /// converges from the previous sweep point (§16.1 rule 5); a later round
    /// re-solves from the last solution with plain Newton.
    pub(crate) fn equilibrium(&mut self, first: bool) -> crate::circuit::result::Result<ndarray::Array1<f64>> {
        if first {
            if let Some(solution) = self.from_previous_point() {
                return Ok(solution);
            }
            self.settle_around_given_start();
            let trace = self.system.context.policy.trace.clone();
            self.first_non_finite = None;
            // an escalation that does not converge reports the first value that was not finite, which names its instance and term; with
            // none, its last failure
            let outcome = self.operating_point(&trace).map_err(|last| {
                let reported = self.first_non_finite.take().map_or(last, piperine_analog_solver::error::AnalogError::Run);
                self.system.held.named(reported)
            })?;
            self.homotopy_strategy = outcome.homotopy;
            return Ok(outcome.solution);
        }
        self.newton_from_latest()
    }

    /// Solves the circuit with its given start values held, and leaves the solution and the values the limits took there as
    /// what the solve of the circuit itself starts from (§16 step 3). A junction starts from its seed whatever the potential
    /// of its nodes (§18 rule 1), so a start value given as a first iterate alone would reach no device behind a `limit`.
    /// With no value given, or when Newton does not converge around them, nothing moves.
    fn settle_around_given_start(&mut self) {
        if self.system.start.is_empty() {
            return;
        }
        let rows = self.solver.state_snapshot();
        let devices = self.system.circuit.abi.analog.snapshot();
        self.system.start.hold(true);
        let settled = self.newton_from_latest();
        self.system.start.hold(false);
        if settled.is_err() {
            self.solver.restore_state(rows);
            self.system.circuit.abi.analog.restore(&devices);
        }
    }

    /// One Newton solve from the newest row of the solver's history.
    fn newton_from_latest(&mut self) -> crate::circuit::result::Result<ndarray::Array1<f64>> {
        self.system.context.refuse_cancelled(self.system.time)?;
        let policy = self.system.context.policy.clone();
        let solved = self.solver.solve_to_tolerances(&mut self.system, &self.unknown_tolerances, &policy);
        solved.map_err(|error| self.system.held.named(error))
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

    /// Carries the derivatives `request` names through the solve, read after it with [`gradients`](Self::gradients); a point of
    /// a sweep takes the request with its own values.
    pub fn with_gradients(mut self, request: GradientRequest) -> crate::circuit::result::Result<Self> {
        let absolute = self.system.context.tolerances.absolute(self.system.circuit.netlist());
        self.system.circuit.abi.analog.set_unknown_tolerances(absolute);
        // an equilibrium locates no crossing, so it has no time tolerance to give one
        self.gradients = Some(ForwardSensitivity::new(request, self.system.circuit, self.system.context.tolerances.gshunt, 0.0)?);
        Ok(self)
    }

    /// What the solve carries of the derivatives.
    pub fn sensitivity(&self) -> Option<&ForwardSensitivity> {
        self.gradients.as_ref()
    }

    /// What the derivatives of the equilibrium just solved, `solution`, are taken over.
    pub(crate) fn solved_equilibrium(&mut self, solution: &ndarray::Array1<f64>) -> SolvedEquilibrium {
        let mut added = StampList::default();
        self.system.push_solver_stamps(&mut added);
        SolvedEquilibrium { solution: solution.to_vec(), ambient: self.system.ambient(), added: added.into_vec(), held: self.system.held.rows() }
    }

    /// Keeps the equilibrium just solved for its derivatives, when the solve carries some.
    pub(crate) fn keep_equilibrium(&mut self, solution: &ndarray::Array1<f64>) {
        if self.gradients.is_none() {
            return;
        }
        let solved = self.solved_equilibrium(solution);
        if let Some(gradients) = &mut self.gradients {
            gradients.solved_equilibrium(solved);
        }
    }

    /// Differentiates the equilibrium kept last (`AnalogSide::differentiate`).
    pub(crate) fn differentiate(&mut self, solve: TangentSolve, due: Option<&[Motion]>) -> crate::circuit::result::Result<InstantMotion> {
        match &mut self.gradients {
            Some(gradients) => gradients.differentiate(solve, due, &mut self.system.circuit.abi.analog),
            None => Ok(InstantMotion::default()),
        }
    }

    /// Takes how the discrete values move (`AnalogSide::take_motions`).
    pub(crate) fn take_motions(&mut self, changed: &[DeliveredChange], motions: &[Vec<SlotMotion>]) -> crate::circuit::result::Result<()> {
        self.gradients.as_mut().map_or(Ok(()), |gradients| gradients.take_slots(changed, motions))
    }

    /// The derivatives of the solved point; `None` when none was asked.
    pub fn gradients(&self) -> Option<&GradientView> {
        self.solved_gradients.as_ref()
    }

    /// Whether the model wrote `finish` in the last solve.
    pub(crate) fn has_finished(&self) -> bool {
        self.finished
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
        let analyses = self.globals.linkages();
        bound.enter_analyses(&analyses);
        let mut digital = std::mem::replace(&mut bound.digital, DigitalSolverAdapter::empty_digital(spt)?);
        if self.gradients.is_none() {
            digital.drop_tangents();
        }
        // Reactions and discrete functions read the continuation values at rest: every
        // instant runs after the last solve of its sequence (ABI §7.1).
        digital.set_continuation(self.system.context.tolerances.gmin, 1.0);
        let changes = std::mem::take(&mut bound.host_changes);
        self.previous_point = bound.sweep_solution.take().filter(|_| self.after_point);
        let after_point = self.after_point;
        let (time, instant) = (self.system.time, self.instant);
        let mut side = DigitalSolverAdapter::new(digital, bound, &analyses)?;
        if after_point {
            side = side.continuing(bound, changes)?;
        }
        let reasons = bound.sweep_reasons.take().filter(|_| after_point);
        if let Err(refused) = self.carry_gradients(&mut side, reasons) {
            self.system.circuit.abi.digital = side.into_digital();
            return Err(refused);
        }
        let run_gradients = self.gradients.as_ref().map(ForwardSensitivity::run_gradients);
        let hooks = self.host.clone();
        let options = ProtocolOptions { max_rounds: self.system.context.max_rounds, ..ProtocolOptions::new(spt) };
        let mut protocol = Protocol::new(side, EquilibriumSide { dc: self, solution: None }, options).with_gradients(run_gradients);
        if after_point {
            protocol = protocol.continue_sweep();
        }
        if let Some((tick, observer)) = instant {
            protocol.resume_at_tick(time, tick, Vec::new());
            protocol = protocol.with_step_observer(Box::new(LentObserver(observer)));
        }
        let mut protocol = hooks.install(protocol);
        let ran = protocol.operating_point();
        if instant.is_some() && ran.is_ok() {
            protocol.observe_step(time);
        }
        let finished = protocol.has_finished();
        let solved_gradients = protocol.gradients().filter(|_| ran.is_ok()).cloned();
        if !more_points {
            protocol.end_sweep();
        }
        let (side, analog) = protocol.into_sides();
        let solution = analog.solution;
        self.finished = finished;
        self.solved_gradients = solved_gradients;
        self.hand_back(side, solution.as_ref(), ran.is_ok() && more_points);
        let ended = ran.map_err(|error| self.system.circuit.name_error(error))?;
        // A design with no continuous pin runs its instants with no solve.
        Ok(self.point_result(solution.as_ref(), &ended))
    }

    /// Gives the circuit back its discrete side after a point; where the sweep `continues`, keeps the reasons of its
    /// gradients and the point's `solution` for the next one.
    fn hand_back(&mut self, side: crate::analyses::adapters::DigitalSolverAdapter, solution: Option<&ndarray::Array1<f64>>, continues: bool) {
        let bound = &mut self.system.circuit.abi;
        bound.digital = match self.gradients.as_ref().filter(|_| continues) {
            Some(gradients) => {
                bound.sweep_reasons = Some(gradients.reasons().clone());
                side.into_digital_between_points()
            }
            None => side.into_digital(),
        };
        if continues {
            bound.sweep_solution = solution.map(|solution| solution.to_vec());
        }
    }

    /// The result of the solved point: the value of each unknown of `solution`, and how the solve went.
    fn point_result(&self, solution: Option<&ndarray::Array1<f64>>, ended: &crate::protocol::Ended) -> DcAnalysisResult {
        let mut values = HashMap::new();
        if let Some(solution) = solution {
            for reference in self.system.circuit.netlist().all_references() {
                if let Some(i) = reference.index() {
                    values.insert(reference.variable().clone(), solution[i]);
                }
            }
        }
        let mut result = DcAnalysisResult::new(values).ended_by_finish(matches!(ended, crate::protocol::Ended::Finish(_)));
        result.stats.newton_iterations = self.solver.total_iterations();
        result.stats.converged = true;
        result.stats.homotopy_strategy = self.homotopy_strategy.map(str::to_string);
        result.stats.homotopy_levels = self.newton_calls.saturating_sub(1);
        result.stats.assembly_time_nanoseconds = self.solver.assembly_time_nanoseconds();
        result.stats.solve_time_nanoseconds = self.solver.solve_time_nanoseconds();
        result
    }

    /// Takes the gradients of the sweep into `side`, the discrete side of the point, under the reasons the point
    /// before it left.
    fn carry_gradients(&mut self, side: &mut crate::analyses::adapters::DigitalSolverAdapter, reasons: Option<crate::protocol::MissingReasons>) -> crate::circuit::result::Result<()> {
        let Some(gradients) = self.gradients.take() else { return Ok(()) };
        let later_point = reasons.is_some();
        let gradients = gradients.with_reasons(reasons.unwrap_or_default());
        let carried = side.carry_gradients(&self.system.circuit.abi.names, gradients.request(), gradients.reasons(), later_point);
        self.gradients = Some(gradients);
        carried
    }

}

impl HomotopyDriver for DcSolver<'_> {
    /// One attempt of the escalation. One that fails leaves the iterate and the limits as they were before it, so the next starts from the
    /// last solution reached, or from the first guess, and never from where this one ran to.
    fn newton(&mut self) -> crate::circuit::result::Result<ndarray::Array1<f64>> {
        use piperine_analog_solver::error::{AnalogError, RunCode};
        self.system.context.refuse_cancelled(self.system.time)?;
        self.newton_calls += 1;
        let rows = self.solver.state_snapshot();
        let devices = self.system.circuit.abi.analog.snapshot();
        let policy = self.system.context.policy.clone();
        self.solver.solve_to_tolerances(
            &mut self.system,
            &self.unknown_tolerances,
            &policy,
        )
        .inspect_err(|error| {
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

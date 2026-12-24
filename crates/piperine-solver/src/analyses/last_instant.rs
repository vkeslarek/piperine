//! The analyses at the last instant of a transient (§16.4 rule 2): an operating point, a DC sweep, an AC sweep or a
//! noise run taken from the state the transient reached, which is put back after them.
//!
//! The analysis runs on the run's own circuit and engine, whose state is set aside first (`RunAside`) and put back
//! whatever the analysis came to: a result, a failure or a cancel. What it does not set aside it never touches: the
//! kept steps, the step controller, the Newton rows and the plan of the run live in its parts, and an analysis builds
//! solvers of its own.

use std::cell::RefCell;

use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::device::AnalysisMark;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::tolerances::Policy;
use piperine_digital_solver::engine::aside::EngineAside;
use piperine_digital_solver::engine::EngineDigital;
use piperine_digital_solver::net::DigitalNetId;

use crate::analyses::AnalysisContext;
use crate::analyses::ac::{AcSolver, AcSweepAnalysisOptions};
use crate::analyses::adapters::{DigitalSolverAdapter, HostHooks, SinkCell};
use crate::analyses::dc::{AnalysisGlobals, DcSolver, InstantPoint, PointObserver};
use crate::analyses::noise::{NoiseAnalysisOptions, NoiseSolver};
use crate::analyses::transient::{HostHands, LiveInstant, LiveTransient, RunParts};
use crate::circuit::bind::{BindBound, ParamValue, Recipe};
use crate::circuit::instance::{CircuitInstance, ParamWrite};
use crate::circuit::result::{AcAnalysisResult, DcAnalysisResult, FlowTerm, NoiseAnalysisResult, Result};

/// An analysis at the last instant of a transient.
pub enum InstantAnalysis {
    /// One more instant at the same time, solved as an equilibrium.
    OperatingPoint,
    /// A sweep of a param from the instant's discrete state.
    Dc {
        /// The path of the instance.
        path: String,
        /// The param swept.
        param: String,
        /// Its values, in order.
        points: Vec<f64>,
    },
    /// A sweep whose every point writes several params, or one whose value is no plain real: what the host gives when
    /// the param swept is an `Option`, or when the params of other instances are computed from it.
    Sweep {
        /// What each point writes, in order.
        points: Vec<Vec<ParamWrite>>,
    },
    /// A small-signal sweep around the instant's solution.
    Ac(AcSweepAnalysisOptions),
    /// An `Ac` sweep whose steps also give the phasor of each flow term asked for (`AcAnalysisStep::term_phasor`): the
    /// current of a branch with no potential contribution is no unknown of the circuit.
    AcWithTerms {
        /// The sweep.
        options: AcSweepAnalysisOptions,
        /// The terms whose phasors the steps give.
        terms: Vec<FlowTerm>,
    },
    /// A noise run around the instant's solution.
    Noise(NoiseAnalysisOptions),
}

impl InstantAnalysis {
    /// The analysis globals the model reads as true during the analysis (§11.1.1): those of the analysis run alone.
    fn globals(&self) -> AnalysisGlobals {
        match self {
            InstantAnalysis::OperatingPoint => AnalysisGlobals::of(LinkageKind::AnalysisDc),
            InstantAnalysis::Dc { .. } | InstantAnalysis::Sweep { .. } => AnalysisGlobals::of_a_sweep_point(),
            InstantAnalysis::Ac(_) | InstantAnalysis::AcWithTerms { .. } => AnalysisGlobals::of(LinkageKind::AnalysisAc),
            InstantAnalysis::Noise(_) => AnalysisGlobals::of(LinkageKind::AnalysisNoise),
        }
    }

    /// Whether the analysis writes params of the circuit.
    fn writes_params(&self) -> bool {
        matches!(self, InstantAnalysis::Dc { .. } | InstantAnalysis::Sweep { .. })
    }

    /// Whether the analysis runs an instant, in which reactions run. A small-signal sweep has none (§16.2).
    fn runs_an_instant(&self) -> bool {
        !matches!(self, InstantAnalysis::Ac(_) | InstantAnalysis::AcWithTerms { .. } | InstantAnalysis::Noise(_))
    }
}

/// What an analysis at the last instant gives, by its kind.
pub enum InstantResult {
    /// The solution of the operating point.
    OperatingPoint(DcAnalysisResult),
    /// The solution at each point of the sweep, up to the one the model wrote `finish` at (§19 rule 5).
    Dc(Vec<DcAnalysisResult>),
    /// The sweep over frequency.
    Ac(AcAnalysisResult),
    /// The noise over frequency.
    Noise(NoiseAnalysisResult),
}

impl LiveTransient {
    /// Runs `analysis` at the last instant of the run and puts the run back as it was, whether or not it succeeds.
    ///
    /// The observer of `hands` receives each solved point of an operating point or a sweep, in order, with the nets,
    /// the operating-point variables and the flows as they stand there: nothing of them is left once the call returns.
    /// Around the points of `Ac` and `Noise`, which solve none, they are those of [`view`](LiveTransient::view).
    ///
    /// A net the host forces and a node it holds stay so in the analysis.
    ///
    /// Refused, with nothing changed: a run that has not begun, and one that failed; one paused inside an instant, or with a commit of the
    /// host's still due at it; an operating point or a sweep of a circuit with an `IRREVERSIBLE` reaction, which cannot
    /// be undone; a sweep that writes a structural param, or needs an instance in another shape.
    pub fn analyze(&mut self, analysis: &InstantAnalysis, hands: HostHands<'_>) -> Result<InstantResult> {
        self.refuse_failed()?;
        self.refuse_analysis(analysis)?;
        let at = self.at();
        let solution = self.last_solution()?;
        let mut aside = RunAside::take(self, analysis)?;
        let ran = aside.prepare(self, analysis.globals()).and_then(|()| {
            aside.exchange_engines(self);
            let ran = self.run_at_instant(analysis, at, &solution, hands);
            aside.exchange_engines(self);
            ran
        });
        aside.put_back(self);
        ran
    }

    /// The refusal of an analysis at an instant, for `reason`.
    fn refused_analysis(reason: String) -> AnalogError {
        AnalogError::simple(SolverDomain::Transient, format!("no analysis is run at this instant of the transient: {reason}"))
    }

    /// Refuses `analysis` where the run cannot take it, or could not be put back after it.
    fn refuse_analysis(&self, analysis: &InstantAnalysis) -> Result<()> {
        let Some(parts) = &self.parts else {
            return Err(LiveTransient::refused_analysis("the run has not begun".to_string()));
        };
        if !self.is_instant_over() {
            return Err(LiveTransient::refused_analysis("the instant is not over, the run is paused inside it or a commit is still due at it".to_string()));
        }
        match parts.digital.engine().irreversible_instance().filter(|_| analysis.runs_an_instant()) {
            Some(path) => Err(LiveTransient::refused_analysis(format!("`{path}` has an IRREVERSIBLE reaction, and what it does there could not be undone"))),
            None => Ok(()),
        }
    }

    /// The solution of the run at its last instant, by unknown index.
    fn last_solution(&self) -> Result<Vec<f64>> {
        let size = self.circuit.netlist().max_index().map_or(0, |index| index + 1);
        let view = self.view();
        let solution: Option<Vec<f64>> = (0..size).map(|index| view.unknown(index)).collect();
        solution.ok_or_else(|| LiveTransient::refused_analysis("the run holds no solution there".to_string()))
    }

    /// Runs `analysis` at the instant `at`, whose solution is `solution`, on the circuit with the run's engine in it.
    fn run_at_instant(&mut self, analysis: &InstantAnalysis, at: LiveInstant, solution: &[f64], hands: HostHands<'_>) -> Result<InstantResult> {
        let HostHands { sink, observer } = hands;
        let (sink, observer) = (RefCell::new(sink), RefCell::new(observer));
        // the flag that pauses the run cancels the analysis
        let cancel = self.options.cancel.clone().or_else(|| self.context.cancel.clone());
        let context = AnalysisContext { cancel, ..self.context.clone() };
        let mut run = InstantRun {
            circuit: &mut self.circuit,
            context: &context,
            policy: &self.policy,
            point: InstantPoint { time: at.time, tick: at.tick, solution, globals: analysis.globals() },
            sink: &sink,
            observer: &observer,
        };
        match analysis {
            InstantAnalysis::OperatingPoint => run.operating_point(false).map(|(solved, _)| InstantResult::OperatingPoint(solved)),
            InstantAnalysis::Dc { path, param, points } => {
                let write = |value: &f64| vec![ParamWrite { path: path.clone(), param: param.clone(), value: ParamValue::Real(*value) }];
                let points: Vec<Vec<ParamWrite>> = points.iter().map(write).collect();
                run.sweep(&points).map(InstantResult::Dc)
            }
            InstantAnalysis::Sweep { points } => run.sweep(points).map(InstantResult::Dc),
            InstantAnalysis::Ac(options) => run.small_signal(options, &[]).map(InstantResult::Ac),
            InstantAnalysis::AcWithTerms { options, terms } => run.small_signal(options, terms).map(InstantResult::Ac),
            InstantAnalysis::Noise(options) => run.noise(options).map(InstantResult::Noise),
        }
    }
}

/// One analysis at an instant: the circuit it runs on, with the run's engine in it, and what it runs with.
struct InstantRun<'r> {
    /// The circuit of the run.
    circuit: &'r mut CircuitInstance,
    /// The run's configuration.
    context: &'r AnalysisContext,
    /// The run's convergence tunables.
    policy: &'r Policy,
    /// The instant.
    point: InstantPoint<'r>,
    /// The host's sink.
    sink: &'r dyn SinkCell,
    /// The host's observer of solved points.
    observer: &'r dyn PointObserver,
}

impl InstantRun<'_> {
    /// One more instant, solved from the transient's solution, or from the point before when a sweep has one (§16.1
    /// rule 5). `more_points` says another point of a sweep follows, so
    /// the settle commits this one holds land at it (§15 S6). The flag is whether the model wrote `finish` there.
    fn operating_point(&mut self, more_points: bool) -> Result<(DcAnalysisResult, bool)> {
        let mut dc = DcSolver::at_instant(self.circuit, self.context.clone(), self.point, self.observer)?.followed_by_another_point(more_points);
        dc.policy = self.policy.clone();
        dc.host = HostHooks { sink: Some(self.sink), ..HostHooks::default() };
        let solved = dc.solve()?;
        Ok((solved, dc.has_finished()))
    }

    /// A small-signal sweep around the transient's solution, at the instant (§16.2 rule 3).
    fn small_signal(&mut self, options: &AcSweepAnalysisOptions, terms: &[FlowTerm]) -> Result<AcAnalysisResult> {
        let solved = self.point.solved(self.circuit);
        let mut ac = AcSolver::at_point(self.circuit, self.context.clone(), solved, self.point.time)?;
        ac.policy = self.policy.clone();
        ac.with_terms(terms.to_vec()).solve_sweep(options.clone())
    }

    /// The noise around the transient's solution, at the instant.
    fn noise(&mut self, options: &NoiseAnalysisOptions) -> Result<NoiseAnalysisResult> {
        let solved = self.point.solved(self.circuit);
        NoiseSolver::at_point(self.circuit, options.clone(), self.context.clone(), solved, self.point.time)?.solve()
    }

    /// The points of a sweep, each on the discrete state the one before left (§16.1 rule 2), the first on the
    /// transient's. A `finish` ends the sweep at its point (§19 rule 5).
    fn sweep(&mut self, points: &[Vec<ParamWrite>]) -> Result<Vec<DcAnalysisResult>> {
        let mut results = Vec::with_capacity(points.len());
        for (index, writes) in points.iter().enumerate() {
            self.write(writes)?;
            let (solved, finished) = self.operating_point(index + 1 < points.len())?;
            results.push(solved);
            if finished {
                break;
            }
        }
        Ok(results)
    }

    /// Makes the writes of the next point as one: each `where` is judged once, over the final values (§23.1 rule 6). One the
    /// circuit would have to be bound again for is refused: the new instances would start from initial values, and the state
    /// the sweep goes on from would be lost.
    fn write(&mut self, writes: &[ParamWrite]) -> Result<()> {
        let bound = self.circuit.bound();
        for ParamWrite { path, param, value } in writes {
            let (net, _) = bound.param_bytes(path, param, value)?;
            if bound.digital.plan().nets[net.0 as usize].structural {
                return Err(LiveTransient::refused_analysis(format!("`{path}.{param}` is a structural param, whose write would lose the state the sweep starts from")));
            }
        }
        self.circuit.check_together(writes).and_then(|()| self.circuit.set_together(writes)).map_err(|refusal| refusal.of_all(writes))
    }
}

/// The state of a run while an analysis is run at its last instant.
struct RunAside {
    /// The parts of the run; the engine in them is lent to the circuit while the analysis runs.
    parts: RunParts,
    /// The state of the engine.
    engine: EngineAside,
    /// The state of the assembly.
    assembly: AnalysisMark,
    /// The host's writes to param nets.
    host_writes: Vec<(DigitalNetId, Vec<u8>)>,
    /// The host's writes the next analysis would commit: they are not this one's.
    host_changes: Vec<(DigitalNetId, Vec<u8>)>,
    /// Where the next point of a sweep would start: not the first point of this one.
    sweep_solution: Option<Vec<f64>>,
    /// Why derivatives of the points of a sweep are missing so far.
    sweep_reasons: Option<crate::protocol::MissingReasons>,
    /// What the instances are bound from, whose values a sweep writes; `None` for an analysis that writes none.
    recipe: Option<Recipe>,
}

impl RunAside {
    /// Sets the state of `run` aside for `analysis`; an error leaves it as it was.
    fn take(run: &mut LiveTransient, analysis: &InstantAnalysis) -> Result<RunAside> {
        let mut parts = run.parts.take().ok_or_else(|| LiveTransient::refused_analysis("the run has not begun".to_string()))?;
        let engine = parts.digital.engine_mut().set_aside();
        let recipe = analysis.writes_params().then(|| run.circuit.recipe.clone());
        let bound = &mut run.circuit.abi;
        Ok(RunAside {
            parts,
            engine,
            assembly: bound.analog.set_aside(),
            host_writes: bound.host_writes.clone(),
            host_changes: std::mem::take(&mut bound.host_changes),
            sweep_solution: bound.sweep_solution.take(),
            sweep_reasons: bound.sweep_reasons.take(),
            recipe,
        })
    }

    /// Makes the engine and the assembly read what the analysis does from its start: the globals of
    /// `analysis` hold, and a slot a settle commit was delivered to ahead of the next time point holds its net's
    /// value again, for the instant is not that time point (§15 S1, S2).
    fn prepare(&mut self, run: &mut LiveTransient, analysis: AnalysisGlobals) -> Result<()> {
        let bound = &mut run.circuit.abi;
        let engine = self.parts.digital.engine_mut();
        let globals = RunAside::globals(bound, engine, analysis);
        engine.hold_for_analysis(&globals).map_err(DigitalSolverAdapter::digital_error)?;
        for (slot, bytes) in self.parts.digital.current_slots()? {
            bound.analog.align_discrete(slot.0, &bytes);
        }
        Ok(())
    }

    /// The value of each analysis global of `bound` while the globals of `analysis` hold, over the nets of `engine`.
    fn globals(bound: &BindBound, engine: &EngineDigital, analysis: AnalysisGlobals) -> Vec<(DigitalNetId, Vec<u8>)> {
        let linkages = analysis.linkages();
        let value = |(kind, net, on): &(LinkageKind, DigitalNetId, Vec<u8>)| {
            let off = &engine.plan().nets[net.0 as usize].initial_value;
            let bytes = match (linkages.contains(kind), off.is_empty()) {
                (true, _) => on.clone(),
                (false, false) => off.clone(),
                // a net with no initial value holds zeros until something writes it
                (false, true) => vec![0; on.len()],
            };
            (*net, bytes)
        };
        bound.analyses.iter().map(value).collect()
    }

    /// Lends the run's engine to its circuit, or takes it back: the two change places.
    fn exchange_engines(&mut self, run: &mut LiveTransient) {
        self.parts.digital.swap_engine(&mut run.circuit.abi);
    }

    /// Puts the state of `run` back.
    fn put_back(self, run: &mut LiveTransient) {
        let RunAside { mut parts, engine, assembly, host_writes, host_changes, sweep_solution, sweep_reasons, recipe } = self;
        parts.digital.engine_mut().put_back(engine);
        let bound = &mut run.circuit.abi;
        bound.analog.put_back(assembly);
        bound.host_writes = host_writes;
        bound.host_changes = host_changes;
        bound.sweep_solution = sweep_solution;
        bound.sweep_reasons = sweep_reasons;
        if let Some(recipe) = recipe {
            run.circuit.recipe = recipe;
        }
        run.parts = Some(parts);
    }
}

//! The analyses at the last instant of a transient (§16.4 rule 2): an operating point, a DC sweep, an AC sweep or a
//! noise run taken from the state the transient reached, which is put back after them.
//!
//! The analysis runs on the run's own circuit and engine, whose state is set aside first (`RunAside`) and put back
//! whatever the analysis came to: a result, a failure or a cancel. What it does not set aside it never touches: the
//! kept steps, the step controller, the Newton rows and the plan of the run live in its parts, and an analysis builds
//! solvers of its own.


use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::device::AnalysisMark;
use piperine_digital_solver::engine::aside::EngineAside;
use piperine_digital_solver::engine::EngineDigital;
use piperine_digital_solver::net::DigitalNetId;

use crate::analyses::AnalysisContext;
use crate::analyses::ac::{AcSolver, AcSweepAnalysisOptions};
use crate::analyses::adapters::{DigitalSolverAdapter, HostHooks, SinkCell};
use crate::analyses::dc::{AnalysisGlobals, DcSolver, InstantPoint, PointObserver};
use crate::analyses::noise::{NoiseAnalysisOptions, NoiseSolver};
use crate::analyses::transient::{LiveTransient, RunParts};
use crate::circuit::bind::{BindBound, Recipe};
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
    pub(in crate::analyses) fn globals(&self) -> AnalysisGlobals {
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
    pub(in crate::analyses) fn runs_an_instant(&self) -> bool {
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

/// One analysis at an instant: the circuit it runs on, with the run's engine in it, and what it runs with.
pub(in crate::analyses) struct InstantRun<'r> {
    /// The circuit of the run.
    pub(in crate::analyses) circuit: &'r mut CircuitInstance,
    /// The run's configuration.
    pub(in crate::analyses) context: &'r AnalysisContext,
    /// The instant.
    pub(in crate::analyses) point: InstantPoint<'r>,
    /// The host's sink.
    pub(in crate::analyses) sink: &'r dyn SinkCell,
    /// The host's observer of solved points.
    pub(in crate::analyses) observer: &'r dyn PointObserver,
}

impl InstantRun<'_> {
    /// One more instant, solved from the transient's solution, or from the point before when a sweep has one (§16.1
    /// rule 5). `more_points` says another point of a sweep follows, so
    /// the settle commits this one holds land at it (§15 S6). The flag is whether the model wrote `finish` there.
    pub(in crate::analyses) fn operating_point(&mut self, more_points: bool) -> Result<(DcAnalysisResult, bool)> {
        let mut dc = DcSolver::at_instant(self.circuit, self.context.clone(), self.point, self.observer)?.followed_by_another_point(more_points);
        dc.host = HostHooks { sink: Some(self.sink), ..HostHooks::default() };
        let solved = dc.solve()?;
        Ok((solved, dc.has_finished()))
    }

    /// A small-signal sweep around the transient's solution, at the instant (§16.2 rule 3).
    pub(in crate::analyses) fn small_signal(&mut self, options: &AcSweepAnalysisOptions, terms: &[FlowTerm]) -> Result<AcAnalysisResult> {
        let solved = self.point.solved(self.circuit);
        let ac = AcSolver::at_point(self.circuit, self.context.clone(), solved, self.point.time)?;
        ac.with_terms(terms.to_vec()).solve_sweep(options.clone())
    }

    /// The noise around the transient's solution, at the instant.
    pub(in crate::analyses) fn noise(&mut self, options: &NoiseAnalysisOptions) -> Result<NoiseAnalysisResult> {
        let solved = self.point.solved(self.circuit);
        NoiseSolver::at_point(self.circuit, options.clone(), self.context.clone(), solved, self.point.time)?.solve()
    }

    /// The points of a sweep, each on the discrete state the one before left (§16.1 rule 2), the first on the
    /// transient's. A `finish` ends the sweep at its point (§19 rule 5).
    pub(in crate::analyses) fn sweep(&mut self, points: &[Vec<ParamWrite>]) -> Result<Vec<DcAnalysisResult>> {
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
    pub(in crate::analyses) fn write(&mut self, writes: &[ParamWrite]) -> Result<()> {
        let bound = self.circuit.bound();
        for ParamWrite { path, param, value } in writes {
            let (net, _) = bound.param_bytes(path, param, value)?;
            if bound.digital.plan().is_structural(net) {
                return Err(LiveTransient::refused_analysis(format!("`{path}.{param}` is a structural param, whose write would lose the state the sweep starts from")));
            }
        }
        self.circuit.check_together(writes).and_then(|()| self.circuit.set_together(writes)).map_err(|refusal| refusal.of_all(writes))
    }
}

/// The state of a run while an analysis is run at its last instant.
pub(in crate::analyses) struct RunAside {
    /// The parts of the run; the engine in them is lent to the circuit while the analysis runs.
    pub(in crate::analyses) parts: RunParts,
    /// The state of the engine.
    pub(in crate::analyses) engine: EngineAside,
    /// The state of the assembly.
    pub(in crate::analyses) assembly: AnalysisMark,
    /// The host's writes to param nets.
    pub(in crate::analyses) host_writes: Vec<(DigitalNetId, Vec<u8>)>,
    /// The host's writes the next analysis would commit: they are not this one's.
    pub(in crate::analyses) host_changes: Vec<(DigitalNetId, Vec<u8>)>,
    /// Where the next point of a sweep would start: not the first point of this one.
    pub(in crate::analyses) sweep_solution: Option<Vec<f64>>,
    /// Why derivatives of the points of a sweep are missing so far.
    pub(in crate::analyses) sweep_reasons: Option<crate::protocol::MissingReasons>,
    /// What the instances are bound from, whose values a sweep writes; `None` for an analysis that writes none.
    pub(in crate::analyses) recipe: Option<Recipe>,
}

impl RunAside {
    /// Sets the state of `run` aside for `analysis`; an error leaves it as it was.
    pub(in crate::analyses) fn take(run: &mut LiveTransient, analysis: &InstantAnalysis) -> Result<RunAside> {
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
    pub(in crate::analyses) fn prepare(&mut self, run: &mut LiveTransient, analysis: AnalysisGlobals) -> Result<()> {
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
    pub(in crate::analyses) fn globals(bound: &BindBound, engine: &EngineDigital, analysis: AnalysisGlobals) -> Vec<(DigitalNetId, Vec<u8>)> {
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
    pub(in crate::analyses) fn exchange_engines(&mut self, run: &mut LiveTransient) {
        self.parts.digital.swap_engine(&mut run.circuit.abi);
    }

    /// Puts the state of `run` back.
    pub(in crate::analyses) fn put_back(self, run: &mut LiveTransient) {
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

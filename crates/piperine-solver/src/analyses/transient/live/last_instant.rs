//! The `LiveTransient` methods of `analyses::last_instant`.

use crate::analyses::last_instant::RunAside;
use crate::analyses::last_instant::InstantRun;
use std::cell::RefCell;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use crate::analyses::AnalysisContext;
use crate::analyses::dc::InstantPoint;
use crate::analyses::transient::{HostHands, LiveInstant, LiveTransient};
use crate::circuit::bind::ParamValue;
use crate::circuit::instance::ParamWrite;
use crate::circuit::result::Result;
use crate::analyses::last_instant::*;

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
    pub(crate) fn refused_analysis(reason: String) -> AnalogError {
        AnalogError::simple(SolverDomain::Transient, format!("no analysis is run at this instant of the transient: {reason}"))
    }

    /// Refuses `analysis` where the run cannot take it, or could not be put back after it.
    pub(crate) fn refuse_analysis(&self, analysis: &InstantAnalysis) -> Result<()> {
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
    pub(crate) fn last_solution(&self) -> Result<Vec<f64>> {
        let size = self.circuit.netlist().max_index().map_or(0, |index| index + 1);
        let view = self.view();
        let solution: Option<Vec<f64>> = (0..size).map(|index| view.unknown(index)).collect();
        solution.ok_or_else(|| LiveTransient::refused_analysis("the run holds no solution there".to_string()))
    }

    /// Runs `analysis` at the instant `at`, whose solution is `solution`, on the circuit with the run's engine in it.
    pub(crate) fn run_at_instant(&mut self, analysis: &InstantAnalysis, at: LiveInstant, solution: &[f64], hands: HostHands<'_>) -> Result<InstantResult> {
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
            observer: &|point| observer.borrow_mut().step(point),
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

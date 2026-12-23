//! The transient: a run in time, recorded step by step.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_solver::prelude::{Solver, StepObserver, StopTick};

use super::Session;
use super::fourier_window::{FourierWindow, WindowTap};
use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::host::HostAction;
use crate::probe::Probe;
use crate::recorder::{Recorder, Tap};
use crate::run_timing::{StepClock, StepStamps};
use crate::statistics::TransientStatistics;
use crate::table::Table;

/// Runs a `transient` request.
pub(super) struct TransientRunner<'s> {
    run: AnalysisRun<'s>,
}

impl<'s> TransientRunner<'s> {
    /// A runner over `run`.
    pub(super) fn new(run: AnalysisRun<'s>) -> Self {
        TransientRunner { run }
    }

    /// Runs to `stop`, keeping what is at or after `from`, on the grid `print_step` when given.
    pub(super) fn solve(self, stop: f64, max_step: Option<f64>, print_step: Option<f64>, from: Option<f64>) -> Result<Table, Failure> {
        let AnalysisRun { session, circuit, mut delivery, design, held, timed } = self.run;
        // every printed signal finds its place in a step before the first one is taken
        let columns = session.probes.iter().map(|probe| probe.column_with(&circuit, &held)).collect::<Result<Vec<_>, Failure>>()?;
        let labels = session.probes.iter().map(Probe::label).collect();
        let window = session.spec.fourier.map(|request| {
            let (signals, names): (Vec<_>, Vec<_>) = session.probes.iter().zip(&columns).filter(|(probe, _)| probe.is_analog_signal()).map(|(probe, column)| (column.clone(), probe.label())).unzip();
            Rc::new(RefCell::new(FourierWindow::new(request, signals, names)))
        });
        let mut recorder = Recorder::new(columns, labels, from.unwrap_or(0.0));
        if let Some(step) = print_step {
            recorder = recorder.with_grid(step, stop);
        }
        // a table file named by the options is written as the run goes, when every column is one value
        if let (Some(path), true) = (session.spec.options.table_file.clone(), recorder.can_stream()) {
            recorder = recorder.with_file(&path)?;
        }
        let recorder = Rc::new(RefCell::new(recorder));
        let finished = delivery.finished.clone();
        delivery.recorder = Some(recorder.clone());
        delivery.external.stop_at(stop);
        let stamps = Rc::new(RefCell::new(StepStamps::default()));
        session.step_stamps = Some(Rc::clone(&stamps));
        let options = Session::bounded(Session::transient_options(stop, max_step), &session.spec.options);
        let tap = Tap(recorder.clone());
        let observer: Box<dyn StepObserver> = match &window {
            Some(window) => Box::new(WindowTap { window: Rc::clone(window), next: tap }),
            None => Box::new(tap),
        };
        let mut solver = Solver::new(circuit)
            .with_context(session.context.clone())
            .with_tran_opts(options)
            .with_sink(delivery)
            .with_step_observer(Box::new(StepClock { observer, stamps: Rc::clone(&stamps) }))
            .build();
        let (result, ticks) = solver
            .tran()
            .and_then(|mut tran| {
                for action in &timed {
                    match action {
                        HostAction::Drive { net, value, at } => tran.schedule_write(*at, net.clone(), value.clone()),
                        HostAction::Set { path, value, at } => tran.schedule_set(*at, path.instance.clone(), path.param.clone(), value.clone()),
                    }
                }
                let result = tran.solve()?;
                Ok((result, tran.stop()))
            })
            .map_err(|error| Failure::from_fault("transient", error, recorder.borrow().reached(), &design))?;
        session.outcome.statistics = Some(TransientStatistics::new(result.statistics().clone(), result.stats.clone()));
        let (table, rows) = Self::table(solver, recorder, ticks, *finished.borrow())?;
        session.table_rows = rows;
        if let Some(window) = window {
            session.outcome.fourier = window.borrow_mut().tables()?;
        }
        Ok(table)
    }

    /// The table of a finished run. A run that stopped short of the tick of its stop has no table to give:
    /// how far it got is the last step the observer saw, which a design with no analog unknown
    /// reaches too (its result holds no analog accept). A model that wrote `finish` ended
    /// the run at that instant: it is the run's end, and the grid stops there.
    fn table(solver: Solver<'_>, recorder: Rc<RefCell<Recorder>>, stop: StopTick, finished: Option<f64>) -> Result<(Table, Option<u64>), Failure> {
        let end = finished.map_or(stop.seconds(), |at| at.min(stop.seconds()));
        recorder.borrow_mut().reaching(stop, finished.map(|_| end));
        let reached = recorder.borrow().reached();
        if reached.is_none_or(|last| !stop.reaches(last, end)) {
            let at = reached.map_or_else(|| "no step".to_string(), |t| format!("the last step at {t:e}"));
            return Err(Failure::Backend(format!("the transient ended with {at}, before its stop at {end:e}")));
        }
        // the solver held the observers; with it gone the recorder has one owner
        drop(solver);
        let recorder = Rc::try_unwrap(recorder).map_err(|_| Failure::Backend("the run's recorder is still shared after the run".into()))?;
        recorder.into_inner().finish()
    }
}

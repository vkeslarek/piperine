//! A session that runs in pieces: where it is, what it holds of a run between two calls, and the calls that run it.

mod transient;

use piperine_solver::prelude::Seconds;
use piperine_digital_solver::plan::DigitalPlan;
use piperine_solver::prelude::{CircuitInstance, LiveTransient, Until};

use super::{Session, StandingWrites};
use super::fourier_window::FourierWindow;
use super::transient::{CallEnd, TransientCall};
use crate::external_records::{ExternalDelivery, ExternalRecords};
use crate::failure::Failure;
use crate::gradients::SharedEntries;
use crate::held::Held;
use crate::params::Params;
use crate::record::Record;
use crate::record_file::RecordLines;
use crate::recorder::Recorder;
use crate::request::{PointLimit, RequestAnalysis};
use crate::run_control::{Instant, RunPast, SessionCall, SessionState, Stop, StopReason, Wait};
use crate::run_sink::RunSink;
use crate::run_stack::RunStack;
use crate::statistics::{FastReport, TransientStatistics};
use crate::table::Table;
use crate::table_file::TableFile;

/// What a session holds of its run.
pub(crate) enum RunStage {
    /// Not run: the circuit is the session's (`Session::circuit`).
    Ready,
    /// A transient, suspended or finished.
    Live(Box<LiveRun>),
    /// An analysis that keeps nothing between two calls is over.
    Over,
    /// The run failed with this.
    Failed(Failure),
}

/// A transient between two calls.
pub(crate) struct LiveRun {
    /// The run itself, which owns the circuit.
    pub(crate) transient: LiveTransient,
    /// `Suspended` or `Finished`, with the instant.
    pub(crate) state: SessionState,
    /// The stop of the run, seconds: the request's, or the one `continue_to` gave.
    pub(crate) stop: f64,
    /// `continue_to` moved the stop since the run reached it.
    pub(crate) stop_moved: bool,
    /// The host ended the run where it was (`Session::end_here`): nothing of it goes on.
    pub(crate) ended_here: bool,
    /// The record the model finished the run with.
    pub(crate) finish: Option<Record>,
    /// The rows so far.
    pub(crate) recorder: Recorder,
    /// The steps of the last period, when the request asks a Fourier table.
    pub(super) window: Option<FourierWindow>,
    /// The records of extern devices written and due later than now: a call that ends before they are due loses none.
    pub(super) external: ExternalDelivery,
    /// The records file, which every call appends to; `None` when the run names none.
    pub(super) lines: Option<RecordLines>,
    /// The derivatives of the records given since the session last took them; `None` for a run with no gradient.
    pub(super) gradients: Option<SharedEntries>,
    /// The printed params no net holds, whose changes the columns of `recorder` read.
    pub(super) held: Vec<Held>,
    /// The host set a param since `held` was last brought up to date.
    pub(super) held_changed: bool,
    /// The params as they are at the instant, once a `set` given there made the session's table that of the next microstep;
    /// `None` while the two are the same.
    pub(crate) before_set: Option<Params>,
    /// The fast step of a fast run, seconds; `None` for a normal one.
    pub(super) fast_step: Option<f64>,
}

impl LiveRun {
    /// What a refusal by state needs of the run. A wait told before the `finish` of the same instant leaves a run suspended
    /// that the model finished, while one inside an instant still going on has its record and no end yet. A param `set` at the last instant is due there whether or not a net holds it.
    fn past(&self) -> RunPast {
        RunPast {
            is_transient: true,
            stop_moved: self.stop_moved,
            finish: self.finish.as_ref().filter(|_| self.is_over_for_the_model()).and_then(|record| record.time),
            still_due: !self.transient.is_instant_over() || self.before_set.is_some(),
            failure: None,
        }
    }

    /// Whether a `finish` of the model ended the run, told to the host or not.
    fn is_over_for_the_model(&self) -> bool {
        matches!(self.state, SessionState::Finished(_)) || self.transient.is_finished()
    }
}

impl Session {
    /// Where the session is.
    pub fn state(&self) -> SessionState {
        match &self.stage {
            RunStage::Ready => SessionState::Ready,
            RunStage::Live(run) => run.state,
            RunStage::Over => SessionState::Finished(Instant { time: 0.0, microstep: 0 }),
            RunStage::Failed(_) => SessionState::Failed,
        }
    }

    /// Refuses `call` when the session's state does not take it (`SessionState::refuse`), and every call but a read once the
    /// host ended the run where it was; changes nothing.
    pub(crate) fn admit(&self, call: SessionCall) -> Result<(), Failure> {
        if let RunStage::Live(run) = &self.stage
            && run.ended_here
            && call != SessionCall::Read
        {
            let message = format!("`{}` is not taken now: the session was ended where it stopped (`end_here`)", call.name());
            return Err(Failure::Host { code: "P0012", message });
        }
        let past = match &self.stage {
            RunStage::Live(run) => run.past(),
            RunStage::Failed(failure) => RunPast { failure: Some(failure.to_string()), ..RunPast::default() },
            RunStage::Ready | RunStage::Over => RunPast::default(),
        };
        self.state().refuse(call, &past)
    }

    /// The running transient; `None` before the run, after an analysis that is no transient and after a failure.
    pub(crate) fn transient(&self) -> Option<&LiveTransient> {
        match &self.stage {
            RunStage::Live(run) => Some(&run.transient),
            _ => None,
        }
    }

    /// The running transient, to act on.
    pub(crate) fn transient_mut(&mut self) -> Option<&mut LiveTransient> {
        match &mut self.stage {
            RunStage::Live(run) => Some(&mut run.transient),
            _ => None,
        }
    }

    /// The bound circuit, wherever the session holds it; `None` once an analysis that keeps nothing took it.
    pub(crate) fn bound_circuit(&self) -> Option<&CircuitInstance> {
        self.transient().map(LiveTransient::circuit).or(self.circuit.as_ref())
    }

    /// The digital plan of the bound circuit, wherever the engine is.
    pub(crate) fn digital_plan(&self) -> Option<&DigitalPlan> {
        self.transient().map(LiveTransient::digital_plan).or_else(|| self.circuit.as_ref().map(|circuit| circuit.bound().digital.plan()))
    }

    /// The stop of a transient, seconds: the one `continue_to` gave, else the request's; `None` for any other analysis.
    pub(crate) fn stop_time(&self) -> Option<f64> {
        match (&self.stage, &self.spec.analysis) {
            (RunStage::Live(run), _) => Some(run.stop),
            (_, RequestAnalysis::Transient { stop, .. }) => Some(*stop),
            _ => None,
        }
    }

    /// Runs the transient until the first of `waits` fires, or to `stop` (the run's own stop when `None`), and suspends it
    /// there; `sink` is lent for this call. The next call goes on from that instant. Of several waits that fire at one
    /// microstep the first given is reported. A call with neither a wait nor a stop is `run`.
    ///
    /// A run that starts with a wait, a stop or the force of a carrier is not fused, and its fusion report says so. A run its
    /// `CancelToken` stopped is suspended, and goes on once the token is reset. One stopped inside its operating point has not
    /// begun: the session is `Ready`, with everything the host said kept, and the next call begins again.
    ///
    /// `P0010` for a wait or a stop on an analysis that is no transient, `P0012` in a state that does not run, `P0014` for a wait
    /// on the discrete side of a run that started fused, `E0801`, `E0802` and `E0806` for a wait that fits nothing of the design
    /// or of the time to come, and `E0806` for a stop that is past or after the run's own: each leaves the session as it was. A
    /// failure of the run is the session's end.
    pub fn run_until(&mut self, waits: &[Wait], stop: Option<f64>, sink: &mut dyn RunSink) -> Result<Stop, Failure> {
        RunStack::lent()?.observed(sink, |sink| self.run_part(waits, stop, sink)).map_err(|failure| self.located(failure))
    }

    /// [`Session::run_until`], on the stack of the run.
    fn run_part(&mut self, waits: &[Wait], stop: Option<f64>, sink: &mut dyn RunSink) -> Result<Stop, Failure> {
        self.refuse_batch()?;
        self.admit(SessionCall::RunUntil)?;
        if !self.runs_a_transient() {
            if !waits.is_empty() || stop.is_some() {
                let message = format!("only a `transient` run waits or stops on its way: this run is `{}`", self.spec().analysis.name());
                return Err(Failure::Host { code: "P0010", message });
            }
            let reason = if self.run_analysis(sink)? { StopReason::Cancelled } else { StopReason::StopTime };
            return Ok(Stop { at: Instant { time: 0.0, microstep: 0 }, reason });
        }
        self.run_on(waits, stop, sink)
    }

    /// Ends a suspended transient where it is, for a host that will not go on with it: the rows not yet handed go to `sink`
    /// and to the `table_file`, which is written out (`table_file_rows`), and the session is finished at its instant, so its
    /// outputs can be made (`plot`, a raw file). The rows of a print grid past the last step are not made, and no Fourier
    /// table. `P0012` unless the transient is suspended.
    pub fn end_here(&mut self, sink: &mut dyn RunSink) -> Result<(), Failure> {
        let refused = || Failure::Host { code: "P0012", message: "`end_here` ends a suspended transient, and this session holds none".to_string() };
        let RunStage::Live(run) = &mut self.stage else { return Err(refused()) };
        let SessionState::Suspended(at) = run.state else { return Err(refused()) };
        // a table of composite values is no file yet: only the whole table names its columns (`Recorder::can_stream`)
        self.table_rows = match (run.recorder.write_out_made(sink)?, &self.spec.options.table_file) {
            (None, Some(path)) => Some(TableFile::write_table(path, run.recorder.table())?),
            (written, _) => written,
        };
        run.state = SessionState::Finished(at);
        run.ended_here = true;
        Ok(())
    }

    /// Moves the stop of a finished transient to the later time `stop`; nothing runs until the next `run_until` or `run`, which
    /// go on from the last instant. The table is then the whole run's: its first rows are those already given. The corners of
    /// a `source` that lay after the old stop are taken up.
    ///
    /// `P0010` for a stop that gives the print grid more rows than a run holds.
    /// `E0806` for a stop that is not after the last instant, `P0012` unless the transient got to its stop, and after a `finish`
    /// of the model; each leaves the session as it was.
    pub fn continue_to(&mut self, stop: f64) -> Result<(), Failure> {
        self.admit(SessionCall::ContinueTo)?;
        let RunStage::Live(run) = &mut self.stage else { return Err(Session::ran()) };
        let at = run.transient.at();
        let is_later = run.transient.digital_plan().resolution.tick_of(stop).is_ok_and(|tick| tick.0 > at.tick);
        if !is_later {
            let [stop, last] = Seconds::apart(stop, at.time);
            let message = format!("`continue_to` is given the stop {stop}, which is not after the last instant of the run, {last}");
            return Err(Failure::Host { code: "E0806", message });
        }
        // with a table file the rows leave as they settle
        if let RequestAnalysis::Transient { print_step: Some(step), from, .. } = &self.spec.analysis
            && self.spec.options.table_file.is_none()
            && let Some(message) = PointLimit::rows(&self.spec.name, *step, stop - from.unwrap_or(0.0))
        {
            return Err(Failure::Host { code: "P0010", message });
        }
        run.transient.extend(stop, None).map_err(|error| Failure::Solver { analysis: "transient", error, frame: None })?;
        run.recorder.extend_stop(stop);
        run.external.stop_at(stop);
        run.stop_moved = true;
        let before = std::mem::replace(&mut run.stop, stop);
        self.schedule_corners(before, stop)
    }

    /// The rows so far, with the columns of the table `run` gives: none before the run, and those made before it failed for a
    /// run that did. A run whose `table_file` is written as it goes holds only the rows that have not settled yet; a transient
    /// alone has columns before it ran.
    pub fn table(&self) -> &Table {
        match &self.stage {
            RunStage::Live(run) => run.recorder.table(),
            RunStage::Ready | RunStage::Over | RunStage::Failed(_) => &self.rows,
        }
    }

    /// Whether the request is a transient, which alone runs in pieces.
    pub(crate) fn runs_a_transient(&self) -> bool {
        matches!(self.spec().analysis, RequestAnalysis::Transient { .. })
    }

    /// One call of the transient, which `admit` let through: the checks that leave the session as it was, then the run.
    pub(super) fn run_on(&mut self, waits: &[Wait], stop: Option<f64>, sink: &mut dyn RunSink) -> Result<Stop, Failure> {
        let entered = std::time::Instant::now();
        self.check_waits(waits)?;
        let pause = self.pause(stop)?;
        if matches!(self.stage, RunStage::Ready) {
            self.refuse_not_ready()?;
            if !waits.is_empty() || stop.is_some() || self.forces_a_carrier() {
                self.bind_interactive()?;
            }
        }
        let until = Until { waits: self.host_waits(waits)?, stop: pause };
        let begins = matches!(self.stage, RunStage::Ready);
        let call = TransientCall { until, watched: self.watched_external(waits)?, streams: self.streams.clone(), design: self.design.ir().clone(), deny_warnings: self.design.denies_warnings(), verdict: self.verdict.clone() };
        let report = match self.take_run().and_then(|run| {
            if begins {
                sink.columns(&run.recorder.table().columns);
            }
            run.advance(call, sink)
        }) {
            Ok(report) => report,
            Err(failure) => return Err(self.failed(failure)),
        };
        let stamps = report.stamps;
        let ended = self.keep(report.run, report.end, report.file_rows);
        if !matches!(self.stage, RunStage::Ready)
            && let Some(spent) = stamps.timing(entered, std::time::Instant::now())
        {
            let before = self.outcome.timing;
            self.outcome.timing = Some(before.map_or(spent, |before| before.with_call(spent)));
        }
        ended
    }

    /// The time a call given `stop` pauses at, before the run's own stop; `None` when it runs to that. `E0806` for a stop after
    /// the run's own, which only `continue_to` moves, and for one the run has passed.
    fn pause(&self, stop: Option<f64>) -> Result<Option<f64>, Failure> {
        let Some(stop) = stop else { return Ok(None) };
        let (Some(end), Some(plan)) = (self.stop_time(), self.digital_plan()) else { return Err(Session::ran()) };
        let [given, end_text] = Seconds::apart(stop, end);
        let refused = |why: String| Failure::Host { code: "E0806", message: format!("`run_until` is given the stop {given}, {why}") };
        let tick = plan.resolution.tick_of(stop).map_err(|_| refused("which is no time of the run".to_string()))?.0;
        let last = plan.resolution.tick_of(end).map_err(|error| Failure::Backend(format!("the stop of the run, {end}, is no tick: {error}", end = Seconds(end))))?.0;
        let now = self.transient().map_or(0, |transient| transient.at().tick);
        match tick {
            _ if tick < now => Err(refused("a time already past".to_string())),
            _ if tick > last => Err(refused(format!("after the run's own at {end_text}: `continue_to` moves that one"))),
            _ => Ok((tick < last).then_some(stop)),
        }
    }

    /// The extern streams `waits` name, whether or not the run keeps them.
    fn watched_external(&self, waits: &[Wait]) -> Result<ExternalRecords, Failure> {
        let mut paths = Vec::new();
        for wait in waits {
            if let Wait::Record(stream) = wait {
                paths.extend(self.streams.pins_named(stream)?);
            }
        }
        if paths.is_empty() || !self.streams.awaits_external() {
            return Ok(ExternalRecords::default());
        }
        let all = ExternalRecords::of(self.design.ir(), self.design.compiled())?;
        Ok(all.kept(|path| paths.iter().any(|named| named == path)))
    }

    /// The run, out of the session for one call: begun over the circuit the first time, and with what the host set since the last
    /// one in the columns no net holds. Until `keep` puts it back the session has failed.
    fn take_run(&mut self) -> Result<LiveRun, Failure> {
        self.revise_held()?;
        let away = RunStage::Failed(Failure::Backend("the run did not come back from its last call".into()));
        match std::mem::replace(&mut self.stage, away) {
            RunStage::Live(run) => Ok(*run),
            _ => self.begin_transient(),
        }
    }

    /// The params no net holds, printed by a run that goes on: from here on they have the values of now and the later sets'. A
    /// call before which the host set nothing derives nothing again.
    fn revise_held(&mut self) -> Result<(), Failure> {
        let run = match &self.stage {
            RunStage::Live(run) if run.held_changed => run,
            _ => return Ok(()),
        };
        let changes = Session::timed_changes(&self.params, self.design.compiled(), self.ir(), &run.transient, &self.timed_sets, StandingWrites::default())?;
        let now = self.held_params(run.transient.digital_plan(), &changes)?;
        let time = run.transient.at().time;
        run.held.iter().zip(&now).for_each(|(held, now)| held.revise(now, time));
        if let RunStage::Live(run) = &mut self.stage {
            run.held_changed = false;
        }
        Ok(())
    }

    /// Takes back `run` after a call that ended as `end`, with what it gives beside its rows: its counts at each stop, its
    /// files and its Fourier tables at its end.
    fn keep(&mut self, mut run: LiveRun, end: CallEnd, file_rows: Option<u64>) -> Result<Stop, Failure> {
        if let Some((steps, analog)) = run.transient.statistics() {
            self.outcome.fast = run.fast_step.map(|step| {
                let first = analog.fast.first_pulse.and_then(|(time, place)| Some((time, run.transient.node_path(place)?)));
                FastReport::new(step, &analog, run.transient.at().time, first)
            });
            self.outcome.statistics = Some(TransientStatistics::new(steps, analog));
        }
        self.keep_gradients(run.gradients.as_ref());
        let ended = match end {
            CallEnd::Refused(refusal) => {
                self.stage = RunStage::Live(Box::new(run));
                return Err(refusal);
            }
            CallEnd::NeverBegan => {
                let at = Instant { time: run.transient.at().time, microstep: 0 };
                self.never_ran(run).map_err(|failure| self.failed(failure))?;
                return Ok(Stop { at, reason: StopReason::Cancelled });
            }
            CallEnd::Failed(failure) => Err(failure),
            CallEnd::Stopped(stop) if matches!(run.state, SessionState::Finished(_)) => self.finish_run(&mut run, file_rows).map(|()| stop),
            CallEnd::Stopped(stop) => Ok(stop),
        };
        // what was set where the run was before the call is done
        run.before_set = None;
        match ended {
            Ok(stop) => {
                self.stage = RunStage::Live(Box::new(run));
                self.take_due_sets()?;
                Ok(stop)
            }
            Err(failure) => {
                self.rows = run.recorder.table().clone();
                Err(self.failed(failure))
            }
        }
    }

    /// What a run gives each time it gets to its end: the table file, whole when the run did not write it as it went, and the
    /// Fourier tables of its last period.
    fn finish_run(&mut self, run: &mut LiveRun, file_rows: Option<u64>) -> Result<(), Failure> {
        self.table_rows = match (&self.spec().options.table_file, file_rows) {
            (Some(path), None) => Some(TableFile::write_table(path, run.recorder.table())?),
            (_, written) => written,
        };
        if let Some(window) = &mut run.window {
            self.outcome.fourier = window.tables()?;
        }
        Ok(())
    }

    /// The session ends with `failure`, which every later call names.
    pub(super) fn failed(&mut self, failure: Failure) -> Failure {
        self.stage = RunStage::Failed(failure.duplicate());
        failure
    }
}

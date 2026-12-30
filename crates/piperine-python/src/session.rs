//! The native session: one Rust `Session` opened from a project, a run selection and the Python
//! keyword overrides. The settings come from the environment, exactly as the command line reads them.
//!
//! The Rust session lives on its own worker thread: every call sends one owned command and waits
//! with the GIL released, so other Python threads run while a native build or simulation works.
//! Any thread may call. One operation is in flight per session: a second call, of another thread or of a sink, is refused
//! before a command is sent. A sink is called on the calling thread while the worker waits for it (`sink`), so no Python runs
//! inside the solver's thread.
//!
//! A run ends where it is when its `cancel` token is cancelled, by another thread or by a signal whose handler raises while the
//! calling thread waits (`KeyboardInterrupt`). A signal or a sink's exception cancels a token of the session's own, nested in the
//! caller's: no other holder of the caller's token sees it, and it is taken back once the run answered, so a suspended
//! transient goes on. A cancel of the caller's token stays. Python handles signals on its main thread only,
//! so Ctrl-C does not reach a call another thread makes.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

use piperine_api::{
    At, CancelToken, CompiledDesign, Failure, FastReport, HostValue, Metadata, NodeSource, Project, Record, RequestAnalysis, RunOutcome, RunSpec,
    Session, SessionState, Settings, Stop, Table, TableCell, TransientStatistics, Verdict, Wait,
};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::analyses::{FourierSections, NativeFourier, NativeNoiseReport};
use crate::control::{ControlArguments, ControlSections, StateSections, StopSections};
use crate::design::NativeCompiledDesign;
use crate::failure::{FailureMap, MappedFailure};
use crate::gradients::{GradientSections, GradientSnapshot};
use crate::metadata::NativeMetadata;
use crate::record::{NativeRecord, NativeRecords};
use crate::request::KeywordOverrides;
use crate::signal_wait::SignalWait;
use crate::sink::{Observation, PythonSink, RelaySink, SinkCallables, Wanted};
use crate::source::NativeNodeSource;
use crate::table::NativeTable;
use crate::value::PythonValue;
use crate::verdict::NativeVerdict;

/// One command the Python side sends to the session worker.
enum Command {
    /// Open the selected request on the project.
    Open {
        /// The project the worker opens the session from.
        project: Arc<Project>,
        /// The validated request.
        spec: RunSpec,
        /// The runtime settings.
        settings: Settings,
    },
    /// Open the request on a design already built.
    OpenDesign {
        /// The design the session is bound to.
        design: CompiledDesign,
        /// The validated request.
        spec: RunSpec,
    },
    /// A call that runs an analysis and shows a sink what it gives.
    Running {
        /// What is run.
        call: RunCall,
        /// What the Python sink takes.
        wanted: Wanted,
        /// The calling thread's word that the sink returned.
        returned: Receiver<()>,
    },
    /// Read the design's metadata.
    Metadata,
    /// Reads what the run gave beside its table.
    Outcome,
    /// Where the session is.
    State,
    /// The rows so far.
    Table,
    /// The value of a path now.
    Read {
        /// The path.
        path: String,
    },
    /// Give a top node port a source.
    Source {
        /// The node port.
        port: String,
        /// The source.
        source: NodeSource,
    },
    /// Drive a top input or a sourced node port.
    Drive {
        /// The port.
        port: String,
        /// The value.
        value: HostValue,
        /// The time.
        at: At,
    },
    /// Set a param.
    Set {
        /// The param path.
        path: String,
        /// The value.
        value: HostValue,
        /// The time.
        at: At,
    },
    /// Name a node the host will force.
    Forceable {
        /// The node.
        node: String,
    },
    /// Force a carrier or a node.
    Force {
        /// The path.
        path: String,
        /// The value.
        value: HostValue,
        /// The time.
        at: At,
    },
    /// Release a force.
    Release {
        /// The path.
        path: String,
        /// The time.
        at: At,
    },
    /// Move the stop of a finished transient.
    ContinueTo {
        /// The new stop, seconds.
        stop: f64,
    },
    /// Narrow the record streams.
    Subscribe {
        /// The stream names.
        streams: Vec<String>,
    },
    /// Release the Rust session.
    Close,
}

/// A call that runs an analysis.
enum RunCall {
    /// `run`.
    Run,
    /// `run_until`.
    RunUntil {
        /// The waits, in order.
        waits: Vec<Wait>,
        /// The stop; the run's own when `None`.
        stop: Option<f64>,
    },
    /// `analyze_here`.
    AnalyzeHere {
        /// The analysis.
        analysis: RequestAnalysis,
        /// What it prints; empty for the entries of the run's `print` it can give.
        print: Vec<String>,
    },
}

/// What a call that runs an analysis gave.
enum CallResult {
    /// The table of `run` or `analyze_here`.
    Table(Table),
    /// Where `run_until` ended.
    Stop(Stop),
}

/// The answer of a call that runs an analysis.
pub(crate) struct RunAnswer {
    /// What it gave, or why it failed.
    outcome: Result<CallResult, MappedFailure>,
    /// The records delivered during the call, in order.
    records: Vec<Record>,
    /// Where the session is after it.
    state: SessionState,
    /// What the checks of the run so far say, those of the streams it does not keep included; empty for a session that failed
    /// to open.
    verdict: Verdict,
}

/// What a successful open gives the Python side.
pub(crate) struct OpenedSession {
    /// The top module's name.
    top: String,
    /// `compiled` or `cached`.
    built_kind: String,
    /// The generated Rust source, when the design was compiled or found in the cache.
    built_source: Option<PathBuf>,
    /// Why the build was linked by the compiler's own linker, when it was.
    built_own_linker: Option<String>,
}

/// One owned message from the session worker.
pub(crate) enum Answer {
    /// The open result.
    Opened(Result<OpenedSession, MappedFailure>),
    /// One thing the running call shows its sink; the answer of the call comes after.
    Observed(Observation),
    /// The answer of a call that runs an analysis.
    Ran(RunAnswer),
    /// The design's metadata.
    Metadata(Result<Metadata, MappedFailure>),
    /// What the run gave beside its table.
    Outcome(Result<RunOutcome, MappedFailure>),
    /// An action's result.
    Action(Result<(), MappedFailure>),
    /// Where the session is.
    State(Result<SessionState, MappedFailure>),
    /// The rows so far.
    Table(Result<Table, MappedFailure>),
    /// The value of a path.
    Cell(Result<TableCell, MappedFailure>),
    /// The worker released the session.
    Closed,
}

/// Counts by name.
pub(crate) type NamedCounts = HashMap<&'static str, u64>;

/// The sections of an outcome as the facade reads them: the noise report, the Fourier tables in print order, and the
/// protocol's and the analog side's counts, the gradients of a run that asked for them and the report of a fast run.
pub(crate) type OutcomeSections = (Option<NativeNoiseReport>, Vec<FourierSections>, Option<(NamedCounts, NamedCounts)>, Option<GradientSections>, Option<FastSections>);

/// The fields of a fast run's report, in the order of the Rust struct, and the text of its warning.
pub(crate) type FastSections = (f64, usize, usize, f64, usize, usize, f64, usize, Option<(f64, String)>, Option<String>);

/// The counts of one transient as owned numbers, by name: the protocol's count of its steps and the
/// analog side's count of its attempts.
pub(crate) struct StatisticsSnapshot {
    /// The protocol's counts: accepted steps, instants run, steps retaken, zero-width solves.
    steps: NamedCounts,
    /// The analog side's counts: iterations, accepted and rejected attempts and their causes, jump steps.
    analog: NamedCounts,
}

impl StatisticsSnapshot {
    /// The sections of `outcome`, of a session's run or of a point of a batch: its noise report, its Fourier tables,
    /// the counts of its transient as `(protocol counts, analog counts)` and its gradients.
    pub(crate) fn sections(outcome: &RunOutcome) -> OutcomeSections {
        let counts = outcome.statistics.as_ref().map(StatisticsSnapshot::of).map(|snapshot| (snapshot.steps, snapshot.analog));
        let fourier = outcome.fourier.iter().map(NativeFourier::sections).collect();
        let gradients = outcome.gradients.as_ref().map(GradientSnapshot::sections);
        let fast = outcome.fast.as_ref().map(StatisticsSnapshot::fast);
        (outcome.noise.clone().map(|report| NativeNoiseReport { report }), fourier, counts, gradients, fast)
    }

    /// The fields of `report`.
    fn fast(report: &FastReport) -> FastSections {
        let warning = report.warning();
        let FastReport { step, untested_steps, steps, untested_time, raised_bounds, close_points, closest, pulses, first_pulse } = report.clone();
        (step, untested_steps, steps, untested_time, raised_bounds, close_points, closest, pulses, first_pulse, warning)
    }

    /// The counts of `statistics`.
    fn of(statistics: &TransientStatistics) -> StatisticsSnapshot {
        let steps = statistics.steps();
        let analog = statistics.analog();
        StatisticsSnapshot {
            steps: HashMap::from([("accepted", steps.accepted()), ("instants_run", steps.instants_run()), ("retaken", steps.retaken()), ("zero_width_solves", steps.zero_width_solves())]),
            analog: HashMap::from([
                ("newton_iterations", analog.newton_iterations as u64),
                ("steps_accepted", analog.steps_accepted as u64),
                ("steps_rejected", analog.steps_rejected as u64),
                ("rejected_truncation", analog.rejected_truncation as u64),
                ("rejected_newton", analog.rejected_newton as u64),
                ("jump_steps", analog.jump_steps as u64),
                ("jump_retakes", analog.jump_retakes as u64),
                ("steps_at_max_step", analog.steps_at_max_step as u64),
            ]),
        }
    }
}

/// One command and the channel its answer goes to.
struct Request {
    /// The command.
    command: Command,
    /// The answer channel of this call.
    answer: Sender<Answer>,
}

/// The worker that owns the non-`Send` Rust session.
struct SessionThread {
    /// The Rust session; `None` before it opens and after it closes.
    session: Option<Session>,
}

impl SessionThread {
    /// Starts the worker on its own thread.
    fn start(receiver: Receiver<Request>) -> std::io::Result<JoinHandle<()>> {
        thread::Builder::new().name("piperine-session".to_string()).spawn(move || {
            let mut worker = SessionThread { session: None };
            worker.answer_all(receiver);
        })
    }

    /// Answers commands until the channel closes or a close is answered.
    fn answer_all(&mut self, receiver: Receiver<Request>) {
        while let Ok(request) = receiver.recv() {
            let Request { command, answer } = request;
            let closing = matches!(command, Command::Close);
            let given = self.handle(command, &answer);
            if answer.send(given).is_err() {
                return;
            }
            if closing {
                return;
            }
        }
    }

    /// The answer to one command; a running call sends its observations on `answer` before it.
    fn handle(&mut self, command: Command, answer: &Sender<Answer>) -> Answer {
        match command {
            Command::Open { project, spec, settings } => Answer::Opened(self.keep(Session::open(&project, &spec, &settings))),
            Command::OpenDesign { design, spec } => Answer::Opened(self.keep(design.session(&spec))),
            Command::Running { call, wanted, returned } => self.run(call, RelaySink::new(wanted, answer.clone(), returned)),
            Command::Metadata => Answer::Metadata(self.with(|session| Ok(session.metadata()))),
            Command::Outcome => Answer::Outcome(self.with(|session| Ok(session.outcome().clone()))),
            Command::State => Answer::State(self.with(|session| Ok(session.state()))),
            Command::Table => Answer::Table(self.with(|session| Ok(session.table().clone()))),
            Command::Read { path } => Answer::Cell(self.with(|session| session.read(&path))),
            Command::Source { port, source } => Answer::Action(self.with(|session| session.source(&port, source))),
            Command::Drive { port, value, at } => Answer::Action(self.with(|session| session.drive(&port, value, at))),
            Command::Set { path, value, at } => Answer::Action(self.with(|session| session.set(&path, value, at))),
            Command::Forceable { node } => Answer::Action(self.with(|session| session.forceable(&node))),
            Command::Force { path, value, at } => Answer::Action(self.with(|session| session.force(&path, value, at))),
            Command::Release { path, at } => Answer::Action(self.with(|session| session.release(&path, at))),
            Command::ContinueTo { stop } => Answer::Action(self.with(|session| session.continue_to(stop))),
            Command::Subscribe { streams } => Answer::Action(self.with(|session| {
                let names: Vec<&str> = streams.iter().map(String::as_str).collect();
                session.subscribe(&names)
            })),
            Command::Close => {
                self.session = None;
                Answer::Closed
            }
        }
    }

    /// What `call` gives on the open session, its failure mapped.
    fn with<T>(&mut self, call: impl FnOnce(&mut Session) -> Result<T, Failure>) -> Result<T, MappedFailure> {
        let session = self.session.as_mut().ok_or_else(SessionThread::closed)?;
        call(session).map_err(|failure| MappedFailure::of(&failure))
    }

    /// Keeps the session opened on the worker, and gives its names and build provenance.
    fn keep(&mut self, opened: Result<Session, Failure>) -> Result<OpenedSession, MappedFailure> {
        let session = opened.map_err(|failure| MappedFailure::of(&failure))?;
        let (built_kind, built_source) = NativeCompiledDesign::provenance(session.built());
        let built_own_linker = session.own_linker().map(|reason| reason.to_string());
        let opened = OpenedSession { top: session.top().to_string(), built_kind, built_source, built_own_linker };
        self.session = Some(session);
        Ok(opened)
    }

    /// Runs `call`, `sink` showing the Python sink what it takes and keeping the records.
    fn run(&mut self, call: RunCall, mut sink: RelaySink) -> Answer {
        let outcome = self.with(|session| match call {
            RunCall::Run => session.run(&mut sink).map(CallResult::Table),
            RunCall::RunUntil { waits, stop } => session.run_until(&waits, stop, &mut sink).map(CallResult::Stop),
            RunCall::AnalyzeHere { analysis, print } => session.analyze_here(analysis, &print, &mut sink).map(CallResult::Table),
        });
        let state = self.session.as_ref().map_or(SessionState::Failed, Session::state);
        let verdict = self.session.as_ref().map_or_else(Verdict::default, Session::verdict);
        Answer::Ran(RunAnswer { outcome, records: sink.delivered, state, verdict })
    }

    /// The host refusal of a command that needs an open session.
    fn closed() -> MappedFailure {
        MappedFailure::state("this session is closed: open another")
    }
}

/// The records, verdict and worker of one native session.
struct WorkerState {
    /// The command channel; `None` once the session is closed.
    commands: Option<Sender<Request>>,
    /// The worker thread; joined on close and drop.
    join: Option<JoinHandle<()>>,
    /// The records the run delivered, in order; kept after `close`. Those of `analyze_here` are its result's.
    records: Vec<Record>,
    /// The verdict of the completed run; `None` before one, while it is suspended and after a failed one.
    verdict: Option<Verdict>,
}

impl Drop for WorkerState {
    /// Releases the worker once when the Python object is dropped without `close`.
    fn drop(&mut self) {
        if let Some(commands) = self.commands.take() {
            let (answer, wait) = mpsc::channel();
            if commands.send(Request { command: Command::Close, answer }).is_ok() {
                let _ = wait.recv();
            }
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// The native session, opened once and used by the facade.
#[pyclass(module = "piperine._piperine", name = "_Session")]
pub(crate) struct NativeSession {
    /// The worker handle, the delivered records and the completed verdict.
    state: Mutex<WorkerState>,
    /// The top module's name, kept after `close`.
    top: String,
    /// How the design was built; kept after `close`.
    built_kind: String,
    /// The generated Rust source, when there is one; kept after `close`.
    built_source: Option<PathBuf>,
    /// Why the build was linked by the compiler's own linker, when it was.
    built_own_linker: Option<String>,
    /// The token an interrupt cancels, the session's own: nested in the caller's `cancel`, which stops the run too.
    interrupt: CancelToken,
}

impl NativeSession {
    /// Registers the session class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeSession>()
    }

    /// Opens the run `run` (or the sole or named package run) with `keywords` over the request.
    pub(crate) fn open(py: Python<'_>, project: Arc<Project>, run: Option<String>, keywords: &Bound<'_, PyDict>) -> PyResult<NativeSession> {
        let mut spec = KeywordOverrides::read(py, keywords)?.requested(py, &project, run.as_deref())?;
        let settings = Settings::from_environment().map_err(|error| FailureMap::raised(py, &Failure::Backend(error.to_string())))?;
        let interrupt = NativeSession::interrupted_by(&mut spec);
        NativeSession::opened(py, Command::Open { project, spec, settings }, interrupt)
    }

    /// Opens a session of `spec` on the design `design`, built already.
    pub(crate) fn on_design(py: Python<'_>, design: CompiledDesign, mut spec: RunSpec) -> PyResult<NativeSession> {
        let interrupt = NativeSession::interrupted_by(&mut spec);
        NativeSession::opened(py, Command::OpenDesign { design, spec }, interrupt)
    }

    /// The token of a new session of `spec`, put in its request: nested in the one the caller gave, which stays the caller's.
    fn interrupted_by(spec: &mut RunSpec) -> CancelToken {
        let interrupt = spec.options.cancel.take().map_or_else(CancelToken::new, |caller| caller.nested());
        spec.options.cancel = Some(interrupt.clone());
        interrupt
    }

    /// The session the command `opening` opens on a worker of its own, `interrupt` the token its request holds.
    fn opened(py: Python<'_>, opening: Command, interrupt: CancelToken) -> PyResult<NativeSession> {
        let (commands, receiver) = mpsc::channel();
        let join = SessionThread::start(receiver).map_err(|error| FailureMap::state(py, &format!("could not start the session worker: {error}")))?;
        let answer = NativeSession::wait(py, commands.clone(), opening)?;
        match answer {
            Answer::Opened(Ok(opened)) => Ok(NativeSession {
                state: Mutex::new(WorkerState { commands: Some(commands), join: Some(join), records: Vec::new(), verdict: None }),
                top: opened.top,
                built_kind: opened.built_kind,
                built_source: opened.built_source,
                built_own_linker: opened.built_own_linker,
                interrupt,
            }),
            Answer::Opened(Err(mapped)) => {
                drop(commands);
                let _ = join.join();
                Err(NativeSession::mapped(py, mapped))
            }
            _ => {
                drop(commands);
                let _ = join.join();
                Err(FailureMap::state(py, "the session worker gave no open reply"))
            }
        }
    }

    /// Sends one owned command and waits for its answer with the GIL released.
    fn wait(py: Python<'_>, commands: Sender<Request>, command: Command) -> PyResult<Answer> {
        let answer = py.allow_threads(move || {
            let (sender, receiver) = mpsc::channel();
            commands.send(Request { command, answer: sender }).map_err(|_| ())?;
            receiver.recv().map_err(|_| ())
        });
        answer.map_err(|()| FailureMap::state(py, "the session worker stopped"))
    }

    /// Sends the running call `call` and waits for its answer, showing `sink` each observation and reading the pending
    /// signals. An exception of the sink or of a signal handler cancels the run and is returned with the answer the run gave
    /// once it stopped; the cancel it made is taken back.
    fn running(&self, py: Python<'_>, commands: Sender<Request>, call: RunCall, sink: SinkCallables) -> PyResult<(RunAnswer, PyResult<()>)> {
        let stopped = || FailureMap::state(py, "the session worker stopped");
        let sink = PythonSink::new(sink);
        let (sender, mut receiver) = mpsc::channel();
        let (returned, returns) = mpsc::channel();
        let command = Command::Running { call, wanted: sink.wanted(), returned: returns };
        commands.send(Request { command, answer: sender }).map_err(|_| stopped())?;
        let mut wait = SignalWait::new(self.interrupt.clone());
        loop {
            match wait.receive(py, &mut receiver).ok_or_else(stopped)? {
                Answer::Observed(observation) => {
                    sink.deliver(py, &mut wait, observation);
                    // the worker is gone only when it panicked, which the next receive reports
                    let _ = returned.send(());
                }
                Answer::Ran(answer) => {
                    wait.restore();
                    return Ok((answer, wait.finish()));
                }
                _ => return Err(FailureMap::state(py, "the session worker gave no run reply")),
            }
        }
    }

    /// Runs `call` of the run itself: keeps its records, judges a finished run and raises what interrupted it, else its
    /// failure.
    fn advance(&self, py: Python<'_>, call: RunCall, sink: SinkCallables) -> PyResult<CallResult> {
        let mut state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        let (answer, interrupted) = self.running(py, commands, call, sink)?;
        state.records.extend(answer.records);
        match (&answer.outcome, answer.state) {
            (Ok(_), SessionState::Finished(_)) => state.verdict = Some(answer.verdict),
            (_, SessionState::Failed) => state.verdict = None,
            _ => {}
        }
        interrupted?;
        answer.outcome.map_err(|mapped| NativeSession::mapped(py, mapped))
    }

    /// The Python exception of a mapped failure.
    fn mapped(py: Python<'_>, mapped: MappedFailure) -> PyErr {
        FailureMap::mapped(py, &mapped)
    }

    /// The state, or the busy refusal of a second call in flight.
    fn locked(&self, py: Python<'_>) -> PyResult<MutexGuard<'_, WorkerState>> {
        self.state.try_lock().map_err(|_| FailureMap::state(py, "another operation is in flight on this session (a sink must not call the session it observes)"))
    }

    /// The command channel of an open session.
    fn commands(state: &WorkerState, py: Python<'_>) -> PyResult<Sender<Request>> {
        state.commands.as_ref().cloned().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))
    }

    /// Runs one action and maps its refusal.
    fn action(&self, py: Python<'_>, command: Command) -> PyResult<()> {
        let state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        match NativeSession::wait(py, commands, command)? {
            Answer::Action(Ok(())) => Ok(()),
            Answer::Action(Err(mapped)) => Err(NativeSession::mapped(py, mapped)),
            _ => Err(FailureMap::state(py, "the session worker gave no action reply")),
        }
    }
}

#[pymethods]
impl NativeSession {
    /// The top module's name.
    #[getter]
    fn top(&self) -> &str {
        &self.top
    }

    /// How the design was built and the generated source, when it was compiled or cached.
    #[getter]
    fn built(&self) -> (String, Option<PathBuf>, Option<String>) {
        (self.built_kind.clone(), self.built_source.clone(), self.built_own_linker.clone())
    }

    /// Whether `close` has released the Rust session.
    #[getter]
    fn closed(&self) -> bool {
        self.state.try_lock().map_or(false, |state| state.commands.is_none())
    }

    /// Releases the Rust session once; a second close is a no-op.
    fn close(&self, py: Python<'_>) -> PyResult<()> {
        let mut state = self.locked(py)?;
        let Some(commands) = state.commands.clone() else { return Ok(()) };
        match NativeSession::wait(py, commands, Command::Close)? {
            Answer::Closed => {}
            _ => return Err(FailureMap::state(py, "the session worker gave no close reply")),
        }
        state.commands = None;
        if let Some(join) = state.join.take() {
            let _ = join.join();
        }
        Ok(())
    }

    /// The records the run delivered, in delivery order; a snapshot never consumes them.
    #[getter]
    fn records(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeRecord>>> {
        let state = self.locked(py)?;
        NativeRecords::of(py, &state.records)
    }

    /// Runs the selected analysis to its end and returns its typed table: a transient from where it is. The records delivered
    /// so far stay available whether the run succeeds or fails; a run that has finished is the Rust refusal.
    fn run(&self, py: Python<'_>, sink: SinkCallables) -> PyResult<NativeTable> {
        match self.advance(py, RunCall::Run, sink)? {
            CallResult::Table(table) => Ok(NativeTable { table }),
            CallResult::Stop(_) => Err(FailureMap::state(py, "the session worker gave no table")),
        }
    }

    /// Runs the transient until one of `waits` fires or to `stop`, and suspends it there.
    #[pyo3(signature = (waits, stop, sink))]
    fn run_until(&self, py: Python<'_>, waits: &Bound<'_, PyAny>, stop: Option<f64>, sink: SinkCallables) -> PyResult<StopSections> {
        let waits = ControlArguments::waits(waits)?;
        match self.advance(py, RunCall::RunUntil { waits, stop }, sink)? {
            CallResult::Stop(stop) => ControlSections::stop(py, stop),
            CallResult::Table(_) => Err(FailureMap::state(py, "the session worker gave no stop")),
        }
    }

    /// Runs the analysis `keywords` describe at the last instant of the finished transient, printing `print`; gives its table
    /// and its records, which are not the run's.
    fn analyze_here(&self, py: Python<'_>, keywords: &Bound<'_, PyDict>, print: Vec<String>, sink: SinkCallables) -> PyResult<(NativeTable, Vec<Py<NativeRecord>>)> {
        KeywordOverrides::analysis_keys(py, keywords)?;
        let analysis = KeywordOverrides::read(py, keywords)?.analysis(py)?;
        let state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        let (answer, interrupted) = self.running(py, commands, RunCall::AnalyzeHere { analysis, print }, sink)?;
        interrupted?;
        match answer.outcome {
            Ok(CallResult::Table(table)) => Ok((NativeTable { table }, NativeRecords::of(py, &answer.records)?)),
            Ok(CallResult::Stop(_)) => Err(FailureMap::state(py, "the session worker gave no table")),
            Err(mapped) => Err(NativeSession::mapped(py, mapped)),
        }
    }

    /// Where the session is, as its name and instant.
    fn state(&self, py: Python<'_>) -> PyResult<StateSections> {
        let state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        match NativeSession::wait(py, commands, Command::State)? {
            Answer::State(Ok(found)) => Ok(ControlSections::state(found)),
            Answer::State(Err(mapped)) => Err(NativeSession::mapped(py, mapped)),
            _ => Err(FailureMap::state(py, "the session worker gave no state reply")),
        }
    }

    /// The rows so far.
    fn table(&self, py: Python<'_>) -> PyResult<NativeTable> {
        let state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        match NativeSession::wait(py, commands, Command::Table)? {
            Answer::Table(Ok(table)) => Ok(NativeTable { table }),
            Answer::Table(Err(mapped)) => Err(NativeSession::mapped(py, mapped)),
            _ => Err(FailureMap::state(py, "the session worker gave no table reply")),
        }
    }

    /// The value of `path` at the instant the session is at.
    fn read(&self, py: Python<'_>, path: &str) -> PyResult<Py<PyAny>> {
        let state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        match NativeSession::wait(py, commands, Command::Read { path: path.to_string() })? {
            Answer::Cell(Ok(cell)) => PythonValue::of_cell(py, &cell),
            Answer::Cell(Err(mapped)) => Err(NativeSession::mapped(py, mapped)),
            _ => Err(FailureMap::state(py, "the session worker gave no value reply")),
        }
    }

    /// What the design declares: every param with its exact value, `where` text and structural
    /// flag, the top's ports, and every record stream. No analysis runs.
    fn metadata(&self, py: Python<'_>) -> PyResult<NativeMetadata> {
        let state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        match NativeSession::wait(py, commands, Command::Metadata)? {
            Answer::Metadata(Ok(metadata)) => Ok(NativeMetadata { metadata }),
            Answer::Metadata(Err(mapped)) => Err(NativeSession::mapped(py, mapped)),
            _ => Err(FailureMap::state(py, "the session worker gave no metadata reply")),
        }
    }

    /// What the run gives beside its table: the report of a noise run, the Fourier tables of a run with the key
    /// `fourier`, how the steps of a transient were spent as `(protocol counts, analog counts)` by name, and the gradients of a
    /// run with the key `gradients`. Before the run and for any other analysis the report and the counts are `None` and there
    /// is no table; without the key the gradients are `None`.
    #[getter]
    fn outcome(&self, py: Python<'_>) -> PyResult<OutcomeSections> {
        let state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        match NativeSession::wait(py, commands, Command::Outcome)? {
            Answer::Outcome(Ok(outcome)) => Ok(StatisticsSnapshot::sections(&outcome)),
            Answer::Outcome(Err(mapped)) => Err(NativeSession::mapped(py, mapped)),
            _ => Err(FailureMap::state(py, "the session worker gave no outcome reply")),
        }
    }

    /// Gives the node port `port` of the top the source `source` before the run: its DC value,
    /// AC stimulus and piecewise-linear corners. A later call replaces the earlier one; a
    /// refusal leaves the session as it was.
    fn source(&self, py: Python<'_>, port: &str, source: &NativeNodeSource) -> PyResult<()> {
        self.action(py, Command::Source { port: port.to_string(), source: source.source.clone() })
    }

    /// Drives the discrete `in` port or the sourced node port `port` of the top with `value` at `at`; a `str` is read as
    /// the port's type reads it.
    fn drive(&self, py: Python<'_>, port: &str, value: &Bound<'_, PyAny>, at: &Bound<'_, PyAny>) -> PyResult<()> {
        let value = ControlArguments::value(value, "drive")?;
        let at = ControlArguments::at(at)?;
        self.action(py, Command::Drive { port: port.to_string(), value, at })
    }

    /// Sets the param `path` to `value` at `at`; a `str` is read as the param's type reads it.
    fn set(&self, py: Python<'_>, path: &str, value: &Bound<'_, PyAny>, at: &Bound<'_, PyAny>) -> PyResult<()> {
        // `None` is the `none` of an `Option` param, the text the param's type reads
        let value = if value.is_none() { HostValue::Text("None".to_string()) } else { ControlArguments::value(value, "set")? };
        let at = ControlArguments::at(at)?;
        self.action(py, Command::Set { path: path.to_string(), value, at })
    }

    /// Lets the host force `node` later; said before the run.
    fn forceable(&self, py: Python<'_>, node: &str) -> PyResult<()> {
        self.action(py, Command::Forceable { node: node.to_string() })
    }

    /// Forces the carrier or forceable node `path` to `value` from `at` until its release.
    fn force(&self, py: Python<'_>, path: &str, value: &Bound<'_, PyAny>, at: &Bound<'_, PyAny>) -> PyResult<()> {
        let value = ControlArguments::value(value, "force")?;
        let at = ControlArguments::at(at)?;
        self.action(py, Command::Force { path: path.to_string(), value, at })
    }

    /// Releases the force on `path` at `at`.
    fn release(&self, py: Python<'_>, path: &str, at: &Bound<'_, PyAny>) -> PyResult<()> {
        let at = ControlArguments::at(at)?;
        self.action(py, Command::Release { path: path.to_string(), at })
    }

    /// Moves the stop of a finished transient to `stop`; its verdict is that of a run that has not ended again.
    fn continue_to(&self, py: Python<'_>, stop: f64) -> PyResult<()> {
        let mut state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        match NativeSession::wait(py, commands, Command::ContinueTo { stop })? {
            Answer::Action(Ok(())) => {
                state.verdict = None;
                Ok(())
            }
            Answer::Action(Err(mapped)) => Err(NativeSession::mapped(py, mapped)),
            _ => Err(FailureMap::state(py, "the session worker gave no action reply")),
        }
    }

    /// Narrows the session's record streams to `streams` before the run.
    fn subscribe(&self, py: Python<'_>, streams: Vec<String>) -> PyResult<()> {
        self.action(py, Command::Subscribe { streams })
    }

    /// The verdict of the completed run; before one, or after a failed one, a `HostError`.
    fn verdict(&self, py: Python<'_>) -> PyResult<NativeVerdict> {
        let state = self.locked(py)?;
        state
            .verdict
            .as_ref()
            .map(|verdict| NativeVerdict { verdict: verdict.clone() })
            .ok_or_else(|| FailureMap::state(py, "no verdict: the session has not completed a run"))
    }

    /// A readable summary of the open session.
    fn __repr__(&self) -> String {
        format!("Session(top={:?}, closed={})", self.top, self.closed())
    }
}

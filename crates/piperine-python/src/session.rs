//! The native session: one Rust `Session` opened from a project, a run selection and the Python
//! keyword overrides. The backend keyword, the environment, the run table's key and `rust` are
//! read in that order through the host's own selection (T5), and the selected backend is written
//! back into the request before the session opens, exactly as the command line does.
//!
//! The Rust session lives on its own worker thread: every call sends one owned command and waits
//! with the GIL released, so other Python threads run while a native build or simulation works.
//! One operation is in flight per session; a second call sees the busy state before a command is
//! sent. No Python callback enters a solver iteration, and a native call cannot be interrupted
//! before it returns: cancellation remains with `host-iii`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

use piperine_api::noise::NoiseReport;
use piperine_api::{
    ApiProject, ApiVerdict, Metadata, NodeSource, ParamValue, Record, RunSpec, RuntimeSelection, SelectionError, Session,
    SessionBuilt, Settings, Table, TransientStatistics,
};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt};

use crate::analyses::NativeNoiseReport;
use crate::failure::{FailureMap, MappedFailure};
use crate::metadata::NativeMetadata;
use crate::record::{NativeRecord, NativeRecords, RecordCollector};
use crate::request::KeywordOverrides;
use crate::source::NativeNodeSource;
use crate::table::NativeTable;
use crate::verdict::NativeVerdict;

/// One command the Python side sends to the session worker.
enum Command {
    /// Open the selected request on the project.
    Open {
        /// The project the worker opens the session from.
        project: Arc<ApiProject>,
        /// The validated request with its selected backend.
        spec: RunSpec,
        /// The runtime settings.
        settings: Settings,
    },
    /// Run the selected analysis once.
    Run,
    /// Read the design's metadata.
    Metadata,
    /// Read the step counts of a completed transient.
    Statistics,
    /// Read the report of a completed noise run.
    NoiseReport,
    /// Give a top node port a source.
    Source {
        /// The node port.
        port: String,
        /// The source.
        source: NodeSource,
    },
    /// Change a top node port at a time.
    SourceAt {
        /// The node port.
        port: String,
        /// The value.
        value: f64,
        /// The time.
        at: f64,
    },
    /// Drive a top input.
    Drive {
        /// The port.
        port: String,
        /// The value.
        value: ParamValue,
        /// The time.
        at: f64,
    },
    /// Drive a top `Logic<N>` input with a pattern.
    DrivePattern {
        /// The port.
        port: String,
        /// The four-state pattern.
        pattern: String,
        /// The time.
        at: f64,
    },
    /// Set a param at a time.
    SetAt {
        /// The param path.
        path: String,
        /// The value.
        value: f64,
        /// The time.
        at: f64,
    },
    /// Set a param from text.
    SetText {
        /// The param path.
        path: String,
        /// The text.
        text: String,
    },
    /// Narrow the record streams.
    Subscribe {
        /// The stream names.
        streams: Vec<String>,
    },
    /// Release the Rust session.
    Close,
}

/// What a successful open gives the Python side.
struct OpenedSession {
    /// The top module's name.
    top: String,
    /// The selected backend's name.
    backend: String,
    /// `compiled`, `cached` or `interpreted`.
    built_kind: String,
    /// The generated Rust source, when the design was compiled or found in the cache.
    built_source: Option<PathBuf>,
}

/// One owned answer from the session worker.
enum Answer {
    /// The open result.
    Opened(Result<OpenedSession, MappedFailure>),
    /// The run result and the records delivered, in order.
    Run {
        /// The table, or why the run failed.
        outcome: Result<Table, MappedFailure>,
        /// The records delivered so far.
        records: Vec<Record>,
    },
    /// The design's metadata.
    Metadata(Result<Metadata, MappedFailure>),
    /// The step counts of a completed transient, when the run was one.
    Statistics(Result<Option<StatisticsSnapshot>, MappedFailure>),
    /// The noise report, when the run took one.
    NoiseReport(Result<Option<NoiseReport>, MappedFailure>),
    /// An action's result.
    Action(Result<(), MappedFailure>),
    /// The worker released the session.
    Closed,
}

/// The counts of one transient as owned numbers, by name: the protocol's count of its steps and the
/// analog side's count of its attempts.
struct StatisticsSnapshot {
    /// The protocol's counts: accepted steps, instants run, steps retaken, zero-width solves.
    steps: HashMap<&'static str, u64>,
    /// The analog side's counts: iterations, accepted and rejected attempts and their causes, jump steps.
    analog: HashMap<&'static str, u64>,
}

impl StatisticsSnapshot {
    /// The counts of `statistics`.
    fn of(statistics: &TransientStatistics) -> StatisticsSnapshot {
        let steps = statistics.steps();
        let analog = statistics.analog();
        StatisticsSnapshot {
            steps: HashMap::from([("accepted", steps.accepted()), ("instants", steps.instants_run()), ("retaken", steps.retaken()), ("zero_width_solves", steps.zero_width_solves())]),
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
            if answer.send(self.handle(command)).is_err() {
                return;
            }
            if closing {
                return;
            }
        }
    }

    /// The answer to one command.
    fn handle(&mut self, command: Command) -> Answer {
        match command {
            Command::Open { project, spec, settings } => Answer::Opened(self.open(&project, &spec, &settings)),
            Command::Run => self.run(),
            Command::Metadata => Answer::Metadata(self.session.as_ref().map_or_else(|| Err(SessionThread::closed()), |session| Ok(session.metadata()))),
            Command::Statistics => Answer::Statistics(self.session.as_ref().map_or_else(|| Err(SessionThread::closed()), |session| Ok(session.statistics().map(StatisticsSnapshot::of)))),
            Command::NoiseReport => Answer::NoiseReport(
                self.session.as_ref().map_or_else(|| Err(SessionThread::closed()), |session| Ok(session.noise_report().cloned())),
            ),
            Command::Source { port, source } => Answer::Action(self.session.as_mut().map_or_else(|| Err(SessionThread::closed()), |session| session.source(&port, source).map_err(|failure| MappedFailure::of(&failure)))),
            Command::SourceAt { port, value, at } => Answer::Action(self.session.as_mut().map_or_else(|| Err(SessionThread::closed()), |session| session.source_at(&port, value, at).map_err(|failure| MappedFailure::of(&failure)))),
            Command::Drive { port, value, at } => Answer::Action(self.session.as_mut().map_or_else(|| Err(SessionThread::closed()), |session| session.drive(&port, value, at).map_err(|failure| MappedFailure::of(&failure)))),
            Command::DrivePattern { port, pattern, at } => Answer::Action(self.session.as_mut().map_or_else(|| Err(SessionThread::closed()), |session| session.drive_pattern(&port, &pattern, at).map_err(|failure| MappedFailure::of(&failure)))),
            Command::SetAt { path, value, at } => Answer::Action(self.session.as_mut().map_or_else(|| Err(SessionThread::closed()), |session| session.set_at(&path, value, at).map_err(|failure| MappedFailure::of(&failure)))),
            Command::SetText { path, text } => Answer::Action(self.session.as_mut().map_or_else(|| Err(SessionThread::closed()), |session| session.set_text(&path, &text).map_err(|failure| MappedFailure::of(&failure)))),
            Command::Subscribe { streams } => Answer::Action(self.session.as_mut().map_or_else(|| Err(SessionThread::closed()), |session| {
                let names: Vec<&str> = streams.iter().map(String::as_str).collect();
                session.subscribe(&names).map_err(|failure| MappedFailure::of(&failure))
            })),
            Command::Close => {
                self.session = None;
                Answer::Closed
            }
        }
    }

    /// Opens the session on the worker and keeps its names and build provenance.
    fn open(&mut self, project: &ApiProject, spec: &RunSpec, settings: &Settings) -> Result<OpenedSession, MappedFailure> {
        let session = Session::open(project, spec, settings).map_err(|failure| MappedFailure::of(&failure))?;
        let (built_kind, built_source) = match session.built() {
            SessionBuilt::Compiled { source } => ("compiled".to_string(), Some(source)),
            SessionBuilt::Cached { source } => ("cached".to_string(), Some(source)),
            SessionBuilt::Interpreted => ("interpreted".to_string(), None),
        };
        let opened = OpenedSession { top: session.top().to_string(), backend: session.backend().name().to_string(), built_kind, built_source };
        self.session = Some(session);
        Ok(opened)
    }

    /// Runs the analysis once, with an owned collector for the delivered records.
    fn run(&mut self) -> Answer {
        let Some(session) = self.session.as_mut() else {
            return Answer::Run { outcome: Err(SessionThread::closed()), records: Vec::new() };
        };
        let collector = Rc::new(RefCell::new(RecordCollector::new()));
        let outcome = session.run(collector.clone()).map_err(|failure| MappedFailure::of(&failure));
        let records = collector.borrow().records().to_vec();
        Answer::Run { outcome, records }
    }

    /// The host refusal of a command that needs an open session.
    fn closed() -> MappedFailure {
        MappedFailure::state("this session is closed: open another")
    }
}

/// The records, verdict and worker of one native session.
struct SessionState {
    /// The command channel; `None` once the session is closed.
    commands: Option<Sender<Request>>,
    /// The worker thread; joined on close and drop.
    join: Option<JoinHandle<()>>,
    /// The records the run delivered, in order; kept after `close`.
    records: Vec<Record>,
    /// The verdict of the completed run; `None` before one and after a failed one.
    verdict: Option<ApiVerdict>,
}

impl Drop for SessionState {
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
    state: Mutex<SessionState>,
    /// The top module's name, kept after `close`.
    top: String,
    /// The selected backend's name, kept after `close`.
    backend: String,
    /// How the design was built; kept after `close`.
    built_kind: String,
    /// The generated Rust source, when there is one; kept after `close`.
    built_source: Option<PathBuf>,
}

impl NativeSession {
    /// Registers the session class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeSession>()
    }

    /// Opens the run `run` (or the sole or named package run) with `keywords` over the request.
    pub(crate) fn open(py: Python<'_>, project: Arc<ApiProject>, run: Option<String>, keywords: &Bound<'_, PyDict>) -> PyResult<NativeSession> {
        let keyword = KeywordOverrides::read(py, keywords)?;
        let spec = project.request(run.as_deref(), &keyword.overrides).map_err(|failure| FailureMap::keyword(py, &failure))?;
        let selection = RuntimeSelection::from_environment(keyword.backend.as_deref(), spec.backend.as_deref()).map_err(|error| match error {
            SelectionError::Flag(failure) => FailureMap::keyword(py, &failure),
            SelectionError::Other(failure) => FailureMap::raised(py, &failure),
        })?;
        let mut spec = spec;
        spec.backend = Some(selection.backend.name().to_string());
        let (commands, receiver) = mpsc::channel();
        let join = SessionThread::start(receiver).map_err(|error| FailureMap::state(py, &format!("could not start the session worker: {error}")))?;
        let answer = NativeSession::wait(py, commands.clone(), Command::Open { project, spec, settings: selection.settings })?;
        match answer {
            Answer::Opened(Ok(opened)) => Ok(NativeSession {
                state: Mutex::new(SessionState { commands: Some(commands), join: Some(join), records: Vec::new(), verdict: None }),
                top: opened.top,
                backend: opened.backend,
                built_kind: opened.built_kind,
                built_source: opened.built_source,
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

    /// The Python exception of a mapped failure.
    fn mapped(py: Python<'_>, mapped: MappedFailure) -> PyErr {
        match FailureMap::create(py, &mapped) {
            Ok(exception) => PyErr::from_value(exception.into_bound(py)),
            Err(error) => error,
        }
    }

    /// The state, or the busy refusal of a second call in flight.
    fn locked(&self, py: Python<'_>) -> PyResult<MutexGuard<'_, SessionState>> {
        self.state.try_lock().map_err(|_| FailureMap::state(py, "another operation is in flight on this session"))
    }

    /// The command channel of an open session.
    fn commands(state: &SessionState, py: Python<'_>) -> PyResult<Sender<Request>> {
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

    /// The `ParamValue` a Python drive value spells: a bool, an integer or a real.
    fn drive_value(value: &Bound<'_, PyAny>) -> PyResult<ParamValue> {
        // a NumPy scalar (`numpy.bool_`, `numpy.int64`) reads as the Python scalar it is: a table cell is one
        let numpy_bool = value.get_type().name().is_ok_and(|name| name == "bool_" || name == "bool");
        if value.is_instance_of::<PyBool>() || numpy_bool {
            return value.is_truthy().map(ParamValue::Bool);
        }
        if value.is_instance_of::<PyInt>() || value.hasattr("__index__")? {
            let index = if value.is_instance_of::<PyInt>() { value.clone() } else { value.call_method0("__index__")? };
            let integer: i64 = index.extract().map_err(|_| PyTypeError::new_err("drive() takes an integer of at most 64 bits"))?;
            return Ok(ParamValue::Integer(integer));
        }
        if value.is_instance_of::<PyFloat>() || value.hasattr("__float__")? {
            return value.extract::<f64>().map(ParamValue::Real);
        }
        Err(PyTypeError::new_err("drive() takes a bool, an integer or a real"))
    }
}

#[pymethods]
impl NativeSession {
    /// The top module's name.
    #[getter]
    fn top(&self) -> &str {
        &self.top
    }

    /// The backend the design runs on.
    #[getter]
    fn backend(&self) -> &str {
        &self.backend
    }

    /// How the design was built and the generated source, when it was compiled or cached.
    #[getter]
    fn built(&self) -> (String, Option<PathBuf>) {
        (self.built_kind.clone(), self.built_source.clone())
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

    /// Runs the selected analysis once and returns its typed table. The records delivered so far
    /// stay available whether the run succeeds or fails; a second run is the Rust refusal.
    fn run(&self, py: Python<'_>) -> PyResult<NativeTable> {
        let mut state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        match NativeSession::wait(py, commands, Command::Run)? {
            Answer::Run { outcome, records } => {
                if !records.is_empty() {
                    state.records = records;
                }
                match outcome {
                    Ok(table) => {
                        state.verdict = Some(ApiVerdict::judge(&state.records));
                        Ok(NativeTable { table })
                    }
                    Err(mapped) => Err(NativeSession::mapped(py, mapped)),
                }
            }
            _ => Err(FailureMap::state(py, "the session worker gave no run reply")),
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

    /// How the steps of this session's transient were spent, as `(protocol counts, analog counts)`
    /// by name; `None` before the run and for any other analysis.
    #[getter]
    fn statistics(&self, py: Python<'_>) -> PyResult<Option<(HashMap<&'static str, u64>, HashMap<&'static str, u64>)>> {
        let state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        match NativeSession::wait(py, commands, Command::Statistics)? {
            Answer::Statistics(Ok(snapshot)) => Ok(snapshot.map(|snapshot| (snapshot.steps, snapshot.analog))),
            Answer::Statistics(Err(mapped)) => Err(NativeSession::mapped(py, mapped)),
            _ => Err(FailureMap::state(py, "the session worker gave no statistics reply")),
        }
    }

    /// The report of the noise run this session took: its rows, totals and groups; `None` before
    /// the run and for any other analysis.
    #[getter]
    fn noise_report(&self, py: Python<'_>) -> PyResult<Option<NativeNoiseReport>> {
        let state = self.locked(py)?;
        let commands = NativeSession::commands(&state, py)?;
        match NativeSession::wait(py, commands, Command::NoiseReport)? {
            Answer::NoiseReport(Ok(report)) => Ok(report.map(|report| NativeNoiseReport { report })),
            Answer::NoiseReport(Err(mapped)) => Err(NativeSession::mapped(py, mapped)),
            _ => Err(FailureMap::state(py, "the session worker gave no noise report reply")),
        }
    }

    /// Gives the node port `port` of the top the source `source` before the run: its DC value,
    /// AC stimulus and piecewise-linear corners. A later call replaces the earlier one; a
    /// refusal leaves the session as it was.
    fn source(&self, py: Python<'_>, port: &str, source: &NativeNodeSource) -> PyResult<()> {
        self.action(py, Command::Source { port: port.to_string(), source: source.source.clone() })
    }

    /// Changes the node port `port` to `value` at time `at`, the source's jump. The port must
    /// already have a source; a refusal leaves the session as it was.
    fn source_at(&self, py: Python<'_>, port: &str, value: f64, at: f64) -> PyResult<()> {
        self.action(py, Command::SourceAt { port: port.to_string(), value, at })
    }

    /// Drives the discrete `in` port `port` of the top with `value` at `at`: before the run for
    /// `at = 0`, else a commit at that transient time. The value must be a bool, an integer or a
    /// real, each as `drive` reads it.
    fn drive(&self, py: Python<'_>, port: &str, value: &Bound<'_, PyAny>, at: f64) -> PyResult<()> {
        let chosen = NativeSession::drive_value(value)?;
        self.action(py, Command::Drive { port: port.to_string(), value: chosen, at })
    }

    /// Drives the `Logic<N>` input `port` of the top with the four-state `pattern` at `at`.
    fn drive_pattern(&self, py: Python<'_>, port: &str, pattern: &str, at: f64) -> PyResult<()> {
        self.action(py, Command::DrivePattern { port: port.to_string(), pattern: pattern.to_string(), at })
    }

    /// Sets the param `path` to `value` at time `at`.
    fn set_at(&self, py: Python<'_>, path: &str, value: f64, at: f64) -> PyResult<()> {
        self.action(py, Command::SetAt { path: path.to_string(), value, at })
    }

    /// Sets the param `path` to `text`, read as its type reads it, before the run.
    fn set_text(&self, py: Python<'_>, path: &str, text: &str) -> PyResult<()> {
        self.action(py, Command::SetText { path: path.to_string(), text: text.to_string() })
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
        format!("Session(top={:?}, backend={:?}, closed={})", self.top, self.backend, self.closed())
    }
}

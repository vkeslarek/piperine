//! The native batch calls: `_Project.sweep`, `monte_carlo` and `optimize` over the Rust `Batch`. A call builds the request of
//! the run with the keywords over it, lays the arguments of the batch over its batch keys, builds one `CompiledDesign` and runs
//! the batch with the GIL released. Each point reaches the Python callback with the GIL, on the calling thread, in index order.
//!
//! The batch runs on a thread of its own while the calling thread waits ([`SignalWait`]). It is stopped by one `CancelToken`,
//! the request's own `cancel` or a fresh one: a signal whose handler raises cancels it, which stops a point inside its
//! analysis, and the exception is raised once the batch has returned; an exception of the callback does the same.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use piperine_api::{
    Batch, BatchOptions, BatchReport, BatchSink, CancelToken, CheckVerdict, Combine, CompiledDesign, Distribution, DrawOutcome, DrawScope, Failure, FastPoints, UncheckedDraws,
    HostValue, Method, MonteCarlo, MonteCarloReport, Objective, Optimize, OptimizeReport, OptimizeStop, PointResult, Project, RunSpec, Settings,
    Spread, Sweep, SweepAxis, SweptReport, Table, Vary,
};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyString, PyTuple};

use crate::failure::{FailureMap, MappedFailure};
use crate::record::{NativeRecord, NativeRecords};
use crate::request::KeywordOverrides;
use crate::session::{OutcomeSections, StatisticsSnapshot};
use crate::signal_wait::SignalWait;
use crate::table::NativeTable;
use crate::value::PythonValue;
use crate::verdict::NativeVerdict;

/// The arguments of one batch method, by name: the facade gives only the ones that are not `None`.
struct BatchArguments<'py> {
    /// The mapping the facade built.
    given: Bound<'py, PyDict>,
}

impl<'py> BatchArguments<'py> {
    /// The argument `name` read as `T`, `None` when it was not given; a value of another shape is `P0010` naming what `name`
    /// takes.
    fn read<T: FromPyObject<'py>>(&self, name: &str, wanted: &str) -> PyResult<Option<T>> {
        let py = self.given.py();
        match self.given.get_item(name)? {
            Some(value) => value.extract().map(Some).map_err(|_| PyBatch::refused(py, format!("the argument `{name}` needs {wanted}"))),
            None => Ok(None),
        }
    }

    /// The axes of a sweep, each the tuple `Axis` makes.
    fn axes(&self) -> PyResult<Option<Vec<SweepAxis>>> {
        let Some(given) = self.read::<Vec<Bound<'py, PyTuple>>>("axes", "a sequence of `piperine.Axis`")? else { return Ok(None) };
        if given.is_empty() {
            return Err(PyBatch::refused(self.given.py(), "the argument `axes` needs at least one axis".to_string()));
        }
        given.iter().map(BatchArguments::axis).collect::<PyResult<Vec<_>>>().map(Some)
    }

    /// One axis: `("linear", param, from, to, step)`, `("values", param, values)` or `("log", param, from, to, points)`.
    fn axis(given: &Bound<'py, PyTuple>) -> PyResult<SweepAxis> {
        let py = given.py();
        let kind: String = given.get_item(0)?.extract()?;
        let malformed = |_| PyBatch::refused(py, format!("a `{kind}` axis has a value of the wrong kind: a param path, then numbers"));
        match kind.as_str() {
            "linear" => {
                let (_, param, from, to, step): (String, String, f64, f64, f64) = given.extract().map_err(malformed)?;
                (2..5).try_for_each(|at| KeywordOverrides::refuse_rounded(&given.get_item(at)?))?;
                Ok(SweepAxis::Linear { param, from, to, step })
            }
            "log" => {
                let (_, param, from, to, points): (String, String, f64, f64, u32) = given.extract().map_err(malformed)?;
                (2..4).try_for_each(|at| KeywordOverrides::refuse_rounded(&given.get_item(at)?))?;
                Ok(SweepAxis::Log { param, from, to, points })
            }
            "values" => {
                let (_, param, values): (String, String, Vec<Bound<'py, PyAny>>) = given.extract().map_err(malformed)?;
                let values = values.iter().map(BatchArguments::host_value).collect::<PyResult<Vec<_>>>()?;
                Ok(SweepAxis::Values { param, values })
            }
            other => Err(PyBatch::refused(py, format!("`{other}` is no kind of axis: `linear`, `values` or `log`"))),
        }
    }

    /// The `HostValue` a Python value spells: a bool, a text, an integer or a real; a NumPy scalar as the scalar it is.
    fn host_value(value: &Bound<'py, PyAny>) -> PyResult<HostValue> {
        let py = value.py();
        let numpy_bool = value.get_type().name().is_ok_and(|name| name == "bool_" || name == "bool");
        if value.is_instance_of::<PyBool>() || numpy_bool {
            return value.is_truthy().map(HostValue::Bool);
        }
        if value.is_instance_of::<PyString>() {
            return value.extract().map(HostValue::Text);
        }
        if value.is_none() {
            return Ok(HostValue::Text("None".to_string()));
        }
        if value.hasattr("__index__")? {
            let index = value.call_method0("__index__")?;
            let integer = index.extract().map_err(|_| PyBatch::refused(py, "an axis value is a whole number of at most 128 bits".to_string()))?;
            return Ok(HostValue::Integer(integer));
        }
        value.extract().map(HostValue::Real).map_err(|_| PyBatch::refused(py, "an axis value is a bool, a number or a text".to_string()))
    }

    /// The drawn params of a Monte Carlo run, in the order the mapping gives them.
    fn vary(&self) -> PyResult<Option<Vec<Vary>>> {
        let Some(given) = self.read::<Vec<(String, Bound<'py, PyTuple>)>>("vary", "a mapping of param to `piperine.normal` or `piperine.uniform`")? else {
            return Ok(None);
        };
        given.into_iter().map(|(param, distribution)| BatchArguments::varied(param, &distribution)).collect::<PyResult<Vec<_>>>().map(Some)
    }

    /// One drawn param, from the `(kind, rel, sigma, lo, hi, per)` its `Distribution` makes.
    fn varied(param: String, given: &Bound<'py, PyTuple>) -> PyResult<Vary> {
        let py = given.py();
        let (kind, relative, absolute, lo, hi, per): (String, Option<f64>, Option<f64>, Option<f64>, Option<f64>, Option<String>) =
            given.extract().map_err(|_| PyBatch::refused(py, format!("`{param}`: a distribution has numbers for `rel`, `sigma`, `lo`, `hi` and a text for `per`")))?;
        let spread = match (relative, absolute) {
            (Some(relative), None) => Some(Spread::Relative(relative)),
            (None, Some(absolute)) => Some(Spread::Absolute(absolute)),
            _ => None,
        };
        let distribution = match (kind.as_str(), spread, lo, hi) {
            ("normal", Some(spread), None, None) => Distribution::Normal { spread },
            ("uniform", Some(spread), None, None) => Distribution::UniformAround { spread },
            ("uniform", None, Some(lo), Some(hi)) if relative.is_none() && absolute.is_none() => Distribution::Uniform { lo, hi },
            ("normal", ..) => return Err(PyBatch::refused(py, format!("`{param}`: a normal distribution takes one of `rel` and `sigma`"))),
            _ => return Err(PyBatch::refused(py, format!("`{param}`: a uniform distribution takes `lo` with `hi`, or one of `rel` and `sigma`"))),
        };
        let per = match per.as_deref() {
            None | Some("instance") => DrawScope::Instance,
            Some("global") => DrawScope::Global,
            Some(other) => return Err(PyBatch::refused(py, format!("`{param}`: `per` is `instance` or `global`, not `{other}`"))),
        };
        Ok(Vary { param, distribution, per })
    }

    /// How several objectives make one score.
    fn combine(&self) -> PyResult<Option<Combine>> {
        match self.read::<String>("combine", "`worst` or `sum`")?.as_deref() {
            None => Ok(None),
            Some("worst") => Ok(Some(Combine::WorstMargin)),
            Some("sum") => Ok(Some(Combine::Sum)),
            Some(other) => Err(PyBatch::refused(self.given.py(), format!("`combine` is `worst` or `sum`, not `{other}`"))),
        }
    }

    /// How the search goes.
    fn method(&self) -> PyResult<Option<Method>> {
        match self.read::<String>("method", "`nelder-mead` or `gradient`")?.as_deref() {
            None => Ok(None),
            Some("nelder-mead") => Ok(Some(Method::NelderMead)),
            Some("gradient") => Ok(Some(Method::Gradient)),
            Some(other) => Err(PyBatch::refused(self.given.py(), format!("`method` is `nelder-mead` or `gradient`, not `{other}`"))),
        }
    }

    /// What a candidate is scored by.
    fn objective(&self) -> PyResult<Option<Objective>> {
        match self.read::<String>("objective", "`targets` or `yield`")?.as_deref() {
            None => Ok(None),
            Some("targets") => Ok(Some(Objective::Targets)),
            Some("yield") => Ok(Some(Objective::Yield)),
            Some(other) => Err(PyBatch::refused(self.given.py(), format!("`objective` is `targets` or `yield`, not `{other}`"))),
        }
    }
}

/// What the thread of a batch tells the calling thread.
enum BatchMessage {
    /// A point is done, in the order of the points; the thread waits until it is answered.
    Point {
        /// The number of the point.
        index: u32,
        /// The value of each param the point sets.
        values: Vec<(String, HostValue)>,
        /// What its run gave, or why it has none.
        result: Result<PointResult, MappedFailure>,
    },
    /// The batch returned.
    Done(Result<BatchReport, Failure>),
}

/// The sink the batch is lent on its own thread: each point goes to the calling thread, which the batch waits for, so that a
/// token the callback cancels stops the batch before its next point.
struct PointRelay {
    /// Where the points go.
    messages: Sender<BatchMessage>,
    /// Where the calling thread says it is done with one.
    answers: Receiver<()>,
}

impl BatchSink for PointRelay {
    /// Hands the point over and waits. A caller that is gone answers nothing and waits for nothing.
    fn point(&mut self, index: u32, values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let result = result.as_ref().map(Clone::clone).map_err(MappedFailure::of);
        if self.messages.send(BatchMessage::Point { index, values: values.to_vec(), result }).is_ok() {
            // an error here is the caller gone, which the batch's token already answers
            let _ = self.answers.recv();
        }
    }
}

/// One batch call: the request of its run, the arguments of its batch and what it lends the batch.
pub(crate) struct PyBatch<'py> {
    /// The project the design is built from.
    project: Arc<Project>,
    /// The request of the run, the keywords over it.
    spec: RunSpec,
    /// The arguments of the batch method.
    arguments: BatchArguments<'py>,
    /// The batch's token.
    token: CancelToken,
    /// The host's callback.
    on_point: Option<Py<PyAny>>,
}

impl<'py> PyBatch<'py> {
    /// The call of the run `run` of `project` with `keywords` over its request and `arguments` for its batch.
    pub(crate) fn prepared(
        project: &Arc<Project>,
        run: Option<String>,
        arguments: &Bound<'py, PyDict>,
        on_point: Option<Py<PyAny>>,
        keywords: &Bound<'py, PyDict>,
    ) -> PyResult<PyBatch<'py>> {
        let py = arguments.py();
        let mut spec = KeywordOverrides::read(py, keywords)?.requested(py, project, run.as_deref())?;
        let arguments = BatchArguments { given: arguments.clone() };
        if let Some(jobs) = arguments.read::<usize>("jobs", "a whole number of at least 1")? {
            if jobs == 0 {
                return Err(PyBatch::refused(py, "`jobs` is at least 1".to_string()));
            }
            spec.jobs = Some(jobs);
        }
        let token = spec.options.cancel.clone().unwrap_or_default();
        spec.options.cancel = Some(token.clone());
        Ok(PyBatch { project: Arc::clone(project), spec, arguments, token, on_point })
    }

    /// The one table of a sweep over `axes`, or over the run's `sweeps` key.
    pub(crate) fn sweep(mut self) -> PyResult<NativeTable> {
        let py = self.arguments.given.py();
        if let Some(axes) = self.arguments.axes()? {
            self.spec.sweep = Some(Sweep { axes });
        }
        match self.batch()? {
            Some(batch @ Batch::Sweep(_)) => match self.run(&batch)? {
                BatchReport::Sweep(report) => Ok(NativeTable { table: report.table }),
                _ => Err(PyBatch::other_report(py)),
            },
            Some(_) => Err(PyBatch::refused(py, format!("run `{}` asks more than a sweep: `sweep` gives the one table of a sweep", self.spec.name))),
            None => Err(PyBatch::refused(py, format!("run `{}` asks no sweep: give `axes=` or a `sweeps` key", self.spec.name))),
        }
    }

    /// The report of a Monte Carlo run of the run's `mc` and `vary` keys, the arguments over them; over `axes` or the run's
    /// `sweeps` key, a list of one `(values, report)` for each point of the grid, in order.
    pub(crate) fn monte_carlo(mut self) -> PyResult<Py<PyAny>> {
        let py = self.arguments.given.py();
        if let Some(axes) = self.arguments.axes()? {
            self.spec.sweep = Some(Sweep { axes });
        }
        self.spec.monte_carlo = self.drawn()?;
        match self.batch()? {
            Some(batch @ (Batch::MonteCarlo(_) | Batch::SweptMonteCarlo { .. })) => match self.run(&batch)? {
                BatchReport::MonteCarlo(report) => Ok(Py::new(py, NativeMonteCarloReport::of(&report))?.into_any()),
                BatchReport::SweptMonteCarlo(points) => PyBatch::swept(py, &points),
                _ => Err(PyBatch::other_report(py)),
            },
            Some(_) => Err(PyBatch::refused(py, format!("run `{}` asks an optimization: `optimize` runs it", self.spec.name))),
            None => Err(PyBatch::refused(py, format!("run `{}` asks no Monte Carlo run: give `draws=` and `vary=`, or the `mc` and `vary` keys", self.spec.name))),
        }
    }

    /// The report of an optimization of the run's `optimize` key, the arguments over it.
    pub(crate) fn optimize(mut self) -> PyResult<NativeOptimizeReport> {
        let py = self.arguments.given.py();
        self.spec.optimize = self.searched()?;
        match self.batch()? {
            Some(batch @ (Batch::Optimize(_) | Batch::YieldOptimize { .. })) => match self.run(&batch)? {
                BatchReport::Optimize(report) => Ok(NativeOptimizeReport { report }),
                _ => Err(PyBatch::other_report(py)),
            },
            Some(_) => Err(PyBatch::refused(py, format!("run `{}` asks more than an optimization", self.spec.name))),
            None => Err(PyBatch::refused(py, format!("run `{}` asks no optimization: give `vary=` and `objectives=`, or an `optimize` key", self.spec.name))),
        }
    }

    /// The points of a swept Monte Carlo run as `(values, report)`, in order; a point with no report has the exception of its
    /// failure in its place, which is not raised.
    fn swept(py: Python<'_>, points: &[SweptReport]) -> PyResult<Py<PyAny>> {
        let given = PyList::empty(py);
        for point in points {
            let report = match &point.report {
                Ok(report) => Py::new(py, NativeMonteCarloReport::of(report))?.into_any(),
                Err(failure) => FailureMap::create(py, &MappedFailure::of(failure))?,
            };
            given.append((PyBatch::named_values(py, &point.values)?, report))?;
        }
        Ok(given.unbind().into_any())
    }

    /// The value of each param a point sets, by full path.
    fn named_values<'v>(py: Python<'v>, values: &[(String, HostValue)]) -> PyResult<Bound<'v, PyDict>> {
        let given = PyDict::new(py);
        for (path, value) in values {
            given.set_item(path, PythonValue::of_cell(py, &value.cell())?)?;
        }
        Ok(given)
    }

    /// The Monte Carlo run the request has, the arguments laid over it; the run of the key alone when no argument is given.
    fn drawn(&self) -> PyResult<Option<MonteCarlo>> {
        let py = self.arguments.given.py();
        let draws = self.arguments.read::<u32>("draws", "a whole number of at least 1")?;
        let seed = self.arguments.read::<u64>("seed", "a whole number that is not negative")?;
        let vary = self.arguments.vary()?;
        let constraints = self.arguments.read::<Vec<String>>("constraints", "a list of target names")?;
        if draws.is_none() && seed.is_none() && vary.is_none() && constraints.is_none() {
            return Ok(self.spec.monte_carlo.clone());
        }
        let mut run = self.spec.monte_carlo.clone().unwrap_or(MonteCarlo { draws: 0, seed: MonteCarlo::DEFAULT_SEED, vary: Vec::new(), constraints: Vec::new() });
        run.draws = draws.unwrap_or(run.draws);
        run.seed = seed.unwrap_or(run.seed);
        run.vary = vary.unwrap_or(run.vary);
        run.constraints = constraints.unwrap_or(run.constraints);
        if run.draws == 0 {
            return Err(PyBatch::refused(py, "a Monte Carlo run has at least 1 draw: give `draws=`".to_string()));
        }
        Ok(Some(run))
    }

    /// The optimization the request has, the arguments laid over it. With no key and no `max_iterations`, the bound is
    /// the key's own default, [`Optimize::default_iterations`].
    fn searched(&self) -> PyResult<Option<Optimize>> {
        let py = self.arguments.given.py();
        let vary = self.arguments.read::<Vec<String>>("vary", "a list of param paths")?;
        let objectives = self.arguments.read::<Vec<String>>("objectives", "a list of target names")?;
        let constraints = self.arguments.read::<Vec<String>>("constraints", "a list of target names")?;
        let combine = self.arguments.combine()?;
        let method = self.arguments.method()?;
        let objective = self.arguments.objective()?;
        let max_iterations = self.arguments.read::<u32>("max_iterations", "a whole number of at least 1")?;
        let untouched = vary.is_none() && objectives.is_none() && constraints.is_none();
        if untouched && combine.is_none() && method.is_none() && objective.is_none() && max_iterations.is_none() {
            return Ok(self.spec.optimize.clone());
        }
        if max_iterations == Some(0) {
            return Err(PyBatch::refused(py, "`max_iterations` is at least 1".to_string()));
        }
        let mut search = self.spec.optimize.clone().unwrap_or(Optimize {
            vary: Vec::new(),
            objectives: Vec::new(),
            constraints: Vec::new(),
            combine: Combine::default(),
            method: Method::default(),
            objective: Objective::default(),
            max_iterations: 0,
        });
        search.vary = vary.unwrap_or(search.vary);
        search.objectives = objectives.unwrap_or(search.objectives);
        search.constraints = constraints.unwrap_or(search.constraints);
        search.combine = combine.unwrap_or(search.combine);
        search.method = method.unwrap_or(search.method);
        search.objective = objective.unwrap_or(search.objective);
        search.max_iterations = max_iterations.unwrap_or(search.max_iterations);
        if search.max_iterations == 0 {
            search.max_iterations = Optimize::default_iterations(search.vary.len());
        }
        Ok(Some(search))
    }

    /// The batch the request now asks; keys that do not go together are the facade's `RequestError`.
    fn batch(&self) -> PyResult<Option<Batch>> {
        Batch::of(&self.spec).map_err(|failure| FailureMap::keyword(self.arguments.given.py(), &failure))
    }

    /// Builds the design and runs `batch` on it, both on a thread of their own, while this one hands each point to the
    /// callback and reads the pending signals; then raises what the callback or a signal raised. A build that is running
    /// when the token is cancelled ends first: `rustc` is not stopped, and no point starts after it.
    fn run(&self, batch: &Batch) -> PyResult<BatchReport> {
        let py = self.arguments.given.py();
        let settings = Settings::from_environment().map_err(|error| FailureMap::raised(py, &Failure::Backend(error.to_string())))?;
        let (project, spec, settings) = (&*self.project, &self.spec, &settings);
        let options = BatchOptions { jobs: spec.jobs, cancel: Some(self.token.clone()) };
        let options = &options;
        let mut wait = SignalWait::new(self.token.clone());
        let mut fast = FastPoints::default();
        let mut unchecked = UncheckedDraws::of(batch);
        let ran = thread::scope(|scope| -> Result<BatchReport, Failure> {
            let (messages, mut received) = mpsc::channel();
            let (answer, answers) = mpsc::channel();
            let worker = thread::Builder::new()
                .name("piperine-batch".to_string())
                .spawn_scoped(scope, move || {
                    let mut relay = PointRelay { messages: messages.clone(), answers };
                    let ran = CompiledDesign::build(project, spec, settings).and_then(|design| {
                        if options.cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
                            return Err(Failure::Cancelled);
                        }
                        batch.run(&design, spec, options, &mut relay)
                    });
                    // nobody is left to tell when the calling thread is gone
                    let _ = messages.send(BatchMessage::Done(ran));
                })
                .map_err(|error| Failure::Backend(format!("could not start the batch thread: {error}")))?;
            let ran = loop {
                match wait.receive(py, &mut received) {
                    Some(BatchMessage::Point { index, values, result }) => {
                        if let Ok(point) = &result {
                            fast.take(index, &point.outcome);
                            unchecked.take(point);
                        }
                        self.deliver(py, &mut wait, index, &values, result);
                        // the thread is gone only when it panicked, which the join below reports
                        let _ = answer.send(());
                    }
                    Some(BatchMessage::Done(ran)) => break Some(ran),
                    None => break None,
                }
            };
            match (worker.join(), ran) {
                (Ok(()), Some(ran)) => ran,
                _ => Err(Failure::Backend("the batch thread stopped without a result".to_string())),
            }
        });
        wait.finish()?;
        let report = ran.map_err(|failure| FailureMap::raised(py, &failure))?;
        // draws nothing of was judged count as nothing: their report has no share
        unchecked.told(&report);
        for warning in [fast.warning(), unchecked.warning(), report.not_varied_warning()].into_iter().flatten() {
            py.import("warnings")?.call_method1("warn", (warning, py.None(), 2))?;
        }
        Ok(report)
    }

    /// Hands a point to the callback: its index, its values and what the run of a point gave, else the exception of its
    /// failure. After the first exception nothing more is handed over; an exception of the callback is such a one.
    fn deliver(&self, py: Python<'_>, wait: &mut SignalWait, index: u32, values: &[(String, HostValue)], result: Result<PointResult, MappedFailure>) {
        wait.read_signals(py);
        let Some(callback) = &self.on_point else { return };
        if wait.interrupted() {
            return;
        }
        if let Err(error) = PyBatch::call(py, callback, index, values, result) {
            wait.hold(error);
        }
    }

    /// Calls `on_point(index, values, outcome)`.
    fn call(py: Python<'_>, callback: &Py<PyAny>, index: u32, values: &[(String, HostValue)], result: Result<PointResult, MappedFailure>) -> PyResult<()> {
        let given = PyBatch::named_values(py, values)?;
        let outcome = match result {
            Ok(point) => Py::new(py, NativePointResult { point })?.into_any(),
            Err(failure) => FailureMap::create(py, &failure)?,
        };
        callback.call1(py, (index, given, outcome))?;
        Ok(())
    }

    /// The `RequestError(P0010)` of a batch this host refuses.
    fn refused(py: Python<'_>, message: String) -> PyErr {
        FailureMap::keyword(py, &Failure::Host { code: "P0010", message })
    }

    /// The error of a batch whose report is of another kind, which the Rust host does not give.
    fn other_report(py: Python<'_>) -> PyErr {
        FailureMap::raised(py, &Failure::Backend("the batch gave a report of another kind".to_string()))
    }
}

/// The native mirror of what one point of a batch gives.
#[pyclass(module = "piperine._piperine", name = "_PointResult")]
pub(crate) struct NativePointResult {
    /// The Rust result.
    point: PointResult,
}

impl NativePointResult {
    /// Registers the result class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativePointResult>()
    }
}

#[pymethods]
impl NativePointResult {
    /// The table of the point's run.
    #[getter]
    fn table(&self) -> NativeTable {
        NativeTable { table: self.point.table.clone() }
    }

    /// What the run gave beside its table, as `_Session.outcome` gives it.
    #[getter]
    fn outcome(&self) -> OutcomeSections {
        StatisticsSnapshot::sections(&self.point.outcome)
    }

    /// The verdict of the run.
    #[getter]
    fn verdict(&self) -> NativeVerdict {
        NativeVerdict { verdict: self.point.verdict.clone() }
    }

    /// The records of the run, in delivery order.
    #[getter]
    fn records(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeRecord>>> {
        NativeRecords::of(py, &self.point.records)
    }

    /// The yield of a candidate of a yield optimization, `None` for any other point.
    #[getter]
    fn yield_share(&self) -> Option<f64> {
        self.point.yield_share
    }

    /// How many draws of that yield reached no check; 0 for a point that is one run.
    #[getter]
    fn draws_with_no_check(&self) -> usize {
        self.point.draws_with_no_check
    }
}

/// The native mirror of one draw of a Monte Carlo run.
#[pyclass(module = "piperine._piperine", name = "_Draw")]
#[derive(Clone)]
pub(crate) struct NativeDraw {
    /// Its number, from 0.
    index: u32,
    /// The value drawn for each param, by full path.
    values: Vec<(String, f64)>,
    /// The last margin of each target, by its full path.
    targets: Vec<(String, f64)>,
    /// Whether every record of each `require` passed.
    requires: Vec<(String, bool)>,
    /// Whether the model called `fatal`.
    fatal: bool,
    /// Why the draw did not run.
    failure: Option<MappedFailure>,
}

impl NativeDraw {
    /// Registers the draw class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeDraw>()
    }

    /// The mirror of `draw`; a draw that did not run has no target, no `require` and a failure.
    fn of(draw: &DrawOutcome) -> NativeDraw {
        let mut mirror = NativeDraw {
            index: draw.index,
            values: draw.values.clone(),
            targets: Vec::new(),
            requires: Vec::new(),
            fatal: false,
            failure: None,
        };
        match &draw.result {
            Ok(result) => {
                mirror.targets = result.targets.iter().map(|target| (target.label(), target.margin)).collect();
                mirror.requires = result.requires.iter().map(|(name, verdict)| (name.clone(), *verdict == CheckVerdict::Pass)).collect();
                mirror.fatal = result.fatal;
            }
            Err(failure) => mirror.failure = Some(MappedFailure::of(failure)),
        }
        mirror
    }
}

#[pymethods]
impl NativeDraw {
    /// Its number, from 0.
    #[getter]
    fn index(&self) -> u32 {
        self.index
    }

    /// The value drawn for each param, by full path.
    #[getter]
    fn values(&self) -> Vec<(String, f64)> {
        self.values.clone()
    }

    /// The last margin of each target, by its full path.
    #[getter]
    fn targets(&self) -> Vec<(String, f64)> {
        self.targets.clone()
    }

    /// Whether every record of each `require` passed.
    #[getter]
    fn requires(&self) -> Vec<(String, bool)> {
        self.requires.clone()
    }

    /// Whether the model called `fatal`.
    #[getter]
    fn fatal(&self) -> bool {
        self.fatal
    }

    /// The exception of a draw that did not run.
    #[getter]
    fn failure(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.failure.as_ref().map(|failure| FailureMap::create(py, failure)).transpose()
    }
}

/// The native mirror of a Monte Carlo report.
#[pyclass(module = "piperine._piperine", name = "_MonteCarloReport")]
pub(crate) struct NativeMonteCarloReport {
    /// Every draw, in order.
    draws: Vec<NativeDraw>,
    /// The share of the draws that passed; `None` when nothing was judged.
    yield_share: Option<f64>,
    /// How many draws ran and reached no check.
    draws_with_no_check: usize,
    /// Whether every draw ran with no failing `require` and no `fatal`.
    passed: bool,
    /// The report as a table.
    table: Table,
}

impl NativeMonteCarloReport {
    /// Registers the report class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeMonteCarloReport>()
    }

    /// The mirror of `report`.
    fn of(report: &MonteCarloReport) -> NativeMonteCarloReport {
        NativeMonteCarloReport {
            draws: report.draws.iter().map(NativeDraw::of).collect(),
            yield_share: report.yield_share,
            draws_with_no_check: report.draws_with_no_check,
            passed: report.passed(),
            table: report.table(),
        }
    }
}

#[pymethods]
impl NativeMonteCarloReport {
    /// Every draw, in order.
    #[getter]
    fn draws(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeDraw>>> {
        self.draws.iter().map(|draw| Py::new(py, draw.clone())).collect()
    }

    /// The share of the draws that passed, from 0 to 1; `None` when nothing was judged.
    #[getter]
    fn yield_share(&self) -> Option<f64> {
        self.yield_share
    }

    /// How many draws ran and reached no check; they count as passing.
    #[getter]
    fn draws_with_no_check(&self) -> usize {
        self.draws_with_no_check
    }

    /// Whether every draw ran with no failing `require` and no `fatal`.
    #[getter]
    fn passed(&self) -> bool {
        self.passed
    }

    /// The draws as a table: the draw, each varied param, each target and each `require`.
    fn table(&self) -> NativeTable {
        NativeTable { table: self.table.clone() }
    }
}

/// The native mirror of an optimization report.
#[pyclass(module = "piperine._piperine", name = "_OptimizeReport")]
pub(crate) struct NativeOptimizeReport {
    /// The Rust report.
    report: OptimizeReport,
}

impl NativeOptimizeReport {
    /// Registers the report class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeOptimizeReport>()
    }
}

#[pymethods]
impl NativeOptimizeReport {
    /// The best candidate: each varied param by full path.
    #[getter]
    fn best(&self) -> Vec<(String, f64)> {
        self.report.best.clone()
    }

    /// The margin of each objective and constraint at the best candidate.
    #[getter]
    fn margins(&self) -> Vec<(String, f64)> {
        self.report.margins.clone()
    }

    /// In a yield search, how many draws of the best candidate reached no check; else 0.
    #[getter]
    fn draws_with_no_check(&self) -> usize {
        self.report.draws_with_no_check
    }

    /// The varied params whose best value lies on a bound of their `where`, by full path.
    #[getter]
    fn at_bounds(&self) -> Vec<String> {
        self.report.at_bounds.clone()
    }

    /// How many candidates were simulated, those whose run failed included.
    #[getter]
    fn candidates(&self) -> u32 {
        self.report.candidates
    }

    /// How many of them failed in their run.
    #[getter]
    fn failed(&self) -> u32 {
        self.report.failed
    }

    /// How many more a `where` refused, which were not simulated.
    #[getter]
    fn not_simulated(&self) -> u32 {
        self.report.not_simulated
    }

    /// The iterations the search took, of `max_iterations`.
    #[getter]
    fn iterations(&self) -> u32 {
        self.report.iterations
    }

    /// Why the search ended: `converged`, `flat` or `max_iterations`.
    #[getter]
    fn stopped(&self) -> &'static str {
        match self.report.stopped {
            OptimizeStop::Converged => "converged",
            OptimizeStop::Flat => "flat",
            OptimizeStop::MaxIterations => "max_iterations",
            // a cancelled Python batch raises: no report of one reaches Python
            OptimizeStop::Interrupted => "interrupted",
        }
    }
}

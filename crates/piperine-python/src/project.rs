//! The native mirror of `Project`: opening a package or a lone file, its runs in manifest
//! order, and the whole check. The public facade `piperine.project` wraps these values and adds
//! the Python spelling; this module only moves the Rust host's results across the boundary.

use std::path::PathBuf;
use std::sync::Arc;

use piperine_api::{Project, Checked};
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use crate::batch::{NativeOptimizeReport, PyBatch};
use crate::failure::{FailureMap, MappedFailure};
use crate::table::NativeTable;

/// The native project: the opened package or lone file, kept for the session it builds.
#[pyclass(module = "piperine._piperine", name = "_Project")]
pub(crate) struct NativeProject {
    /// The project every operation of this object reads; the session worker shares it.
    pub(crate) project: Arc<Project>,
}

impl NativeProject {
    /// Registers the project class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeProject>()
    }

    /// Opens `path` by Rust's rule: a directory is the package at it, anything else a lone file.
    fn opened(py: Python<'_>, path: PathBuf) -> PyResult<NativeProject> {
        let opened = if path.is_dir() { Project::at(&path) } else { Project::file(&path) };
        opened.map(|project| NativeProject { project: Arc::new(project) }).map_err(|failure| FailureMap::raised(py, &failure))
    }

    /// One failure raised as its mapped exception; several as `ExceptionGroup`.
    fn raise_group(py: Python<'_>, failures: Vec<piperine_api::Failure>) -> PyErr {
        let exceptions: PyResult<Vec<Py<PyAny>>> = failures.iter().map(|failure| FailureMap::create(py, &MappedFailure::of(failure))).collect();
        let exceptions = match exceptions {
            Ok(exceptions) => exceptions,
            Err(error) => return error,
        };
        let mut exceptions = exceptions.into_iter();
        let first = match exceptions.next() {
            Some(first) if failures.len() == 1 => return PyErr::from_value(first.into_bound(py)),
            Some(first) => first,
            None => return PyErr::new::<PyRuntimeError, _>("check failed with no failure"),
        };
        let all = std::iter::once(first).chain(exceptions).collect::<Vec<_>>();
        let members = match PyTuple::new(py, all.iter().map(|exception| exception.bind(py))) {
            Ok(members) => members,
            Err(error) => return error,
        };
        match py.import("builtins").and_then(|builtins| builtins.getattr("ExceptionGroup")).and_then(|class| class.call1(("project check failed", members))) {
            Ok(group) => PyErr::from_value(group),
            Err(error) => error,
        }
    }
}

#[pymethods]
impl NativeProject {
    /// The project at a package directory or a lone `.msl` file.
    #[staticmethod]
    fn open(py: Python<'_>, path: PathBuf) -> PyResult<NativeProject> {
        NativeProject::opened(py, path)
    }

    /// The package's name; a lone file's stem.
    #[getter]
    fn name(&self) -> &str {
        self.project.name()
    }

    /// The package directory; a lone file's directory when it has no package.
    #[getter]
    fn directory(&self) -> PathBuf {
        self.project.directory().to_path_buf()
    }

    /// The manifest's run names in source order; empty for a lone file.
    #[getter]
    fn runs(&self) -> Vec<String> {
        self.project.runs().iter().map(|run| run.name.clone()).collect()
    }

    /// The run `run` (the named or sole package run, or a lone file's request) opened as a
    /// session; `keywords` are the request overrides.
    #[pyo3(signature = (run=None, keywords=None))]
    fn session(&self, py: Python<'_>, run: Option<String>, keywords: Option<&Bound<'_, PyDict>>) -> PyResult<crate::session::NativeSession> {
        let empty = PyDict::new(py);
        let keywords = keywords.unwrap_or(&empty);
        crate::session::NativeSession::open(py, self.project.clone(), run, keywords)
    }

    /// The design of the run `run` (the named or sole package run, or a lone file's request) built once; `keywords` are the
    /// request overrides.
    #[pyo3(signature = (run=None, keywords=None))]
    fn compile(&self, py: Python<'_>, run: Option<String>, keywords: Option<&Bound<'_, PyDict>>) -> PyResult<crate::design::NativeCompiledDesign> {
        let empty = PyDict::new(py);
        crate::design::NativeCompiledDesign::build(py, &self.project, run, keywords.unwrap_or(&empty))
    }

    /// The one table of a sweep of the run `run`: `arguments` are the method's own, `keywords` the request overrides and
    /// `on_point` what each point is handed to.
    #[pyo3(signature = (run, arguments, on_point=None, keywords=None))]
    fn sweep(
        &self,
        run: Option<String>,
        arguments: &Bound<'_, PyDict>,
        on_point: Option<Py<PyAny>>,
        keywords: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<NativeTable> {
        let empty = PyDict::new(arguments.py());
        PyBatch::prepared(&self.project, run, arguments, on_point, keywords.unwrap_or(&empty))?.sweep()
    }

    /// The report of a Monte Carlo run of the run `run`, as [`NativeProject::sweep`] reads its arguments; one `(values, report)`
    /// for each point of a run that is swept.
    #[pyo3(signature = (run, arguments, on_point=None, keywords=None))]
    fn monte_carlo(
        &self,
        run: Option<String>,
        arguments: &Bound<'_, PyDict>,
        on_point: Option<Py<PyAny>>,
        keywords: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Py<PyAny>> {
        let empty = PyDict::new(arguments.py());
        PyBatch::prepared(&self.project, run, arguments, on_point, keywords.unwrap_or(&empty))?.monte_carlo()
    }

    /// The report of an optimization of the run `run`, as [`NativeProject::sweep`] reads its arguments.
    #[pyo3(signature = (run, arguments, on_point=None, keywords=None))]
    fn optimize(
        &self,
        run: Option<String>,
        arguments: &Bound<'_, PyDict>,
        on_point: Option<Py<PyAny>>,
        keywords: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<NativeOptimizeReport> {
        let empty = PyDict::new(arguments.py());
        PyBatch::prepared(&self.project, run, arguments, on_point, keywords.unwrap_or(&empty))?.optimize()
    }

    /// Every stage before the design is built; a single failure is raised as its mapped exception, several
    /// as a Python `ExceptionGroup` preserving their order and individual codes.
    fn check(&self, py: Python<'_>) -> PyResult<NativeChecked> {
        match self.project.check() {
            Ok(checked) => Ok(NativeChecked { checked }),
            Err(failures) => Err(NativeProject::raise_group(py, failures)),
        }
    }
}

/// What a passing check covered: the package, its crates and runs, and whether it was typed.
#[pyclass(module = "piperine._piperine", name = "_Checked")]
pub(crate) struct NativeChecked {
    /// The Rust check result.
    pub(crate) checked: Checked,
}

impl NativeChecked {
    /// Registers the checked-result class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeChecked>()
    }
}

#[pymethods]
impl NativeChecked {
    /// The project that was checked, holding the designs the check read.
    #[getter]
    fn project(&self) -> NativeProject {
        NativeProject { project: Arc::new(self.checked.project().clone()) }
    }

    /// The package's name; a lone file's stem.
    #[getter]
    fn package(&self) -> &str {
        &self.checked.package
    }

    /// The crates of the package graph, the embedded `std` among them.
    #[getter]
    fn crates(&self) -> usize {
        self.checked.crates
    }

    /// The runs whose top was checked.
    #[getter]
    fn runs(&self) -> usize {
        self.checked.runs
    }

    /// Whether the package was type-checked.
    #[getter]
    fn typed(&self) -> bool {
        self.checked.typed
    }

    /// The warnings of the check, each rendered against its file.
    #[getter]
    fn warnings(&self) -> Vec<String> {
        self.checked.warnings.clone()
    }

    /// A readable summary of what was checked.
    fn __repr__(&self) -> String {
        format!("Checked(package={:?}, crates={}, runs={}, typed={})", self.checked.package, self.checked.crates, self.checked.runs, self.checked.typed)
    }
}

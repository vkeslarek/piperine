//! The native mirror of `CompiledDesign` and of `CancelToken`: a design built once that opens sessions, and the token a second
//! thread cancels.

use std::path::PathBuf;
use std::sync::Arc;

use piperine_api::{CancelToken, CompiledDesign, Failure, Project, RunSpec, SessionBuilt, Settings};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::failure::{FailureMap, MappedFailure};
use crate::request::KeywordOverrides;
use crate::session::NativeSession;

/// The native compiled design: the Rust design and the request it was built from.
#[pyclass(module = "piperine._piperine", name = "_CompiledDesign")]
pub(crate) struct NativeCompiledDesign {
    /// The design every session shares.
    design: CompiledDesign,
    /// The request of the build, which a session's keywords change.
    spec: RunSpec,
}

impl NativeCompiledDesign {
    /// Registers the design class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeCompiledDesign>()
    }

    /// Builds the design of the run `run` (or the sole or named package run) with `keywords` over the request, the GIL
    /// released while it compiles.
    pub(crate) fn build(py: Python<'_>, project: &Arc<Project>, run: Option<String>, keywords: &Bound<'_, PyDict>) -> PyResult<NativeCompiledDesign> {
        let spec = KeywordOverrides::read(py, keywords)?.requested(py, project, run.as_deref())?;
        let settings = Settings::from_environment().map_err(|error| FailureMap::raised(py, &Failure::Backend(error.to_string())))?;
        let project = Arc::clone(project);
        let request = spec.clone();
        let built = py.allow_threads(move || CompiledDesign::build(&project, &request, &settings).map_err(|failure| MappedFailure::of(&failure)));
        built.map(|design| NativeCompiledDesign { design, spec }).map_err(|mapped| FailureMap::mapped(py, &mapped))
    }

    /// The kind and the generated source of a build, as the facade's `Built` reads them.
    pub(crate) fn provenance(built: SessionBuilt) -> (String, Option<PathBuf>) {
        match built {
            SessionBuilt::Compiled { source } => ("compiled".to_string(), Some(source)),
            SessionBuilt::Cached { source } => ("cached".to_string(), Some(source)),
        }
    }
}

#[pymethods]
impl NativeCompiledDesign {
    /// The top module's name.
    #[getter]
    fn top(&self) -> &str {
        self.design.top()
    }

    /// How the design was built and the generated source.
    #[getter]
    fn built(&self) -> (String, Option<PathBuf>, Option<String>) {
        let (kind, source) = NativeCompiledDesign::provenance(self.design.built());
        (kind, source, self.design.own_linker().map(|reason| reason.to_string()))
    }

    /// A session of the request of the build with `keywords` over it, on this design: nothing is elaborated or compiled. A
    /// request the build fixed otherwise is `P0010`.
    #[pyo3(signature = (keywords=None))]
    fn session(&self, py: Python<'_>, keywords: Option<&Bound<'_, PyDict>>) -> PyResult<NativeSession> {
        let empty = PyDict::new(py);
        let spec = KeywordOverrides::read(py, keywords.unwrap_or(&empty))?.merged(py, &self.spec)?;
        NativeSession::on_design(py, self.design.clone(), spec)
    }

    /// A readable summary of the design.
    fn __repr__(&self) -> String {
        format!("CompiledDesign(top={:?})", self.design.top())
    }
}

/// The native cancel token: one flag any thread sets.
#[pyclass(module = "piperine._piperine", name = "_CancelToken")]
pub(crate) struct NativeCancelToken {
    /// The Rust token, shared with every run it was given to.
    pub(crate) token: CancelToken,
}

impl NativeCancelToken {
    /// Registers the token class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeCancelToken>()
    }
}

#[pymethods]
impl NativeCancelToken {
    /// A token nothing has cancelled.
    #[new]
    fn new() -> NativeCancelToken {
        NativeCancelToken { token: CancelToken::new() }
    }

    /// Asks every run that holds this token to stop.
    fn cancel(&self) {
        self.token.cancel();
    }

    /// Takes the request back, so that a run it suspended can go on.
    fn reset(&self) {
        self.token.reset();
    }

    /// Whether the token was cancelled.
    #[getter]
    fn cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// A readable summary of the token.
    fn __repr__(&self) -> String {
        format!("CancelToken(cancelled={})", self.token.is_cancelled())
    }
}

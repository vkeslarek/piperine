//! The typed failures of the Python host: every Rust [`Failure`] maps to one Python exception
//! class with its stage, message, supplied code, structured diagnostics and the uncoloured report.
//! The mapping is exhaustive, so a new Rust variant is a binding review. The library prints
//! nothing; the exception's `str` is the report.

use std::path::Path;

use piperine_api::Failure;

/// One structured source diagnostic: the code and message the language supplied, and, when the
/// design still holds its source, the file, line, column and source line.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MappedDiagnostic {
    /// The specification code.
    pub(crate) code: String,
    /// The one-line message.
    pub(crate) message: String,
    /// The file name, when the diagnostic points into a file.
    pub(crate) file: Option<String>,
    /// One-based line of the primary span, when it has one.
    pub(crate) line: Option<usize>,
    /// One-based column of the primary span, when it has one.
    pub(crate) column: Option<usize>,
    /// The source line the primary span starts on.
    pub(crate) excerpt: Option<String>,
}

impl MappedDiagnostic {
    /// A diagnostic of `code` and `message` at byte `start` of `source`, shown against `file`.
    fn new(code: &str, message: &str, file: Option<String>, source: &str, start: usize) -> MappedDiagnostic {
        let (line, column, excerpt) = MappedDiagnostic::position(source, start);
        MappedDiagnostic { code: code.to_string(), message: message.to_string(), file, line, column, excerpt }
    }

    /// The line, column and source line of byte `start` in `source`; each `None` when `start` is
    /// not a boundary of the source.
    fn position(source: &str, start: usize) -> (Option<usize>, Option<usize>, Option<String>) {
        let Some(before) = source.get(..start) else { return (None, None, None) };
        let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |at| at + 1);
        let column = source.get(line_start..start).map(|text| text.chars().count() + 1);
        let excerpt = source.lines().nth(line - 1).map(str::to_string);
        (Some(line), column, excerpt)
    }

    /// The name the report uses for `path`: its file name, else the whole path.
    fn file_name(path: &Path) -> Option<String> {
        Some(path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned()))
    }
}

/// One failure mapped for Python: the exception class, the host data it keeps and the report.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MappedFailure {
    /// The Python exception class name.
    pub(crate) class_name: String,
    /// The stage that failed, as the Rust host names it.
    pub(crate) stage: String,
    /// The Rust message, without the report's framing.
    pub(crate) message: String,
    /// The supplied code, when there is exactly one; multiple codes stay on the diagnostics.
    pub(crate) code: Option<String>,
    /// The structured diagnostics in the order the Rust host gave them.
    pub(crate) diagnostics: Vec<MappedDiagnostic>,
    /// The uncoloured report the command line writes for the same failure.
    pub(crate) report: String,
}

impl MappedFailure {
    /// Maps every current [`Failure`] variant; the match is exhaustive so a new variant cannot
    /// reach Python without a binding decision.
    pub(crate) fn of(failure: &Failure) -> MappedFailure {
        let stage = failure.stage().to_string();
        let report = failure.report();
        let (exception, message, code, diagnostics): (&str, String, Option<String>, Vec<MappedDiagnostic>) = match failure {
            Failure::Package(errors) => {
                let code = match errors.as_slice() {
                    [one] => Some(one.code().to_string()),
                    _ => None,
                };
                let diagnostics = errors
                    .iter()
                    .map(|error| {
                        MappedDiagnostic::new(
                            &error.diagnostic.code,
                            &error.diagnostic.message,
                            MappedDiagnostic::file_name(&error.file),
                            &error.text,
                            error.diagnostic.span().start,
                        )
                    })
                    .collect();
                ("PackageError", failure.to_string(), code, diagnostics)
            }
            Failure::Diagnostics { design, found, .. } => {
                let code = match found.as_slice() {
                    [one] => Some(one.diagnostic.code.to_string()),
                    _ => None,
                };
                let files = design.files();
                let diagnostics = found
                    .iter()
                    .map(|found| {
                        let (file, text) = files.get(found.file.index()).map_or((None, ""), |file| (Some(file.name().to_string()), file.text()));
                        MappedDiagnostic::new(&found.diagnostic.code, &found.diagnostic.message, file, text, found.diagnostic.span().start)
                    })
                    .collect();
                ("DiagnosticsError", failure.to_string(), code, diagnostics)
            }
            Failure::Request { diagnostic, file, text } => {
                let mapped = MappedDiagnostic::new(
                    &diagnostic.code,
                    &diagnostic.message,
                    MappedDiagnostic::file_name(file),
                    text,
                    diagnostic.span().start,
                );
                ("RequestError", failure.to_string(), Some(diagnostic.code.to_string()), vec![mapped])
            }
            Failure::NoRun { .. } => ("NoRunError", failure.to_string(), None, Vec::new()),
            Failure::Host { code, message } => ("HostError", message.clone(), Some((*code).to_string()), Vec::new()),
            Failure::Backend(message) => ("BackendError", message.clone(), None, Vec::new()),
            Failure::Solver { .. } => ("SolverError", failure.to_string(), None, Vec::new()),
            Failure::Io { .. } => ("IoError", failure.to_string(), None, Vec::new()),
        };
        MappedFailure { class_name: exception.to_string(), stage, message, code, diagnostics, report }
    }

    /// A host state refusal, such as a closed session or a verdict before a completed run: the
    /// facade's `HostError` with no code, as the design's error table specifies.
    #[cfg(feature = "python")]
    pub(crate) fn state(message: &str) -> MappedFailure {
        MappedFailure {
            class_name: "HostError".to_string(),
            stage: "host".to_string(),
            message: message.to_string(),
            code: None,
            diagnostics: Vec::new(),
            report: format!("error: {message}\n"),
        }
    }

    /// A request the Python host refused for a keyword: the same Rust stage, message, codes and
    /// report, raised as the facade's `RequestError` (PYH-03.2, PYH-06.1). A run that a package
    /// could not choose stays `NoRunError`.
    #[cfg(feature = "python")]
    pub(crate) fn of_keyword(failure: &Failure) -> MappedFailure {
        let mut mapped = MappedFailure::of(failure);
        if matches!(failure, Failure::Host { .. } | Failure::Request { .. }) {
            mapped.class_name = "RequestError".to_string();
        }
        mapped
    }
}

/// The internal Python factory for mapped failures: the binding's operations raise through it,
/// and the failure tests construct each class through it until those operations land.
#[cfg(feature = "python")]
mod binding {
    use piperine_api::Failure;
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;
    use pyo3::types::{PyDict, PyList};

    use super::{MappedDiagnostic, MappedFailure};

    /// The static namespace that turns a mapped failure into its Python exception.
    #[pyclass(module = "piperine._piperine", name = "_FailureMap")]
    pub(crate) struct FailureMap;

    impl FailureMap {
        /// Registers the factory on the extension module.
        pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
            module.add_class::<FailureMap>()
        }

        /// A required field of a failure description.
        fn required<'py>(parts: &Bound<'py, PyDict>, key: &str) -> PyResult<Bound<'py, PyAny>> {
            parts.get_item(key)?.ok_or_else(|| PyValueError::new_err(format!("a failure description needs `{key}`")))
        }

        /// A required string field.
        fn string(parts: &Bound<'_, PyDict>, key: &str) -> PyResult<String> {
            FailureMap::required(parts, key)?.extract()
        }

        /// An optional string field (`None` and an absent key are the same).
        fn optional_string(parts: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<String>> {
            match parts.get_item(key)? {
                Some(value) if !value.is_none() => value.extract().map(Some),
                _ => Ok(None),
            }
        }

        /// An optional whole-number field.
        fn optional_usize(parts: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<usize>> {
            match parts.get_item(key)? {
                Some(value) if !value.is_none() => value.extract().map(Some),
                _ => Ok(None),
            }
        }

        /// The mapped failure a Python description names.
        fn mapped(parts: &Bound<'_, PyDict>) -> PyResult<MappedFailure> {
            let class_name = FailureMap::string(parts, "exception")?;
            let stage = FailureMap::string(parts, "stage")?;
            let message = FailureMap::string(parts, "message")?;
            let report = FailureMap::string(parts, "report")?;
            let code = FailureMap::optional_string(parts, "code")?;
            let mut diagnostics = Vec::new();
            if let Some(value) = parts.get_item("diagnostics")? {
                if !value.is_none() {
                    let list = value.downcast::<PyList>()?;
                    for item in list.iter() {
                        let diagnostic = item.downcast::<PyDict>()?;
                        diagnostics.push(MappedDiagnostic {
                            code: FailureMap::string(diagnostic, "code")?,
                            message: FailureMap::string(diagnostic, "message")?,
                            file: FailureMap::optional_string(diagnostic, "file")?,
                            line: FailureMap::optional_usize(diagnostic, "line")?,
                            column: FailureMap::optional_usize(diagnostic, "column")?,
                            excerpt: FailureMap::optional_string(diagnostic, "excerpt")?,
                        });
                    }
                }
            }
            Ok(MappedFailure { class_name, stage, message, code, diagnostics, report })
        }

        /// The Python exception of a mapped failure, constructed from the facade's classes so
        /// `str`, `stage`, `code` and `diagnostics` are the facade's own.
        pub(crate) fn create(py: Python<'_>, mapped: &MappedFailure) -> PyResult<Py<PyAny>> {
            let errors = py.import("piperine.errors")?;
            let class = errors.getattr(mapped.class_name.as_str())?;
            let diagnostics = PyList::empty(py);
            for diagnostic in &mapped.diagnostics {
                let diagnostic_class = errors.getattr("Diagnostic")?;
                let kwargs = PyDict::new(py);
                kwargs.set_item("file", diagnostic.file.clone())?;
                kwargs.set_item("line", diagnostic.line)?;
                kwargs.set_item("column", diagnostic.column)?;
                kwargs.set_item("excerpt", diagnostic.excerpt.clone())?;
                diagnostics.append(diagnostic_class.call((diagnostic.code.clone(), diagnostic.message.clone()), Some(&kwargs))?)?;
            }
            let kwargs = PyDict::new(py);
            kwargs.set_item("report", mapped.report.clone())?;
            kwargs.set_item("stage", mapped.stage.clone())?;
            kwargs.set_item("code", mapped.code.clone())?;
            kwargs.set_item("diagnostics", diagnostics)?;
            Ok(class.call((mapped.message.clone(),), Some(&kwargs))?.unbind())
        }
    }

    #[pymethods]
    impl FailureMap {
        /// The exception for one mapped failure description.
        #[staticmethod]
        fn map(py: Python<'_>, parts: &Bound<'_, PyDict>) -> PyResult<Py<PyAny>> {
FailureMap::create(py, &FailureMap::mapped(parts)?)
        }

        /// The exceptions for a list of mapped failure descriptions, in their order.
        #[staticmethod]
        fn map_all(py: Python<'_>, parts: &Bound<'_, PyList>) -> PyResult<Py<PyList>> {
            let mapped = PyList::empty(py);
            for item in parts.iter() {
                let description = item.downcast::<PyDict>()?;
                mapped.append(FailureMap::create(py, &FailureMap::mapped(description)?)?)?;
            }
            Ok(mapped.unbind())
        }

        /// The `BackendError` of a real Rust `Failure::Backend`, through the same exhaustive
        /// mapping the project and session operations use.
        #[staticmethod]
        fn backend(py: Python<'_>, message: &str) -> PyResult<Py<PyAny>> {
            FailureMap::create(py, &MappedFailure::of(&Failure::Backend(message.to_string())))
        }
    }

    impl FailureMap {
        /// The Python exception for `failure`, or the error constructing it.
        pub(crate) fn exception(py: Python<'_>, failure: &Failure) -> PyErr {
            match FailureMap::create(py, &MappedFailure::of(failure)) {
                Ok(exception) => PyErr::from_value(exception.into_bound(py)),
                Err(error) => error,
            }
        }

        /// The Python `RequestError` for a keyword the Python host refused.
        pub(crate) fn keyword(py: Python<'_>, failure: &Failure) -> PyErr {
            match FailureMap::create(py, &MappedFailure::of_keyword(failure)) {
                Ok(exception) => PyErr::from_value(exception.into_bound(py)),
                Err(error) => error,
            }
        }

        /// The `HostError` of a host state refusal, with no invented code.
        pub(crate) fn state(py: Python<'_>, message: &str) -> PyErr {
            match FailureMap::create(py, &MappedFailure::state(message)) {
                Ok(exception) => PyErr::from_value(exception.into_bound(py)),
                Err(error) => error,
            }
        }
    }
}

#[cfg(feature = "python")]
pub(crate) use binding::FailureMap;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use piperine_api::{ApiProject, Failure, RequestOverrides};

    use super::MappedFailure;

    /// A project written under a temporary directory.
    struct TestProject;

    impl TestProject {
        fn written(files: &[(&str, &str)]) -> tempfile::TempDir {
            let dir = tempfile::tempdir().expect("a temporary directory");
            for (path, text) in files {
                let at = dir.path().join(path);
                std::fs::create_dir_all(at.parent().expect("a parent")).expect("a directory");
                std::fs::write(at, text).expect("a file");
            }
            dir
        }

        fn manifest(name: &str, run: &str) -> String {
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n{run}")
        }
    }

    #[test]
    fn every_variant_maps_to_its_class_and_keeps_its_report() {
        let failures = [
            (Failure::Host { code: "P0011", message: "no top".into() }, "HostError", "host", "no top"),
            (Failure::Backend("the backend refused".into()), "BackendError", "backend", "the backend refused"),
            (Failure::NoRun { asked: Some("missing".into()), runs: vec!["main".into()] }, "NoRunError", "request", "no run named `missing`: the runs are: main"),
            (
                Failure::Io { path: PathBuf::from("/tmp/x"), error: std::io::Error::new(std::io::ErrorKind::NotFound, "missing") },
                "IoError",
                "io",
                "/tmp/x: missing",
            ),
        ];
        for (failure, exception, stage, message) in failures {
            let mapped = MappedFailure::of(&failure);
            assert_eq!(mapped.class_name, exception, "{failure}");
            assert_eq!(mapped.stage, stage, "{failure}");
            assert_eq!(mapped.report, failure.report(), "{failure}");
            assert_eq!(mapped.message, message, "{failure}");
        }
        let host = MappedFailure::of(&Failure::Host { code: "P0011", message: "no top".into() });
        assert_eq!(host.code.as_deref(), Some("P0011"));
        assert_eq!(host.diagnostics, Vec::new());
    }

    #[test]
    fn a_package_failure_maps_its_manifest_diagnostic() {
        let dir = TestProject::written(&[]);
        let failure = ApiProject::at(dir.path()).expect_err("the directory holds no package");
        let mapped = MappedFailure::of(&failure);
        assert_eq!(mapped.class_name, "PackageError", "{failure}");
        assert_eq!(mapped.stage, "package");
        assert_eq!(mapped.report, failure.report());
        assert!(!mapped.diagnostics.is_empty(), "{mapped:?}");
        assert!(mapped.diagnostics.iter().all(|d| d.code == "E0170"), "{mapped:?}");
        assert!(mapped.diagnostics.iter().any(|d| d.file.as_deref() == Some("Piperine.toml")), "{mapped:?}");
    }

    #[test]
    fn a_diagnostics_failure_keeps_the_stage_and_the_one_code() {
        // The fixture is the byte-for-byte report `piperine check` wrote for this project; the
        // Python failure test uses the same file for `str(error)`, so the two hosts are pinned
        // to one text (T4 wrote it, and T4's CLI test holds the CLI to `Failure::report`).
        let expected = include_str!("../tests/fixtures/type_error.report");
        let project = ApiProject::at(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-cli/tests/projects/type_error")).expect("the fixture opens");
        let failures = project.check().expect_err("the fixture has one type error");
        let failure = failures.first().expect("one failure");
        let mapped = MappedFailure::of(failure);
        assert_eq!(mapped.class_name, "DiagnosticsError", "{failure}");
        assert_eq!(mapped.stage, "typeck");
        assert_eq!(mapped.code.as_deref(), Some("E0180"));
        assert_eq!(mapped.report, failure.report());
        assert_eq!(mapped.report, expected);
        assert_eq!(mapped.diagnostics.len(), 1);
        assert_eq!(mapped.diagnostics[0].file.as_deref(), Some("lib.msl"));
        assert_eq!(mapped.diagnostics[0].line, Some(2));
    }

    #[test]
    fn a_request_failure_keeps_its_manifest_and_span() {
        let manifest = TestProject::manifest("typed", "\n[run.main]\nanalysis = 3\n");
        let dir = TestProject::written(&[("Piperine.toml", manifest.as_str()), ("src/lib.msl", "module Top() {}\n")]);
        let project = ApiProject::at(dir.path()).expect("the manifest opens");
        let failure = project.request(Some("main"), &RequestOverrides::default()).expect_err("the analysis is no name");
        let mapped = MappedFailure::of(&failure);
        assert_eq!(mapped.class_name, "RequestError", "{failure}");
        assert_eq!(mapped.stage, "request");
        assert_eq!(mapped.code.as_deref(), Some("P0010"));
        assert_eq!(mapped.report, failure.report());
        assert_eq!(mapped.diagnostics.len(), 1);
        assert_eq!(mapped.diagnostics[0].code, "P0010");
        assert_eq!(mapped.diagnostics[0].file.as_deref(), Some("Piperine.toml"));
        assert_eq!(mapped.diagnostics[0].line, Some(6));
    }

    #[test]
    fn a_solver_failure_keeps_its_analysis() {
        let failure = Failure::Solver {
            analysis: "op",
            error: piperine_solver::prelude::AnalogError::simple(piperine_analog_solver::error::SolverDomain::Dc, "boom"),
        };
        let mapped = MappedFailure::of(&failure);
        assert_eq!(mapped.class_name, "SolverError", "{failure}");
        assert_eq!(mapped.stage, "solver");
        assert_eq!(mapped.code, None);
        assert_eq!(mapped.message, failure.to_string());
        assert_eq!(mapped.report, failure.report());
    }
}

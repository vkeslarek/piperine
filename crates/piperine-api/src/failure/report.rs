//! The uncoloured report of a [`Failure`]: every diagnostic with its code, file, line and source
//! excerpt, then one `error:` line naming the stage. It is the host library's one rendering of a
//! failure, so the command line and the Python host show the same bytes; the library prints
//! nothing itself.

use piperine_solver::prelude::RunError;
use std::fmt::Write;

use piperine_language::pom::{Design, DesignDiagnostic};

use crate::failure::Failure;

impl Failure {
    /// One diagnostic of `design` as the language renders it against its file.
    pub(crate) fn rendered(design: &Design, found: &DesignDiagnostic) -> String {
        match design.files().get(found.file.index()) {
            Some(file) => found.diagnostic.render(file.name(), file.text()),
            None => format!("{}[{}]: {}", if found.diagnostic.is_warning() { "warning" } else { "error" }, found.diagnostic.code, found.diagnostic.message),
        }
    }

    /// The report a host writes for this failure: the package errors or the language and request
    /// diagnostics in their own order, each as the language renders it (never coloured), then
    /// `error: <the failure's own message>`. A failure with no structured detail (a `NoRun`, a
    /// `Host`, a `Backend`, a `Solver`, an `Io`, a `Cancelled`, a `MarginNotFinite` or an `Infeasible`) is that last line alone. A `Structure` is a
    /// line naming its values, then the report of its cause. The report ends with a newline. This is the text `piperine check` writes to standard error.
    pub fn report(&self) -> String {
        if let Failure::Structure { values, cause } = self {
            return format!("the design for {values} did not build\n{}", cause.report());
        }
        let mut text = String::new();
        match self {
            Failure::Package(errors) => {
                for error in errors {
                    // a `String` takes every write
                    let _ = writeln!(text, "{}", error.render());
                }
            }
            Failure::Diagnostics { design, found, .. } => {
                for d in found {
                    let _ = writeln!(text, "{}", Failure::rendered(design, d));
                }
            }
            Failure::Request { diagnostic, file, text: source } => {
                let name = file.file_name().map_or_else(|| file.display().to_string(), |n| n.to_string_lossy().into_owned());
                let _ = writeln!(text, "{}", diagnostic.render(&name, source));
            }
            Failure::Solver { frame: Some(frame), .. } => {
                let _ = writeln!(text, "{frame}");
            }
            Failure::NoRun { .. } | Failure::Host { .. } | Failure::Backend(_) | Failure::Solver { .. } | Failure::Circuit { .. } | Failure::Io { .. } | Failure::Cancelled | Failure::Structure { .. } | Failure::MarginNotFinite { .. } | Failure::Infeasible { .. } => {}
        }
        // a `String` takes every write
        let _ = writeln!(text, "error: {self}");
        // a fault that names no placement has no frame to carry the help of its code
        if let Failure::Solver { error, frame: None, .. } = self
            && let Some(help) = Failure::run_fault(error).and_then(RunError::help)
        {
            let _ = writeln!(text, "  help: {help}");
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use piperine_language::msl::{Diagnostic, Span};
    use piperine_language::pom::Design;
    use piperine_project::PackageError;

    use crate::failure::Failure;

    /// A failure turned into the report a host writes.
    struct Reported;

    impl Reported {
        fn of(failure: &Failure) -> String {
            failure.report()
        }
    }

    #[test]
    fn a_language_diagnostic_has_its_code_file_line_excerpt_and_stage() {
        let design = Design::builder().source("top.msl", "struct Ok {}\nanalog for Nope { }\n").build();
        let found = design.diagnostics().to_vec();
        assert_eq!(found.len(), 1, "{found:?}");
        let report = Reported::of(&Failure::Diagnostics { stage: "parse", design: Box::new(design), found });
        assert!(report.contains("E0401"), "the code:\n{report}");
        assert!(report.contains("top.msl:2:12"), "the file, line and column:\n{report}");
        assert!(report.contains("analog for Nope { }"), "the excerpt:\n{report}");
        assert!(report.ends_with("error: parse failed with 1 diagnostic(s)\n"), "the stage line:\n{report}");
        assert!(!report.contains('\u{1b}'), "no color escape:\n{report}");
    }

    #[test]
    fn a_package_error_renders_against_its_manifest() {
        let error = PackageError {
            file: PathBuf::from("/tmp/pkg/Piperine.toml"),
            text: "name = 1\n".into(),
            diagnostic: Diagnostic::new("E0170", "`name` must be a string", Span::new(7, 8), "expected a string"),
        };
        let report = Reported::of(&Failure::Package(vec![error]));
        assert!(report.contains("E0170"), "the code:\n{report}");
        assert!(report.contains("Piperine.toml"), "the manifest:\n{report}");
        assert!(report.ends_with("error: the package failed with 1 error(s): E0170\n"), "the package line:\n{report}");
    }

    #[test]
    fn a_request_error_renders_at_its_span_in_the_manifest() {
        let diagnostic = Diagnostic::new("P0010", "unknown key `stop_time`", Span::new(0, 9), "not a key of a run");
        let failure = Failure::Request { diagnostic, file: PathBuf::from("/tmp/pkg/Piperine.toml"), text: "[run.main]\nstop_time = 1\n".into() };
        let report = Reported::of(&failure);
        assert!(report.contains("P0010"), "the code:\n{report}");
        assert!(report.contains("Piperine.toml"), "the manifest:\n{report}");
        assert!(report.contains("stop_time = 1"), "the excerpt:\n{report}");
        assert!(report.ends_with("error: P0010: unknown key `stop_time` (/tmp/pkg/Piperine.toml)\n"), "the request line:\n{report}");
    }

    #[test]
    fn a_failure_with_no_structured_detail_is_the_error_line_alone() {
        assert_eq!(Reported::of(&Failure::Host { code: "P0011", message: "no top".into() }), "error: P0011: no top\n");
        assert_eq!(Reported::of(&Failure::Cancelled), "error: the run was cancelled\n");
        assert_eq!(Failure::Cancelled.stage(), "cancelled");
        let infeasible = Failure::Infeasible { constraint: "area_margin".into(), margin: -0.25, values: vec![("Top.r".into(), 2000.0), ("Top.c".into(), 2e-10)] };
        assert_eq!(Reported::of(&infeasible), "error: no candidate meets every constraint: `area_margin` is -0.25 at the best one (Top.r = 2000, Top.c = 2e-10)\n");
    }

    #[test]
    fn a_structure_failure_names_its_values_then_reports_its_cause() {
        let cause = Failure::Host { code: "P0011", message: "no top".into() };
        let failure = Failure::Structure { values: "sections = 3".into(), cause: Arc::new(cause) };
        assert_eq!(failure.stage(), "host");
        assert_eq!(Reported::of(&failure), "the design for sections = 3 did not build\nerror: P0011: no top\n");
    }
}

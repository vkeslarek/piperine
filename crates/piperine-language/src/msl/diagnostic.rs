//! The one diagnostic type of the MSL front end.

use std::borrow::Cow;
use std::fmt;

use miette::{GraphicalReportHandler, GraphicalTheme, LabeledSpan, NamedSource};

use serde::{Deserialize, Serialize};

use super::span::Span;

/// The help of the `E0161` for `Clone`, `Copy` and `clone` (§1.4.6): every value is copied where it is used.
pub const COPY_HELP: &str = "every value is copied; delete the name";

/// The help of the `E0161` for `Unknown` and the flag methods (§3.3): a value is always known, and what
/// the flag modelled has three explicit forms.
pub const UNKNOWN_HELP: &str = "no value is unknown: give the carrier an initial value, hold an absence in an `Option<T>`, or use `Logic` for the four-state level";

/// The names the language took out (§1.4.6, §3.3) and the help the `E0161` for each carries. The table words a refusal and
/// decides nothing: that a name is missing is the resolver's and the method lookup's finding.
pub struct RemovedNames;

impl RemovedNames {
    /// The path names §1.4.6 took out: a value is copied where it is used.
    const COPY_PATHS: [&'static str; 3] = ["Clone", "Copy", Self::COPY_METHOD];
    /// The method §1.4.6 took out.
    const COPY_METHOD: &'static str = "clone";
    /// The path name the explicit model of unknowns took out (§3.3).
    const UNKNOWN_PATHS: [&'static str; 1] = ["Unknown"];
    /// The methods the explicit model of unknowns took out (§3.3).
    const UNKNOWN_METHODS: [&'static str; 6] = ["known", "known_or", "is_known", "high", "level", "merge"];

    /// The constants of the prelude that took a full-word name (§1 rule 3, §22.2): the old name, and the help that names the new one.
    const RENAMED_CONSTANTS: [(&'static str, &'static str); 4] = [
        ("Q", "the elementary charge is `ELEMENTARY_CHARGE`"),
        ("K_B", "the Boltzmann constant is `BOLTZMANN_CONSTANT`"),
        ("EPS0", "the vacuum permittivity is `ELECTRIC_CONSTANT`"),
        ("E", "Euler's number is `EULER_NUMBER`"),
    ];

    /// Whether `name` is the method §1.4.6 took out.
    pub fn is_copy_method(name: &str) -> bool {
        name == Self::COPY_METHOD
    }

    /// The help of the `E0161` for a path that names `name`, if the language took the name out.
    pub fn path_help(name: &str) -> Option<&'static str> {
        if Self::COPY_PATHS.contains(&name) {
            Some(COPY_HELP)
        } else if Self::UNKNOWN_PATHS.contains(&name) {
            Some(UNKNOWN_HELP)
        } else {
            Self::RENAMED_CONSTANTS.iter().find(|(old, _)| *old == name).map(|(_, help)| *help)
        }
    }

    /// The help of the `E0161` for a method called `name`, if the language took the method out.
    pub fn method_help(name: &str) -> Option<&'static str> {
        if Self::is_copy_method(name) {
            Some(COPY_HELP)
        } else if Self::UNKNOWN_METHODS.contains(&name) {
            Some(UNKNOWN_HELP)
        } else {
            None
        }
    }
}

/// How much a diagnostic costs: an error refuses the design, a warning changes no result and no exit status (§0.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Severity {
    /// The design is refused.
    #[default]
    Error,
    /// A code `Wppnn`: reported, and an error only under `--deny-warnings`.
    Warning,
}

/// An MSL diagnostic: a spec code (`E09xx`, `E0121`, `W0101`, ...), a one-line message, a
/// primary label at the offending span, optional secondary labels and an
/// optional help line naming the correct form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Specification error code.
    pub code: Cow<'static, str>,
    /// One-line error message.
    pub message: String,
    /// The offending span and the text of its label.
    pub primary: (Span, String),
    /// Additional source spans and their labels.
    pub secondary: Vec<(Span, String)>,
    /// Optional guidance on the correct form.
    pub help: Option<String>,
    /// Whether the diagnostic is an error or a warning.
    #[serde(default)]
    pub severity: Severity,
    /// Labels in other files than the primary span's: the user's call that reaches a fault in a `std` file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub foreign: Vec<ForeignLabel>,
}

/// A label in another file than the diagnostic's own, carrying the text it is rendered against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForeignLabel {
    /// The name of the file the span is in.
    pub name: String,
    /// The text of that file.
    pub text: String,
    /// The labelled span.
    pub span: Span,
    /// What the span is to the diagnostic.
    pub label: String,
}

impl Diagnostic {
    /// Creates an error with a primary source label and no secondary labels or help.
    pub fn new(code: &'static str, message: impl Into<String>, span: Span, label: impl Into<String>) -> Self {
        Diagnostic {
            code: Cow::Borrowed(code),
            message: message.into(),
            primary: (span, label.into()),
            secondary: Vec::new(),
            help: None,
            severity: Severity::Error,
            foreign: Vec::new(),
        }
    }

    /// Creates a warning (a code `Wppnn`) with a primary source label.
    pub fn warning(code: &'static str, message: impl Into<String>, span: Span, label: impl Into<String>) -> Self {
        Self { severity: Severity::Warning, ..Self::new(code, message, span, label) }
    }

    /// Whether the diagnostic is a warning.
    pub fn is_warning(&self) -> bool {
        self.severity == Severity::Warning
    }

    /// The same diagnostic as an error: what `--deny-warnings` does to a warning.
    pub fn denied(mut self) -> Self {
        self.severity = Severity::Error;
        self
    }

    /// Replaces the help text and returns the diagnostic.
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Adds a secondary source label and returns the diagnostic.
    pub fn with_label(mut self, span: Span, label: impl Into<String>) -> Self {
        self.secondary.push((span, label.into()));
        self
    }

    /// Returns the source range of the primary label.
    pub fn span(&self) -> Span {
        self.primary.0
    }

    /// Render this diagnostic as a `miette` graphical report (no color) against `src`,
    /// named `name` in the report header.
    pub fn render(&self, name: &str, src: &str) -> String {
        let report = miette::Report::new(self.clone())
            .with_source_code(NamedSource::new(name, src.to_string()));
        let handler = GraphicalReportHandler::new_themed(GraphicalTheme::unicode_nocolor());
        let mut out = String::new();
        if handler.render_report(&mut out, report.as_ref()).is_err() {
            return format!("error[{}]: {}", self.code, self.message);
        }
        for foreign in &self.foreign {
            out.push_str(&self.at(foreign).render(&foreign.name, &foreign.text));
        }
        out
    }

    /// The report of the label `foreign` of this diagnostic: its code and severity at that span.
    fn at(&self, foreign: &ForeignLabel) -> Diagnostic {
        Diagnostic {
            code: self.code.clone(),
            message: foreign.label.clone(),
            primary: (foreign.span, "called here".to_string()),
            secondary: Vec::new(),
            help: None,
            severity: self.severity,
            foreign: Vec::new(),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Diagnostic {}

impl miette::Diagnostic for Diagnostic {
    fn code<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        Some(Box::new(self.code.clone()))
    }

    fn severity(&self) -> Option<miette::Severity> {
        self.is_warning().then_some(miette::Severity::Warning)
    }

    fn help<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        self.help.as_ref().map(|h| Box::new(h) as Box<dyn fmt::Display>)
    }

    fn labels(&self) -> Option<Box<dyn Iterator<Item = LabeledSpan> + '_>> {
        let primary = LabeledSpan::new_primary_with_span(Some(self.primary.1.clone()), self.primary.0);
        let rest = self
            .secondary
            .iter()
            .map(|(s, l)| LabeledSpan::new_with_span(Some(l.clone()), *s));
        Some(Box::new(std::iter::once(primary).chain(rest)))
    }
}

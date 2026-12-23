//! `Failure`: every way a request of the host library fails, typed, with what a host needs to
//! report it (design "Error Handling Strategy"). A failure is data: the library prints nothing.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;

use piperine_ir::Ir;
use piperine_language::msl::Diagnostic;
use piperine_language::pom::{Design, DesignDiagnostic};
use piperine_language::types::PatternFault;
use piperine_project::PackageError;
use piperine_solver::prelude::AnalogError;

use crate::host_value::HostValue;

mod report;

/// A diagnostic code (`E0801`, `P0010`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Code(&'static str);

impl Code {
    /// The code as text.
    pub fn as_str(self) -> &'static str {
        self.0
    }

    /// The codes an engine or a device writes at the head of the text of a fault, which no field of the fault holds (Part V;
    /// `RunCode` has its own).
    const WRITTEN: [&'static str; 19] = [
        "E0105", "E0317", "E0418", "E0435", "E0453", "E0454", "E0501", "E0502", "E0503", "E0504", "E0505", "E0506", "E0507", "E0508", "E0509", "E0510",
        "E0511", "E0512", "E0705",
    ];

    /// The first code `text` writes before a message (`E0506: the operating point ..`), whatever comes before it.
    fn written_in(text: &str) -> Option<Code> {
        let places = Code::WRITTEN.into_iter().filter_map(|code| text.find(&format!("{code}: ")).map(|at| (at, code)));
        places.min().map(|(_, code)| Code(code))
    }

    /// The code of `diagnostic`. The language and the packages name theirs by constants; one read back from a serialized tree is
    /// looked up among the codes a fault writes.
    fn of_diagnostic(diagnostic: &Diagnostic) -> Option<Code> {
        match &diagnostic.code {
            Cow::Borrowed(code) => Some(Code(code)),
            Cow::Owned(text) => Code::WRITTEN.into_iter().find(|code| text == code).map(Code),
        }
    }

    /// The code of a solver's `error`: the one it holds, else the one its text or its cause's writes.
    fn of_solver(error: &AnalogError) -> Option<Code> {
        error.code().map(|code| Code(code.as_str())).or_else(|| Code::written_in(&error.to_string()))
    }
}

/// Why a request failed.
#[derive(Debug)]
pub enum Failure {
    /// The package or a dependency broke a manifest rule, or could not be located (`E0170` to
    /// `E0176`).
    Package(Vec<PackageError>),
    /// A stage of the language (`parse`, `resolve`, `typeck`, `elaborate`) reported diagnostics;
    /// `design` owns the sources they point into.
    Diagnostics {
        /// Language stage that reported the diagnostics.
        stage: &'static str,
        /// Design owning the sources referenced by the diagnostics.
        design: Box<Design>,
        /// Diagnostics reported by the stage.
        found: Vec<DesignDiagnostic>,
    },
    /// A run request that is malformed (`P0010`), at a span of `text`, the content of `file`.
    Request {
        /// Fault and span within the request text.
        diagnostic: Diagnostic,
        /// Manifest containing the request.
        file: PathBuf,
        /// Manifest text referenced by the diagnostic.
        text: String,
    },
    /// `run` named no run of the project (`asked`), or named none while the project has no run
    /// or several: a usage error, with the project's run names.
    NoRun {
        /// Run name requested, if one was given.
        asked: Option<String>,
        /// Available run names.
        runs: Vec<String>,
    },
    /// A host error with a code and no span: `P0010` without a span, `P0011`, `E0801`, `E0802`.
    Host {
        /// Diagnostic code.
        code: &'static str,
        /// Explanation for the host to report.
        message: String,
    },
    /// The design could not be built, bound or run; the message says why.
    Backend(String),
    /// The solver failed an analysis.
    Solver {
        /// Analysis that failed.
        analysis: &'static str,
        /// Failure reported by the solver.
        error: piperine_solver::prelude::AnalogError,
    },
    /// A file could not be read or written.
    Io {
        /// File that could not be accessed.
        path: PathBuf,
        /// Underlying input or output error.
        error: std::io::Error,
    },
    /// The `CancelToken` of the request was cancelled: the run or the batch stopped between two steps or two points. Nothing
    /// failed, so it has no code.
    Cancelled,
    /// The design of some points of a batch did not build: every point that sets these structural values fails with it.
    Structure {
        /// The structural values the design was built for, as a host writes them (`sections = 3`).
        values: String,
        /// Why it did not build.
        cause: Arc<Failure>,
    },
    /// An optimization ended with no candidate that meets every constraint.
    Infeasible {
        /// The constraint the best candidate misses by the most.
        constraint: String,
        /// Its margin there, below 0.
        margin: f64,
        /// The best candidate: each varied param by its full path, with its value.
        values: Vec<(String, f64)>,
    },
}

impl Failure {
    /// `E0702` for the text `text`, given for `what` as a pattern of `width` levels, that `fault` says is none (§22.1.4 rule 2).
    pub fn logic_pattern(fault: PatternFault, text: &str, width: u32, what: &str) -> Failure {
        let text = text.trim();
        let message = match fault {
            PatternFault::Character(bad) => format!("`{text}` for {what}: the character `{bad}` is none of `0`, `1`, `x` and `z` (§22.1.4)"),
            PatternFault::Length(length) => format!("`{text}` for {what} has {length} levels, and the value has {width} (§22.1.4)"),
        };
        Failure::Host { code: "E0702", message }
    }

    /// The code of this failure; `None` for one that has none: a run that is not named, a file that cannot be read, a cancel,
    /// an optimization with no solution, and a fault whose text names no code. Of several diagnostics it is the first one's,
    /// and of a point that did not build its cause's.
    pub fn code(&self) -> Option<Code> {
        match self {
            Failure::Package(errors) => errors.first().and_then(|error| Code::of_diagnostic(&error.diagnostic)),
            Failure::Diagnostics { found, .. } => found.first().and_then(|found| Code::of_diagnostic(&found.diagnostic)),
            Failure::Request { diagnostic, .. } => Code::of_diagnostic(diagnostic),
            Failure::Host { code, .. } => Some(Code(code)),
            Failure::Backend(message) => Code::written_in(message),
            Failure::Solver { error, .. } => Code::of_solver(error),
            Failure::Structure { cause, .. } => cause.code(),
            Failure::NoRun { .. } | Failure::Io { .. } | Failure::Cancelled | Failure::Infeasible { .. } => None,
        }
    }

    /// The stage that failed, as a user reads it.
    pub fn stage(&self) -> &'static str {
        match self {
            Failure::Package(_) => "package",
            Failure::Diagnostics { stage, .. } => stage,
            Failure::Request { .. } | Failure::NoRun { .. } => "request",
            Failure::Host { .. } => "host",
            Failure::Backend(_) => "backend",
            Failure::Solver { .. } => "solver",
            Failure::Io { .. } => "io",
            Failure::Cancelled => "cancelled",
            Failure::Structure { cause, .. } => cause.stage(),
            Failure::Infeasible { .. } => "optimize",
        }
    }

    /// This failure again, for a second reader: a batch hands the failure of a point to its sink and keeps it in its report. The
    /// variant and the text are the same; an error of the system or under a solver's error is kept as its text.
    pub(crate) fn duplicate(&self) -> Failure {
        match self {
            Failure::Package(errors) => Failure::Package(errors.clone()),
            Failure::Diagnostics { stage, design, found } => Failure::Diagnostics { stage: *stage, design: design.clone(), found: found.clone() },
            Failure::Request { diagnostic, file, text } => Failure::Request { diagnostic: diagnostic.clone(), file: file.clone(), text: text.clone() },
            Failure::NoRun { asked, runs } => Failure::NoRun { asked: asked.clone(), runs: runs.clone() },
            Failure::Host { code, message } => Failure::Host { code: *code, message: message.clone() },
            Failure::Backend(message) => Failure::Backend(message.clone()),
            Failure::Solver { analysis, error } => Failure::Solver { analysis: *analysis, error: Failure::duplicate_fault(error) },
            Failure::Io { path, error } => Failure::Io { path: path.clone(), error: std::io::Error::new(error.kind(), error.to_string()) },
            Failure::Cancelled => Failure::Cancelled,
            Failure::Structure { values, cause } => Failure::Structure { values: values.clone(), cause: Arc::clone(cause) },
            Failure::Infeasible { constraint, margin, values } => Failure::Infeasible { constraint: constraint.clone(), margin: *margin, values: values.clone() },
        }
    }

    /// The solver's `error` again, its cause as text.
    fn duplicate_fault(error: &AnalogError) -> AnalogError {
        match error {
            AnalogError::Run(run) => AnalogError::Run(run.clone()),
            AnalogError::Simple { domain, detail } => AnalogError::Simple { domain: *domain, detail: detail.clone() },
            AnalogError::Unsettled { domain, tick, drives } => AnalogError::Unsettled { domain: *domain, tick: *tick, drives: drives.clone() },
            AnalogError::Cancelled { time } => AnalogError::Cancelled { time: *time },
            AnalogError::WithCause { domain, detail, cause } => AnalogError::WithCause { domain: *domain, detail: detail.clone(), cause: cause.to_string().into() },
        }
    }
}

/// What a model panic under known control looks like in the text of a solver fault: the panic's own
/// message, the instance that ran it and, when the fault is the digital engine's, its tick (the
/// one decoding place of a device fault, design D19).
struct PanicFault {
    /// The panic's message, without the `panic: ` the ABI's thunk puts before it.
    operation: String,
    /// The path of the instance whose function panicked.
    instance: String,
    /// The tick of a digital fault, which the analog engine's fault does not carry.
    tick: Option<String>,
}

impl PanicFault {
    /// The marker the ABI's thunk writes before the text of a panic (`piperine-abi` `thunk.rs`).
    const MARKER: &'static str = "panic: ";

    /// The panic `text` carries, or `None` when the fault is not a model panic.
    fn read(text: &str) -> Option<PanicFault> {
        let (before, after) = text.split_once(Self::MARKER)?;
        let operation = after.lines().next().unwrap_or(after).trim().to_string();
        let instance = Self::between(before, "instance `", "`").or_else(|| Self::between(before, "in `", "`")).unwrap_or_else(|| "an unknown instance".to_string());
        let tick = Self::between(before, " at tick ", ":");
        Some(PanicFault { operation, instance, tick })
    }

    /// The text of `text` after the first `start` up to the next `end`.
    fn between(text: &str, start: &str, end: &str) -> Option<String> {
        let rest = text.split_once(start)?.1;
        Some(rest.split_once(end)?.0.to_string())
    }

    /// A spec code the panic's message starts with (`E0705: ..`), and the message without it.
    fn leading_code(&self) -> Option<(&'static str, &str)> {
        // the codes a model panic may carry as its own: `E0705` is `table_model` outside its table under `E`
        const CODES: [&str; 2] = ["E0105", "E0705"];
        let code = CODES.iter().find(|code| self.operation.starts_with(&format!("{code}: ")))?;
        Some((code, &self.operation[code.len() + 2..]))
    }
}

/// The `E0511` fault of a loop that did not settle (spec §8.2.3 step 4), with the drives of the loop named as the
/// author wrote them (resolved-nets D24): the engine names the drive nets `<net>$drive<k>`, which no author wrote, so
/// each is replaced by the instance path of its holder (`host` for the host's drive), in drive order.
struct LoopDrives<'ir> {
    /// The design whose resolved nets say who holds each drive net.
    ir: &'ir Ir,
}

impl<'ir> LoopDrives<'ir> {
    /// The loops of runs over `ir`.
    fn of(ir: &'ir Ir) -> LoopDrives<'ir> {
        LoopDrives { ir }
    }

    /// The host failure `error` stands for when it is an unsettled loop (the engine's fault carries the drive nets as
    /// data), `None` for any other fault. The message is the engine's own, with the holders in place of the drive nets.
    fn failure(&self, error: &piperine_solver::prelude::AnalogError) -> Option<Failure> {
        let (tick, named) = error.unsettled()?;
        let mut holders: Vec<((String, usize), String)> = named.iter().enumerate().map(|(place, drive)| self.holder(drive, place)).collect();
        holders.sort();
        let names: Vec<String> = holders.into_iter().map(|(_, name)| name).collect();
        Some(Failure::Host { code: "E0511", message: format!("the loop at tick {tick} did not settle; its drives: {}", names.join(", ")) })
    }

    /// The sort key (the resolved net, the drive's place in its drives) and the name of the holder of the drive net
    /// `drive`; a net that is no drive keeps its own name, in the order the engine gave.
    fn holder(&self, drive: &str, place: usize) -> ((String, usize), String) {
        for net in self.ir.nets() {
            let Some(resolution) = net.resolution() else { continue };
            let Some(index) = resolution.drives.iter().position(|id| self.ir.net(*id).path() == drive) else { continue };
            let holder = resolution.holders[index].map_or_else(|| "host".to_string(), |held| self.ir.instance(held.instance).path().to_string());
            return ((net.path().to_string(), index), holder);
        }
        ((String::new(), place), drive.to_string())
    }
}

impl Failure {
    /// The failure of `analysis`, which stopped with the solver's `error`. A device fault that is a
    /// model panic under known control is `E0105` naming the operation, the instance and the time;
    /// a panic whose message starts with a spec code keeps that code (design D19). `time` is the
    /// simulated time the run had reached, when the analysis has one; a digital fault gives its
    /// own tick. A loop that did not settle is `E0511` naming its drives by their holders (`ir` knows them). A run its
    /// `CancelToken` stopped is `Failure::Cancelled`. Any other error is the solver's, as it was.
    pub fn from_fault(analysis: &'static str, error: piperine_solver::prelude::AnalogError, time: Option<f64>, ir: &Ir) -> Failure {
        if matches!(error, piperine_solver::prelude::AnalogError::Cancelled { .. }) {
            return Failure::Cancelled;
        }
        if let Some(unsettled) = LoopDrives::of(ir).failure(&error) {
            return unsettled;
        }
        let Some(panic) = PanicFault::read(&error.to_string()) else { return Failure::Solver { analysis, error } };
        let (code, operation) = panic.leading_code().unwrap_or(("E0105", panic.operation.as_str()));
        let at = match (&panic.tick, time) {
            (Some(tick), _) => format!("tick {tick}"),
            (None, Some(seconds)) => format!("t = {seconds:e} s"),
            (None, None) => format!("the {analysis} analysis"),
        };
        Failure::Host { code, message: format!("a model panicked under known control in `{}` at {at}: {operation}", panic.instance) }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Package(errors) => {
                let codes: Vec<&str> = errors.iter().map(|e| &*e.diagnostic.code).collect();
                write!(f, "the package failed with {} error(s): {}", errors.len(), codes.join(", "))
            }
            Failure::Diagnostics { stage, found, .. } => write!(f, "{stage} failed with {} diagnostic(s)", found.len()),
            Failure::Request { diagnostic, file, .. } => write!(f, "{}: {} ({})", diagnostic.code, diagnostic.message, file.display()),
            Failure::NoRun { asked, runs } => {
                let listed = if runs.is_empty() { "the project has no run".to_string() } else { format!("the runs are: {}", runs.join(", ")) };
                match asked {
                    Some(name) => write!(f, "no run named `{name}`: {listed}"),
                    None if runs.is_empty() => f.write_str("no run to choose: the project has no run"),
                    None => write!(f, "several runs, name one: {listed}"),
                }
            }
            Failure::Host { code, message } => write!(f, "{code}: {message}"),
            Failure::Backend(message) => f.write_str(message),
            Failure::Solver { analysis, error } => write!(f, "the {analysis} analysis failed: {error}"),
            Failure::Io { path, error } => write!(f, "{}: {error}", path.display()),
            Failure::Cancelled => f.write_str("the run was cancelled"),
            Failure::Structure { values, cause } => write!(f, "the design for {values} did not build: {cause}"),
            Failure::Infeasible { constraint, margin, values } => {
                let at: Vec<String> = values.iter().map(|(param, value)| format!("{param} = {}", HostValue::Real(*value).shown())).collect();
                write!(f, "no candidate meets every constraint: `{constraint}` is {} at the best one ({})", HostValue::Real(*margin).shown(), at.join(", "))
            }
        }
    }
}

impl std::error::Error for Failure {}

#[cfg(test)]
mod tests {
    use super::Code;

    #[test]
    fn a_code_is_read_where_a_fault_writes_it() {
        // HIII-21 AC 61: the forms of the engines' texts; of two codes the first is the fault's own
        let written = [
            ("Transient: E0506: the operating point did not settle in 1 rounds; nets still changing: Top.d", Some("E0506")),
            ("Digital: fault 453 in `Top.d` at tick 7: E0453: delay site 0 reads a negative td", Some("E0453")),
            ("sp at 1e6 Hz, port 2: Newton: E0503: the solve is singular\nCaused by: E0507: a stamp is non-finite", Some("E0503")),
            ("the net `E0506` changed without a change reaching the recorder", None),
            ("this session has already run: open another", None),
        ];
        for (text, code) in written {
            assert_eq!(Code::written_in(text).map(Code::as_str), code, "{text}");
        }
    }
}

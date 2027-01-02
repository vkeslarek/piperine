//! `Failure`: every way a request of the host library fails, typed, with what a host needs to
//! report it (design "Error Handling Strategy"). A failure is data: the library prints nothing.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;

use piperine_digital_solver::tick::TickResolution;
use piperine_ir::Ir;
use piperine_language::msl::Diagnostic;
use piperine_language::pom::{Design, DesignDiagnostic};
use piperine_language::types::PatternFault;
use piperine_project::PackageError;
use piperine_solver::prelude::{AnalogError, Seconds};

use crate::host_value::HostValue;

mod located;

pub(crate) use located::SourceTexts;
mod report;

/// A diagnostic code (`E0801`, `P0010`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Code(&'static str);

impl Code {
    /// The code as text.
    pub fn as_str(self) -> &'static str {
        self.0
    }

    /// The codes a fault of a run begins its text with, which no field of the solver's error holds: those of the phase `run` of the
    /// specification, `E0317`, judged again when a run starts, and the `P0010` of a derivative a solver refuses (§23.3). A
    /// unit test holds it to the specification and to the texts of the engines, so a new code is a row here.
    const WRITTEN: [&'static str; 23] = [
        "E0105", "E0231", "E0317", "E0418", "E0435", "E0453", "E0454", "E0501", "E0502", "E0503", "E0504", "E0505", "E0506", "E0507", "E0508", "E0509",
        "E0510", "E0511", "E0512", "E0513", "E0514",
        "E0705",
        "P0010",
    ];

    /// The code `text` begins with (`E0506: the operating point ..`); one written further in is part of a message.
    fn heading(text: &str) -> Option<Code> {
        Code::WRITTEN.into_iter().find(|code| text.strip_prefix(code).is_some_and(|rest| rest.starts_with(": "))).map(Code)
    }

    /// The code of a fault whose `detail` an engine wrote: its own text, or the text of the device after the engine's fixed head.
    fn of_fault(detail: &str) -> Option<Code> {
        Code::heading(Code::device_text(detail).unwrap_or(detail))
    }

    /// What a device said, after the head an engine puts before it: ``fault <n> in `<instance>` at tick <t>: `` of the digital one,
    /// ``instance `<path>`: function `<name>` (<origin>): fault (status <s>, code <n>): `` of the analog one. `None` for a text with
    /// neither head.
    fn device_text(detail: &str) -> Option<&str> {
        let numbered = match detail.strip_prefix("fault ") {
            Some(rest) => rest.split_once("` at tick ")?.1.split_once(": ")?,
            None => detail.strip_prefix("instance `")?.split_once("): fault (status ")?.1.split_once("): ")?,
        };
        Some(numbered.1)
    }

    /// The code of `diagnostic`. The language and the packages name theirs by constants; one read back from a serialized tree is
    /// looked up among the codes a fault writes.
    fn of_diagnostic(diagnostic: &Diagnostic) -> Option<Code> {
        match &diagnostic.code {
            Cow::Borrowed(code) => Some(Code(code)),
            Cow::Owned(text) => Code::WRITTEN.into_iter().find(|code| text == code).map(Code),
        }
    }

    /// The code of a solver's `error`: the field that holds it, that of the solver's error under it, else the head of its text.
    fn of_solver(error: &AnalogError) -> Option<Code> {
        match error {
            AnalogError::Run(run) => Some(Code(run.code.as_str())),
            AnalogError::Unsettled { .. } => Some(Code("E0511")),
            AnalogError::Scattering { cause, .. } => Code::of_solver(cause),
            AnalogError::WithCause { detail, cause, .. } => match cause.downcast_ref::<AnalogError>() {
                Some(cause) => Code::of_solver(cause),
                None => Code::of_fault(detail).or_else(|| Code::of_fault(&cause.to_string())),
            },
            AnalogError::Simple { detail, .. } => Code::of_fault(detail),
            AnalogError::Cancelled { .. } => None,
        }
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
        /// The frame of the placements the fault names, when it names some.
        frame: Option<String>,
    },
    /// The circuit has no single solution whatever its values (`E0503`), found before a solve: an island with no path to
    /// `gnd`, or a loop of potential contributions.
    Circuit {
        /// Each fault, by its instances and nodes.
        faults: Vec<piperine_plan::CircuitFault>,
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
    /// A candidate of an optimization whose run wrote a margin that is not finite, `NaN` or an infinity, for an objective or a
    /// constraint: the candidate failed (§22.6.3 rule 7).
    MarginNotFinite {
        /// The target, as `objectives` or `constraints` names it.
        target: String,
        /// The margin written.
        margin: f64,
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

    /// The innermost of the errors that caused the solver to fail this analysis, or the point whose design did not build for
    /// it; `None` for a failure with no error under it.
    pub fn root_cause(&self) -> Option<String> {
        let error: &dyn std::error::Error = match self {
            // the failed point of a scattering sweep holds its error in a field its `source` does not give
            Failure::Solver { error: piperine_solver::prelude::AnalogError::Scattering { cause, .. }, .. } => &**cause,
            Failure::Solver { error, .. } => error,
            Failure::Structure { cause, .. } => return cause.root_cause(),
            _ => return None,
        };
        std::iter::successors(error.source(), |under| under.source()).last().map(ToString::to_string)
    }

    /// The same failure, naming the record field `field` whose bytes could not be read (ABI §1.7). Only a backend fault
    /// carries a message of its own to name it in.
    pub(crate) fn in_field(self, field: &str) -> Failure {
        match self {
            Failure::Backend(why) => Failure::Backend(format!("the record field `{field}`: {why}")),
            other => other,
        }
    }

    /// The code of this failure; `None` for one that has none: a run that is not named, a file that cannot be read, a cancel,
    /// an optimization with no solution, and a fault whose text begins with no code. Of several diagnostics it is the first one's,
    /// and of a point that did not build its cause's.
    pub fn code(&self) -> Option<Code> {
        match self {
            Failure::Package(errors) => errors.first().and_then(|error| Code::of_diagnostic(&error.diagnostic)),
            Failure::Diagnostics { found, .. } => found.first().and_then(|found| Code::of_diagnostic(&found.diagnostic)),
            Failure::Request { diagnostic, .. } => Code::of_diagnostic(diagnostic),
            Failure::Host { code, .. } => Some(Code(code)),
            Failure::Backend(message) => Code::heading(message),
            Failure::Solver { error, .. } => Code::of_solver(error),
            Failure::Structure { cause, .. } => cause.code(),
            Failure::Circuit { .. } => Some(Code("E0503")),
            Failure::NoRun { .. } | Failure::Io { .. } | Failure::Cancelled | Failure::MarginNotFinite { .. } | Failure::Infeasible { .. } => None,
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
            Failure::Circuit { .. } => "circuit",
            Failure::Cancelled => "cancelled",
            Failure::Structure { cause, .. } => cause.stage(),
            Failure::MarginNotFinite { .. } | Failure::Infeasible { .. } => "optimize",
        }
    }

    /// Whether a `where` of the design refused the values: `E0802`. Of a point of a batch it
    /// says that the point was skipped and not that it failed: every value a param cannot take is an error of the request,
    /// given before the first point.
    pub fn is_refused_by_where(&self) -> bool {
        matches!(self, Failure::Host { code: "E0802", .. })
    }

    /// What a batch that nothing of was judged says (§23.1 rule 5).
    const NOTHING_TO_JUDGE: &'static str = "nothing was judged";

    /// What a batch that has no yield and no verdict says; `targets` says that it writes a `target`, which judges nothing
    /// unless `constraints` names it.
    pub(crate) fn nothing_judged_sentence(targets: bool) -> String {
        let alone = if targets { "; a `target` judges only when `constraints` names it" } else { "" };
        format!("{} (no require, fatal or constraint in the design{alone})", Failure::NOTHING_TO_JUDGE)
    }

    /// The `P0010` that refuses a batch for `sentence`, of [`Failure::nothing_judged_sentence`].
    pub(crate) fn nothing_to_judge(sentence: String) -> Failure {
        Failure::Host { code: "P0010", message: sentence }
    }

    /// Whether this says that nothing of a batch was judged.
    pub fn is_nothing_to_judge(&self) -> bool {
        matches!(self, Failure::Host { code: "P0010", message } if message.starts_with(Failure::NOTHING_TO_JUDGE))
    }

    /// What a `where` says of `values`, the structural values a design was elaborated with, when this is why it was not: a
    /// diagnostic says that a `where` is false (`E0317`). It is then the refusal a `set` of any other value gets, `E0802`, for the points
    /// that give those values; `None` for a design that failed in any other way.
    pub(crate) fn where_refusal(&self, values: &str) -> Option<Failure> {
        let Failure::Diagnostics { found, .. } = self else { return None };
        let refusal = found.iter().find(|one| one.diagnostic.code == "E0317")?;
        Some(Failure::Host { code: "E0802", message: format!("the design refuses {values}: {}", refusal.diagnostic.message) })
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
            Failure::Solver { analysis, error, frame } => Failure::Solver { analysis: *analysis, error: Failure::duplicate_fault(error), frame: frame.clone() },
            Failure::Circuit { faults } => Failure::Circuit { faults: faults.clone() },
            Failure::Io { path, error } => Failure::Io { path: path.clone(), error: std::io::Error::new(error.kind(), error.to_string()) },
            Failure::Cancelled => Failure::Cancelled,
            Failure::Structure { values, cause } => Failure::Structure { values: values.clone(), cause: Arc::clone(cause) },
            Failure::MarginNotFinite { target, margin } => Failure::MarginNotFinite { target: target.clone(), margin: *margin },
            Failure::Infeasible { constraint, margin, values } => Failure::Infeasible { constraint: constraint.clone(), margin: *margin, values: values.clone() },
        }
    }

    /// The solver's `error` again; a cause that is no solver's error is kept as its text.
    fn duplicate_fault(error: &AnalogError) -> AnalogError {
        match error {
            AnalogError::Run(run) => AnalogError::Run(run.clone()),
            AnalogError::Simple { domain, detail } => AnalogError::Simple { domain: *domain, detail: detail.clone() },
            AnalogError::Unsettled { domain, tick, drives } => AnalogError::Unsettled { domain: *domain, tick: *tick, drives: drives.clone() },
            AnalogError::Cancelled { time } => AnalogError::Cancelled { time: *time },
            AnalogError::WithCause { domain, detail, cause } => {
                // a solver's error under it stays one, and keeps its code
                let cause: Box<dyn std::error::Error + Send + Sync> = match cause.downcast_ref::<AnalogError>() {
                    Some(cause) => Box::new(Failure::duplicate_fault(cause)),
                    None => cause.to_string().into(),
                };
                AnalogError::WithCause { domain: *domain, detail: detail.clone(), cause }
            }
            AnalogError::Scattering { frequency, port, cause } => AnalogError::Scattering { frequency: *frequency, port: *port, cause: Box::new(Failure::duplicate_fault(cause)) },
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

    /// The code of the rule the panic's message starts with (`E0231: ..`, `E0705: ..`), and the message without it: a
    /// run is stopped by a panic for a fault of a rule too, and the failure shows that rule's code.
    fn leading_code(&self) -> Option<(&'static str, &str)> {
        let code = Code::heading(&self.operation)?.as_str();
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
    /// own tick, told as a time at `resolution`. A loop that did not settle is `E0511` naming its drives by their holders (`ir` knows them). A run its
    /// `CancelToken` stopped is `Failure::Cancelled`. Any other error is the solver's, as it was.
    pub fn from_fault(analysis: &'static str, error: piperine_solver::prelude::AnalogError, time: Option<f64>, ir: &Ir, resolution: TickResolution) -> Failure {
        if matches!(error, piperine_solver::prelude::AnalogError::Cancelled { .. }) {
            return Failure::Cancelled;
        }
        if let Some(unsettled) = LoopDrives::of(ir).failure(&error) {
            return unsettled;
        }
        let Some(panic) = PanicFault::read(&error.to_string()) else { return Failure::Solver { analysis, error, frame: None } };
        let (code, operation) = panic.leading_code().unwrap_or(("E0105", panic.operation.as_str()));
        let at = match (&panic.tick, time) {
            (Some(tick), _) => tick.parse().map_or_else(|_| format!("tick {tick}"), |tick| format!("t = {}", Seconds(resolution.seconds_of(tick)))),
            (None, Some(seconds)) => format!("t = {}", Seconds(seconds)),
            (None, None) => format!("the {analysis} analysis"),
        };
        Failure::Host { code, message: format!("a model panicked in `{}` at {at}: {operation}", panic.instance) }
    }
}

impl Failure {
    /// The failure of the load of `design`, which has diagnostics: of the stage `parse` when the grammar refuses a file, and
    /// `resolve` when every file parses and something in them names nothing.
    pub(crate) fn from_load(design: Design) -> Failure {
        let stage = if design.syntax_refused() { "parse" } else { "resolve" };
        let found = design.diagnostics().to_vec();
        Failure::Diagnostics { stage, design: Box::new(design), found }
    }

    /// The failure of the read of the `let` at `path`, whose evaluation for the host panicked with `message` at `time` (§21 rule 6).
    pub(crate) fn from_let(path: &str, message: &str, time: f64) -> Failure {
        Failure::Host { code: "E0105", message: format!("the `let` `{path}` panicked when it was evaluated for the host at t = {}: {message}", Seconds(time)) }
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
            Failure::Solver { analysis, error, .. } => write!(f, "the {analysis} analysis failed: {error}"),
            Failure::Io { path, error } => write!(f, "{}: {error}", path.display()),
            Failure::Circuit { faults } => {
                let told: Vec<String> = faults.iter().map(|fault| format!("E0503: {}", crate::circuit_report::CircuitFaultText(fault))).collect();
                f.write_str(&told.join("\n"))
            }
            Failure::Cancelled => f.write_str("the run was cancelled"),
            Failure::Structure { values, cause } => write!(f, "the design for {values} did not build: {cause}"),
            Failure::MarginNotFinite { target, margin } => write!(f, "the margin of `{target}` is {margin}"),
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
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use super::{Code, PanicFault};

    /// What the repository says of the codes a run can raise.
    struct RunCodes;

    impl RunCodes {
        /// Where the engines, the ABI and the printed code write the texts of their faults.
        const WRITERS: [&'static str; 7] = [
            "crates/piperine-abi/src",
            "crates/piperine-analog-solver/src",
            "crates/piperine-digital-solver/src",
            "crates/piperine-numbers/src",
            "crates/piperine-solver/src",
            "crates/piperine-transpile/src/print",
            "crates/piperine-transpile/src/runtime",
        ];

        /// The files under `directory`, a path from the root of the repository, whose extension is `extension`.
        fn files(directory: &Path, extension: &str) -> Vec<PathBuf> {
            let entries = std::fs::read_dir(directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
            let paths = entries.map(|entry| entry.expect("an entry").path());
            paths
                .flat_map(|path| match path.is_dir() {
                    true => RunCodes::files(&path, extension),
                    false => Vec::from_iter(path.extension().is_some_and(|found| found == extension).then_some(path)),
                })
                .collect()
        }

        /// The lines of the files of `extension` under `directory` of the repository.
        fn lines(directory: &str, extension: &str) -> Vec<String> {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(directory);
            let texts = RunCodes::files(&root, extension).into_iter().map(|path| std::fs::read_to_string(path).expect("a text"));
            texts.flat_map(|text| text.lines().map(str::to_string).collect::<Vec<_>>()).collect()
        }

        /// The code `text` begins with, whatever follows it: an `E` and four digits.
        fn leading(text: &str) -> Option<String> {
            let digits = text.strip_prefix('E')?.get(..4)?;
            digits.bytes().all(|digit| digit.is_ascii_digit()).then(|| format!("E{digits}"))
        }

        /// The codes whose row in an error table of the specification has the phase `run`, alone or among others.
        fn specified() -> BTreeSet<String> {
            let rows = RunCodes::lines("docs/spec", "md");
            let coded = rows.iter().filter_map(|row| {
                let (code, rest) = row.strip_prefix("| `")?.trim_end().strip_suffix('|')?.split_once('`')?;
                let phase = rest.rsplit('|').next()?;
                phase.split(|letter: char| !letter.is_alphabetic()).any(|word| word == "run").then_some(code)
            });
            coded.filter_map(RunCodes::leading).collect()
        }

        /// The codes a string of the writers begins with.
        fn raised() -> BTreeSet<String> {
            let lines = RunCodes::WRITERS.iter().flat_map(|directory| RunCodes::lines(directory, "rs"));
            let code_lines = lines.filter(|line| !line.trim_start().starts_with("//"));
            code_lines.flat_map(|line| line.split('"').skip(1).filter_map(RunCodes::leading).collect::<Vec<_>>()).collect()
        }

        /// Fails naming the codes of `found` that `Code::WRITTEN` has no row for.
        fn assert_written(found: &BTreeSet<String>, place: &str) {
            assert!(found.len() > 10, "the codes of {place} are read: {found:?}");
            let missing: Vec<&String> = found.iter().filter(|code| !Code::WRITTEN.contains(&code.as_str())).collect();
            assert!(missing.is_empty(), "`Code::WRITTEN` has no row for {missing:?} of {place}: `Failure::code` would lose them");
        }
    }

    #[test]
    fn the_root_cause_is_the_innermost_error_under_a_failure() {
        use super::Failure;
        use piperine_solver::device_authoring::{AnalogError, SolverDomain};
        let under = |detail: &str, cause: Box<dyn std::error::Error + Send + Sync>| AnalogError::WithCause { domain: SolverDomain::Transient, detail: detail.into(), cause };
        let failure = Failure::Solver { analysis: "transient", error: under("outer", Box::new(under("middle", "inner".into()))), frame: None };
        assert_eq!(failure.root_cause().as_deref(), Some("inner"));
        assert_eq!(Failure::Backend("no cause".into()).root_cause(), None);
    }

    #[test]
    fn a_panic_that_starts_with_the_code_of_a_rule_shows_that_code() {
        // §5.1.11: a commit that makes the `where` of a signal false is `E0231`; a panic that names no code has none
        let fault = |operation: &str| PanicFault::read(&format!("instance `Top` at tick 2000000: panic: {operation}")).expect("a panic");
        assert_eq!(fault("E0231: the `where` of the signal `code` is false").leading_code(), Some(("E0231", "the `where` of the signal `code` is false")));
        assert_eq!(fault("index out of range").leading_code(), None);
    }

    #[test]
    fn every_code_a_run_can_raise_has_a_row() {
        // HIII-21 AC 61: a new code fails here instead of reaching a host as no code
        RunCodes::assert_written(&RunCodes::specified(), "the phase `run` of the specification");
        RunCodes::assert_written(&RunCodes::raised(), "the texts of the engines");
    }

    #[test]
    fn a_code_is_read_at_the_head_of_a_fault_alone() {
        let written = [
            ("E0506: the operating point did not settle in 1 rounds; nets still changing: Top.d", Some("E0506")),
            ("fault 453 in `Top.d` at tick 7: E0453: delay site 0 reads a negative td", Some("E0453")),
            ("instance `Top.r`: function `f` (top.msl:3:1): fault (status 1, code 418): E0418: branch b0 receives both", Some("E0418")),
            ("instance `Top.r`: function `f` (top.msl:3:1): fault (status 1, code 1): the model says E0418: no", None),
            ("P0010: instance `Top.t`: term `tline` (top.msl:3:1) has a delay that moves with the unknowns", Some("P0010")),
            ("the text quotes E0506: and is not that fault", None),
            ("E0506 with no message", None),
        ];
        for (detail, code) in written {
            assert_eq!(Code::of_fault(detail).map(Code::as_str), code, "{detail}");
        }
    }
}

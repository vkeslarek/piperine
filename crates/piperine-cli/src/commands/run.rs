//! `RunCommand`: `piperine run`. Discover the project, take the run, open the
//! session, print the header, every record as it arrives, an empty line and the result table.
//! Standard output is data and deterministic; a first compile is announced on standard error.

use std::cell::RefCell;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use piperine_api::{Backend, CsvTable, JsonRecord, RenderNumber, TableCell, Failure, ApiRecordField, RequestOverrides, ApiProject, Record, RecordSink, RunSpec, RuntimeSelection, SelectionError, Session, Settings, Table, ApiVerdict};

use crate::cli::Out;
use crate::commands::Locate;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;
use crate::render::record::RecordLine;
use crate::render::svg::SvgPlot;
use crate::render::table::TextTable;


/// `piperine run`: the project, the run asked for, and the settings the flags gave.
pub struct RunCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// Run name or source file, when supplied.
    pub target: Option<String>,
    /// Settings supplied by command-line flags.
    pub overrides: RequestOverrides,
    /// A flag value that is no number: the run fails with it (`P0010`) before it starts.
    pub refused: Option<String>,
}

/// Why a run ended before its table: a failure of the request (a usage error when the command
/// line is wrong), or a standard output that cannot be written.
pub(crate) enum CommandRunStop {
    Failed(Failure),
    Usage(Failure),
    Closed(io::Error),
}

impl From<Failure> for CommandRunStop {
    /// A run that cannot be chosen is the command line's fault: exit 2.
    fn from(failure: Failure) -> CommandRunStop {
        match failure {
            Failure::NoRun { .. } => CommandRunStop::Usage(failure),
            other => CommandRunStop::Failed(other),
        }
    }
}

impl From<io::Error> for CommandRunStop {
    /// Classifies an output write failure as a closed output stream.
    fn from(error: io::Error) -> CommandRunStop {
        CommandRunStop::Closed(error)
    }
}

/// Where the records of a run go the moment the solver delivers them.
enum Destination {
    /// Standard output, as text lines.
    Terminal { out: Out, all_checks: bool },
    /// A file, as JSON Lines; `path` is the name the user gave it.
    File { file: io::BufWriter<std::fs::File>, path: PathBuf },
}

/// The records of a run, written as the solver delivers them. A write that fails is kept, for
/// the command to report once the solve ends.
struct LiveRecords {
    to: Destination,
    closed: Option<io::Error>,
    /// The first `sim` record whose `failed` is true: a `fatal` of the model.
    fatal: Option<Record>,
}

impl RecordSink for LiveRecords {
    /// Writes a record to its destination and retains the first fatal record or write error.
    fn record(&mut self, record: &Record) {
        if self.fatal.is_none() && ApiVerdict::is_fatal(record) {
            self.fatal = Some(record.clone());
        }
        if self.closed.is_some() {
            return;
        }
        let written = match &mut self.to {
            // CLI-06 AC 7: the terminal hides a passing check unless asked; a file keeps every record
            Destination::Terminal { all_checks: false, .. } if record.is_passing_check() => return,
            Destination::Terminal { out, .. } => {
                let mut out = out.borrow_mut();
                RecordLine::write(record, &mut *out).and_then(|()| out.flush())
            }
            Destination::File { file, .. } => JsonRecord::write(record, file),
        };
        if let Err(error) = written {
            self.closed = Some(error);
        }
    }
}

impl LiveRecords {
    /// Writes out what a file has buffered; the error of a failed write, whenever it happened,
    /// is the command's to report.
    fn finish(&mut self) -> Result<(), CommandRunStop> {
        if let Destination::File { file, path } = &mut self.to {
            if let Err(error) = file.flush() {
                self.closed.get_or_insert(error);
            }
            if let Some(error) = self.closed.take() {
                return Err(CommandRunStop::Failed(Failure::Io { path: path.clone(), error }));
            }
            return Ok(());
        }
        match self.closed.take() {
            Some(error) => Err(error.into()),
            None => Ok(()),
        }
    }
}

impl RunCommand {
    /// `fatal at <t:e>: <msg>`: what a run says of the `fatal` record that ended it.
    pub(crate) fn fatal_line(record: &Record) -> String {
        let msg = record.fields.iter().find_map(|(name, field)| match field {
            ApiRecordField::Text(text) if name == "msg" => Some(text.as_str()),
            _ => None,
        });
        format!("fatal at {}: {}", RenderNumber::text(&TableCell::Real(record.time)), msg.unwrap_or(""))
    }

    /// Runs the command: exit 0 when the run completed, 1 for a failed design or run or a
    /// `fatal` of the model, 2 for a run that cannot be chosen or a backend the flag does not
    /// name.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        match self.attempt(out, err) {
            Ok(None) => CliExit::Done,
            Ok(Some(fatal)) => {
                // a closed standard error leaves nothing to tell; the command fails either way
                let _ = writeln!(err, "{}", Self::fatal_line(&fatal));
                CliExit::Failed
            }
            Err(CommandRunStop::Failed(failure)) => {
                // a closed standard error leaves nothing to tell; the command fails either way
                let _ = DiagnosticReport::write(&failure, err);
                CliExit::Failed
            }
            Err(CommandRunStop::Usage(failure)) => {
                let _ = DiagnosticReport::write(&failure, err);
                CliExit::Usage
            }
            Err(CommandRunStop::Closed(error)) => {
                let _ = writeln!(err, "error: cannot write to standard output: {error}");
                CliExit::Failed
            }
        }
    }

    /// Runs the selected analysis and writes its output, returning any fatal record or failure.
    fn attempt(&self, out: &Out, err: &mut dyn Write) -> Result<Option<Record>, CommandRunStop> {
        if let Some(message) = &self.refused {
            return Err(CommandRunStop::Failed(Failure::Host { code: "P0010", message: message.clone() }));
        }
        if self.lone().is_some() && self.overrides.analysis.is_none() {
            // CLI-03 AC 12: a lone file has no run table, so the flags must say what to run
            let message = "a lone file has no run table: name the analysis with --analysis (op, dc, ac, transient, tf, pz, sens, pss or noise)".to_string();
            return Err(CommandRunStop::Usage(Failure::Host { code: "P0010", message }));
        }
        let project = self.discover()?;
        let name = if self.lone().is_some() { None } else { self.target.as_deref() };
        let (mut spec, settings) = self.selected(&project, name)?;
        let base = self.base(&project)?;
        // DP-38: `--csv` is written as the run goes, a row at a time, unless a plot needs the rows kept
        if let (Some(file), None) = (&spec.csv, &spec.plot) {
            spec.options.table_file = Some(base.join(file));
        }
        // CLI-07 AC 8: said before `rustc` runs, while the user waits for it
        let mut session = Session::open_announced(&project, &spec, &settings, &mut |top| Self::announce(err, &spec.name, top))?;
        let to = Self::destination(&spec, &base, out)?;
        {
            let mut out = out.borrow_mut();
            writeln!(out, "run {}: {}, top {}, backend {}", spec.name, spec.analysis.name(), session.top(), session.backend().name())?;
            out.flush()?;
        }
        let live = Rc::new(RefCell::new(LiveRecords { to, closed: None, fatal: None }));
        let table = session.run(live.clone());
        live.borrow_mut().finish()?;
        let table = table?;
        let fatal = live.borrow().fatal.clone();
        Self::write_result(&spec, &session, &table, &base, out)?;
        Ok(fatal)
    }

    /// Where the records of the run go: the file `--records` names, else the terminal.
    fn destination(spec: &RunSpec, base: &Path, out: &Out) -> Result<Destination, CommandRunStop> {
        Ok(match &spec.records {
            Some(path) => {
                let file = std::fs::File::create(base.join(path)).map_err(|error| Failure::Io { path: path.clone(), error })?;
                Destination::File { file: io::BufWriter::new(file), path: path.clone() }
            }
            None => Destination::Terminal { out: out.clone(), all_checks: spec.all_checks },
        })
    }

    /// The table of the run as the request asks: the CSV file (already written as the run went when the options named it), else
    /// the text table, then the plot.
    fn write_result(spec: &RunSpec, session: &Session, table: &Table, base: &Path, out: &Out) -> Result<(), CommandRunStop> {
        let mut out = out.borrow_mut();
        writeln!(out)?;
        match (&spec.csv, session.table_file_rows()) {
            (Some(file), Some(rows)) => writeln!(out, "wrote {} ({rows} rows)", file.display())?,
            (Some(file), None) => {
                let mut text = Vec::new();
                CsvTable::write(table, &mut text)?;
                Self::replace(base, file, &text)?;
                writeln!(out, "wrote {} ({} rows)", file.display(), table.rows.len())?;
            }
            (None, _) => {
                TextTable::write(table, &mut *out)?;
                if let Some(report) = session.noise_report() {
                    TextTable::write_summary(&Table::summary(report), &mut *out)?;
                }
            }
        }
        if let Some(file) = &spec.plot {
            let mut text = Vec::new();
            SvgPlot::write(&session.plot()?, &mut text)?;
            Self::replace(base, file, &text)?;
            writeln!(out, "wrote {}", file.display())?;
        }
        out.flush()?;
        Ok(())
    }

    /// The run's request and the selected settings: the flag, then `PIPERINE_BACKEND`, then the
    /// run's `backend` key, then `rust`; the API selects both.
    fn selected(&self, project: &ApiProject, name: Option<&str>) -> Result<(RunSpec, Settings), CommandRunStop> {
        let mut spec = project.request(name, &RequestOverrides { backend: None, ..self.overrides.clone() })?;
        let selection = RuntimeSelection::from_environment(self.overrides.backend.as_deref(), spec.backend.as_deref()).map_err(|error| match error {
            SelectionError::Flag(failure) => CommandRunStop::Usage(failure),
            SelectionError::Other(failure) => CommandRunStop::Failed(failure),
        })?;
        spec.backend = Some(selection.backend.name().into());
        Ok((spec, selection.settings))
    }

    /// For a command that already holds its settings: the flag, then
    /// `PIPERINE_BACKEND`, then the run's `backend` key, then `rust`; the API selects it.
    pub(crate) fn backend(flag: Option<&str>, spec: &RunSpec) -> Result<Backend, CommandRunStop> {
        RuntimeSelection::backend_from_environment(flag, spec.backend.as_deref()).map_err(|error| match error {
            SelectionError::Flag(failure) => CommandRunStop::Usage(failure),
            SelectionError::Other(failure) => CommandRunStop::Failed(failure),
        })
    }

    /// The line on standard error that says the run's design is being compiled, flushed before
    /// the compiler starts; a closed standard error leaves nothing to tell.
    pub(crate) fn announce(err: &mut dyn Write, run: &str, top: &str) {
        let _ = writeln!(err, "compiling run `{run}` (top {top}) with rustc").and_then(|()| err.flush());
    }

    /// What a relative output path is under: the project directory, the working
    /// directory for a lone file.
    fn base(&self, project: &ApiProject) -> Result<PathBuf, Failure> {
        if self.lone().is_some() {
            return std::env::current_dir().map_err(|error| Failure::Io { path: PathBuf::from("."), error });
        }
        Ok(project.directory().to_path_buf())
    }

    /// Writes `text` to `file` (under `base` when relative), replacing whatever was there.
    fn replace(base: &Path, file: &Path, text: &[u8]) -> Result<(), Failure> {
        let target = base.join(file);
        std::fs::write(&target, text).map_err(|error| Failure::Io { path: file.to_path_buf(), error })
    }

    /// The project: a lone file when the target ends in `.msl` (its run is made from the flags,
    /// named by the file's stem), else the package at `--project`, else the nearest one upward
    /// from here.
    fn discover(&self) -> Result<ApiProject, Failure> {
        if let Some(file) = self.lone() {
            return ApiProject::file(file);
        }
        Locate::package(self.project.as_deref())
    }

    /// The target, when it names a file.
    fn lone(&self) -> Option<&Path> {
        self.target.as_deref().map(Path::new).filter(|p| p.extension().is_some_and(|e| e == "msl"))
    }

}

//! `RunCommand`: `piperine run`. Discover the project, take the run, open the
//! session, print the header, every record as it arrives, an empty line and the result table, then the gradient table of a
//! run with `gradients` and one block for each Fourier table of the run.
//! Standard output is data and deterministic; a first compile is announced on standard error.

use std::cell::RefCell;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use piperine_api::{Resolution, Batch, CsvTable, FourierTable, JsonRecord, Failure, RawDate, RawPlot, RawTarget, RecordField, RequestOverrides, Project, Record, RunSink, RunSpec, Session, Settings, Table, Verdict};

use crate::cli::Out;
use crate::commands::{Locate, Warnings};
use crate::commands::batch::BatchCommand;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;
use crate::render::gradients::GradientTable;
use crate::render::record::RecordLine;
use crate::render::plot_output::PlotOutput;
use crate::render::table::TextTable;


/// `piperine run`: the project, the run asked for, and the settings the flags gave.
pub struct RunCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
    /// Run name or source file, when supplied.
    pub target: Option<String>,
    /// Settings supplied by command-line flags.
    pub overrides: RequestOverrides,
    /// A flag value that is no number: the run fails with it (`P0010`) before it starts.
    pub refused: Option<String>,
    /// Treat every warning as an error.
    pub deny_warnings: bool,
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

impl RunSink for LiveRecords {
    /// Writes a record to its destination and retains the first fatal record or write error.
    fn record(&mut self, record: &Record) {
        if self.fatal.is_none() && Verdict::is_fatal(record) {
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
    /// `fatal at <t:e>: <msg>` (`at <swept param>=<value>` in a `dc` sweep): what a run says of the `fatal` record that ended it.
    pub(crate) fn fatal_line(record: &Record) -> String {
        let msg = record.fields.iter().find_map(|(name, field)| match field {
            RecordField::Text(text) if name == "msg" => Some(text.as_str()),
            _ => None,
        });
        format!("fatal at {}: {}", record.stamp(), msg.unwrap_or(""))
    }

    /// Runs the command: exit 0 when the run completed, 1 for a failed design or run or a
    /// `fatal` of the model, 2 for a run that cannot be chosen.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        match self.attempt(out, err) {
            Ok(exit) => exit,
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

    /// Runs the selected analysis, or the batch its request asks, and writes its output, returning the exit code or the failure.
    fn attempt(&self, out: &Out, err: &mut dyn Write) -> Result<CliExit, CommandRunStop> {
        if let Some(message) = &self.refused {
            return Err(CommandRunStop::Failed(Failure::Host { code: "P0010", message: message.clone() }));
        }
        if self.lone().is_some() && self.overrides.analysis.is_none() {
            // CLI-03 AC 12: a lone file has no run table, so the flags must say what to run
            let message = "a lone file has no run table: name the analysis with --analysis (op, dc, ac, transient, tf, pz, sens, pss, noise or sp)".to_string();
            return Err(CommandRunStop::Usage(Failure::Host { code: "P0010", message }));
        }
        let mut project = self.discover()?;
        project.set_deny_warnings(self.deny_warnings);
        let name = if self.lone().is_some() { None } else { self.target.as_deref() };
        let (mut spec, settings) = self.selected(&project, name)?;
        let base = self.base(&project)?;
        if let Some(batch) = Batch::of(&spec)? {
            return Ok(BatchCommand { project: &project, spec: &spec, batch: &batch, settings: &settings, base: &base, judge: false }.run(out, err));
        }
        // DP-38: `--csv` is written as the run goes, a row at a time, unless a plot or a raw file needs the rows kept
        if let (Some(file), None, None) = (&spec.csv, &spec.plot, &spec.raw) {
            spec.options.table_file = Some(base.join(file));
        }
        // CLI-07 AC 8: said before `rustc` runs, while the user waits for it
        let mut session = Session::open_announced(&project, &spec, &settings, &mut |top| Self::announce(err, &spec.name, top))?;
        Warnings::write(session.warnings(), err);
        let report = Self::report_stream(&spec, out);
        let to = Self::destination(&spec, &base, &report)?;
        {
            let mut out = report.borrow_mut();
            writeln!(out, "run {}: {}, top {}", spec.name, spec.analysis.name(), session.top())?;
            out.flush()?;
        }
        let mut live = LiveRecords { to, closed: None, fatal: None };
        let table = session.run(&mut live);
        live.finish()?;
        let table = table?;
        let fatal = live.fatal.clone();
        Self::write_result(&spec, &session, &table, &base, &report)?;
        if spec.raw_target() == Some(RawTarget::StandardOutput) {
            let bytes = Self::raw_bytes(&spec, &session, Path::new("-"))?;
            let mut out = out.borrow_mut();
            out.write_all(&bytes)?;
            out.flush()?;
        }
        let Some(fatal) = fatal else { return Ok(CliExit::Done) };
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = writeln!(err, "{}", Self::fatal_line(&fatal));
        Ok(CliExit::Failed)
    }

    /// Where the report of the run goes (its header, records, table and `wrote` lines): `out`, but standard error
    /// when the raw file takes standard output, which holds nothing else.
    fn report_stream(spec: &RunSpec, out: &Out) -> Out {
        match spec.raw_target() {
            Some(RawTarget::StandardOutput) => Rc::new(RefCell::new(io::stderr())),
            _ => out.clone(),
        }
    }

    /// The raw file of the run; `file` is what a refusal to write it names.
    fn raw_bytes(spec: &RunSpec, session: &Session, file: &Path) -> Result<Vec<u8>, Failure> {
        let mut bytes = Vec::new();
        let date = RawDate::utc(SystemTime::now());
        RawPlot::of(session)?.write(spec.raw_format, &date, &mut bytes).map_err(|error| Failure::Io { path: file.to_path_buf(), error })?;
        Ok(bytes)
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
    /// the text table; then the gradients, the Fourier tables, the plot, and the raw file when it is a file.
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
                if let Some(report) = session.outcome().noise.as_ref() {
                    TextTable::write_summary(&Table::summary(report), &mut *out)?;
                }
            }
        }
        // after the table or the `wrote` line, never in the CSV: the derivatives of the run's records
        if let Some(gradients) = &session.outcome().gradients {
            GradientTable::write_lost(gradients, table, &mut *out)?;
            GradientTable::write(gradients, &mut *out)?;
        }
        // after the table or the `wrote` line: the Fourier tables are part of the report, never of the CSV
        Self::write_fourier(&session.outcome().fourier, &mut *out)?;
        if let Some(target) = spec.plot_target() {
            PlotOutput::write(&session.plot()?, &target, base, &mut *out)?;
        }
        if let Some(RawTarget::File(file)) = spec.raw_target() {
            let bytes = Self::raw_bytes(spec, session, &file)?;
            Self::replace(base, &file, &bytes)?;
            writeln!(out, "wrote {}", file.display())?;
        }
        out.flush()?;
        Ok(())
    }

    /// One block for each of `tables`, each after an empty line: `fourier <signal>`, the harmonics, then `thd`, `hd2`
    /// and `hd3`. A run writes its own after its table; a batch can write those of each of its points.
    pub(crate) fn write_fourier(tables: &[FourierTable], out: &mut dyn Write) -> io::Result<()> {
        for table in tables {
            writeln!(out)?;
            writeln!(out, "fourier {}", table.signal)?;
            TextTable::write(&Table::fourier(table), out)?;
            TextTable::write_summary(&Table::distortion(table), out)?;
        }
        Ok(())
    }

    /// The run's request and the settings of this process's environment.
    fn selected(&self, project: &Project, name: Option<&str>) -> Result<(RunSpec, Settings), CommandRunStop> {
        let spec = project.request(name, &self.overrides)?;
        let settings = Settings::from_environment().map_err(|error| CommandRunStop::Failed(Failure::Backend(error.to_string())))?;
        Ok((spec, settings))
    }

    /// The line on standard error that says the run's design is being compiled, flushed before
    /// the compiler starts; a closed standard error leaves nothing to tell.
    pub(crate) fn announce(err: &mut dyn Write, run: &str, top: &str) {
        let _ = writeln!(err, "compiling run `{run}` (top {top}) with rustc").and_then(|()| err.flush());
    }

    /// What a relative output path is under: the project directory, the working
    /// directory for a lone file.
    fn base(&self, project: &Project) -> Result<PathBuf, Failure> {
        if self.lone().is_some() {
            return std::env::current_dir().map_err(|error| Failure::Io { path: PathBuf::from("."), error });
        }
        Ok(project.directory().to_path_buf())
    }

    /// Writes `text` to `file` (under `base` when relative), replacing whatever was there.
    pub(crate) fn replace(base: &Path, file: &Path, text: &[u8]) -> Result<(), Failure> {
        let target = base.join(file);
        std::fs::write(&target, text).map_err(|error| Failure::Io { path: file.to_path_buf(), error })
    }

    /// The project: a lone file when the target ends in `.msl` (its run is made from the flags,
    /// named by the file's stem), else the package at `--project`, else the nearest one upward
    /// from here.
    fn discover(&self) -> Result<Project, Failure> {
        if let Some(file) = self.lone() {
            return Project::file_with(file, self.resolution);
        }
        Locate::package(self.project.as_deref(), self.resolution)
    }

    /// The target, when it names a file.
    fn lone(&self) -> Option<&Path> {
        self.target.as_deref().map(Path::new).filter(|p| p.extension().is_some_and(|e| e == "msl"))
    }

}

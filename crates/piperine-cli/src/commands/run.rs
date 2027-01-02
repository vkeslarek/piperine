//! `RunCommand`: `piperine run`. Discover the project, take the run, open the
//! session, print the header, every record as it arrives, an empty line and the result table, then the gradient table of a
//! run with `gradients` and one block for each Fourier table of the run.
//! Standard output is data and deterministic; a first compile is announced on standard error. On a terminal, standard error also has the line of
//! where the run is and, at its end, how it went.

use std::cell::RefCell;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Instant, SystemTime};

use piperine_api::{BuildStep, OwnLinkerReason, CancelToken, FastReport, Progress, RenderNumber, RunStatus, RunSummary, Resolution, Batch, CsvTable, FourierTable, JsonRecord, Failure, OutputDestination, RawDate, RawPlot, RecordField, RequestOverrides, Project, Record, RunSink, RunSpec, Session, SessionState, Settings, Table, TableCell, Verdict};

use crate::cli::Out;
use crate::commands::{Locate, Warnings};
use crate::commands::batch::BatchCommand;
use crate::exit::CliExit;
use crate::interrupt::Interrupt;
use crate::render::diagnostic::DiagnosticReport;
use crate::render::delivery::Delivery;
use crate::render::gradients::GradientTable;
use crate::render::live_csv::LiveCsv;
use crate::render::record::RecordLine;
use crate::render::status_line::StatusLine;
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
    /// A file or standard output, as JSON Lines; `path` is the name the user gave it.
    Lines { to: Box<dyn Write>, path: PathBuf },
}

/// What a run writes as the solver delivers it, with the status line that says where it is. The line leaves the screen
/// before anything else is written to it.
struct LiveRecords {
    to: Destination,
    /// The status line, when there is one and the run has not ended.
    line: Option<StatusLine>,
    /// Standard output is the screen the status line is on.
    output_on_screen: bool,
    closed: Option<io::Error>,
    /// The first `sim` record whose `failed` is true: a `fatal` of the model.
    fatal: Option<Record>,
    /// The CSV on standard output, when `csv` is `-`.
    csv: Option<LiveCsv>,
    /// The token of the run, cancelled at a write that fails: nobody reads what the rest of the run would give.
    run: CancelToken,
}

impl RunSink for LiveRecords {
    fn progress(&mut self, progress: &Progress) {
        if let Some(line) = &self.line {
            line.change(|status| status.reach(progress));
        }
    }

    /// Takes the columns of a CSV written as the run goes.
    fn columns(&mut self, columns: &[String]) {
        if let Some(csv) = &mut self.csv {
            csv.columns(columns);
        }
    }

    /// Writes a row of a CSV written as the run goes.
    fn row(&mut self, row: &[TableCell]) {
        let line = self.line.as_ref().filter(|_| self.output_on_screen);
        if let Some(csv) = &mut self.csv {
            RunCommand::around(line, || csv.row(row));
            if csv.is_closed() {
                self.run.cancel();
            }
        }
    }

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
            Destination::Terminal { out, .. } => RunCommand::around(self.line.as_ref(), || {
                let mut out = out.borrow_mut();
                RecordLine::write(record, &mut *out).and_then(|()| out.flush())
            }),
            Destination::Lines { to, path } => {
                let on_screen = self.output_on_screen && OutputDestination::read(path) == OutputDestination::StandardOutput;
                RunCommand::around(self.line.as_ref().filter(|_| on_screen), || JsonRecord::write(record, to))
            }
        };
        if let Err(error) = written {
            self.closed = Some(error);
            self.run.cancel();
        }
    }
}

impl LiveRecords {
    /// Takes the status line off the screen for good and gives what it said last.
    fn stop_line(&mut self) -> Option<RunStatus> {
        self.line.take().map(StatusLine::stop)
    }

    /// Writes out what a file has buffered; the error of a failed write, whenever it happened,
    /// is the command's to report.
    fn finish(&mut self) -> Result<(), CommandRunStop> {
        if let Destination::Lines { to, path } = &mut self.to {
            if let Err(error) = to.flush() {
                self.closed.get_or_insert(error);
            }
            if let OutputDestination::File(_) = OutputDestination::read(path)
                && let Some(error) = self.closed.take()
            {
                return Err(CommandRunStop::Failed(Failure::Io { path: path.clone(), error }));
            }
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
        // standard output is the data's when an output asks for it, and the report then goes to standard error
        let report = Self::report_stream(&spec, out);
        if let Some(batch) = Batch::of(&spec)? {
            return Ok(BatchCommand { project: &project, spec: &spec, batch: &batch, settings: &settings, base: &base, judge: false, cancel: None, standard: out }.run(&report, err));
        }
        // DP-38: `--csv` is written as the run goes, a row at a time, unless a plot or a raw file needs the rows kept
        if let (Some(file), None, None) = (&spec.csv, &spec.plot, &spec.raw)
            && let OutputDestination::File(file) = OutputDestination::read(file)
        {
            spec.options.table_file = Some(base.join(file));
        }
        let delivery = Delivery { base: &base, standard: out };
        Self::single(&project, spec, &settings, delivery, &report, err)
    }

    /// The run that is no batch: its session opened and run to `delivery`, under the status line of a terminal.
    fn single(project: &Project, mut spec: RunSpec, settings: &Settings, delivery: Delivery, report: &Out, err: &mut dyn Write) -> Result<CliExit, CommandRunStop> {
        let line = StatusLine::on_terminal();
        let interrupt = Interrupt::handled()?;
        spec.options.cancel = Some(interrupt.token());
        let mut session = Self::open(project, &spec, settings, line.as_ref(), err)?;
        Self::around(line.as_ref(), || Warnings::write(session.warnings(), err));
        RunOutputs { spec: &spec, delivery, report }.run(interrupt, &mut session, line, err)
    }

    /// The session of `spec`, saying on `line`, else on `err`, what `rustc` builds while the user waits for it.
    fn open(project: &Project, spec: &RunSpec, settings: &Settings, line: Option<&StatusLine>, err: &mut dyn Write) -> Result<Session, CommandRunStop> {
        // CLI-07 AC 8: said before `rustc` runs, while the user waits for it
        let session = Session::open_announced(project, spec, settings, &mut |top, step| match line {
            Some(line) => line.change(|status| {
                if step == BuildStep::Started {
                    status.linked_by(OwnLinkerReason::expected(settings));
                }
                status.building(&spec.name, top, step);
            }),
            None => Self::announce(err, &spec.name, top, step, settings),
        })?;
        Ok(session)
    }

    /// The exit of a run that ran: failed when a record was fatal, which `err` then says.
    fn exit_of(fatal: Option<Record>, err: &mut dyn Write) -> CliExit {
        let Some(fatal) = fatal else { return CliExit::Done };
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = writeln!(err, "{}", Self::fatal_line(&fatal));
        CliExit::Failed
    }

    /// Runs `write` with the status line, when there is one, off the screen.
    fn around<T>(line: Option<&StatusLine>, write: impl FnOnce() -> T) -> T {
        match line {
            Some(line) => line.around(write),
            None => write(),
        }
    }

    /// What a verdict line says of a fast run after its counts: `, fast (step ...)`; nothing for a normal run.
    pub(super) fn fast_label(spec: &RunSpec) -> String {
        spec.fast_step().map(|step| format!(", {}", FastReport::label(step))).unwrap_or_default()
    }

    /// What a fast run did not check, on standard error after what it made.
    pub(super) fn write_fast(session: &Session, err: &mut dyn Write) {
        if let Some(fast) = &session.outcome().fast {
            // a closed standard error leaves nothing to tell, as for any line said there
            let _ = writeln!(err, "{}", fast.closing_lines());
        }
    }

    /// Where the report of the run goes (its header, records, table and `wrote` lines): `out`, but standard error
    /// when an output takes standard output, which holds nothing else.
    fn report_stream(spec: &RunSpec, out: &Out) -> Out {
        if spec.data_on_standard_output() { Rc::new(RefCell::new(io::stderr())) } else { out.clone() }
    }

    /// The raw file of the run; `file` is what a refusal to write it names.
    fn raw_bytes(spec: &RunSpec, session: &Session, file: &Path) -> Result<Vec<u8>, Failure> {
        let mut bytes = Vec::new();
        let date = RawDate::utc(SystemTime::now());
        RawPlot::of(session)?.write(spec.raw_format, &date, &mut bytes).map_err(|error| Failure::Io { path: file.to_path_buf(), error })?;
        Ok(bytes)
    }

    /// One block for each of `tables`, each after an empty line: `fourier <signal>`, the harmonics, then `thd`, `hd2`
    /// and `hd3`. A run writes its own after its table; a batch can write those of each of its points.
    pub(crate) fn write_fourier(tables: &[FourierTable], out: &mut dyn Write) -> io::Result<()> {
        for table in tables {
            writeln!(out)?;
            writeln!(out, "fourier {}", table.signal)?;
            TextTable::write(&Table::fourier(table), out)?;
            TextTable::write_summary(&Table::distortion(table), out)?;
            if let Some(warning) = table.warning() {
                writeln!(out, "warning: {warning}")?;
            }
        }
        Ok(())
    }

    /// The run's request and the settings of this process's environment.
    fn selected(&self, project: &Project, name: Option<&str>) -> Result<(RunSpec, Settings), CommandRunStop> {
        let spec = project.request(name, &self.overrides)?;
        let settings = Settings::from_environment().map_err(|error| CommandRunStop::Failed(Failure::Backend(error.to_string())))?;
        Ok((spec, settings))
    }

    /// The line on standard error that says the run's design is being compiled, written at the build's first step and
    /// flushed before the compiler starts; a closed standard error leaves nothing to tell.
    pub(crate) fn announce(err: &mut dyn Write, run: &str, top: &str, step: BuildStep, settings: &Settings) {
        if step == BuildStep::Started {
            let own = OwnLinkerReason::note(OwnLinkerReason::expected(settings));
            let _ = writeln!(err, "compiling run `{run}` (top {top}) with rustc{own}").and_then(|()| err.flush());
        }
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

/// The outputs of one run: what its request names, and where its report goes.
struct RunOutputs<'a> {
    spec: &'a RunSpec,
    delivery: Delivery<'a>,
    report: &'a Out,
}

impl RunOutputs<'_> {
    /// Runs the open session, watched by `interrupt`, and writes what it made: to its outputs as it goes and at its end,
    /// or where an interrupt stopped it. `line` says where the run is until then.
    fn run(&self, interrupt: &'static Interrupt, session: &mut Session, line: Option<StatusLine>, err: &mut dyn Write) -> Result<CliExit, CommandRunStop> {
        let mut live = self.live(interrupt, line)?;
        self.head(session, live.line.as_ref())?;
        let running = Instant::now();
        let ran = {
            let _watched = interrupt.watch();
            session.run(&mut live)
        };
        let elapsed = running.elapsed();
        let status = live.stop_line();
        live.finish()?;
        let table = match ran {
            Err(Failure::Cancelled) => {
                let stopped = self.write_stopped(session, &mut live);
                RunCommand::write_fast(session, err);
                return stopped;
            }
            ran => ran?,
        };
        if let Some(csv) = &mut live.csv {
            csv.finish(&table)?;
        }
        self.write_result(session, &table)?;
        RunCommand::write_fast(session, err);
        if let Some(status) = status {
            // a closed standard error leaves nothing to tell
            let _ = writeln!(err, "{}", RunSummary::of(&status, session, elapsed).line());
        }
        Ok(RunCommand::exit_of(live.fatal, err))
    }

    /// What the run writes as it goes.
    fn live(&self, interrupt: &Interrupt, line: Option<StatusLine>) -> Result<LiveRecords, CommandRunStop> {
        let csv = match &self.spec.csv {
            Some(path) if OutputDestination::read(path) == OutputDestination::StandardOutput => Some(LiveCsv::new(self.delivery.stream(path)?)),
            _ => None,
        };
        let to = match &self.spec.records {
            Some(path) => Destination::Lines { to: self.delivery.stream(path)?, path: path.clone() },
            None => Destination::Terminal { out: self.report.clone(), all_checks: self.spec.all_checks },
        };
        Ok(LiveRecords { to, line, output_on_screen: io::stdout().is_terminal(), closed: None, fatal: None, csv, run: interrupt.token() })
    }

    /// The line of the report that says what runs, after which the status line says it runs.
    fn head(&self, session: &Session, line: Option<&StatusLine>) -> io::Result<()> {
        RunCommand::around(line, || {
            let mut out = self.report.borrow_mut();
            writeln!(out, "{}", self.spec.heading(session.top()))?;
            out.flush()
        })?;
        if let Some(line) = line {
            line.change(RunStatus::running);
        }
        Ok(())
    }

    /// What a run an interrupt stopped made, to every output the run names, with a line that says where it stopped: exit
    /// 130. The status line has left the screen.
    fn write_stopped(&self, session: &mut Session, live: &mut LiveRecords) -> Result<CliExit, CommandRunStop> {
        let at = match session.state() {
            SessionState::Suspended(at) => {
                session.end_here(live)?;
                Some(format!("stopped at t = {:e} s", at.time))
            }
            // cancelled inside its operating point: nothing began
            SessionState::Ready => Some("stopped inside the operating point".to_string()),
            SessionState::Finished(_) | SessionState::Failed => None,
        };
        let table = session.table().clone();
        if let Some(csv) = &mut live.csv {
            csv.finish(&table)?;
        }
        let line = at.unwrap_or_else(|| match table.rows.last() {
            Some(row) => format!("stopped at {} = {}", table.columns[0], RenderNumber::text(&row[0])),
            None => "stopped before the first row".to_string(),
        });
        // an analysis that was ended has its outputs; one that never gave a row has no plot to draw
        // a table that went to its file as the run went holds no row here, and the file is still reported
        let has_rows = !table.rows.is_empty() || session.table_file_rows().is_some_and(|rows| rows > 0);
        if matches!(session.state(), SessionState::Finished(_)) && has_rows {
            self.write_result(session, &table)?;
        }
        let mut out = self.report.borrow_mut();
        writeln!(out, "{line}")?;
        out.flush()?;
        Ok(CliExit::Interrupted)
    }

    /// The table of the run as the request asks: the CSV table (already written as the run went when the options named a
    /// file for it), else the text table; then the gradients, the Fourier tables, the plot and the raw file.
    fn write_result(&self, session: &Session, table: &Table) -> Result<(), CommandRunStop> {
        let (spec, delivery) = (self.spec, &self.delivery);
        let mut out = self.report.borrow_mut();
        writeln!(out)?;
        // LF-L7: an output on standard output as the run went takes the place of the table
        let records_alone = spec.records.as_ref().is_some_and(|path| OutputDestination::read(path) == OutputDestination::StandardOutput);
        match (&spec.csv, session.table_file_rows()) {
            (Some(file), Some(rows)) => writeln!(out, "wrote {} ({rows} rows)", file.display())?,
            // already written, a row at a time (`LiveCsv`)
            (Some(file), None) if OutputDestination::read(file) == OutputDestination::StandardOutput => {}
            (Some(file), None) => {
                let mut text = Vec::new();
                CsvTable::write(table, &mut text)?;
                if delivery.whole(file, &text)? {
                    writeln!(out, "wrote {} ({} rows)", file.display(), table.rows.len())?;
                }
            }
            (None, _) => {
                if !records_alone {
                    TextTable::write(table, &mut *out)?;
                }
                if let Some(noise) = session.outcome().noise.as_ref() {
                    TextTable::write_summary(&Table::summary(noise), &mut *out)?;
                }
            }
        }
        // after the table or the `wrote` line, never in the CSV: the derivatives of the run's records
        if let Some(gradients) = &session.outcome().gradients {
            GradientTable::write_lost(gradients, table, &mut *out)?;
            GradientTable::write(gradients, &mut *out)?;
        }
        // after the table or the `wrote` line: the Fourier tables are part of the report, never of the CSV
        RunCommand::write_fourier(&session.outcome().fourier, &mut *out)?;
        if let Some(target) = spec.plot_target() {
            PlotOutput::write(&session.plot()?, &target, delivery.base, &mut *out)?;
        }
        if let Some(file) = &spec.raw
            && delivery.whole(file, &RunCommand::raw_bytes(spec, session, file)?)?
        {
            writeln!(out, "wrote {}", file.display())?;
        }
        out.flush()?;
        Ok(())
    }
}

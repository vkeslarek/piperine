//! `ReplCommand`: `piperine repl`. A shell over one session at a time: each line is read by [`ReplLine`] and is one call of
//! `piperine-api`. A line that fails is reported on standard error and the shell goes on; the exit code is 1 when any line
//! failed, else 0.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::PathBuf;

use piperine_api::{At, Batch, Failure, HostValue, Project, Record, RenderNumber, RequestOverrides, Resolution, RunSink, Session, Settings, Table, Verdict};

use crate::cli::Out;
use crate::commands::info::InfoCommand;
use crate::commands::run::{CommandRunStop, RunCommand};
use crate::commands::repl_line::ReplLine;
use crate::commands::{Locate, Warnings};
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;
use crate::render::record::RecordLine;
use crate::render::table::TextTable;

/// What is printed before each line is read from a terminal.
const PROMPT: &str = "piperine> ";

/// `piperine repl`: the package and the run the shell opens first.
pub struct ReplCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
    /// The run to open first.
    pub run: Option<String>,
}

impl ReplCommand {
    /// Runs the command: exit 1 for a project that does not load, before standard input is read, or when a line failed.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        let mut shell = match self.shell() {
            Ok(shell) => shell,
            Err(failure) => {
                // a closed standard error leaves nothing to tell; the command fails either way
                let _ = DiagnosticReport::write(&failure, err);
                return CliExit::Failed;
            }
        };
        if let Some(run) = &self.run
            && let Some(exit) = shell.perform(ReplLine::Open(run.clone()), out, err)
        {
            return exit;
        }
        let stdin = io::stdin();
        let prompt = stdin.is_terminal();
        shell.session(&mut stdin.lock(), prompt, out, err)
    }

    /// The shell over the package asked for, with the compiler settings of this process's environment.
    fn shell(&self) -> Result<ReplShell, Failure> {
        let project = Locate::package(self.project.as_deref(), self.resolution)?;
        let settings = Settings::from_environment().map_err(|error| Failure::Backend(error.to_string()))?;
        Ok(ReplShell::over(project, settings))
    }
}

/// The open session and how much of its table has been printed.
struct OpenRun {
    /// The session of the run.
    session: Session,
    /// The rows of the table printed so far.
    printed: usize,
}

/// The records of a `run` or a `continue`, printed as the solver delivers them.
struct ReplRecords {
    /// Standard output.
    out: Out,
    /// Print the passing checks too, as the run's request says.
    all_checks: bool,
    /// The first write that failed.
    closed: Option<io::Error>,
    /// The first `sim` record whose `failed` is true: a `fatal` of the model.
    fatal: Option<Record>,
}

impl RunSink for ReplRecords {
    /// Prints a record, hiding a passing check as `piperine run` does.
    fn record(&mut self, record: &Record) {
        if self.fatal.is_none() && Verdict::is_fatal(record) {
            self.fatal = Some(record.clone());
        }
        if self.closed.is_some() || (!self.all_checks && record.is_passing_check()) {
            return;
        }
        let mut out = self.out.borrow_mut();
        if let Err(error) = RecordLine::write(record, &mut *out).and_then(|()| out.flush()) {
            self.closed = Some(error);
        }
    }
}

/// The shell: the package, the session open on one of its runs, and whether a line has failed.
struct ReplShell {
    /// The package whose runs `open` takes.
    project: Project,
    /// Where `rustc` and the cache are.
    settings: Settings,
    /// The session open, if any.
    open: Option<OpenRun>,
    /// Whether a line has failed.
    failed: bool,
}

impl ReplShell {
    /// A shell over `project` with no session open.
    fn over(project: Project, settings: Settings) -> ReplShell {
        ReplShell { project, settings, open: None, failed: false }
    }

    /// Reads `input` one line at a time until `quit` or its end, writing the prompt before each read when `prompt`.
    fn session(&mut self, input: &mut dyn BufRead, prompt: bool, out: &Out, err: &mut dyn Write) -> CliExit {
        let mut bytes = Vec::new();
        loop {
            if prompt && let Err(error) = Self::prompt(out) {
                return Self::closed(&error, err);
            }
            bytes.clear();
            match input.read_until(b'\n', &mut bytes) {
                Ok(0) => break,
                Ok(_) => {}
                Err(error) => {
                    let _ = writeln!(err, "error: cannot read standard input: {error}");
                    return CliExit::Failed;
                }
            }
            let read = std::str::from_utf8(&bytes).map_err(|_| "the line is not UTF-8".to_string()).and_then(ReplLine::read);
            match read {
                Ok(ReplLine::Quit) => break,
                Ok(line) => {
                    if let Some(exit) = self.perform(line, out, err) {
                        return exit;
                    }
                }
                Err(message) => {
                    self.failed = true;
                    // a closed standard error leaves nothing to tell; the exit code still says a line failed
                    let _ = writeln!(err, "error: {message}");
                }
            }
        }
        if self.failed { CliExit::Failed } else { CliExit::Done }
    }

    /// Writes the prompt and flushes it.
    fn prompt(out: &Out) -> io::Result<()> {
        let mut out = out.borrow_mut();
        write!(out, "{PROMPT}")?;
        out.flush()
    }

    /// The end of a shell whose standard output cannot be written.
    fn closed(error: &io::Error, err: &mut dyn Write) -> CliExit {
        let _ = writeln!(err, "error: cannot write to standard output: {error}");
        CliExit::Failed
    }

    /// Does `line` and reports its failure; `Some` when the shell cannot go on.
    fn perform(&mut self, line: ReplLine, out: &Out, err: &mut dyn Write) -> Option<CliExit> {
        let done = match line {
            ReplLine::Open(run) => self.open(&run, out, err),
            ReplLine::Set { path, value } => self.set(&path, &value),
            ReplLine::Run => self.run(out, err),
            ReplLine::Continue(stop) => self.continue_to(stop, out, err),
            ReplLine::Print(path) => self.print(&path, out),
            ReplLine::Info => self.info(out),
            // the loop ends on `quit` itself
            ReplLine::Quit | ReplLine::Nothing => Ok(()),
        };
        let done = done.and_then(|()| out.borrow_mut().flush().map_err(CommandRunStop::from));
        match done {
            Ok(()) => None,
            Err(CommandRunStop::Failed(failure) | CommandRunStop::Usage(failure)) => {
                self.failed = true;
                let _ = DiagnosticReport::write(&failure, err);
                None
            }
            Err(CommandRunStop::Closed(error)) => Some(Self::closed(&error, err)),
        }
    }

    /// The open session; `P0012` when none is.
    fn current(open: &mut Option<OpenRun>) -> Result<&mut OpenRun, Failure> {
        open.as_mut().ok_or_else(|| Failure::Host { code: "P0012", message: "no session is open: `open <run>` first".to_string() })
    }

    /// `open <run>`: a session of that run of the manifest, in place of the one open. One that does not open leaves the
    /// one open as it was.
    fn open(&mut self, run: &str, out: &Out, err: &mut dyn Write) -> Result<(), CommandRunStop> {
        let spec = self.project.request(Some(run), &RequestOverrides::default())?;
        if Batch::of(&spec)?.is_some() {
            return Err(CommandRunStop::Failed(Failure::Host { code: "P0010", message: "a batch has no session: run it with `piperine run`".to_string() }));
        }
        let session = Session::open_announced(&self.project, &spec, &self.settings, &mut |top| RunCommand::announce(err, &spec.name, top))?;
        Warnings::write(session.warnings(), err);
        writeln!(out.borrow_mut(), "run {}: {}, top {}", spec.name, spec.analysis.name(), session.top())?;
        self.open = Some(OpenRun { session, printed: 0 });
        Ok(())
    }

    /// The value a `set` gives for `text`: a flag, an integer, a real, else the text the param's type reads. An integer
    /// literal too long for `i128` stays text, so no digit is lost to an `f64`; a word `f64` reads with no digit in it
    /// (`inf`, `nan`) stays text too, as it may name a variant.
    fn value(text: &str) -> HostValue {
        let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
        let is_integer_literal = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
        let is_numeral = !is_integer_literal && text.bytes().any(|byte| byte.is_ascii_digit());
        match text {
            "true" => HostValue::Bool(true),
            "false" => HostValue::Bool(false),
            _ => match (text.parse::<i128>(), text.parse::<f64>()) {
                (Ok(integer), _) => HostValue::Integer(integer),
                (Err(_), Ok(real)) if is_numeral => HostValue::Real(real),
                _ => HostValue::Text(text.to_string()),
            },
        }
    }

    /// `set <path>=<value>`, where the session is.
    fn set(&mut self, path: &str, value: &str) -> Result<(), CommandRunStop> {
        Self::current(&mut self.open)?.session.set(path, Self::value(value), At::Now)?;
        Ok(())
    }

    /// `run`: the session to its stop, then the rows not printed yet. A `fatal` of the model is said on standard error
    /// and fails the line.
    fn run(&mut self, out: &Out, err: &mut dyn Write) -> Result<(), CommandRunStop> {
        let open = Self::current(&mut self.open)?;
        let mut records = ReplRecords { out: out.clone(), all_checks: open.session.spec().all_checks, closed: None, fatal: None };
        let table = open.session.run(&mut records);
        if let Some(error) = records.closed {
            return Err(error.into());
        }
        let table = table?;
        let rows: Vec<_> = table.rows.range(open.printed..table.rows.len()).cloned().collect();
        open.printed = table.rows.len();
        TextTable::write(&Table { columns: table.columns.clone(), rows: rows.into() }, &mut *out.borrow_mut())?;
        if let Some(fatal) = records.fatal {
            self.failed = true;
            let _ = writeln!(err, "{}", RunCommand::fatal_line(&fatal));
        }
        Ok(())
    }

    /// `continue <stop>`: the stop of a finished transient moved, then as `run`.
    fn continue_to(&mut self, stop: f64, out: &Out, err: &mut dyn Write) -> Result<(), CommandRunStop> {
        Self::current(&mut self.open)?.session.continue_to(stop)?;
        self.run(out, err)
    }

    /// `print <path>`: the value at the instant the session is at, written as a table cell is.
    fn print(&mut self, path: &str, out: &Out) -> Result<(), CommandRunStop> {
        let cell = Self::current(&mut self.open)?.session.read(path)?;
        writeln!(out.borrow_mut(), "{path} = {}", RenderNumber::text(&cell))?;
        Ok(())
    }

    /// `info`: the tables of `piperine info`, for the open session.
    fn info(&mut self, out: &Out) -> Result<(), CommandRunStop> {
        let metadata = Self::current(&mut self.open)?.session.metadata();
        InfoCommand::write_tables(&metadata, &mut *out.borrow_mut())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;

    use piperine_parity::compile_cache::CompileCache;

    use super::*;

    /// A shell over a copy of `examples/rc`, and what it wrote.
    struct ShellOnCopy {
        /// The copy, removed when this is dropped.
        directory: tempfile::TempDir,
    }

    impl ShellOnCopy {
        /// A fresh copy of the example.
        fn new() -> ShellOnCopy {
            let directory = tempfile::tempdir().expect("tmp");
            ShellOnCopy::copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rc"), directory.path());
            ShellOnCopy { directory }
        }

        /// Copies the files under `from` into `to`.
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).expect("a directory");
            for entry in std::fs::read_dir(from).expect("a readable directory") {
                let path = entry.expect("an entry").path();
                let target = to.join(path.file_name().expect("a name"));
                if path.is_dir() {
                    ShellOnCopy::copy(&path, &target);
                } else {
                    std::fs::copy(&path, &target).expect("a copy");
                }
            }
        }

        /// The exit, the standard output and the standard error of a shell fed `input`.
        fn feed(&self, input: &str, prompt: bool) -> (CliExit, String, String) {
            let project = Project::at_with(self.directory.path(), Resolution::default()).unwrap_or_else(|failure| panic!("{failure}"));
            let mut shell = ReplShell::over(project, CompileCache::shared().settings());
            let written = Rc::new(RefCell::new(Vec::new()));
            let out: Out = written.clone();
            let mut err = Vec::new();
            let exit = shell.session(&mut io::Cursor::new(input.as_bytes()), prompt, &out, &mut err);
            let text = String::from_utf8(written.borrow().clone()).expect("text");
            (exit, text, String::from_utf8(err).expect("text"))
        }
    }

    #[test]
    fn a_command_before_open_is_refused_and_the_shell_goes_on() {
        let (exit, out, err) = ShellOnCopy::new().feed("run\nprint vout\nopen step\n", false);
        assert_eq!(exit, CliExit::Failed);
        assert_eq!(err.matches("P0012: no session is open: `open <run>` first").count(), 2, "{err}");
        assert_eq!(out, "run step: transient, top Step\n");
    }

    #[test]
    fn quit_ends_before_the_lines_after_it() {
        let (exit, out, err) = ShellOnCopy::new().feed("quit\nbogus\n", false);
        assert_eq!((exit, out.as_str(), err.as_str()), (CliExit::Done, "", ""));
    }

    #[test]
    fn no_prompt_is_printed_when_none_is_asked() {
        let (exit, out, err) = ShellOnCopy::new().feed("# a comment\n\n", false);
        assert_eq!((exit, out.as_str(), err.as_str()), (CliExit::Done, "", ""));
    }

    #[test]
    fn a_prompt_precedes_each_read_when_asked() {
        // three reads: the comment, `quit` is the second, so two prompts
        let (exit, out, _) = ShellOnCopy::new().feed("# a comment\nquit\n", true);
        assert_eq!((exit, out.as_str()), (CliExit::Done, "piperine> piperine> "));
        // the read that finds the end of the input has its prompt too
        let (_, out, _) = ShellOnCopy::new().feed("", true);
        assert_eq!(out, "piperine> ");
    }

    #[test]
    fn a_set_value_is_a_flag_an_integer_a_real_or_a_text() {
        assert_eq!(ReplShell::value("true"), HostValue::Bool(true));
        assert_eq!(ReplShell::value("-3"), HostValue::Integer(-3));
        assert_eq!(ReplShell::value("2e3"), HostValue::Real(2000.0));
        assert_eq!(ReplShell::value("2.5"), HostValue::Real(2.5));
        assert_eq!(ReplShell::value("0x10"), HostValue::Text("0x10".into()));
        assert_eq!(ReplShell::value("Fast"), HostValue::Text("Fast".into()));
        assert_eq!(ReplShell::value("Inf"), HostValue::Text("Inf".into()));
        // 2^127, one past `i128`
        let long = "170141183460469231731687303715884105728";
        assert_eq!(ReplShell::value(long), HostValue::Text(long.into()));
    }
}

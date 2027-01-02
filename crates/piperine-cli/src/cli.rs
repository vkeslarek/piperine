//! `Cli`: the command tree, built from data with `clap`'s builder interface (no derive), its
//! parse into one [`Invocation`], and its execution.

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;

use clap::builder::{OsStringValueParser, PathBufValueParser};
use clap::error::ErrorKind;
use clap::{Arg, ArgAction, Command};

use piperine_api::{GitRef, HostValue, ManifestSource, RequestOverrides, Resolution};

use crate::commands::abi_check::AbiCheckCommand;
use crate::commands::add::AddCommand;
use crate::commands::build::BuildCommand;
use crate::commands::check::CheckCommand;
use crate::commands::clean::CleanCommand;
use crate::commands::external::ExternalCommand;
use crate::commands::fmt::FmtCommand;
use crate::commands::info::InfoCommand;
use crate::commands::list::ListCommand;
use crate::commands::new::NewCommand;
use crate::commands::py::PyInitCommand;
use crate::commands::remove::RemoveCommand;
use crate::commands::repl::ReplCommand;
use crate::commands::run::RunCommand;
use crate::commands::test::TestCommand;
use crate::commands::tree::TreeCommand;
use crate::commands::update::UpdateCommand;
use crate::exit::CliExit;

/// Where a command writes its data. Shared, because the records of a run are written by the
/// solver's sink while the command goes on to write the table.
pub type Out = Rc<RefCell<dyn Write>>;

/// One argument of a command: its id, whether it is a positional, a switch or a valued flag,
/// and its help line.
struct ArgumentRow {
    id: &'static str,
    kind: ArgumentKind,
    help: &'static str,
}

/// How a command-line argument accepts and parses its values.
enum ArgumentKind {
    /// A positional argument; `many` takes any number of values.
    Positional { required: bool, many: bool },
    /// `--<id>`, no value.
    Switch,
    /// `--<id> <value>`, one text; `value` names the placeholder of the usage line.
    Text { value: &'static str },
    /// `--<id> <value>`, one text that is not empty.
    Named { value: &'static str },
    /// `--<id> <value>`, a path.
    Path { value: &'static str },
    /// `--<id> <value>`, a real number.
    Real { value: &'static str },
    /// `--<id> <value>`, a whole number.
    Count { value: &'static str },
    /// `--<id> <value>`, given any number of times.
    Texts { value: &'static str },
    /// `--<id> <value>`, texts split at `,`, given any number of times.
    List { value: &'static str },
    /// `--<id> <value>`, real numbers split at `,`, given any number of times.
    Reals { value: &'static str },
    /// `--<id> <path>=<real>`, given any number of times.
    Param,
    /// `--<id> <path>=<value>`, given any number of times: a real, or text the param's type reads.
    Given,
    /// `--<id> <name>=<value>`, given any number of times; the value is checked when the run is
    /// built, so a value that is no number is a `P0010` naming the entry, not a usage error.
    Setting,
}

/// The parsers of the typed values of a flag.
struct CliValues;

impl CliValues {
    /// A real number.
    fn real(text: &str) -> Result<f64, String> {
        match HostValue::number(text) {
            Some(number) => number.map_err(|refusal| refusal.to_string()),
            None => Err(format!("`{text}` is not a number")),
        }
    }

    /// A text that is not empty.
    fn named(text: &str) -> Result<String, String> {
        if text.is_empty() { Err("the value is empty".to_string()) } else { Ok(text.to_string()) }
    }

    /// A whole number.
    fn count(text: &str) -> Result<u32, String> {
        text.parse::<u32>().map_err(|_| format!("`{text}` is not a whole number"))
    }

    /// The path and the real value of a `<path>=<real>` flag's `text` (`--nodeset`), split at the last `=`; a flag is 1 or 0.
    fn path_real(text: &str) -> Result<(String, f64), String> {
        let (path, value) = CliValues::path_and_value(text)?;
        let real = match value.as_str() {
            "true" => 1.0,
            "false" => 0.0,
            other => CliValues::real(other)?,
        };
        Ok((path, real))
    }

    /// The path and the text of `--param`'s `text`, split at the last `=`: the text is kept whole, for the param's type to read (an integer literal in a radix, a variant name, `None`, a number, a flag, D24).
    fn param(text: &str) -> Result<(String, String), String> {
        CliValues::path_and_value(text)
    }

    /// `<path>=<value>` split at the last `=`; a text with no `=` or no path is refused.
    fn path_and_value(text: &str) -> Result<(String, String), String> {
        let (path, value) = text.rsplit_once('=').ok_or_else(|| format!("`{text}` is not <path>=<value>"))?;
        if path.is_empty() {
            return Err(format!("`{text}` names no path"));
        }
        Ok((path.to_string(), value.to_string()))
    }

    /// The name and the text of `--simparam`'s `text`, split at the first `=`.
    fn setting(text: &str) -> Result<(String, String), String> {
        let (name, value) = text.split_once('=').ok_or_else(|| format!("`{text}` is not <name>=<value>"))?;
        if name.is_empty() {
            return Err(format!("`{text}` names no session parameter"));
        }
        Ok((name.to_string(), value.to_string()))
    }
}

/// One command: its name, its help line and its arguments.
struct CommandRow {
    name: &'static str,
    about: &'static str,
    arguments: &'static [ArgumentRow],
}

/// The built-in commands but `py`, in the order `--help` lists them.
const COMMANDS: &[CommandRow] = &[
    CommandRow {
        name: "check",
        about: "Parse, resolve, type-check and elaborate the project's runs, without building the design",
        arguments: &[ArgumentRow { id: "target", kind: ArgumentKind::Positional { required: false, many: false }, help: "a lone .msl file to check" }, DENY_WARNINGS_ROW],
    },
    CommandRow {
        name: "build",
        about: "Compile the top of every run",
        arguments: &[
            ArgumentRow { id: "runs", kind: ArgumentKind::Positional { required: false, many: true }, help: "the runs to build; all when none is named" },
            ArgumentRow { id: "verbose", kind: ArgumentKind::Switch, help: "print the path of the generated Rust source" },
            DENY_WARNINGS_ROW,
        ],
    },
    CommandRow {
        name: "run",
        about: "Run one run of the project, or a lone .msl file",
        arguments: &[
            ArgumentRow { id: "target", kind: ArgumentKind::Positional { required: false, many: false }, help: "a run name, or a .msl file" },
            ArgumentRow { id: "bench", kind: ArgumentKind::Path { value: "FILE" }, help: "the bench file; the root crate is this file" },
            ArgumentRow { id: "top", kind: ArgumentKind::Text { value: "MODULE" }, help: "the module without ports to elaborate" },
            ArgumentRow { id: "analysis", kind: ArgumentKind::Text { value: "ANALYSIS" }, help: "op, dc, ac, noise, transient, tf, pz, sens, pss or sp" },
            ArgumentRow { id: "stop", kind: ArgumentKind::Real { value: "SECONDS" }, help: "transient: the end time" },
            ArgumentRow { id: "max-step", kind: ArgumentKind::Real { value: "SECONDS" }, help: "transient, pss: the largest step" },
            ArgumentRow { id: "print-step", kind: ArgumentKind::Real { value: "SECONDS" }, help: "transient, pss: the spacing of the printed rows" },
            ArgumentRow { id: "sweep", kind: ArgumentKind::Text { value: "PATH" }, help: "dc: the source to sweep" },
            ArgumentRow { id: "from", kind: ArgumentKind::Real { value: "VALUE" }, help: "the first value of a sweep (dc), the first frequency (ac, noise, sp), or the first time kept" },
            ArgumentRow { id: "to", kind: ArgumentKind::Real { value: "VALUE" }, help: "the last value of a sweep (dc), or the last frequency (ac, noise, sp)" },
            ArgumentRow { id: "step", kind: ArgumentKind::Real { value: "VALUE" }, help: "dc: the sweep step" },
            ArgumentRow { id: "per-decade", kind: ArgumentKind::Count { value: "N" }, help: "ac, noise, sp: points per decade" },
            ArgumentRow { id: "points", kind: ArgumentKind::Count { value: "N" }, help: "ac, noise, sp: points in all" },
            ArgumentRow { id: "print", kind: ArgumentKind::Texts { value: "SIGNAL" }, help: "a signal to print (repeatable)" },
            ArgumentRow { id: "stream", kind: ArgumentKind::Texts { value: "STREAM" }, help: "a record stream to print (repeatable)" },
            ArgumentRow { id: "param", kind: ArgumentKind::Given, help: "set a parameter before the run: <path>=<value> (repeatable)" },
            ArgumentRow { id: "csv", kind: ArgumentKind::Path { value: "FILE" }, help: "write the table as CSV to this file, or `-` for standard output, a row at a time" },
            ArgumentRow { id: "records", kind: ArgumentKind::Path { value: "FILE" }, help: "write the records as JSON Lines to this file, or `-` for standard output" },
            ArgumentRow { id: "plot", kind: ArgumentKind::Path { value: "FILE" }, help: "write the plot to this file (.svg or .png), or `-` for a text plot" },
            ArgumentRow { id: "raw", kind: ArgumentKind::Path { value: "FILE" }, help: "write the result as an ngspice raw file to this file" },
            ArgumentRow { id: "raw-format", kind: ArgumentKind::Text { value: "FORMAT" }, help: "the form of the raw file: binary (default) or ascii" },
            ArgumentRow { id: "all-checks", kind: ArgumentKind::Switch, help: "print the passing checks too, of the streams the run keeps" },
            ArgumentRow { id: "reltol", kind: ArgumentKind::Real { value: "VALUE" }, help: "the relative tolerance of the solver" },
            ArgumentRow { id: "abstol", kind: ArgumentKind::Real { value: "AMPERES" }, help: "the absolute tolerance of a flow" },
            ArgumentRow { id: "vntol", kind: ArgumentKind::Real { value: "VOLTS" }, help: "the absolute tolerance of a potential" },
            ArgumentRow { id: "trtol", kind: ArgumentKind::Real { value: "VALUE" }, help: "the factor on the truncation error a transient accepts" },
            ArgumentRow { id: "temp", kind: ArgumentKind::Real { value: "CELSIUS" }, help: "the temperature of the run, in degrees Celsius" },
            ArgumentRow { id: "resolution", kind: ArgumentKind::Real { value: "SECONDS" }, help: "the tick of the digital engine, in seconds" },
            ArgumentRow { id: "maxrounds", kind: ArgumentKind::Count { value: "N" }, help: "the bound on the rounds of an operating point" },
            ArgumentRow { id: "maxmicro", kind: ArgumentKind::Count { value: "N" }, help: "the bound on the microsteps of one instant" },
            ArgumentRow { id: "max-steps", kind: ArgumentKind::Count { value: "N" }, help: "the budget of attempts a transient may make (default 2000000)" },
            ArgumentRow { id: "threads", kind: ArgumentKind::Count { value: "N" }, help: "how many threads evaluate the analog devices of a run (default 1; one for a batch's point)" },
            ArgumentRow { id: "ttol", kind: ArgumentKind::Real { value: "SECONDS" }, help: "the time tolerance of a `cross` that writes none (default 1 ps)" },
            ArgumentRow { id: "dt-min", kind: ArgumentKind::Real { value: "SECONDS" }, help: "the smallest step a transient takes (default 1 fs)" },
            ArgumentRow { id: "fast", kind: ArgumentKind::Switch, help: "a fast transient, at the stop time divided by 1000: what is shorter than one fast step is not there" },
            ArgumentRow { id: "fast-step", kind: ArgumentKind::Real { value: "SECONDS" }, help: "a fast transient with this fast step: a ringing loses about 3 % at twenty fast steps a period, and one of four or five a period loses its size without a warning" },
            ArgumentRow { id: "nodeset", kind: ArgumentKind::Param, help: "seed an operating point's first iterate: <node>=<value> (repeatable)" },
            ArgumentRow { id: "simparam", kind: ArgumentKind::Setting, help: "set a session parameter a design reads with simparam(): <name>=<value> (repeatable)" },
            ArgumentRow { id: "input", kind: ArgumentKind::Text { value: "SOURCE" }, help: "tf, pz: the instance that excites; noise: the instance the noise is referred to" },
            ArgumentRow { id: "output", kind: ArgumentKind::Text { value: "NODE" }, help: "tf, pz, noise: the node that is measured (noise: also v(a, b) or i(instance))" },
            ArgumentRow { id: "wrt", kind: ArgumentKind::Texts { value: "PARAM" }, help: "sens: a param to differentiate by (repeatable)" },
            ArgumentRow { id: "period", kind: ArgumentKind::Real { value: "SECONDS" }, help: "pss: the period of the drive" },
            ArgumentRow { id: "tstab", kind: ArgumentKind::Real { value: "SECONDS" }, help: "pss: the length of the transient that comes before the orbit (default 0)" },
            ArgumentRow { id: "ports", kind: ArgumentKind::List { value: "NODE,.." }, help: "sp: the nodes that are the ports, in order (repeatable)" },
            ArgumentRow { id: "z0", kind: ArgumentKind::Reals { value: "OHMS,.." }, help: "sp: the reference impedance of every port, or one for each (default 50)" },
            ArgumentRow { id: "fourier", kind: ArgumentKind::Real { value: "HERTZ" }, help: "transient, pss: the fundamental of a Fourier table of each printed signal" },
            ArgumentRow { id: "harmonics", kind: ArgumentKind::Count { value: "N" }, help: "transient, pss: how many harmonics each Fourier table has, 1 to 99 (default 9)" },
            ArgumentRow { id: "gradients", kind: ArgumentKind::Texts { value: "PARAM" }, help: "op, dc, transient: a param to differentiate every record and signal by (repeatable)" },
            ArgumentRow { id: "exclude-gradients", kind: ArgumentKind::Texts { value: "PARAM" }, help: "a param with no gradient in this run (repeatable)" },
            ArgumentRow { id: "sweeps", kind: ArgumentKind::Texts { value: "AXIS" }, help: "one axis of a sweep: <path>=<from>:<to>:<step> or <path>=<v1>,<v2>,.. (repeatable)" },
            ArgumentRow { id: "mc", kind: ArgumentKind::Text { value: "KEY=VALUE,.." }, help: "a Monte Carlo run: draws=<n>,seed=<s>" },
            ArgumentRow { id: "vary", kind: ArgumentKind::Texts { value: "ENTRY" }, help: "a param drawn: <param>=<dist>,<key>=<value>,.. (repeatable)" },
            ArgumentRow { id: "jobs", kind: ArgumentKind::Count { value: "N" }, help: "how many points of a batch run at once (default one for each core)" },
            DENY_WARNINGS_ROW,
        ],
    },
    CommandRow {
        name: "test",
        about: "Run the project's runs and judge them by their checks",
        arguments: &[ArgumentRow { id: "runs", kind: ArgumentKind::Positional { required: false, many: true }, help: "the runs to test; all when none is named" }, DENY_WARNINGS_ROW],
    },
    CommandRow {
        name: "new",
        about: "Create a project: the RC low-pass filter",
        arguments: &[ArgumentRow { id: "name", kind: ArgumentKind::Positional { required: true, many: false }, help: "the package name, and the directory created" }],
    },
    CommandRow {
        name: "clean",
        about: "Remove the project's target directory",
        arguments: &[ArgumentRow { id: "cache", kind: ArgumentKind::Switch, help: "also remove the cache of compiled designs" }],
    },
    CommandRow {
        name: "fmt",
        about: "Format the project's .msl files, keeping every comment",
        arguments: &[
            ArgumentRow { id: "files", kind: ArgumentKind::Positional { required: false, many: true }, help: "the files to format; every file under src/ and benches/ when none is named" },
            ArgumentRow { id: "check", kind: ArgumentKind::Switch, help: "write nothing; fail if a file would change" },
        ],
    },
    CommandRow {
        name: "info",
        about: "List the params, ports and record streams of a run's design, simulating nothing",
        arguments: &[ArgumentRow { id: "target", kind: ArgumentKind::Positional { required: false, many: false }, help: "the run to describe, or a lone .msl file; the only run when none is named" }],
    },
    CommandRow {
        name: "add",
        about: "Add a path or git dependency to the package",
        arguments: &[
            ArgumentRow { id: "name", kind: ArgumentKind::Positional { required: false, many: false }, help: "the dependency's key; the package's name or the URL's last segment when none is given" },
            ArgumentRow { id: "path", kind: ArgumentKind::Path { value: "DIR" }, help: "the directory of the package to depend on" },
            ArgumentRow { id: "git", kind: ArgumentKind::Named { value: "URL" }, help: "the git repository to depend on" },
            ArgumentRow { id: "rev", kind: ArgumentKind::Named { value: "REV" }, help: "with --git: the commit" },
            ArgumentRow { id: "tag", kind: ArgumentKind::Named { value: "TAG" }, help: "with --git: the tag" },
            ArgumentRow { id: "branch", kind: ArgumentKind::Named { value: "BRANCH" }, help: "with --git: the branch" },
        ],
    },
    CommandRow {
        name: "remove",
        about: "Remove a dependency from the package",
        arguments: &[ArgumentRow { id: "name", kind: ArgumentKind::Positional { required: true, many: false }, help: "the dependency's key" }],
    },
    CommandRow {
        name: "tree",
        about: "List the package's dependencies as a tree",
        arguments: &[],
    },
    CommandRow {
        name: "update",
        about: "Resolve the lockfile's references again",
        arguments: &[ArgumentRow { id: "name", kind: ArgumentKind::Positional { required: false, many: false }, help: "the package of the lockfile to update; every one when none is named" }],
    },
    CommandRow {
        name: "repl",
        about: "Open an interactive shell on a run of the project",
        arguments: &[ArgumentRow { id: "target", kind: ArgumentKind::Positional { required: false, many: false }, help: "the run to open first" }],
    },
];

/// The `--deny-warnings` switch of `check`, `build`, `run` and `test` (§0.2).
const DENY_WARNINGS: &str = "deny-warnings";

/// The row of `--deny-warnings`.
const DENY_WARNINGS_ROW: ArgumentRow = ArgumentRow { id: DENY_WARNINGS, kind: ArgumentKind::Switch, help: "treat every warning as an error" };

/// The arguments of `piperine py init`, in the order its `--help` lists them.
const PY_INIT: &[ArgumentRow] = &[
    ArgumentRow { id: "dir", kind: ArgumentKind::Positional { required: false, many: false }, help: "the project directory; the current directory when none is named" },
    ArgumentRow { id: "source", kind: ArgumentKind::Path { value: "PATH" }, help: "the piperine-python directory or built wheel to install; PIPERINE_PYTHON_SOURCE, else the checkout found upward" },
    ArgumentRow { id: "python", kind: ArgumentKind::Named { value: "PYTHON" }, help: "the interpreter that creates the venv; PYTHON, else python3 or python" },
    ArgumentRow { id: "venv", kind: ArgumentKind::Path { value: "DIR" }, help: "the virtual environment to create or reuse; <dir>/.venv when none is named" },
    ArgumentRow { id: "run", kind: ArgumentKind::Named { value: "RUN" }, help: "the run the generated test runs; the test only opens the project when none is named" },
    ArgumentRow { id: "force", kind: ArgumentKind::Switch, help: "replace an existing tests/test_piperine.py" },
];

/// The name of the command that checks a device library.
const ABI_CHECK: &str = "abi-check";

/// The flag every command but `new` and `abi-check` takes: the package directory, searched nowhere else.
const PROJECT: &str = "project";

/// The switches of the resolution, which every command that takes [`PROJECT`] takes too.
const LOCKED: &str = "locked";

/// The switch that forbids a fetch.
const OFFLINE: &str = "offline";

/// The switch of `piperine` itself that lists every command.
const LIST: &str = "list";

/// What the command line asked for: one command and its arguments. `project` is the directory
/// given with `--project`.
#[derive(Debug, Clone, PartialEq)]
pub enum Invocation {
    /// Check a project or a single source file.
    Check {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// A single source file to check instead of the package.
        target: Option<PathBuf>,
        /// Treat every warning as an error.
        deny_warnings: bool,
    },
    /// Build the selected project runs.
    Build {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// Run names; an empty list selects all runs.
        runs: Vec<String>,
        /// Include generated source paths in the output.
        verbose: bool,
        /// Treat every warning as an error.
        deny_warnings: bool,
    },
    /// `refused` is the `P0010` of a flag value that is no number, raised when the command runs.
    Run {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// Run name or source file, when supplied.
        target: Option<String>,
        /// Settings supplied by command-line flags.
        overrides: RequestOverrides,
        /// Invalid numeric flag value to report before the run.
        refused: Option<String>,
        /// Treat every warning as an error.
        deny_warnings: bool,
    },
    /// Run and judge the selected project runs.
    Test {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// Run names; an empty list selects all runs.
        runs: Vec<String>,
        /// Treat every warning as an error.
        deny_warnings: bool,
    },
    /// Create a project from the embedded template.
    New {
        /// Package name and directory to create.
        name: String,
    },
    /// Create the Python environment and the starting test of a project (`piperine py init`).
    PyInit {
        /// The project directory; the current directory when none is named.
        directory: Option<PathBuf>,
        /// The `piperine-python` source to install.
        source: Option<PathBuf>,
        /// The interpreter that creates the venv.
        python: Option<String>,
        /// The virtual environment; `<dir>/.venv` when none is named.
        venv: Option<PathBuf>,
        /// The run the generated test runs.
        run: Option<String>,
        /// Replace an existing starting test.
        force: bool,
    },
    /// Remove project build output and optionally the compiled design cache.
    Clean {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// Also remove owned compiled design cache entries.
        cache: bool,
    },
    /// Format source files or check whether they need formatting.
    Fmt {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// Files to format; an empty list selects the project sources.
        files: Vec<PathBuf>,
        /// Report changes without writing files.
        check: bool,
    },
    /// Describe a run or single source file without simulation.
    Info {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// Run name or source file, when supplied.
        target: Option<String>,
    },
    /// Add a dependency to the package.
    Add {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// The dependency's key; chosen from the source when none is given.
        name: Option<String>,
        /// Where the dependency is.
        source: ManifestSource,
    },
    /// Remove a dependency of the package.
    Remove {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// The dependency's key.
        name: String,
    },
    /// List the dependencies of the package as a tree.
    Tree {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
    },
    /// Resolve the lockfile's references again.
    Update {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// The package of the lockfile to update; every one when none is named.
        name: Option<String>,
    },
    /// Open the shell.
    Repl {
        /// Package directory, or discover one upward from the current directory.
        project: Option<PathBuf>,
        /// What `--locked` and `--offline` allow of the resolution.
        resolution: Resolution,
        /// The run to open first.
        run: Option<String>,
    },
    /// `piperine <name> [args]` with `<name>` no built-in command.
    External {
        /// The command's name.
        name: String,
        /// Everything written after it.
        arguments: Vec<OsString>,
    },
    /// `piperine --list`.
    List,
    /// Hold a device library to the device ABI.
    AbiCheck {
        /// The file of the library.
        library: PathBuf,
    },
}

impl Invocation {
    /// The command's name, as a user types it.
    pub fn name(&self) -> &'static str {
        match self {
            Invocation::Check { .. } => "check",
            Invocation::Build { .. } => "build",
            Invocation::Run { .. } => "run",
            Invocation::Test { .. } => "test",
            Invocation::New { .. } => "new",
            Invocation::PyInit { .. } => "py",
            Invocation::Clean { .. } => "clean",
            Invocation::Fmt { .. } => "fmt",
            Invocation::Info { .. } => "info",
            Invocation::Add { .. } => "add",
            Invocation::Remove { .. } => "remove",
            Invocation::Tree { .. } => "tree",
            Invocation::Update { .. } => "update",
            Invocation::Repl { .. } => "repl",
            Invocation::External { .. } => "external",
            Invocation::List => "list",
            Invocation::AbiCheck { .. } => ABI_CHECK,
        }
    }
}

/// The command line.
pub struct Cli;

impl Cli {
    /// The command tree: `piperine` with the commands of [`COMMANDS`] `abi-check` and `py`, `--list`, and any other name taken as an
    /// external command.
    pub fn command() -> Command {
        let mut root = Command::new("piperine")
            .version(env!("CARGO_PKG_VERSION"))
            .about("Run MSL projects: check, build, run, test, new, clean, fmt, info, abi-check, add, remove, tree, update, repl and py")
            .subcommand_required(false)
            .arg_required_else_help(true)
            .disable_help_subcommand(true)
            .allow_external_subcommands(true)
            .external_subcommand_value_parser(OsStringValueParser::new())
            .arg(Arg::new(LIST).long(LIST).action(ArgAction::SetTrue).help("list every command, the `piperine-<name>` programs of PATH included"));
        for row in COMMANDS {
            let mut command = Command::new(row.name).about(row.about);
            if row.name != "new" {
                command = command.arg(Arg::new(PROJECT).long(PROJECT).value_name("DIR").value_parser(PathBufValueParser::new()).help("the package directory; no search upward"));
                command = command.arg(Arg::new(LOCKED).long(LOCKED).action(ArgAction::SetTrue).help("fail instead of writing the lockfile"));
                command = command.arg(Arg::new(OFFLINE).long(OFFLINE).action(ArgAction::SetTrue).help("fetch nothing: use what is cached"));
            }
            for arg in row.arguments {
                command = command.arg(Cli::argument(arg));
            }
            root = root.subcommand(command);
        }
        root.subcommand(Cli::abi_check_command()).subcommand(Cli::py_command())
    }

    /// `piperine abi-check`: it takes a file and no project.
    fn abi_check_command() -> Command {
        Command::new(ABI_CHECK)
            .about("Hold a device library to the device ABI, one line per check")
            .arg(Arg::new("library").required(true).value_name("LIBRARY").value_parser(PathBufValueParser::new()).help("the shared library that exports `piperine_abi_1`"))
            .after_help("Exit codes:\n  0  every check that ran passed\n  1  a check failed, nothing could be checked, or the file is no device library\n  2  the command line is wrong\n\nThe checks run the library's code in this process: check only a library you trust.")
    }

    /// `piperine py`: the Python setup submenu. With no subcommand it prints its help.
    fn py_command() -> Command {
        let mut init = Command::new("init").about("Create the project's Python environment and a starting pytest script");
        for arg in PY_INIT {
            init = init.arg(Cli::argument(arg));
        }
        Command::new("py").about("Set up the Python host: init").subcommand_required(true).arg_required_else_help(true).disable_help_subcommand(true).subcommand(init)
    }

    /// Builds the clap argument and value parser described by a command row.
    fn argument(row: &ArgumentRow) -> Arg {
        let arg = Arg::new(row.id).help(row.help);
        match row.kind {
            ArgumentKind::Positional { required, many } => {
                let arg = arg.required(required);
                if many { arg.action(ArgAction::Append).num_args(0..) } else { arg.action(ArgAction::Set) }
            }
            ArgumentKind::Switch => arg.long(row.id).action(ArgAction::SetTrue),
            ArgumentKind::Text { value } => arg.long(row.id).value_name(value).action(ArgAction::Set),
            ArgumentKind::Named { value } => arg.long(row.id).value_name(value).value_parser(CliValues::named).action(ArgAction::Set),
            ArgumentKind::Path { value } => arg.long(row.id).value_name(value).value_parser(PathBufValueParser::new()).action(ArgAction::Set),
            ArgumentKind::Real { value } => arg.long(row.id).value_name(value).value_parser(CliValues::real).allow_negative_numbers(true).action(ArgAction::Set),
            ArgumentKind::Count { value } => arg.long(row.id).value_name(value).value_parser(CliValues::count).action(ArgAction::Set),
            ArgumentKind::Texts { value } => arg.long(row.id).value_name(value).action(ArgAction::Append),
            ArgumentKind::List { value } => arg.long(row.id).value_name(value).value_delimiter(',').action(ArgAction::Append),
            ArgumentKind::Reals { value } => arg.long(row.id).value_name(value).value_parser(CliValues::real).value_delimiter(',').allow_negative_numbers(true).action(ArgAction::Append),
            ArgumentKind::Param => arg.long(row.id).value_name("PATH=VALUE").value_parser(CliValues::path_real).action(ArgAction::Append),
            ArgumentKind::Given => arg.long(row.id).value_name("PATH=VALUE").value_parser(CliValues::param).action(ArgAction::Append),
            ArgumentKind::Setting => arg.long(row.id).value_name("NAME=VALUE").value_parser(CliValues::setting).action(ArgAction::Append),
        }
    }

    /// The settings the flags of `run` gave, one field per key of a run table.
    fn overrides(m: &clap::ArgMatches) -> RequestOverrides {
        let text = |id: &str| m.get_one::<String>(id).cloned();
        let path = |id: &str| m.get_one::<PathBuf>(id).cloned();
        let real = |id: &str| m.get_one::<f64>(id).copied();
        let count = |id: &str| m.get_one::<u32>(id).copied();
        let texts = |id: &str| -> Vec<String> { m.get_many::<String>(id).map(|v| v.cloned().collect()).unwrap_or_default() };
        RequestOverrides {
            bench: path("bench"),
            top: text("top"),
            analysis: text("analysis"),
            stop: real("stop"),
            max_step: real("max-step"),
            print_step: real("print-step"),
            sweep: text("sweep"),
            from: real("from"),
            to: real("to"),
            step: real("step"),
            per_decade: count("per-decade"),
            points: count("points"),
            print: texts("print"),
            streams: texts("stream"),
            params: Cli::given_params(m),
            all_checks: m.get_flag("all-checks").then_some(true),
            reltol: real("reltol"),
            abstol: real("abstol"),
            vntol: real("vntol"),
            trtol: real("trtol"),
            temp: real("temp"),
            resolution: real("resolution"),
            maxrounds: count("maxrounds"),
            maxmicro: count("maxmicro"),
            max_steps: count("max-steps"),
            threads: count("threads"),
            ttol: real("ttol"),
            dt_min: real("dt-min"),
            fast: m.get_flag("fast").then_some(true),
            fast_step: real("fast-step"),
            input: text("input"),
            output: text("output"),
            with_respect_to: texts("wrt"),
            period: real("period"),
            tstab: real("tstab"),
            nodeset: m.get_many::<(String, f64)>("nodeset").map(|v| v.cloned().collect()).unwrap_or_default(),
            simparam: Cli::simparam_entries(m).0,
            ports: m.get_many::<String>("ports").map(|v| v.cloned().collect()),
            z0: m.get_many::<f64>("z0").map(|v| v.copied().collect()),
            fourier: real("fourier"),
            harmonics: count("harmonics"),
            gradients: texts("gradients"),
            exclude_gradients: texts("exclude-gradients"),
            sweeps: texts("sweeps"),
            mc: text("mc"),
            vary: texts("vary"),
            jobs: count("jobs").map(|jobs| jobs as usize),
            ..Cli::output_overrides(m)
        }
    }

    /// The files a run writes, as the flags name them; every other override is left unset.
    fn output_overrides(m: &clap::ArgMatches) -> RequestOverrides {
        let path = |id: &str| m.get_one::<PathBuf>(id).cloned();
        RequestOverrides {
            csv: path("csv"),
            records: path("records"),
            plot: path("plot"),
            raw: path("raw"),
            raw_format: m.get_one::<String>("raw-format").cloned(),
            ..RequestOverrides::default()
        }
    }

    /// The fault (`P0010`) of the first flag of `m` checked when the run is built whose value is no
    /// number, naming it: a `--simparam` entry.
    fn refusal(m: &clap::ArgMatches) -> Option<String> {
        Cli::simparam_entries(m).1
    }

    /// The `--param` entries of `m`, in the order given, each value as the text it was written.
    fn given_params(m: &clap::ArgMatches) -> Vec<(String, HostValue)> {
        m.get_many::<(String, String)>("param").into_iter().flatten().map(|(path, text)| (path.clone(), HostValue::Text(text.clone()))).collect()
    }

    /// The `--simparam` entries of `m` whose value is a number, in order, and the fault of the
    /// first whose value is none (`P0010`, naming the entry).
    fn simparam_entries(m: &clap::ArgMatches) -> (Vec<(String, f64)>, Option<String>) {
        let mut readable = Vec::new();
        let mut refused = None;
        for (name, text) in m.get_many::<(String, String)>("simparam").into_iter().flatten() {
            match CliValues::real(text) {
                Ok(value) => readable.push((name.clone(), value)),
                Err(why) => {
                    refused.get_or_insert_with(|| format!("`--simparam {name}={text}`: {why}"));
                }
            }
        }
        (readable, refused)
    }

    /// What `--locked` and `--offline` allow of the resolution.
    fn resolution(m: &clap::ArgMatches) -> Resolution {
        Resolution { locked: m.get_flag(LOCKED), offline: m.get_flag(OFFLINE) }
    }

    /// A usage error of the command line: exit 2.
    fn usage(kind: ErrorKind, message: &str) -> clap::Error {
        Cli::command().error(kind, message)
    }

    /// The source `add` was given: exactly one of `--path` and `--git`, and for a repository at most one of `--rev`,
    /// `--tag` and `--branch`.
    fn add_source(m: &clap::ArgMatches) -> Result<ManifestSource, clap::Error> {
        let text = |id: &str| m.get_one::<String>(id).cloned();
        let mut references: Vec<GitRef> = [text("rev").map(GitRef::Rev), text("tag").map(GitRef::Tag), text("branch").map(GitRef::Branch)].into_iter().flatten().collect();
        if references.len() > 1 {
            return Err(Cli::usage(ErrorKind::ArgumentConflict, "at most one of `--rev`, `--tag` and `--branch`"));
        }
        let reference = references.pop();
        match (m.get_one::<PathBuf>("path"), text("git")) {
            (Some(path), None) => {
                if reference.is_some() {
                    return Err(Cli::usage(ErrorKind::ArgumentConflict, "`--rev`, `--tag` and `--branch` belong to `--git`, not to `--path`"));
                }
                let Some(path) = path.to_str() else {
                    return Err(Cli::usage(ErrorKind::InvalidUtf8, "a manifest holds UTF-8 text: the path of `--path` is not"));
                };
                Ok(ManifestSource::Path(path.to_string()))
            }
            (None, Some(url)) => Ok(ManifestSource::Git { url, reference: reference.unwrap_or(GitRef::DefaultBranch) }),
            (Some(_), Some(_)) => Err(Cli::usage(ErrorKind::ArgumentConflict, "give one of `--path` and `--git`, not both")),
            (None, None) => Err(Cli::usage(ErrorKind::MissingRequiredArgument, "`add` needs `--path <DIR>` or `--git <URL>`")),
        }
    }

    /// The invocation `args` spell (the first is the program name), or `clap`'s error: a usage
    /// error, or the text of `--help` or `--version`.
    pub fn parse<I, T>(args: I) -> Result<Invocation, clap::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        let matches = Cli::command().try_get_matches_from(args)?;
        let list = matches.get_flag(LIST);
        let Some((name, m)) = matches.subcommand() else {
            if list {
                return Ok(Invocation::List);
            }
            return Err(Cli::usage(ErrorKind::MissingSubcommand, "a command is required"));
        };
        if list {
            return Err(Cli::usage(ErrorKind::ArgumentConflict, "`--list` takes no command"));
        }
        // the matches of an external command hold its arguments under the empty id, and nothing else
        if m.ids().any(|id| id.as_str().is_empty()) {
            let arguments = m.get_many::<OsString>("").map(|v| v.cloned().collect()).unwrap_or_default();
            return Ok(Invocation::External { name: name.to_string(), arguments });
        }
        if name == ABI_CHECK {
            return Ok(Invocation::AbiCheck { library: m.get_one::<PathBuf>("library").cloned().unwrap_or_default() });
        }
        let project = || m.get_one::<PathBuf>(PROJECT).cloned();
        let text = |id: &str| m.get_one::<String>(id).cloned();
        let texts = |id: &str| -> Vec<String> { m.get_many::<String>(id).map(|v| v.cloned().collect()).unwrap_or_default() };
        let paths = |id: &str| texts(id).into_iter().map(PathBuf::from).collect();
        let flag = |id: &str| m.get_flag(id);
        let resolution = || Cli::resolution(m);
        if name == "py" {
            let Some(("init", m)) = m.subcommand() else {
                return Err(Cli::command().error(clap::error::ErrorKind::MissingSubcommand, "`py` needs a subcommand: init"));
            };
            return Ok(Invocation::PyInit {
                directory: m.get_one::<String>("dir").map(PathBuf::from),
                source: m.get_one::<PathBuf>("source").cloned(),
                python: m.get_one::<String>("python").cloned(),
                venv: m.get_one::<PathBuf>("venv").cloned(),
                run: m.get_one::<String>("run").cloned(),
                force: m.get_flag("force"),
            });
        }
        Ok(match name {
            "check" => Invocation::Check { project: project(), resolution: resolution(), target: text("target").map(PathBuf::from), deny_warnings: flag(DENY_WARNINGS) },
            "build" => Invocation::Build { project: project(), resolution: resolution(), runs: texts("runs"), verbose: flag("verbose"), deny_warnings: flag(DENY_WARNINGS) },
            "run" => Invocation::Run { project: project(), resolution: resolution(), target: text("target"), overrides: Cli::overrides(m), refused: Cli::refusal(m), deny_warnings: flag(DENY_WARNINGS) },
            "test" => Invocation::Test { project: project(), resolution: resolution(), runs: texts("runs"), deny_warnings: flag(DENY_WARNINGS) },
            "new" => Invocation::New { name: text("name").unwrap_or_default() },
            "clean" => Invocation::Clean { project: project(), resolution: resolution(), cache: flag("cache") },
            "fmt" => Invocation::Fmt { project: project(), resolution: resolution(), files: paths("files"), check: flag("check") },
            "info" => Invocation::Info { project: project(), resolution: resolution(), target: text("target") },
            "add" => Invocation::Add { project: project(), resolution: resolution(), name: text("name"), source: Cli::add_source(m)? },
            "remove" => Invocation::Remove { project: project(), resolution: resolution(), name: text("name").unwrap_or_default() },
            "tree" => Invocation::Tree { project: project(), resolution: resolution() },
            "update" => Invocation::Update { project: project(), resolution: resolution(), name: text("name") },
            "repl" => Invocation::Repl { project: project(), resolution: resolution(), run: text("target") },
            other => return Err(Cli::command().error(clap::error::ErrorKind::InvalidSubcommand, format!("unknown command `{other}`"))),
        })
    }

    /// Runs `invocation`, writing data to `out` and diagnostics to `err`.
    pub fn execute(invocation: &Invocation, out: &Out, err: &mut dyn Write) -> CliExit {
        match invocation {
            Invocation::Build { project, resolution, runs, verbose, deny_warnings } => BuildCommand { project: project.clone(), resolution: *resolution, runs: runs.clone(), verbose: *verbose, deny_warnings: *deny_warnings }.execute(out, err),
            Invocation::PyInit { directory, source, python, venv, run, force } => {
                PyInitCommand { directory: directory.clone(), source: source.clone(), python: python.clone(), venv: venv.clone(), run: run.clone(), force: *force }.execute(out, err)
            }
            Invocation::Clean { project, resolution, cache } => CleanCommand { project: project.clone(), resolution: *resolution, cache: *cache }.execute(out, err),
            Invocation::Check { project, resolution, target, deny_warnings } => CheckCommand { project: project.clone(), resolution: *resolution, target: target.clone(), deny_warnings: *deny_warnings }.execute(out, err),
            Invocation::New { name } => NewCommand { name: name.clone() }.execute(out, err),
            Invocation::Test { project, resolution, runs, deny_warnings } => TestCommand { project: project.clone(), resolution: *resolution, runs: runs.clone(), deny_warnings: *deny_warnings }.execute(out, err),
            Invocation::Run { project, resolution, target, overrides, refused, deny_warnings } => {
                RunCommand { project: project.clone(), resolution: *resolution, target: target.clone(), overrides: overrides.clone(), refused: refused.clone(), deny_warnings: *deny_warnings }.execute(out, err)
            }
            Invocation::Info { project, resolution, target } => InfoCommand { project: project.clone(), resolution: *resolution, target: target.clone() }.execute(out, err),
            Invocation::AbiCheck { library } => AbiCheckCommand { library: library.clone() }.execute(out, err),
            Invocation::Fmt { project, resolution, files, check } => FmtCommand { project: project.clone(), resolution: *resolution, files: files.clone(), check: *check }.execute(out, err),
            Invocation::Add { project, resolution, name, source } => AddCommand { project: project.clone(), resolution: *resolution, name: name.clone(), source: source.clone() }.execute(out, err),
            Invocation::Remove { project, resolution, name } => RemoveCommand { project: project.clone(), resolution: *resolution, name: name.clone() }.execute(out, err),
            Invocation::Tree { project, resolution } => TreeCommand { project: project.clone(), resolution: *resolution }.execute(out, err),
            Invocation::Update { project, resolution, name } => UpdateCommand { project: project.clone(), resolution: *resolution, name: name.clone() }.execute(out, err),
            Invocation::Repl { project, resolution, run } => ReplCommand { project: project.clone(), resolution: *resolution, run: run.clone() }.execute(out, err),
            Invocation::External { name, arguments } => ExternalCommand { name: name.clone(), arguments: arguments.clone() }.execute(out, err),
            Invocation::List => ListCommand.execute(out, err),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_built() {
        // CLI-01 AC 5: each of the eight commands runs its own code. Given a project directory
        // that does not exist (and `new` a name the manifest rule refuses, so nothing is
        // written), each fails with its own error, exit 1, and none says it is not built.
        let nowhere = std::env::temp_dir().join(format!("piperine-cli-no-such-project-{}", std::process::id()));
        assert!(!nowhere.exists());
        let nowhere = nowhere.to_string_lossy().into_owned();
        let names: Vec<&str> = COMMANDS.iter().map(|c| c.name).collect();
        assert_eq!(names, ["check", "build", "run", "test", "new", "clean", "fmt", "info", "add", "remove", "tree", "update", "repl"]);
        for name in names {
            let args: Vec<&str> = match name {
                "new" => vec!["piperine", name, "a/b"],
                // `add` needs a source and `remove` a name: their absence is the command line's fault, not the command's
                "add" => vec!["piperine", name, "--path", &nowhere, "--project", &nowhere],
                "remove" => vec!["piperine", name, "absent", "--project", &nowhere],
                _ => vec!["piperine", name, "--project", &nowhere],
            };
            let invocation = Cli::parse(&args).unwrap_or_else(|e| panic!("{args:?}: {e}"));
            assert_eq!(invocation.name(), name);
            let out: Out = Rc::new(RefCell::new(Vec::<u8>::new()));
            let mut err = Vec::new();
            let exit = Cli::execute(&invocation, &out, &mut err);
            let err = String::from_utf8_lossy(&err);
            assert_eq!(exit, CliExit::Failed, "{name}: {err}");
            assert!(err.starts_with("error") || err.contains("\nerror: "), "{name} reports its own error:\n{err}");
            assert!(!err.contains("not built yet"), "{name}: {err}");
        }
    }

    #[test]
    fn every_run_key_has_its_flag() {
        // CLI-03 AC 1 and 2: each key of a run table is a flag of `run`, spelled with dashes
        // (`--print` and `--stream`, `--param` for the three list keys), and no flag besides
        // those and `--project` exists (`--help` is clap's, added when the command is built)
        let flags = [
            "bench", "top", "analysis", "stop", "max-step", "print-step", "sweep", "from", "to", "step", "per-decade", "points", "print", "stream", "param", "csv", "records", "plot", "all-checks",
            "reltol", "abstol", "vntol", "trtol", "temp", "resolution", "maxrounds", "maxmicro", "max-steps", "threads", "ttol", "dt-min", "fast", "fast-step", "nodeset", "input", "output", "wrt", "period", "tstab", "simparam",
            "ports", "z0", "fourier", "harmonics", "gradients", "exclude-gradients", "sweeps", "mc", "vary", "jobs", "deny-warnings", "raw", "raw-format", "locked", "offline",
        ];
        let command = Cli::command();
        let run = command.find_subcommand("run").expect("a `run` command");
        let mut have: Vec<String> = run.get_arguments().filter_map(|a| a.get_long().map(str::to_string)).collect();
        have.sort();
        let mut want: Vec<String> = flags.iter().chain(&["project"]).map(|f| f.to_string()).collect();
        want.sort();
        assert_eq!(have, want);
        // each flag reaches its field, as the spelled-out value (repeatable flags in order)
        let args = [
            "piperine", "run", "x", "--bench", "b.msl", "--top", "Top", "--analysis", "transient", "--stop", "1e-3", "--max-step", "1e-6", "--print-step", "1e-5", "--sweep", "v1.dc", "--from", "-1", "--to", "5",
            "--step", "0.5", "--per-decade", "10", "--points", "20", "--print", "a", "--print", "b", "--stream", "s1", "--stream", "s2", "--param", "r1.r=2000", "--param", "c1.c=1e-9",
            "--csv", "o.csv", "--records", "r.jsonl", "--plot", "p.svg", "--raw", "o.raw", "--raw-format", "ascii", "--all-checks",
            "--reltol", "1e-4", "--abstol", "1e-13", "--vntol", "2e-6", "--trtol", "5", "--temp", "-40", "--resolution", "1e-12", "--maxrounds", "30", "--maxmicro", "500", "--max-steps", "4000000", "--threads", "3", "--ttol", "2e-12", "--dt-min", "3e-15", "--fast", "--fast-step", "2e-9", "--nodeset", "Top.a=1.5",
            "--nodeset", "Top.b=0", "--input", "v1", "--output", "Top.out", "--wrt", "r1.r", "--wrt", "r2.r", "--period", "1e-3", "--tstab", "5e-3",
            "--simparam", "gain=2", "--simparam", "bias=0.5",
            "--ports", "in,out", "--ports", "x", "--z0", "50,75", "--fourier", "1e3", "--harmonics", "5",
            "--gradients", "r1.r", "--gradients", "c1.c", "--exclude-gradients", "v1.dc",
            "--sweeps", "r1.r=1e3,2e3", "--sweeps", "c1.c=1e-9:3e-9:1e-9", "--mc", "draws=8,seed=7", "--vary", "r1.r=normal,rel=0.01", "--jobs", "2",
        ];
        let Ok(Invocation::Run { target, overrides, .. }) = Cli::parse(args) else { panic!("the flags parse as a run") };
        assert_eq!(target.as_deref(), Some("x"));
        let want = RequestOverrides {
            bench: Some("b.msl".into()),
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(1e-3),
            max_step: Some(1e-6),
            print_step: Some(1e-5),
            sweep: Some("v1.dc".into()),
            from: Some(-1.0),
            to: Some(5.0),
            step: Some(0.5),
            per_decade: Some(10),
            points: Some(20),
            print: vec!["a".into(), "b".into()],
            streams: vec!["s1".into(), "s2".into()],
            params: vec![("r1.r".into(), HostValue::Text("2000".into())), ("c1.c".into(), HostValue::Text("1e-9".into()))],
            csv: Some("o.csv".into()),
            records: Some("r.jsonl".into()),
            plot: Some("p.svg".into()),
            raw: Some("o.raw".into()),
            raw_format: Some("ascii".into()),
            all_checks: Some(true),
            reltol: Some(1e-4),
            abstol: Some(1e-13),
            vntol: Some(2e-6),
            trtol: Some(5.0),
            temp: Some(-40.0),
            resolution: Some(1e-12),
            maxrounds: Some(30),
            maxmicro: Some(500),
            max_steps: Some(4_000_000),
            threads: Some(3),
            ttol: Some(2e-12),
            dt_min: Some(3e-15),
            fast: Some(true),
            fast_step: Some(2e-9),
            input: Some("v1".into()),
            output: Some("Top.out".into()),
            with_respect_to: vec!["r1.r".into(), "r2.r".into()],
            period: Some(1e-3),
            tstab: Some(5e-3),
            nodeset: vec![("Top.a".into(), 1.5), ("Top.b".into(), 0.0)],
            simparam: vec![("gain".into(), 2.0), ("bias".into(), 0.5)],
            ports: Some(vec!["in".into(), "out".into(), "x".into()]),
            z0: Some(vec![50.0, 75.0]),
            fourier: Some(1e3),
            harmonics: Some(5),
            gradients: vec!["r1.r".into(), "c1.c".into()],
            exclude_gradients: vec!["v1.dc".into()],
            table_file: None,
            record_file: None,
            sweeps: vec!["r1.r=1e3,2e3".into(), "c1.c=1e-9:3e-9:1e-9".into()],
            mc: Some("draws=8,seed=7".into()),
            vary: vec!["r1.r=normal,rel=0.01".into()],
            jobs: Some(2),
        };
        assert_eq!(overrides, want);
        // a flag not given leaves its field alone, and a bad value is a usage error
        let Ok(Invocation::Run { overrides, .. }) = Cli::parse(["piperine", "run"]) else { panic!("no flag parses") };
        assert_eq!(overrides, RequestOverrides::default());
        for bad in [&["--stop", "soon"][..], &["--points", "1.5"], &["--param", "r1.r"], &["--param", "=3"], &["--maxrounds", "1.5"], &["--temp", "hot"]] {
            let args: Vec<&str> = ["piperine", "run"].iter().chain(bad).copied().collect();
            assert!(Cli::parse(args).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn ports_are_split_at_a_comma_and_repeat() {
        let Ok(Invocation::Run { overrides, .. }) = Cli::parse(["piperine", "run", "--ports", "in,out", "--ports", "x"]) else { panic!("the ports parse") };
        assert_eq!(overrides.ports, Some(vec!["in".to_string(), "out".to_string(), "x".to_string()]));
    }

    #[test]
    fn z0_is_one_number_or_one_for_each_port() {
        for (text, impedances) in [("50", vec![50.0]), ("50,75", vec![50.0, 75.0])] {
            let Ok(Invocation::Run { overrides, .. }) = Cli::parse(["piperine", "run", "--z0", text]) else { panic!("`{text}` parses") };
            assert_eq!(overrides.z0, Some(impedances), "{text}");
        }
        assert!(Cli::parse(["piperine", "run", "--z0", "50,low"]).is_err(), "an entry that is no number is a usage error");
    }

    #[test]
    fn a_param_is_kept_as_text_for_its_type() {
        // PI-01 to PI-03 (D24): `--param` keeps every value as the text it was written, a number included: the param's type reads
        // it when the session opens (an integer literal in a radix, a variant name, `None`, a number, a flag).
        let args = ["piperine", "run", "--param", "a.x=1e-9", "--param", "a.n=0x1F", "--param", "a.md=Slow", "--param", "a.rs=None", "--param", "a.f=true"];
        let Ok(Invocation::Run { overrides, .. }) = Cli::parse(args) else { panic!("the params parse") };
        // no `--param` is read as a real before its type is known
        let texts: Vec<(&str, &str)> = overrides.params.iter().map(|(path, value)| (path.as_str(), match value { HostValue::Text(text) => text.as_str(), other => panic!("a text, found {other:?}") })).collect();
        assert_eq!(texts, [("a.x", "1e-9"), ("a.n", "0x1F"), ("a.md", "Slow"), ("a.rs", "None"), ("a.f", "true")]);
    }

    #[test]
    fn a_nodeset_flag_without_equals_exits_2() {
        // HII-01 AC 2: `--nodeset` is `<node>=<value>`, as `--param` is; text with no `=`, no node
        // or no number is a usage error, exit 2
        for bad in ["Top.a", "=1.0", "Top.a=high"] {
            let error = Cli::parse(["piperine", "run", "--nodeset", bad]).err().unwrap_or_else(|| panic!("`{bad}` parses"));
            assert_eq!(error.exit_code(), 2, "{bad}");
            assert!(error.to_string().contains("--nodeset"), "{bad}: {error}");
        }
        assert!(Cli::parse(["piperine", "run", "--nodeset", "Top.a=1.0"]).is_ok());
    }

    /// What a command line spells, or the failure of the test.
    struct CommandLine;

    impl CommandLine {
        /// The invocation of `piperine` with `words` after it.
        fn parsed(words: &[&str]) -> Invocation {
            let args: Vec<&str> = ["piperine"].iter().chain(words).copied().collect();
            Cli::parse(&args).unwrap_or_else(|e| panic!("{args:?}: {e}"))
        }

        /// The exit code of the usage error `words` are.
        fn refused(words: &[&str]) -> i32 {
            let args: Vec<&str> = ["piperine"].iter().chain(words).copied().collect();
            Cli::parse(&args).err().unwrap_or_else(|| panic!("{args:?} parses")).exit_code()
        }
    }

    #[test]
    fn the_package_commands_parse() {
        // CLP-01, CLP-02, CLP-03, CLP-10 AC 1
        let resolution = Resolution::default();
        let path = ManifestSource::Path("../lib".into());
        assert_eq!(CommandLine::parsed(&["add", "--path", "../lib"]), Invocation::Add { project: None, resolution, name: None, source: path.clone() });
        assert_eq!(CommandLine::parsed(&["add", "dep", "--path", "../lib"]), Invocation::Add { project: None, resolution, name: Some("dep".into()), source: path });
        for (flag, reference) in [("--rev", GitRef::Rev("abc1234".into())), ("--tag", GitRef::Tag("abc1234".into())), ("--branch", GitRef::Branch("abc1234".into()))] {
            let source = ManifestSource::Git { url: "u".into(), reference };
            assert_eq!(CommandLine::parsed(&["add", "--git", "u", flag, "abc1234"]), Invocation::Add { project: None, resolution, name: None, source }, "{flag}");
        }
        let source = ManifestSource::Git { url: "u".into(), reference: GitRef::DefaultBranch };
        assert_eq!(CommandLine::parsed(&["add", "--git", "u"]), Invocation::Add { project: None, resolution, name: None, source });
        assert_eq!(CommandLine::parsed(&["remove", "dep"]), Invocation::Remove { project: None, resolution, name: "dep".into() });
        assert_eq!(CommandLine::parsed(&["tree"]), Invocation::Tree { project: None, resolution });
        assert_eq!(CommandLine::parsed(&["update"]), Invocation::Update { project: None, resolution, name: None });
        assert_eq!(CommandLine::parsed(&["update", "dep"]), Invocation::Update { project: None, resolution, name: Some("dep".into()) });
        assert_eq!(CommandLine::parsed(&["repl"]), Invocation::Repl { project: None, resolution, run: None });
        assert_eq!(CommandLine::parsed(&["repl", "step"]), Invocation::Repl { project: None, resolution, run: Some("step".into()) });
        assert_eq!(CommandLine::refused(&["remove"]), 2);
    }

    #[test]
    fn add_takes_one_source_and_at_most_one_reference() {
        // CLP-01 AC 4
        for words in [
            &["add"][..],
            &["add", "dep"],
            &["add", "--path", "a", "--git", "u"],
            &["add", "--git", "u", "--rev", "abc1234", "--tag", "t"],
            &["add", "--git", "u", "--tag", "t", "--branch", "b"],
            &["add", "--path", "a", "--rev", "abc1234"],
            &["add", "--path", "a", "--tag", "t"],
            &["add", "--path", "a", "--branch", "b"],
        ] {
            assert_eq!(CommandLine::refused(words), 2, "{words:?}");
        }
    }

    #[test]
    fn locked_and_offline_go_where_project_goes() {
        // CLP-05 AC 1, A10
        for command in Cli::command().get_subcommands() {
            let has = |flag: &str| command.get_arguments().any(|a| a.get_long() == Some(flag));
            assert_eq!((has(LOCKED), has(OFFLINE)), (has(PROJECT), has(PROJECT)), "{}", command.get_name());
        }
        let both = Resolution { locked: true, offline: true };
        assert_eq!(CommandLine::parsed(&["tree", "--locked", "--offline"]), Invocation::Tree { project: None, resolution: both });
        let Invocation::Run { resolution, .. } = CommandLine::parsed(&["run", "--offline"]) else { panic!("a run") };
        assert_eq!(resolution, Resolution { locked: false, offline: true });
        let Invocation::Check { resolution, .. } = CommandLine::parsed(&["check"]) else { panic!("a check") };
        assert_eq!(resolution, Resolution::default());
        assert_eq!(CommandLine::refused(&["new", "a", "--locked"]), 2);
    }

    #[test]
    fn an_unknown_command_is_an_external_one() {
        // CLP-09 AC 1: everything after the name is the program's, its flags included
        let external = CommandLine::parsed(&["hello", "world", "--project", "x", "--help"]);
        let arguments = ["world", "--project", "x", "--help"].map(OsString::from).to_vec();
        assert_eq!(external, Invocation::External { name: "hello".into(), arguments });
        assert_eq!(CommandLine::parsed(&["hello"]), Invocation::External { name: "hello".into(), arguments: vec![] });
        assert_eq!(external.name(), "external");
        assert_eq!(CommandLine::refused(&["--frobnicate"]), 2);
    }

    #[test]
    fn list_needs_no_command() {
        // CLP-09 AC 3
        assert_eq!(CommandLine::parsed(&["--list"]), Invocation::List);
        assert_eq!(CommandLine::refused(&["--list", "check"]), 2);
        assert_eq!(CommandLine::refused(&["--list", "hello"]), 2);
        assert_eq!(CommandLine::refused(&[]), 2);
    }

    #[test]
    fn raw_and_raw_format_reach_the_request() {
        // CLP-06 AC 3
        let Invocation::Run { overrides, .. } = CommandLine::parsed(&["run", "--raw", "a.raw", "--raw-format", "ascii", "--plot", "-"]) else { panic!("a run") };
        assert_eq!(overrides.raw, Some(PathBuf::from("a.raw")));
        assert_eq!(overrides.raw_format, Some("ascii".to_string()));
        assert_eq!(overrides.plot, Some(PathBuf::from("-")));
    }
}

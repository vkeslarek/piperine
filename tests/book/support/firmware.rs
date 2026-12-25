//! What the chapters of the firmware part share: the Book's firmware listings built as a user would build them (a
//! Cargo workspace of their own in a temporary directory, the libraries in the target directory of this test run),
//! the boards they run on, and the comparison of a run with the output the Book shows.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use piperine::{Project, Record, Session};
use piperine_cli::render::record::RecordLine;
use piperine_cli::render::table::TextTable;
use piperine_cli::cli::Out;
use piperine_cli::{Cli, CliExit, Invocation};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// The repository and the target directory the libraries are built in.
pub struct Repository;

impl Repository {
    /// The root of the repository.
    pub fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
    }

    /// The text of the file at `path` of the repository.
    pub fn text(path: &str) -> String {
        std::fs::read_to_string(Self::root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    /// The target directory of this test run: the one the test binary lives in.
    pub fn target() -> PathBuf {
        let exe = std::env::current_exe().expect("the test binary's path");
        exe.ancestors().find(|directory| directory.join("CACHEDIR.TAG").is_file()).expect("a target directory above the test binary").to_path_buf()
    }

    /// The file of the dynamic library of the package `name`, once built.
    pub fn library(name: &str) -> PathBuf {
        Self::target().join("debug").join(format!("lib{}.so", name.replace('-', "_")))
    }

    /// Runs `cargo build` with `arguments` on the manifest at `manifest`, offline, into the target directory of this run.
    pub fn build(manifest: &Path, arguments: &[&str]) {
        let output = Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--offline", "--manifest-path"])
            .arg(manifest)
            .args(arguments)
            .env("CARGO_TARGET_DIR", Self::target())
            .output()
            .expect("cargo runs");
        assert!(output.status.success(), "{} does not build:\n{}", manifest.display(), String::from_utf8_lossy(&output.stderr));
    }
}

/// One crate of a firmware workspace.
pub struct FirmwareCrate {
    /// The package's name.
    name: String,
    /// Whether it is built as a dynamic library.
    dynamic: bool,
    /// The lines of its `[dependencies]` table.
    dependencies: String,
    /// The text of its `src/lib.rs`.
    source: String,
}

impl FirmwareCrate {
    /// A library crate `name` of the source `source`, on the toolkit's traits alone.
    pub fn library(name: &str, source: &str) -> FirmwareCrate {
        FirmwareCrate { name: name.to_string(), dynamic: false, dependencies: Self::local_dependency("piperine-embedded"), source: source.to_string() }
    }

    /// The simulator's target `name`: a dynamic library on the toolkit and the simulated chip.
    pub fn simulated(name: &str, source: &str) -> FirmwareCrate {
        let dependencies = Self::local_dependency("piperine-embedded") + &Self::local_dependency("piperine-mcu");
        FirmwareCrate { name: name.to_string(), dynamic: true, dependencies, source: source.to_string() }
    }

    /// The dependency line of the crate `name` of this repository.
    fn local_dependency(name: &str) -> String {
        format!("{name} = {{ path = \"{}\" }}\n", Repository::root().join("crates").join(name).display())
    }

    /// This crate with the dependency line `line`.
    pub fn with(mut self, line: &str) -> FirmwareCrate {
        self.dependencies.push_str(line);
        self.dependencies.push('\n');
        self
    }

    /// This crate with the crate `other` of the same workspace as a dependency.
    pub fn over(self, other: &str) -> FirmwareCrate {
        let line = format!("{other} = {{ path = \"../{other}\" }}");
        self.with(&line)
    }

    /// Writes the crate under `workspace`.
    fn write(&self, workspace: &Path) {
        let directory = workspace.join(&self.name);
        std::fs::create_dir_all(directory.join("src")).expect("a source directory");
        let kind = if self.dynamic { "[lib]\ncrate-type = [\"cdylib\"]\n\n" } else { "" };
        let manifest = format!("[package]\nname = \"{}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n{kind}[dependencies]\n{}", self.name, self.dependencies);
        std::fs::write(directory.join("Cargo.toml"), manifest).expect("a manifest");
        std::fs::write(directory.join("src/lib.rs"), &self.source).expect("a source");
    }
}

/// A Cargo workspace of firmware crates, built with the repository's lockfile.
pub struct FirmwareWorkspace;

impl FirmwareWorkspace {
    /// Writes `crates` as one workspace and builds it.
    pub fn build(crates: &[FirmwareCrate]) {
        let directory = tempfile::Builder::new().prefix("piperine-book-firmware-").tempdir().expect("a workspace directory");
        for member in crates {
            member.write(directory.path());
        }
        let members: Vec<String> = crates.iter().map(|member| format!("\"{}\"", member.name)).collect();
        std::fs::write(directory.path().join("Cargo.toml"), format!("[workspace]\nresolver = \"2\"\nmembers = [{}]\n", members.join(", "))).expect("a manifest");
        std::fs::copy(Repository::root().join("Cargo.lock"), directory.path().join("Cargo.lock")).expect("the lockfile");
        Repository::build(&directory.path().join("Cargo.toml"), &[]);
    }
}

/// The simulator's target of a firmware that the Book does not spell out: the entry around `body`, the statements of
/// `SimulatedFirmware::run`, on the chip `description`.
pub struct FirmwareTarget;

impl FirmwareTarget {
    /// The source of the library: `preamble` (imports and items) and the entry.
    pub fn source(preamble: &str, body: &str) -> String {
        format!(
            "#![allow(unused_mut, unused_imports)]\nuse piperine_embedded::*;\nuse piperine_mcu::firmware::SimulatedFirmware;\nuse piperine_mcu::piperine_abi::raw::RawLibrary;\nuse piperine_mcu::simulated::Simulated;\n{preamble}\n\
             struct Placed;\nimpl SimulatedFirmware for Placed {{\n    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;\n    fn run(mut chip: Simulated) -> ! {{\n{body}\n    }}\n}}\n\
             #[unsafe(no_mangle)]\npub extern \"C\" fn piperine_abi_1() -> *const RawLibrary {{\n    Simulated::export::<Placed>()\n}}\n"
        )
    }
}

/// The boards of the runs: the parts the Book's lone files are made of.
pub struct Boards;

impl Boards {
    /// The supply, the passives and the power stage, as the example of chapter 44 writes them.
    pub fn parts() -> String {
        Self::with_parts("")
    }

    /// Those parts and the declarations of `more`, every `use` line of both first.
    pub fn with_parts(more: &str) -> String {
        let power = Repository::text("examples/bench_supply/board/src/power.msl");
        let (uses, items): (Vec<&str>, Vec<&str>) = power.lines().chain(more.lines()).filter(|line| !line.starts_with("//!")).partition(|line| line.starts_with("use "));
        format!("use std::mcu::{{GenericPackage, GenericPins, McuIo}};\n{}\n{}\n", uses.join("\n"), items.join("\n"))
    }

    /// A conductance that is closed from `from` to `until`.
    pub fn button(from: &str, until: &str) -> String {
        format!(
            "module Button(p: Electrical, n: Electrical) {{\n    signal closed: Bit = false;\n    let g = transition(if closed {{ 10m }} else {{ 1n }}, 0.0, 1u, 1u);\n}}\n\
             analog for Button {{ i(p, n) +> g * v(p, n); }}\ndigital for Button {{ on at({from}) {{ closed <- true; }} on at({until}) {{ closed <- false; }} }}\n"
        )
    }

    /// The declaration of the firmware module `Firmware` from the library of the package `name`.
    pub fn firmware(name: &str) -> String {
        format!("#[link(\"{}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{}}\n", Repository::library(name).display())
    }

    /// The top `Board`: the generic chip on a 3.3 V rail with the firmware `Firmware`, and `parts` around it.
    pub fn top(parts: &str) -> String {
        format!(
            "module Board() {{\n    signal chip: GenericPins;\n    signal v3: Electrical;\n    let rail = Supply(v3, gnd) {{ volts: 3.3 }};\n    let mcu = GenericPackage(chip, v3, gnd) {{ firmware: Firmware }};\n{parts}\n}}\n"
        )
    }
}

/// A board ready to run: a lone file or a package, in a directory of its own.
pub struct BoardRun {
    /// The directory of the sources; it lives as long as the run.
    directory: tempfile::TempDir,
}

/// What a run gave.
pub struct Printed {
    /// The line that names the run and the records, as the binary writes them.
    records: String,
    /// The table of the run; empty when the run failed.
    table: String,
    /// The report of the failure that ended the run.
    failure: Option<String>,
}

impl BoardRun {
    /// The board in the empty directory of its own, its files `files`, by path.
    pub fn with(files: &[(&str, &str)]) -> BoardRun {
        let directory = tempfile::Builder::new().prefix("piperine-book-board-").tempdir().expect("a board directory");
        for (path, text) in files {
            let target = directory.path().join(path);
            std::fs::create_dir_all(target.parent().expect("a parent")).expect("a directory");
            std::fs::write(target, text).expect("a file");
        }
        BoardRun { directory }
    }

    /// Whether `piperine check` accepts the lone file `file`, and what it says.
    pub fn check(&self, file: &str) -> (bool, String) {
        let path = self.directory.path().join(file);
        let invocation = Cli::parse(["piperine".to_string(), "check".to_string(), path.display().to_string()]).expect("a `check` command");
        let out: Rc<RefCell<Vec<u8>>> = Rc::default();
        let shared: Out = out.clone();
        let mut diagnostics = Vec::new();
        let exit = Cli::execute(&invocation, &shared, &mut diagnostics);
        (exit == CliExit::Done, format!("{}{}", String::from_utf8_lossy(&out.borrow()), String::from_utf8_lossy(&diagnostics)))
    }

    /// The run of the command line `command` (`piperine run <name or file> <flags>`), rendered as the binary does.
    pub fn run(&self, command: &str) -> Printed {
        let Ok(Invocation::Run { target, overrides, .. }) = Cli::parse(command.split_whitespace().map(str::to_string)) else { panic!("`{command}` is no `run` command") };
        let target = target.unwrap_or_else(|| panic!("`{command}` names no run"));
        let lone = target.ends_with(".msl");
        let project = if lone { Project::file(&self.directory.path().join(&target)) } else { Project::at(self.directory.path()) };
        let project = project.unwrap_or_else(|failure| panic!("{}", failure.report()));
        let spec = project.request((!lone).then_some(target.as_str()), &overrides).unwrap_or_else(|failure| panic!("{}", failure.report()));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{}", failure.report()));
        let mut records = format!("run {}: {}, top {}\n", spec.name, spec.analysis.name(), session.top()).into_bytes();
        let mut kept = Kept::default();
        let ran = session.run(&mut kept);
        for record in kept.0.iter().filter(|record| !Record::is_passing_check(record)) {
            RecordLine::write(record, &mut records).expect("a record renders");
        }
        let mut table = Vec::new();
        let failure = match ran {
            Ok(result) => {
                TextTable::write(&result, &mut table).expect("a table renders");
                None
            }
            Err(failure) => Some(failure.report()),
        };
        Printed { records: String::from_utf8(records).expect("text"), table: String::from_utf8(table).expect("text"), failure }
    }
}

impl Printed {
    /// Everything the binary writes on standard output for a run that ended.
    pub fn output(&self) -> String {
        if let Some(failure) = &self.failure {
            panic!("the run fails: {failure}\n{}", self.records);
        }
        format!("{}\n{}", self.records, self.table)
    }

    /// The name of the run and its records.
    pub fn records(&self) -> &str {
        &self.records
    }

    /// The column `name` of the table as `(time, value)` pairs.
    pub fn column(&self, name: &str) -> Vec<(f64, f64)> {
        let mut lines = self.table.lines();
        let header: Vec<&str> = lines.next().unwrap_or_default().split_whitespace().collect();
        let at = header.iter().position(|column| *column == name).unwrap_or_else(|| panic!("no column {name} in {header:?}"));
        let real = |cell: &str| cell.parse::<f64>().unwrap_or_else(|_| panic!("`{cell}` is no number"));
        lines.filter(|line| !line.trim().is_empty()).map(|line| line.split_whitespace().collect::<Vec<_>>()).map(|cells| (real(cells[0]), real(cells[at]))).collect()
    }
}

/// An output the Book shows, compared line by line with what a run printed. A `…` of the Book stands for what it
/// cut: inside a line, any text; alone on a line, any lines. The bytes of the host in a `limits` record
/// (`host=<n>`) are the size of the code this machine built, not a value of the circuit: they are not compared.
pub struct Shown;

impl Shown {
    /// Asserts that `printed` is the output `expected`; `row` names the block.
    pub fn holds(row: &str, expected: &str, printed: &str) {
        let expected: Vec<String> = expected.trim_end().lines().map(Self::masked).collect();
        let printed: Vec<String> = printed.trim_end().lines().map(Self::masked).collect();
        let mut at = 0;
        let mut skipping = false;
        for line in &expected {
            if line == "…" {
                skipping = true;
                continue;
            }
            while skipping && at < printed.len() && !Self::line(line, &printed[at]) {
                at += 1;
            }
            skipping = false;
            assert!(at < printed.len() && Self::line(line, &printed[at]), "{row}: line {} of the run is not `{line}`:\n{}", at + 1, printed.join("\n"));
            at += 1;
        }
        assert!(skipping || at == printed.len(), "{row}: the run prints more than the Book shows, from line {}:\n{}", at + 1, printed.join("\n"));
    }

    /// `line` without trailing blanks, its host bytes masked.
    fn masked(line: &str) -> String {
        line.trim_end().split(' ').map(|word| if word.strip_prefix("host=").is_some_and(|bytes| !bytes.is_empty() && bytes.chars().all(|c| c.is_ascii_digit())) { "host=*" } else { word }).collect::<Vec<_>>().join(" ")
    }

    /// Whether `printed` is the line `expected`, each `…` of which stands for any text.
    fn line(expected: &str, printed: &str) -> bool {
        let parts: Vec<&str> = expected.split('…').collect();
        let [first, rest @ ..] = parts.as_slice() else { return false };
        let Some(mut left) = printed.strip_prefix(first) else { return false };
        let Some((last, middle)) = rest.split_last() else { return left.is_empty() };
        for part in middle {
            let Some(found) = left.find(part) else { return false };
            left = &left[found + part.len()..];
        }
        left.ends_with(last)
    }
}

/// The code of a source without its comment lines and blank lines: what two copies of one program share when one
/// of them has shorter comments.
pub struct CodeOnly;

impl CodeOnly {
    /// The lines of code of `source`.
    pub fn of(source: &str) -> Vec<&str> {
        source.lines().map(str::trim_end).filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with("//")).collect()
    }
}

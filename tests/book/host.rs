//! Scope: the host listings of the Book: wherever a chapter shows how to run
//! its example from a program, the Python and the Rust listing carry `data-host-run="<scenario>"` and the text
//! both print is the block `data-host-output="<scenario>"`. The shell listings beside them are held by
//! `piperine-cli`'s Book test. The Rust listings are compiled here against the `piperine` crate, as one package
//! with a binary each, and each is run in a directory laid out as the Book says at that point; what it prints
//! is the text the Book shows. The Python listings are run the same way by the installed-package `pytest` of
//! `piperine-python` (`tests/test_book.py`), and this module holds that that test reads the Book's own
//! listings and that every scenario has both languages.
//!
//! The layout is the command line's (`crates/piperine-cli/tests/book.rs`): `data-host-project="rc"` is a copy
//! of `examples/rc` plus the files the Book adds to it, any other name is a project assembled from the Book's
//! files, and with no project the directory holds the Book's lone files; a file of the Book is the blocks
//! marked `<!-- cli-file: <path> -->` before the listing. The program runs inside that directory.
//! `data-host-lines="a-b"` only selects the lines the page shows: the block holds the whole program.

use crate::support;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use piperine::{At, Batch, BatchOptions, BatchReport, CancelToken, CompiledDesign, CrossDirection, Failure, Fourier, FourierRequest, HostValue, MonteCarloReport, Project, RecordField, RequestAnalysis, RequestOverrides, Session, SessionState, StopReason, Table, TableCell, Unobserved, Unwatched, Wait};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use support::book::{Block, Book};
use support::chapter::Chapter;
use support::faulty::Faulty;
use support::model::Model;
use support::printed::Printed;
use support::records::{Fields, KeptRecords};
use support::refusal::Refusal;

/// The scenarios of the Book: a listing carries `data-host-run`, the text it must print `data-host-output`.
struct Scenarios;

impl Scenarios {
    /// Every block of `language` that carries `data-host-run`, by scenario, in the Book's order.
    fn listings<'book>(book: &'book Book, language: &str) -> Vec<(String, &'book Block)> {
        book.blocks().iter().filter(|block| block.language() == language).filter_map(|block| block.attribute("data-host-run").map(|name| (name.to_string(), block))).collect()
    }

    /// The listings of `language` whose scenario is one of `names`, in the Book's order.
    fn listings_among<'book>(book: &'book Book, language: &str, names: &[&str]) -> Vec<(String, &'book Block)> {
        Scenarios::listings(book, language).into_iter().filter(|(name, _)| names.contains(&name.as_str())).collect()
    }

    /// The names of the scenarios `language` shows, in the Book's order.
    fn names(book: &Book, language: &str) -> Vec<String> {
        Scenarios::listings(book, language).into_iter().map(|(name, _)| name).collect()
    }

    /// The text the scenario `name` must print: its one `data-host-output` block.
    fn expected(book: &Book, name: &str) -> String {
        let found: Vec<&Block> = book.blocks().iter().filter(|block| block.attribute("data-host-output") == Some(name)).collect();
        assert_eq!(found.len(), 1, "the scenario `{name}` has one output block");
        found[0].text().to_string()
    }
}

/// The directory a listing runs in, as the Book has written its files up to that listing.
struct ListingDirectory;

impl ListingDirectory {
    /// The repository root, where the `piperine` crate and `examples/` live.
    fn repository() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
    }

    /// The Book's marked files as they stand before `listing`, by path.
    fn files_before(book: &Book, listing: &Block) -> BTreeMap<String, String> {
        let mut files: BTreeMap<String, String> = BTreeMap::new();
        for block in book.blocks().iter().take_while(|block| block.id() != listing.id()) {
            if let Some(path) = block.file() {
                let text = files.entry(path.to_string()).or_default();
                text.push_str(block.text());
                text.push('\n');
            }
        }
        files
    }

    /// Lays the directory of `listing` out under `root` and returns where the program runs.
    fn build(book: &Book, listing: &Block, root: &Path) -> PathBuf {
        let project = listing.attribute("data-host-project");
        let directory = project.map_or_else(|| root.to_path_buf(), |name| root.join(name));
        if project == Some("rc") {
            ListingDirectory::copy(&ListingDirectory::repository().join("examples/rc"), &directory);
        }
        std::fs::create_dir_all(&directory).expect("a directory");
        for (path, text) in ListingDirectory::files_before(book, listing) {
            let target = match (project, path.split_once('/')) {
                (Some(name), Some((head, rest))) if head == name => directory.join(rest),
                (None, None) => directory.join(&path),
                _ => continue,
            };
            std::fs::create_dir_all(target.parent().expect("a parent")).expect("a directory");
            std::fs::write(target, text).expect("a file");
        }
        directory
    }

    /// Copies the directory `from` to `to`.
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("a directory");
        for entry in std::fs::read_dir(from).expect("a readable directory") {
            let entry = entry.expect("an entry");
            let target = to.join(entry.file_name());
            if entry.path().is_dir() {
                ListingDirectory::copy(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), &target).expect("a file");
            }
        }
    }
}

/// The Rust listings built as a user of the `piperine` crate would build them: one package, a binary each.
struct BuiltListings {
    /// The directory the binaries were built into.
    built: PathBuf,
}

impl BuiltListings {
    /// The target directory of this test run, where the crates of the workspace are already built, so the
    /// listings' package compiles its own binaries and little else.
    fn target() -> PathBuf {
        CompileCache::target_directory()
    }

    /// The workspace's `[profile.…]` tables. The listings' package takes them so that the crates this run already
    /// built are the ones it links: a crate built under another profile is built again.
    fn manifest_sections() -> String {
        let manifest = std::fs::read_to_string(ListingDirectory::repository().join("Cargo.toml")).expect("the workspace manifest");
        let mut kept = false;
        let mut manifest_sections = String::new();
        for line in manifest.lines() {
            if line.starts_with('[') {
                kept = line.starts_with("[profile.");
            }
            if kept {
                manifest_sections.push_str(line);
                manifest_sections.push('\n');
            }
        }
        manifest_sections
    }

    /// The name of the binary of the scenario `name`.
    fn binary(name: &str) -> String {
        format!("book_host_{}", name.replace('-', "_"))
    }

    /// The programs of every Rust listing of the Book, built by the first test that asks: one call of cargo, since
    /// each call waits for the others on the lock of the one target directory.
    fn shared() -> &'static BuiltListings {
        static BUILT: OnceLock<BuiltListings> = OnceLock::new();
        BUILT.get_or_init(|| BuiltListings::build(&Scenarios::listings(&Book::read(), "rust")))
    }

    /// Writes `text` to `path` unless the file holds it: cargo builds again what was written again.
    fn write(path: &Path, text: &str) {
        if std::fs::read_to_string(path).is_ok_and(|held| held == text) {
            return;
        }
        std::fs::write(path, text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    }

    /// Builds every listing of `listings` as `src/bin/<binary>.rs` of one package that depends on `piperine`. The
    /// package keeps its place in the target directory, so a run that changed no listing links nothing again.
    fn build(listings: &[(String, &Block)]) -> BuiltListings {
        let target = BuiltListings::target();
        let package = target.join("book-host-listings");
        let sources = package.join("src/bin");
        std::fs::create_dir_all(&sources).expect("a source directory");
        // a listing the Book no longer shows leaves no source behind for cargo to build
        let wanted: Vec<PathBuf> = listings.iter().map(|(name, _)| sources.join(format!("{}.rs", BuiltListings::binary(name)))).collect();
        for entry in std::fs::read_dir(&sources).expect("the source directory").flatten().filter(|entry| !wanted.contains(&entry.path())) {
            std::fs::remove_file(entry.path()).expect("a source of a run before");
        }
        let manifest = format!("[package]\nname = \"book_host_listings\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[dependencies]\npiperine = {{ path = \"{}\" }}\n\n[workspace]\n\n{}", ListingDirectory::repository().display(), BuiltListings::manifest_sections());
        BuiltListings::write(&package.join("Cargo.toml"), &manifest);
        std::fs::copy(ListingDirectory::repository().join("Cargo.lock"), package.join("Cargo.lock")).expect("the lockfile");
        for (name, block) in listings {
            BuiltListings::write(&sources.join(format!("{}.rs", BuiltListings::binary(name))), block.text());
        }
        let mut cargo = Command::new(env!("CARGO"));
        cargo.args(["build", "--quiet", "--offline", "--bins", "--manifest-path"]).arg(package.join("Cargo.toml")).env("CARGO_TARGET_DIR", &target);
        // what cargo gave this test is not the user's environment: a build script that watches `CARGO_MANIFEST_DIR`
        // (`ring`'s does) would run again, and everything above it build again, in this build and in the next of the tests
        for (variable, _) in std::env::vars_os().filter(|(variable, _)| variable.to_str().is_some_and(|name| name.starts_with("CARGO_PKG_") || name.starts_with("CARGO_MANIFEST_"))) {
            cargo.env_remove(variable);
        }
        let output = cargo.output().expect("cargo runs");
        assert!(output.status.success(), "the Rust listings of the Book do not build:\n{}", String::from_utf8_lossy(&output.stderr));
        BuiltListings { built: target.join("debug") }
    }

    /// Runs the binary of `name` in `directory` and returns what it printed.
    fn run(&self, name: &str, directory: &Path) -> String {
        let output = Command::new(self.built.join(BuiltListings::binary(name)))
            .current_dir(directory)
            .env("PIPERINE_CACHE_DIR", CompileCache::shared().path())
            .output()
            .expect("the listing's binary runs");
        assert!(output.status.success(), "the Rust listing `{name}` fails:\n{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8_lossy(&output.stdout).into_owned()
    }
}

/// The scenarios the Book shows, in its order: the chapter each is taught in is the one that holds its blocks.
const SCENARIOS: [&str; 18] = ["first", "records", "frame", "verdict", "period", "sweep", "grid", "tolerance", "sizing", "diagnostics", "project", "sized", "starts", "csv", "metadata", "actions", "sequence", "outcome"];

#[test]
fn the_rust_listings_build_and_print_what_the_book_shows() {
    // Book claims held here: analog~1e48cd2a, analog~5b38ab39, mixed~c629380c, simulation~ebd92b3f, host~47fbff4c, simulation~d7e0cbf7, sizing~60b81ce6, sizing~0a3ca6ff
    // every `rust` block with `data-host-run` and every `data-host-output` block of the Book, held by building
    // each listing as a user of `piperine` and running it where the Book says
    let book = Book::read();
    let listings = Scenarios::listings(&book, "rust");
    assert_eq!(Scenarios::names(&book, "rust"), SCENARIOS, "the scenarios the Book shows in Rust");
    let programs = BuiltListings::shared();
    for (name, block) in &listings {
        let work = tempfile::Builder::new().prefix("piperine-host-run-").tempdir().expect("a work directory");
        let directory = ListingDirectory::build(&book, block, work.path());
        let printed = programs.run(name, &directory);
        assert_eq!(printed.trim_end(), Scenarios::expected(&book, name).trim_end(), "the Rust listing `{name}` prints what the Book shows");
    }
}

/// The project the three loops of chapter 11 run in, `tune`, as the Book has written it by the last of its listings.
struct LoopProject {
    /// The directory that holds the project; it lives as long as the runs.
    _work: tempfile::TempDir,
    /// The project.
    project: Project,
}

impl LoopProject {
    /// The project in the directory of `listing`.
    fn of(book: &Book, listing: &Block) -> LoopProject {
        let work = tempfile::Builder::new().prefix("piperine-host-loops-").tempdir().expect("a work directory");
        let directory = ListingDirectory::build(book, listing, work.path());
        let project = Project::at(&directory).unwrap_or_else(|failure| panic!("{failure}"));
        LoopProject { _work: work, project }
    }

    /// The batch of the run `name` with `overrides`, on `jobs` threads.
    fn batch(&self, name: &str, overrides: RequestOverrides, jobs: usize) -> BatchReport {
        let spec = self.project.request(Some(name), &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let design = CompiledDesign::build(&self.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
        let batch = Batch::of(&spec).unwrap_or_else(|failure| panic!("{failure}")).expect("the run has a batch key");
        let options = BatchOptions { jobs: Some(jobs), ..BatchOptions::default() };
        batch.run(&design, &spec, &options, &mut Unwatched).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// The one table of the sweep `grid`.
    fn grid(&self) -> Table {
        match self.batch("grid", RequestOverrides::default(), 4) {
            BatchReport::Sweep(report) => report.table,
            other => panic!("the table of a sweep, found {other:?}"),
        }
    }

    /// The report of the Monte Carlo run `yield` with `overrides`, on `jobs` threads.
    fn tolerance(&self, overrides: RequestOverrides, jobs: usize) -> MonteCarloReport {
        match self.batch("yield", overrides, jobs) {
            BatchReport::MonteCarlo(report) => report,
            other => panic!("the report of a Monte Carlo run, found {other:?}"),
        }
    }
}

#[test]
fn smo16_ac1_the_three_loops_are_listed_and_run() {
    // the grid, the tolerance and the sizing of chapter 11: each a command, a Python listing and a Rust listing, the
    // Rust ones built and run here. The models are the rows exploring#1, exploring#2, tolerances#1 and
    // sizing#1. Book claims held here: simulation~417bb2f8, exploring~c90e5e1b, simulation~f1352d4d,
    // tolerances~5495a5fc
    let loops = ["grid", "tolerance", "sizing"];
    let book = Book::read();
    let rust = Scenarios::listings_among(&book, "rust", &loops);
    for language in ["rust", "python"] {
        let shown = Scenarios::listings_among(&book, language, &loops);
        assert_eq!(shown.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), loops, "the three loops in {language}");
    }
    for command in ["piperine run grid --jobs 4", "piperine run yield --mc draws=4,seed=7 --jobs 4", "piperine test size_rc"] {
        assert!(book.blocks().iter().any(|block| block.language() == "sh" && block.text() == command), "the command `{command}` is listed");
    }
    let programs = BuiltListings::shared();
    for (name, block) in &rust {
        let work = tempfile::Builder::new().prefix("piperine-host-run-").tempdir().expect("a work directory");
        let directory = ListingDirectory::build(&book, block, work.path());
        let printed = programs.run(name, &directory);
        assert_eq!(printed.trim_end(), Scenarios::expected(&book, name).trim_end(), "the Rust listing `{name}` prints what the Book shows");
    }

    let listing = |scenario: &str| rust.iter().find(|(name, _)| name == scenario).map(|(_, block)| *block).expect("a listing of the loops");
    // a column for each axis, by its full path, before the analysis's own
    assert_eq!(LoopProject::of(&book, listing("grid")).grid().columns, ["Divider.r2.r", "Divider.v1.dc", "signal", "value"]);
    // the four draws the command shows are the first four of the thousand, on one thread or on eight
    let project = LoopProject::of(&book, listing("tolerance"));
    let all = project.tolerance(RequestOverrides::default(), 8);
    let four = project.tolerance(RequestOverrides { mc: Some("draws=4,seed=7".to_string()), ..RequestOverrides::default() }, 1);
    assert_eq!(four.draws.len(), 4);
    for (few, many) in four.draws.iter().zip(&all.draws) {
        assert_eq!(few.values, many.values, "draw {}", few.index);
    }
}

#[test]
fn the_python_listings_are_the_ones_the_installed_package_tests_run() {
    // every `python` block of the Book: `piperine-python`'s `tests/test_book.py` runs each `data-host-run`
    // listing with the installed package, in the same layout, and compares what it prints to the Book's
    // text; here every Python block is such a listing, every scenario has its Python and its Rust listing in
    // the same order with the same project, and that test reads the Book rather than copying it
    let book = Book::read();
    let python = Scenarios::listings(&book, "python");
    let rust = Scenarios::listings(&book, "rust");
    assert_eq!(Scenarios::names(&book, "python"), SCENARIOS, "the scenarios the Book shows in Python");
    assert_eq!(book.blocks().iter().filter(|block| block.language() == "python").count(), python.len(), "every Python block of the Book is a listing the installed-package test runs");
    for ((name, python), (_, rust)) in python.iter().zip(&rust) {
        assert_eq!(python.attribute("data-host-project"), rust.attribute("data-host-project"), "the two listings of `{name}` run in the same directory");
    }
    let outputs = book.blocks().iter().filter(|block| block.attribute("data-host-output").is_some()).count();
    assert_eq!(outputs, SCENARIOS.len(), "one output block per scenario");
    let test = std::fs::read_to_string(ListingDirectory::repository().join("crates/piperine-python/tests/test_book.py")).expect("the Python Book test");
    for read in ["content.html", "data-host-run", "data-host-output", "data-host-project", "cli-file"] {
        assert!(test.contains(read), "the Python test reads `{read}` of the Book's own listings:\n{test}");
    }
}

#[test]
fn every_host_listing_selects_lines_inside_its_block() {
    // PYH-15.2: `data-host-lines="a-b"` (or `"a"`) only selects the lines the page shows, 1-based and inclusive, of a
    // block that holds the whole program: a range outside the block would show nothing of what is run
    let book = Book::read();
    let mut selecting = 0;
    for block in book.blocks().iter().filter(|block| block.attribute("data-host-run").is_some()) {
        let Some(range) = block.attribute("data-host-lines") else { continue };
        let (from, to) = range.split_once('-').unwrap_or((range, range));
        let (from, to): (usize, usize) = (from.parse().expect("a first line"), to.parse().expect("a last line"));
        let lines = block.text().lines().count();
        assert!(from >= 1 && from <= to && to <= lines, "{}: `data-host-lines=\"{range}\"` selects outside the block's {lines} lines", block.id());
        selecting += 1;
    }
    assert!(selecting > 0, "the Book shows a host listing by its new lines only");
}

#[test]
fn the_library_refuses_and_fails_as_the_chapter_says() {
    // host~57ed94f5, host~24c5f4c1: on the divider of the chapter's `actions` listing, an action on a name the
    // design does not have is E0801 and a value the design refuses is E0802, each a `Failure::Host`.
    // host~1c082cb1: a transient that uses its step budget up gives no table, and the record the monitor wrote
    // before that instant was delivered to the sink
    let book = Book::read();
    let listings = Scenarios::listings(&book, "rust");
    let (_, actions) = listings.iter().find(|(name, _)| name == "actions").expect("the `actions` listing");
    let work = tempfile::Builder::new().prefix("piperine-host-claims-").tempdir().expect("a work directory");
    let directory = ListingDirectory::build(&book, actions, work.path());
    let project = Project::file(&directory.join("divider.msl")).unwrap_or_else(|failure| panic!("{failure}"));
    let open = |overrides: RequestOverrides| {
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"))
    };
    let transient = || RequestOverrides { analysis: Some("transient".to_string()), stop: Some(40e-6), ..RequestOverrides::default() };
    let code = |result: Result<(), Failure>| match result {
        Err(Failure::Host { code, .. }) => code.to_string(),
        other => panic!("expected a host refusal, the library gave {other:?}"),
    };
    let mut session = open(transient());
    assert_eq!(code(session.set("nothing.r", HostValue::Real(1.0), At::Start)), "E0801");
    assert_eq!(code(session.subscribe(&["nope"])), "E0801");
    assert_eq!(code(session.set("r2.r", HostValue::Real(-1.0), At::Time(1e-6))), "E0802");

    let mut short = open(RequestOverrides { max_steps: Some(30), ..transient() });
    let mut kept = KeptRecords::default();
    let failure = short.run(&mut kept).expect_err("30 steps do not reach 40 us");
    assert_eq!(failure.stage(), "solver", "{failure}");
    assert_eq!(kept.records().iter().map(|record| record.stream.as_str()).collect::<Vec<_>>(), ["half"]);
}

/// The divider of the section "A transient in pieces", opened from Rust as its listing opens it.
struct DividerInPieces {
    /// The directory that holds the file; it lives as long as the sessions.
    _work: tempfile::TempDir,
    /// The file as a project.
    project: Project,
}

impl DividerInPieces {
    /// The time constant of `b`: 1 kOhm beside 4 kOhm, with 10 nF, seconds.
    const TAU: f64 = 8e-6;
    /// The potential `b` climbs toward, volts.
    const FINAL: f64 = 4.0;
    /// The level the program waits for, volts.
    const LEVEL: f64 = 3.0;
    /// The value the program holds `b` at, volts.
    const HELD: f64 = 0.5;
    /// When the program lets go, seconds.
    const LET_GO: f64 = 20e-6;
    /// The end of the run, seconds.
    const END: f64 = 50e-6;

    /// The file as the Book has written it by the listing `sequence`.
    fn of(book: &Book) -> DividerInPieces {
        let listings = Scenarios::listings(book, "rust");
        let (_, listing) = listings.iter().find(|(name, _)| name == "sequence").expect("the `sequence` listing");
        let work = tempfile::Builder::new().prefix("piperine-host-pieces-").tempdir().expect("a work directory");
        let directory = ListingDirectory::build(book, listing, work.path());
        let project = Project::file(&directory.join("divider.msl")).unwrap_or_else(|failure| panic!("{failure}"));
        DividerInPieces { _work: work, project }
    }

    /// The transient of the listing, not run, with `cancel` as its token.
    fn session(&self, cancel: Option<CancelToken>) -> Session {
        let overrides = RequestOverrides { analysis: Some("transient".to_string()), stop: Some(Self::END), print: vec!["b".to_string()], ..RequestOverrides::default() };
        let mut spec = self.project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        spec.options.cancel = cancel;
        Session::open(&self.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// The wait of the listing: `b` rises through 3 V.
    fn up() -> Vec<Wait> {
        vec![Wait::Cross { probe: "v(b)".to_string(), level: Self::LEVEL, direction: CrossDirection::Rising }]
    }

    /// `b` a time `elapsed` after it stood at `from` volts, free.
    fn climb(from: f64, elapsed: f64) -> f64 {
        Self::FINAL - (Self::FINAL - from) * (-elapsed / Self::TAU).exp()
    }

    /// What `read` gives for `b`, volts.
    fn read(session: &Session) -> f64 {
        match session.read("b") {
            Ok(TableCell::Real(volts)) => volts,
            other => panic!("a potential, found {other:?}"),
        }
    }

    /// Holds `b`, read at `time`, to `expected` under the contract of a transient's voltage.
    fn judge(session: &Session, time: f64, expected: f64) {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("divider", "b", Coordinate::Time(time)), expected, Self::read(session));
    }

    /// The code of a host refusal.
    fn code<T>(result: Result<T, Failure>) -> String {
        match result {
            Err(Failure::Host { code, .. }) => code.to_string(),
            Err(other) => panic!("a host refusal, found {other}"),
            Ok(_) => panic!("a host refusal, and the library took the call"),
        }
    }
}

#[test]
fn the_sequence_of_the_chapter_prints_its_output() {
    // simulation#19, simulation#20 and simulation#21, and the claims of "A transient in pieces" on the same sequence made from here:
    // simulation~950db861, simulation~1cbc3fc9, simulation~21de2f0f, simulation~34f5710a, simulation~4913d29d, simulation~0e8fe412, simulation~829664ec,
    // simulation~a8c9379c, simulation~256baabf
    let book = Book::read();
    let listings = Scenarios::listings_among(&book, "rust", &["sequence"]);
    let [(name, listing)] = listings.as_slice() else { panic!("one Rust listing of the sequence") };
    let work = tempfile::Builder::new().prefix("piperine-host-run-").tempdir().expect("a work directory");
    let printed = BuiltListings::shared().run(name, &ListingDirectory::build(&book, listing, work.path()));
    assert_eq!(printed.trim_end(), Scenarios::expected(&book, name).trim_end());

    type Divider = DividerInPieces;
    let divider = Divider::of(&book);
    let mut session = divider.session(None);
    let mut kept = KeptRecords::default();
    assert_eq!(Divider::code(session.force("b", HostValue::Real(Divider::HELD), At::Now)), "P0013", "a node that was not named");
    session.forceable("b").unwrap_or_else(|failure| panic!("{failure}"));

    let first = session.run_until(&Divider::up(), None, &mut kept).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(first.reason, StopReason::Wait { index: 0, record: None });
    Divider::judge(&session, first.at.time, Divider::climb(0.0, first.at.time));
    Divider::judge(&session, first.at.time, Divider::LEVEL);
    // `a` is not printed, and is read
    assert!(matches!(session.read("a"), Ok(TableCell::Real(_))));

    let before = Divider::read(&session);
    session.force("b", HostValue::Real(Divider::HELD), At::Now).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(Divider::read(&session), before, "nothing was solved since the force");
    let held = session.run_until(&[], Some(Divider::LET_GO), &mut kept).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(held.reason, StopReason::StopTime);
    Divider::judge(&session, held.at.time, Divider::HELD);

    session.release("b", At::Now).unwrap_or_else(|failure| panic!("{failure}"));
    let second = session.run_until(&Divider::up(), None, &mut kept).unwrap_or_else(|failure| panic!("{failure}"));
    Divider::judge(&session, second.at.time, Divider::climb(Divider::HELD, second.at.time - Divider::LET_GO));
    assert!(second.at.time - Divider::LET_GO < first.at.time, "the second climb is the shorter one");
    let end = session.run_until(&[], None, &mut kept).unwrap_or_else(|failure| panic!("{failure}"));
    Divider::judge(&session, end.at.time, Divider::climb(Divider::HELD, Divider::END - Divider::LET_GO));

    // one table from 0 s to the end, its times in order, each stop among them
    let times: Vec<f64> = session.table().rows.iter().map(|row| if let TableCell::Real(time) = row[0] { time } else { panic!("a time, found {:?}", row[0]) }).collect();
    assert!(times.windows(2).all(|pair| pair[0] < pair[1]), "{times:?}");
    assert_eq!((times.first(), times.last()), (Some(&0.0), Some(&end.at.time)));
    for stop in [&first, &held, &second] {
        assert!(times.contains(&stop.at.time), "a row at {:e} s", stop.at.time);
    }
    let text = |text: &str| RecordField::Text(text.to_string());
    let actions: Vec<_> = kept.records().iter().filter(|record| record.stream == "sim").collect();
    assert_eq!(actions.len(), 2, "{actions:?}");
    assert_eq!((Fields::of(actions[0], "kind"), Fields::of(actions[0], "target"), Fields::of(actions[0], "value")), (&text("force"), &text("Divider.b"), &text("0.5")));
    assert_eq!((Fields::of(actions[1], "kind"), Fields::of(actions[1], "target")), (&text("release"), &text("Divider.b")));
    assert!(actions[1].fields.iter().all(|(field, _)| field != "value"), "a release has no value");
}

#[test]
fn a_session_takes_what_its_state_allows() {
    // host~c5526d8a, host~2940309f, host~cff1c530, host~1e8d98ff: the states of a session, on the divider of the section,
    // and a cancelled run that goes on
    type Divider = DividerInPieces;
    let book = Book::read();
    let divider = Divider::of(&book);
    let token = CancelToken::new();
    let mut session = divider.session(Some(token.clone()));
    assert_eq!(session.state(), SessionState::Ready);
    assert_eq!(Divider::code(session.continue_to(1e-3)), "P0012");

    // of two waits the first that happens, by its place in the list
    let waits = [Wait::Time(40e-6), Wait::Time(5e-6)];
    let stop = session.run_until(&waits, None, &mut Unobserved).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(stop.reason, StopReason::Wait { index: 1, record: None });
    assert_eq!(session.state(), SessionState::Suspended(stop.at));
    let refused = Divider::code(session.analyze_here(RequestAnalysis::Op, &[], &mut Unobserved));
    assert_eq!((refused.as_str(), session.state()), ("P0012", SessionState::Suspended(stop.at)));

    token.cancel();
    let cancelled = session.run_until(&[], None, &mut Unobserved).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(cancelled.reason, StopReason::Cancelled);
    token.reset();
    let end = session.run_until(&[], None, &mut Unobserved).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(session.state(), SessionState::Finished(end.at));
    assert_eq!(Divider::code(session.run(&mut Unobserved)), "P0012", "a second run");

    // the operating point there is the divider's 4 V, and the transient is where it was
    let before = Divider::read(&session);
    let point = session.analyze_here(RequestAnalysis::Op, &[], &mut Unobserved).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(point.columns, ["signal", "value"]);
    assert_eq!(point.rows.len(), 1, "one printed signal, found {:?}", point.rows);
    let row = &point.rows[0];
    let TableCell::Real(settled) = row[1] else { panic!("a potential, found {:?}", row[1]) };
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("divider", "b", Coordinate::OperatingPoint), Divider::FINAL, settled);
    assert_eq!(Divider::read(&session), before);
    let named = session.analyze_here(RequestAnalysis::Op, &["a".to_string()], &mut Unobserved).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(named.rows.len(), 1, "the signal it was asked for, which the run does not print");
    let sweep = RequestAnalysis::Dc { sweep: "nothing.r".to_string(), from: 0.0, to: 1.0, step: 1.0 };
    assert_eq!(Divider::code(session.analyze_here(sweep, &[], &mut Unobserved)), "E0801");
    session.continue_to(2.0 * Divider::END).unwrap_or_else(|failure| panic!("{failure}"));
    let later = session.run_until(&[], None, &mut Unobserved).unwrap_or_else(|failure| panic!("{failure}"));
    Divider::judge(&session, later.at.time, Divider::climb(0.0, 2.0 * Divider::END));
}

#[test]
fn a_run_that_began_with_no_wait_keeps_its_digital_units() {
    // host~dfb8d8c8: a counter and a step that reads it are one unit; a run begun with no wait and no stop keeps it, and a
    // wait on the count after `continue_to` is P0014
    let work = tempfile::Builder::new().prefix("piperine-host-units-").tempdir().expect("a work directory");
    let file = work.path().join("counter.msl");
    let text = "module Osc(out clk: Bit = false) {}\ndigital for Osc { on clk.changed() { clk <- !clk after 5n; } }\n\n\
                module Count(in clk: Bit, out q: Bit<u32> = 0) {}\ndigital for Count { on clk.rise() { q <- q + 1; } }\n\n\
                module Mix(in a: Bit<u32>, out y: Bit<u32>) { y = (a ^ (a >> 3)) + 7; }\n\n\
                module Top() {\n    signal clk: Bit;\n    signal n: Bit<u32>;\n    signal m: Bit<u32>;\n    let osc = Osc(clk);\n    let count = Count(clk, n);\n    let mix = Mix(n, m);\n}\n";
    std::fs::write(&file, text).expect("a file");
    let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
    let overrides = RequestOverrides { analysis: Some("transient".to_string()), top: Some("Top".to_string()), stop: Some(100e-9), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
    session.run_until(&[], None, &mut Unobserved).unwrap_or_else(|failure| panic!("{failure}"));
    assert!(session.outcome().fusion.decision.is_fused(), "{}", session.outcome().fusion.text());
    session.continue_to(200e-9).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(DividerInPieces::code(session.run_until(&[Wait::Change("n".to_string())], None, &mut Unobserved)), "P0014");
}

#[test]
fn the_outcome_of_the_chapter_holds_its_fourier_tables() {
    // host~4ae24398 "The distortion comes out a little above the 13.7 % of chapter 15: with no harmonics in the request the
    // table goes up to the ninth, and the seventh and the ninth add their share."; host~27e38eb8 "A table for each printed
    // signal: harmonics, with the mean at index 0, and thd, hd2 and hd3 in percent.": the outcome of the `outcome` listing's
    // request, empty before the run, and the same table computed from the run's rows by `Fourier::of`
    let chapter = Chapter::read();
    let model = Model::written("pulse.msl", &format!("{}\n", chapter.text("host#5")));
    let request = |harmonics| RequestOverrides {
        analysis: Some("pss".to_string()),
        period: Some(4e-6),
        tstab: Some(8e-6),
        max_step: Some(1e-9),
        print: vec!["vout".to_string()],
        fourier: Some(250e3),
        harmonics,
        ..Faulty::operating_point_of("Steady")
    };
    let mut session = model.opened(request(None)).unwrap_or_else(|failure| panic!("{failure}"));
    let before = session.outcome();
    assert!(before.noise.is_none() && before.fourier.is_empty() && before.statistics.is_none() && before.timing.is_none(), "nothing before the run: {before:?}");
    let table = session.run(&mut Unobserved).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(session.outcome().fourier.len(), 1, "one table for the one printed signal");
    let found = session.outcome().fourier_of("Steady.vout").expect("the Fourier table of the printed signal");
    assert_eq!(found.harmonics.iter().map(|harmonic| harmonic.index).collect::<Vec<_>>(), (0..=9).collect::<Vec<_>>(), "the mean, then nine harmonics by default");
    Printed::holds("14.0", found.thd, "the distortion over nine harmonics");
    let again = Fourier::of(&table, "Steady.vout", &FourierRequest::new(250e3)).unwrap_or_else(|failure| panic!("{failure}"));
    ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("pulse.msl", "thd from the rows of the table", Coordinate::Frequency(250e3)), found.thd, again.thd);

    let mut shorter = model.opened(request(Some(5))).unwrap_or_else(|failure| panic!("{failure}"));
    shorter.run(&mut Unobserved).unwrap_or_else(|failure| panic!("{failure}"));
    let shorter = shorter.outcome().fourier_of("Steady.vout").expect("the Fourier table of the printed signal");
    Printed::holds("13.7", shorter.thd, "the distortion of chapter 15, over five harmonics");
}

#[test]
fn the_gradient_of_an_edge_is_listed_and_runs() {
    // slopes#10, slopes#11 (run): the parts and the bench of `edge`, with the manifest of slopes#12, run as `fire` runs
    // them with the gradients of the listing slopes#14. slopes~60470a4d "The capacitor follows 1 V · (1 − e−t/RC),
    // with RC = 1 kΩ · 1 µF = 1 ms, and it passes half of its final value at RC · ln 2: 693 µs."; slopes~50dffae4
    // "A higher threshold is reached later, by RC / (1 V − threshold), or 2 ms for each volt.": the time of the
    // comparator's edge and its two slopes are the closed forms, to the bound of a gradient, and the digits the
    // listing prints; the param of the detector has no gradient, and the run that asks for it is refused (E0809)
    let chapter = Chapter::read();
    let edge = Model::package(&chapter.text("slopes#12"))
        .with_source("src/lib.msl", &format!("{}\n", chapter.text("slopes#10")))
        .with_source("benches/edge.msl", &format!("{}\n", chapter.text("slopes#11")))
        .of_run("fire");
    let asked = |params: &[&str]| RequestOverrides { gradients: params.iter().map(|param| param.to_string()).collect(), ..RequestOverrides::default() };
    let mut session = edge.opened(asked(&["vth.dc", "r"])).unwrap_or_else(|failure| panic!("{failure}"));
    let mut kept = KeptRecords::default();
    session.run(&mut kept).unwrap_or_else(|failure| panic!("{failure}"));
    let fired: Vec<f64> = kept.records().iter().filter(|record| record.stream == "edge").map(|record| Fields::real(record, "t")).collect();
    let (resistance, capacitance, threshold) = (1e3_f64, 1e-6_f64, 0.5_f64);
    let time = resistance * capacitance * (1.0 / (1.0 - threshold)).ln();
    assert_eq!(fired.len(), 1, "the comparator fires once: {fired:?}");
    Printed::holds("693", 1e6 * time, "the time of the edge by the closed form, in microseconds");
    Printed::holds("693", 1e6 * fired[0], "the time of the edge of the run, in microseconds");
    let gradients = session.outcome().gradients.as_ref().expect("a run that asks for gradients has them");
    let slope = |param: &str| {
        let entry = gradients.entries.iter().find(|entry| entry.stream == "edge" && entry.field == "t" && entry.param == param).unwrap_or_else(|| panic!("no slope of the edge along `{param}` among {:?}", gradients.entries));
        match &entry.value {
            Ok(slope) => *slope,
            Err(why) => panic!("the edge has no slope along `{param}`: {why:?}"),
        }
    };
    let along_threshold = resistance * capacitance / (1.0 - threshold);
    assert!(ToleranceContract::GRADIENT.holds(along_threshold, slope("Edge.vth.dc")), "the edge along the threshold: the closed form {along_threshold:e}, the run {:e}", slope("Edge.vth.dc"));
    assert!(ToleranceContract::GRADIENT.holds(time / resistance, slope("Edge.r")), "the edge along the resistor: the closed form {:e}, the run {:e}", time / resistance, slope("Edge.r"));
    Printed::holds("2.000000e-3", slope("Edge.vth.dc"), "the slope the listing prints along the threshold, in seconds per volt");
    Printed::holds("6.931321e-7", slope("Edge.r"), "the slope the listing prints along the resistor, in seconds per ohm");

    let refused = edge.opened(asked(&["cmp.ttol"])).and_then(|mut session| session.run(&mut Unobserved).map(|_| ()));
    let failure = refused.expect_err("a param of the detector has no gradient");
    let reported = Refusal::reported(&failure);
    assert!(reported.iter().any(|found| found.code == "E0809" && found.message.contains("`Edge.cmp.ttol` has no gradient")), "the refusal names the param: {failure}");
}

#[test]
fn the_python_only_claims_are_held_by_the_installed_package_test() {
    // host~9820f291, host~7c1064cf: what the chapter says of Python keywords has no Rust side (the compiler
    // refuses an unknown field), so the installed-package test holds it, and this test holds that it does
    let test = std::fs::read_to_string(ListingDirectory::repository().join("crates/piperine-python/tests/test_book.py")).expect("the installed-package test");
    let held = test.split("def test_a_keyword_the_library_refuses_is_a_request_error").nth(1).expect("the test of the Python keywords");
    for claim in ["host~9820f291", "host~7c1064cf"] {
        assert!(held.contains(claim), "the installed-package test names the claim {claim}");
    }
    assert!(held.contains("piperine.RequestError") && held.contains("P0010"), "it expects a RequestError with P0010");
}

#[test]
fn the_python_outcome_claims_are_held_by_the_installed_package_test() {
    // host~57e4b360, host~2e9b18dd, host~cf031d09, host~a88812e8, host~af78276c, host~fd0455cc and
    // host~44f20c77 (test_book.py), host~a05cecec (test_project.py) and host~cf9dc36f (test_verdict.py): the outcomes
    // chapter 23 states of the Python host are asserted by the installed-package tests, which name each claim
    let tests = ListingDirectory::repository().join("crates/piperine-python/tests");
    let held = [
        ("test_book.py", vec!["host~57e4b360", "host~2e9b18dd", "host~cf031d09", "host~a88812e8", "host~af78276c", "host~fd0455cc", "host~44f20c77"]),
        ("test_plot.py", vec!["host~e526b25f"]),
        ("test_project.py", vec!["host~a05cecec"]),
        ("test_verdict.py", vec!["host~cf9dc36f"]),
    ];
    for (file, claims) in held {
        let text = std::fs::read_to_string(tests.join(file)).expect("an installed-package test");
        for claim in claims {
            assert!(text.contains(claim), "{file} names the claim {claim}");
        }
    }
}

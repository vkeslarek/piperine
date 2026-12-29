//! `--raw` through the binary: the file a run writes as an ngspice raw plot, its two forms, and what is refused.

use std::path::{Path, PathBuf};

use super::process::PiperineProcess;
use super::project_directories::ProjectDirectory;

/// A copy of `tests/projects/raw_runs`: a 2 V source over 1 ohm, a level that goes from 3 to 5 at 1.5 us and a flag that is
/// true. Its run `point` is an `op` with `raw = "point.raw"` as text; its run `steps` is a transient of three rows, 1 us apart.
struct RawProject {
    /// The directory the copy lives in, removed with this value.
    _held: tempfile::TempDir,
    /// The project.
    directory: PathBuf,
}

/// A raw file as its three parts.
#[derive(Debug, PartialEq)]
struct RawFile {
    /// The header without its `Date:` line, up to and with the line `Values:` or `Binary:`.
    header: String,
    /// The text of the `Date:` line.
    date: String,
    /// What follows the header.
    values: Vec<u8>,
}

impl RawProject {
    /// The header of the run `point`, without the date and the last line.
    const POINT: &'static str = "Title: run point: op, top Top\nPlotname: Operating Point\nFlags: real\nNo. Variables: 4\nNo. Points: 1\n\
                                 Variables:\n\t0\tv(Top.load)\tvoltage\n\t1\ti(Top.r1)\tcurrent\n\t2\tTop.level\tnotype\n\t3\tTop.ready\tnotype\n";

    /// The header of the run `steps`, without the date and the last line.
    const STEPS: &'static str = "Title: run steps: transient, top Top\nPlotname: Transient Analysis\nFlags: real\nNo. Variables: 3\nNo. Points: 3\n\
                                 Variables:\n\t0\ttime\ttime\n\t1\tv(Top.load)\tvoltage\n\t2\tTop.level\tnotype\n";

    /// The values of the run `steps` as text.
    const STEPS_TEXT: &'static str = " 0\t0.000000000000000e+00\n\t2.000000000000000e+00\n\t3.000000000000000e+00\n\
                                      \x201\t1.000000000000000e-06\n\t2.000000000000000e+00\n\t3.000000000000000e+00\n\
                                      \x202\t2.000000000000000e-06\n\t2.000000000000000e+00\n\t5.000000000000000e+00\n";

    /// A copy of the fixture.
    fn copied() -> RawProject {
        let (held, directory) = ProjectDirectory::copy_of(&ProjectDirectory::fixture("raw_runs"), "raw_runs");
        RawProject { _held: held, directory }
    }

    /// The standard output of `piperine <args>` in the project, which exits 0.
    fn stdout(&self, args: &[&str]) -> String {
        PiperineProcess::stdout_of(&PiperineProcess::piperine_in(&self.directory, args))
    }

    /// The raw file `name` of the project.
    fn file(&self, name: &str) -> RawFile {
        RawFile::read(&self.directory.join(name))
    }

    /// The design of the project as a lone file, `top.msl`, beside nothing else.
    fn lone() -> tempfile::TempDir {
        let directory = tempfile::tempdir().expect("tmp");
        std::fs::copy(ProjectDirectory::fixture("raw_runs").join("src/lib.msl"), directory.path().join("top.msl")).expect("a copy");
        directory
    }

    /// The standard error of `piperine run <args>` in `directory`, which exits 1 with nothing on standard output and before the
    /// design is compiled: a cache of its own stays empty.
    fn refused_before_the_compile(directory: &Path, args: &[&str]) -> String {
        let cache = tempfile::tempdir().expect("tmp");
        let out = PiperineProcess::piperine_cached(directory, cache.path(), &[&["run"][..], args].concat());
        let message = PiperineProcess::failed(&out, 1);
        assert_eq!(PiperineProcess::text(&out.stdout), "", "{message}");
        assert!(!message.contains("compiling"), "{message}");
        assert_eq!(std::fs::read_dir(cache.path()).expect("the cache").count(), 0, "nothing is compiled: {message}");
        message
    }
}

impl RawFile {
    /// The file at `path`.
    fn read(path: &Path) -> RawFile {
        let bytes = std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let end = ["\nValues:\n", "\nBinary:\n"]
            .iter()
            .find_map(|mark| bytes.windows(mark.len()).position(|window| window == mark.as_bytes()).map(|at| at + mark.len()))
            .unwrap_or_else(|| panic!("{}: no values", path.display()));
        let text = String::from_utf8(bytes[..end].to_vec()).expect("a header is text");
        let date = text.lines().find_map(|line| line.strip_prefix("Date: ")).unwrap_or_else(|| panic!("no date in\n{text}")).to_string();
        assert_eq!(text.lines().position(|line| line.starts_with("Date: ")), Some(1), "the date is the second line:\n{text}");
        RawFile { header: text.replacen(&format!("Date: {date}\n"), "", 1), date, values: bytes[end..].to_vec() }
    }

    /// The values as text.
    fn text(&self) -> String {
        String::from_utf8(self.values.clone()).expect("the values are text")
    }

    /// The values as little-endian doubles.
    fn doubles(&self) -> Vec<f64> {
        assert_eq!(self.values.len() % 8, 0, "whole doubles");
        self.values.chunks_exact(8).map(|bytes| f64::from_le_bytes(bytes.try_into().expect("eight bytes"))).collect()
    }
}

#[test]
fn a_run_writes_its_raw_file_and_says_so() {
    // CLP-06 AC 1: the key `raw` of the run table, and `wrote <file>` after the table
    let project = RawProject::copied();
    let out = project.stdout(&["run", "point"]);
    let expected = "run point: op, top Top\n\nsignal     value\nTop.load   2.000000e0\ni(Top.r1)  2.000000e0\nTop.level  3\nTop.ready  true\nwrote point.raw\n";
    assert_eq!(out, expected);
    let file = project.file("point.raw");
    assert_eq!(file.header, format!("{}Values:\n", RawProject::POINT));
    assert_eq!(file.text(), " 0\t2.000000000000000e+00\n\t2.000000000000000e+00\n\t3.000000000000000e+00\n\t1.000000000000000e+00\n");
    // `Thu Dec 24 03:15:02 2026`: the date is the only line two runs may differ in
    let fields: Vec<&str> = file.date.split_whitespace().collect();
    assert!(fields.len() == 5 && fields[3].split(':').count() == 3 && fields[4].parse::<u32>().is_ok_and(|year| year >= 2026), "{}", file.date);
}

#[test]
fn the_flag_overrides_the_run_table() {
    let project = RawProject::copied();
    let out = project.stdout(&["run", "point", "--raw", "other.raw", "--raw-format", "binary"]);
    assert!(out.ends_with("\nwrote other.raw\n"), "{out}");
    assert!(!project.directory.join("point.raw").exists(), "the flag's file takes the key's place");
    let file = project.file("other.raw");
    assert_eq!(file.header, format!("{}Binary:\n", RawProject::POINT));
    assert_eq!(file.doubles().len(), 4);
}

#[test]
fn the_ascii_form_is_text_and_the_binary_form_starts_the_same() {
    // CLP-06 AC 3: binary when no form is given
    let project = RawProject::copied();
    project.stdout(&["run", "steps", "--raw", "text.raw", "--raw-format", "ascii"]);
    project.stdout(&["run", "steps", "--raw", "binary.raw"]);
    let text = project.file("text.raw");
    assert_eq!(text.header, format!("{}Values:\n", RawProject::STEPS));
    assert_eq!(text.text(), RawProject::STEPS_TEXT);
    let binary = project.file("binary.raw");
    assert_eq!(binary.header, format!("{}Binary:\n", RawProject::STEPS));
    // three points of three doubles, each the number the text form writes with 16 digits
    let written: Vec<String> = binary.doubles().iter().map(|value| format!("{value:.15e}")).collect();
    let expected = [0.0, 2.0, 3.0, 1e-6, 2.0, 3.0, 2e-6, 2.0, 5.0].map(|value: f64| format!("{value:.15e}"));
    assert_eq!(written, expected);
}

#[test]
fn raw_on_a_tf_run_exits_1_before_the_compile() {
    // CLP-07 AC 4: the key and the analysis are named
    let directory = RawProject::lone();
    let flags = ["top.msl", "--analysis", "tf", "--input", "v1", "--output", "load", "--raw", "a.raw"];
    let message = RawProject::refused_before_the_compile(directory.path(), &flags);
    assert!(message.contains("P0010") && message.contains("`raw`") && message.contains("`tf`"), "{message}");
    assert!(!directory.path().join("a.raw").exists());
}

#[test]
fn raw_on_a_sweep_exits_1_before_the_compile() {
    // CLP-07 AC 4: a raw file is one plot, so a batch has none
    let project = RawProject::copied();
    let message = RawProject::refused_before_the_compile(&project.directory, &["point", "--sweeps", "r1.r=1,2"]);
    assert!(message.contains("P0010") && message.contains("`raw`") && message.contains("`sweeps`"), "{message}");
    assert!(!project.directory.join("point.raw").exists());
}

#[test]
fn an_unknown_raw_format_exits_1() {
    let project = RawProject::copied();
    let message = RawProject::refused_before_the_compile(&project.directory, &["steps", "--raw", "a.raw", "--raw-format", "hex"]);
    assert!(message.contains("P0010") && message.contains("`raw_format`") && message.contains("`hex`"), "{message}");
}

#[test]
fn raw_format_without_raw_exits_1() {
    let project = RawProject::copied();
    let message = RawProject::refused_before_the_compile(&project.directory, &["steps", "--raw-format", "ascii"]);
    assert!(message.contains("P0010") && message.contains("`raw_format` needs `raw`"), "{message}");
}

#[test]
fn a_missing_directory_exits_1_naming_the_path() {
    let project = RawProject::copied();
    let out = PiperineProcess::piperine_in(&project.directory, &["run", "point", "--raw", "no/such/directory/a.raw"]);
    let message = PiperineProcess::failed(&out, 1);
    assert!(message.contains("no/such/directory/a.raw"), "{message}");
    assert!(!PiperineProcess::text(&out.stdout).contains("wrote"), "{}", PiperineProcess::text(&out.stdout));
    assert!(!project.directory.join("no").exists(), "no directory is made");
}

#[test]
fn raw_with_csv_and_plot_writes_all_three() {
    let project = RawProject::copied();
    let out = project.stdout(&["run", "steps", "--csv", "a.csv", "--plot", "a.svg", "--raw", "a.raw", "--raw-format", "ascii"]);
    let wrote: Vec<&str> = out.lines().filter(|line| line.starts_with("wrote ")).collect();
    assert_eq!(wrote, ["wrote a.csv (3 rows)", "wrote a.svg", "wrote a.raw"], "{out}");
    let csv = ProjectDirectory::read(&project.directory.join("a.csv"));
    assert_eq!(csv, "time,Top.load,Top.level\n0.000000e0,2.000000e0,3\n1.000000e-6,2.000000e0,3\n2.000000e-6,2.000000e0,5\n");
    assert!(ProjectDirectory::read(&project.directory.join("a.svg")).starts_with("<svg"));
    let file = project.file("a.raw");
    let text = file.text();
    assert_eq!((file.header, text), (format!("{}Values:\n", RawProject::STEPS), RawProject::STEPS_TEXT.to_string()));
}

#[test]
fn a_raw_of_dash_is_standard_output_and_holds_nothing_else() {
    // `-` is standard output, as for `--plot`: the file's bytes alone, the report of the run on standard error
    let project = RawProject::copied();
    for form in ["binary", "ascii"] {
        project.stdout(&["run", "steps", "--raw", "steps.raw", "--raw-format", form]);
        let out = PiperineProcess::piperine_in(&project.directory, &["run", "steps", "--raw", "-", "--raw-format", form]);
        let report = PiperineProcess::text(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{report}");
        std::fs::write(project.directory.join("piped.raw"), &out.stdout).expect("the piped bytes");
        assert!(out.stdout.starts_with(b"Title: run steps: transient, top Top\n"), "{}", PiperineProcess::text(&out.stdout));
        let (piped, written) = (project.file("piped.raw"), project.file("steps.raw"));
        assert_eq!((piped.header, piped.values), (written.header, written.values), "{form}");
        assert!(report.lines().any(|line| line == "run steps: transient, top Top"), "{report}");
        assert!(report.lines().any(|line| line.starts_with("time ")) && !report.contains("wrote "), "{report}");
    }
    assert!(!project.directory.join("-").exists());
}

#[test]
fn a_raw_and_a_plot_cannot_both_be_standard_output() {
    let project = RawProject::copied();
    let message = RawProject::refused_before_the_compile(&project.directory, &["steps", "--raw", "-", "--plot", "-"]);
    assert!(message.contains("P0010") && message.contains("`raw` and `plot` cannot both be `-`"), "{message}");
}

#[test]
fn any_two_outputs_of_dash_are_refused_by_name() {
    let project = RawProject::copied();
    for [first, second] in [["raw", "csv"], ["raw", "records"], ["csv", "records"], ["csv", "plot"], ["records", "plot"]] {
        let flags = [format!("--{first}"), format!("--{second}")];
        let message = RawProject::refused_before_the_compile(&project.directory, &["steps", &flags[0], "-", &flags[1], "-"]);
        assert!(message.contains("P0010") && message.contains(&format!("`{first}` and `{second}` cannot both be `-`")), "{message}");
    }
}

#[test]
fn a_csv_or_records_of_dash_is_standard_output_and_holds_nothing_else() {
    // Book claim held here: cli~e09d67b3
    let project = RawProject::copied();
    for (flag, file) in [("--csv", "steps.csv"), ("--records", "steps.jsonl")] {
        project.stdout(&["run", "steps", flag, file]);
        let out = PiperineProcess::piperine_in(&project.directory, &["run", "steps", flag, "-"]);
        let report = PiperineProcess::text(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{report}");
        let written = std::fs::read_to_string(project.directory.join(file)).expect("the file");
        assert_eq!(PiperineProcess::text(&out.stdout), written, "{flag}");
        assert!(report.lines().any(|line| line == "run steps: transient, top Top") && !report.contains("wrote "), "{report}");
    }
    assert!(!project.directory.join("-").exists());
}

#[test]
fn a_sweep_writes_a_csv_of_dash_to_standard_output_alone() {
    // a batch takes the same rule: the points' header and lines are the report
    let (_held, directory) = ProjectDirectory::copy_of(&ProjectDirectory::fixture("batches"), "batches");
    PiperineProcess::stdout_of(&PiperineProcess::piperine_in(&directory, &["run", "family", "--csv", "family.csv"]));
    let out = PiperineProcess::piperine_in(&directory, &["run", "family", "--csv", "-"]);
    let report = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{report}");
    assert_eq!(PiperineProcess::text(&out.stdout), std::fs::read_to_string(directory.join("family.csv")).expect("the file"));
    assert!(report.contains("run family: ac, top Rc") && !report.contains("wrote "), "{report}");
    assert!(!directory.join("-").exists());
}

#[test]
fn a_run_key_of_dash_is_standard_output_too() {
    let project = RawProject::copied();
    let manifest = project.directory.join("Piperine.toml");
    let mut text = std::fs::read_to_string(&manifest).expect("the manifest");
    for (run, keys) in [("table", "csv = \"-\""), ("lines", "records = \"-\"")] {
        text.push_str(&format!("\n[run.{run}]\nanalysis = \"transient\"\nstop = 2e-6\nprint_step = 1e-6\nprint = [\"load\", \"level\"]\n{keys}\n"));
    }
    std::fs::write(&manifest, &text).expect("the manifest is written");
    for (run, flag, file) in [("table", "--csv", "steps.csv"), ("lines", "--records", "steps.jsonl")] {
        project.stdout(&["run", "steps", flag, file]);
        let out = PiperineProcess::piperine_in(&project.directory, &["run", run]);
        let report = PiperineProcess::text(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{report}");
        let written = std::fs::read_to_string(project.directory.join(file)).expect("the file");
        assert_eq!(PiperineProcess::text(&out.stdout), written, "{run}");
        assert!(report.lines().any(|line| line == format!("run {run}: transient, top Top")), "{report}");
    }
    // a fault of one run refuses the manifest, so this one is written after the others have run
    text.push_str("\n[run.both]\nanalysis = \"op\"\ncsv = \"-\"\nrecords = \"-\"\n");
    std::fs::write(&manifest, text).expect("the manifest is written");
    let message = RawProject::refused_before_the_compile(&project.directory, &["both"]);
    assert!(message.contains("P0010") && message.contains("`csv` and `records` cannot both be `-`"), "{message}");
    assert!(!project.directory.join("-").exists());
}

#[test]
fn a_sweep_writes_records_of_dash_to_standard_output_alone() {
    let (_held, directory) = ProjectDirectory::copy_of(&ProjectDirectory::fixture("batches"), "batches");
    PiperineProcess::stdout_of(&PiperineProcess::piperine_in(&directory, &["run", "swept_divider", "--records", "points.jsonl"]));
    let out = PiperineProcess::piperine_in(&directory, &["run", "swept_divider", "--records", "-"]);
    let report = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{report}");
    let written = std::fs::read_to_string(directory.join("points.jsonl")).expect("the file");
    assert!(!written.is_empty(), "the points have records");
    assert_eq!(PiperineProcess::text(&out.stdout), written);
    assert!(report.contains("run swept_divider: transient, top Divider"), "{report}");
    assert!(!directory.join("-").exists());
}

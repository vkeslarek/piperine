//! An interrupt of `piperine run`, sent to the child process of the test alone. The child writes more than a pipe holds
//! while the test reads none of it, so it is inside its run when the signal comes: no case depends on how long it takes.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStderr, ChildStdout, Command, Stdio};

use piperine_parity::compile_cache::CompileCache;

/// An RC behind a source and a clock whose edges are records, and a divider a `dc` run sweeps.
const DESIGN: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\n\
analog for Resistor { i(p, n) +> v(p, n) / r; }\n\
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }\n\
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n\
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\n\
analog for Vsource { v(p, n) +> dc; }\n\
module Clock(out clk: Bit = false) { half: f64 = 100n; }\n\
digital for Clock { on clk.changed() { clk <- !clk after half; } }\n\
module Counter(in clk: Bit) {}\n\
digital for Counter { on clk.rise() { emit(\"edge\", t: now()); } }\n\
module Top() {\n signal a: Electrical;\n signal b: Electrical;\n signal clk: Bit;\n\
 let v1 = Vsource(a, gnd);\n let r1 = Resistor(a, b) { r: 1k };\n let c1 = Capacitor(b, gnd) { c: 1n };\n\
 let osc = Clock(clk);\n let counter = Counter(clk);\n}\n";

/// A `piperine run` of the design, running, its outputs not read yet.
pub(crate) struct Running {
    /// Where the design and the files it writes are.
    pub(crate) directory: tempfile::TempDir,
    /// The child; its pipes close with the test, which ends a run the test left.
    child: Child,
    /// Its standard output.
    out: BufReader<ChildStdout>,
    /// Its standard error.
    errors: BufReader<ChildStderr>,
}

/// What a child left: its exit code, standard output and standard error.
pub(crate) struct Left {
    /// The exit code.
    pub(crate) code: Option<i32>,
    /// What it wrote to standard output.
    pub(crate) out: String,
    /// What it wrote to standard error.
    pub(crate) errors: String,
}

impl Running {
    /// `piperine <args>` in a directory of its own that holds the design as `top.msl`.
    pub(crate) fn start(args: &[&str]) -> Running {
        let directory = tempfile::tempdir().expect("tmp");
        std::fs::write(directory.path().join("top.msl"), DESIGN).expect("write");
        Running::spawn(directory, args)
    }

    /// `piperine <args>` in a package of `manifest` whose root module is the design.
    pub(crate) fn package(manifest: &str, args: &[&str]) -> Running {
        Running::sources(manifest, DESIGN, args)
    }

    /// `piperine <args>` in a package of `manifest` whose root module is `design`.
    pub(crate) fn sources(manifest: &str, design: &str, args: &[&str]) -> Running {
        let directory = tempfile::tempdir().expect("tmp");
        let source = directory.path().join("src");
        std::fs::create_dir(&source).and_then(|()| std::fs::write(source.join("lib.msl"), design)).expect("write");
        std::fs::write(directory.path().join("Piperine.toml"), manifest).expect("write");
        Running::spawn(directory, args)
    }

    /// `piperine <args>` in `directory`.
    fn spawn(directory: tempfile::TempDir, args: &[&str]) -> Running {
        let mut child = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine")))
            .args(args)
            .current_dir(directory.path())
            .env("PIPERINE_CACHE_DIR", CompileCache::shared().path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the binary runs");
        let out = BufReader::new(child.stdout.take().expect("piped"));
        let errors = BufReader::new(child.stderr.take().expect("piped"));
        Running { directory, child, out, errors }
    }

    /// The next line of standard output that holds `text`, those before it kept in `seen`.
    pub(crate) fn read_until(&mut self, text: &str, seen: &mut String) {
        loop {
            let mut line = String::new();
            assert_ne!(self.out.read_line(&mut line).expect("standard output"), 0, "the output ends before `{text}`:\n{seen}");
            seen.push_str(&line);
            if line.contains(text) {
                return;
            }
        }
    }

    /// Writes `line` to the child's standard input.
    pub(crate) fn say(&mut self, line: &str) {
        let input = self.child.stdin.as_mut().expect("piped");
        writeln!(input, "{line}").and_then(|()| input.flush()).expect("standard input");
    }

    /// Sends the child one interrupt.
    pub(crate) fn interrupt(&mut self) {
        let sent = Command::new("kill").args(["-INT", &self.child.id().to_string()]).status().expect("kill runs");
        assert!(sent.success(), "{sent}");
    }

    /// Interrupts the child until it ends, its output never read: only a second interrupt can end a run that is blocked
    /// writing.
    pub(crate) fn interrupt_until_it_ends(&mut self) -> Option<i32> {
        for _ in 0..500 {
            if let Some(status) = self.child.try_wait().expect("the child") {
                return status.code();
            }
            self.interrupt();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("the child outlived every interrupt");
    }

    /// Closes the child's standard output unread and waits for its end: the exit code, the standard error and the directory.
    pub(crate) fn end_unread(self) -> (Option<i32>, String, tempfile::TempDir) {
        let Running { directory, mut child, out, mut errors } = self;
        drop(out);
        let mut text = String::new();
        errors.read_to_string(&mut text).expect("standard error");
        (child.wait().expect("the child").code(), text, directory)
    }

    /// The rest of the outputs and the exit code. `read` is what `read_until` has taken already.
    pub(crate) fn end(mut self, read: String) -> (Left, tempfile::TempDir) {
        drop(self.child.stdin.take());
        let mut errors = self.errors;
        let errors = std::thread::spawn(move || {
            let mut text = String::new();
            errors.read_to_string(&mut text).expect("standard error");
            text
        });
        let mut out = read;
        self.out.read_to_string(&mut out).expect("standard output");
        let code = self.child.wait().expect("the child").code();
        let errors = errors.join().expect("read");
        (Left { code, out, errors }, self.directory)
    }
}

/// What the tests of a stopped run ask of its command line and its text.
struct LongRun;

impl LongRun {
    /// A transient of the design with far more output than a pipe holds, printing `b`, with `rest`.
    fn arguments<'a>(rest: &[&'a str]) -> Vec<&'a str> {
        let mut args = vec!["run", "top.msl", "--analysis", "transient", "--stop", "2m", "--print", "b"];
        args.extend(rest);
        args
    }

    /// The time of the `stopped at t = <t> s` line of `text`.
    fn stopped_at(text: &str) -> f64 {
        let line = text.lines().find(|line| line.starts_with("stopped at t = ")).unwrap_or_else(|| panic!("no stop line:\n{text}"));
        line["stopped at t = ".len()..].trim_end_matches(" s").parse().expect("a time")
    }

    /// A time as a cell of the CSV and of the table is written, which is coarser than the stop line.
    fn shown(time: f64) -> String {
        format!("{time:.6e}")
    }

    /// The times of the rows of a CSV of the run, each row whole.
    fn times(csv: &str) -> Vec<f64> {
        let mut lines = csv.lines();
        assert_eq!(lines.next(), Some("time,Top.b"), "{csv:.200}");
        lines
            .map(|line| {
                let cells: Vec<f64> = line.split(',').map(|cell| cell.parse().expect("a number")).collect();
                assert_eq!(cells.len(), 2, "{line}");
                cells[0]
            })
            .collect()
    }
}

#[test]
fn an_interrupt_stops_the_run_and_keeps_what_it_made() {
    // simulation~501e6e13 "Ctrl-C stops a run at its next step or point and keeps what it made: the files the run names are
    // written whole, the table made so far is printed with a line that says where the run stopped, and the command exits
    // with status 130."
    // LF-L5, LF-L7: the CSV on standard output and the records file, and no table
    let mut run = Running::start(&LongRun::arguments(&["--csv", "-", "--records", "r.jsonl"]));
    let mut read = String::new();
    run.read_until(",", &mut read);
    run.interrupt();
    let (left, directory) = run.end(read);
    assert_eq!(left.code, Some(130), "{}", left.errors);
    let (rows, stop) = (LongRun::times(&left.out), LongRun::stopped_at(&left.errors));
    assert!(rows.windows(2).all(|pair| pair[0] <= pair[1]) && rows.last().map(|last| LongRun::shown(*last)) == Some(LongRun::shown(stop)) && stop < 2e-3, "{stop} after {} rows", rows.len());
    assert!(!left.errors.contains("time "), "a table: {}", left.errors);
    let records = std::fs::read_to_string(directory.path().join("r.jsonl")).expect("the records file");
    let edges = records.lines().filter(|line| line.starts_with('{') && line.ends_with('}')).count();
    assert_eq!(edges, records.lines().count(), "a line cut short");
    // an edge each 200 ns, to where it stopped
    assert!(edges.abs_diff((stop / 200e-9) as usize) <= 1, "{edges} edges to {stop}");

    // the records on standard output and the CSV file, which the report counts
    let mut run = Running::start(&LongRun::arguments(&["--records", "-", "--csv", "f.csv"]));
    let mut read = String::new();
    run.read_until("edge", &mut read);
    run.interrupt();
    let (left, directory) = run.end(read);
    assert_eq!(left.code, Some(130), "{}", left.errors);
    assert!(left.out.lines().all(|line| line.starts_with('{') && line.ends_with('}')), "{:.200}", left.out);
    let rows = LongRun::times(&std::fs::read_to_string(directory.path().join("f.csv")).expect("the CSV file"));
    assert_eq!(rows.last().map(|last| LongRun::shown(*last)), Some(LongRun::shown(LongRun::stopped_at(&left.errors))));
    assert!(left.errors.contains(&format!("wrote f.csv ({} rows)", rows.len())) && !left.errors.contains("time "), "{}", left.errors);

    // no output named: the table made, then where it stopped
    let mut run = Running::start(&LongRun::arguments(&[]));
    let mut read = String::new();
    run.read_until("edge", &mut read);
    run.interrupt();
    let (left, _directory) = run.end(read);
    assert_eq!(left.code, Some(130), "{}", left.errors);
    let last = left.out.lines().rev().nth(1).and_then(|row| row.split_whitespace().next()).and_then(|cell| cell.parse::<f64>().ok());
    assert_eq!(last.map(LongRun::shown), Some(LongRun::shown(LongRun::stopped_at(&left.out))), "the table ends where it stopped");
}

#[test]
fn an_interrupted_sweep_says_its_last_point_and_a_second_interrupt_ends_the_process() {
    // LF-L5: a `dc` run ends at its point
    let sweep = ["run", "top.msl", "--analysis", "dc", "--sweep", "v1.dc", "--from", "0", "--to", "100000", "--step", "1", "--print", "b", "--csv", "-"];
    let mut run = Running::start(&sweep);
    let mut read = String::new();
    run.read_until(",", &mut read);
    run.interrupt();
    let (left, _directory) = run.end(read);
    assert_eq!(left.code, Some(130), "{}", left.errors);
    // the CSV holds the point whole and the sentence writes it short: one number
    let last = left.out.lines().last().and_then(|row| row.split(',').next()).and_then(|cell| cell.parse::<f64>().ok()).expect("a row");
    let stopped = left.errors.lines().find_map(|line| line.strip_prefix("stopped at Top.v1.dc = ")).and_then(|at| at.parse::<f64>().ok());
    assert_eq!(stopped, Some(last), "{}", left.errors);
    assert!(left.out.lines().count() < 100_000);

    // blocked writing, the run cannot stop: only the second interrupt ends it
    let mut run = Running::start(&sweep);
    let mut read = String::new();
    run.read_until(",", &mut read);
    assert_eq!(run.interrupt_until_it_ends(), Some(130));
}

#[test]
fn a_run_ends_once_the_reader_of_its_output_is_gone() {
    // LF-L7: `piperine run --csv - | head` does not run on to its stop for nobody
    let run = Running::start(&LongRun::arguments(&["--csv", "-", "--records", "r.jsonl"]));
    let (code, errors, directory) = run.end_unread();
    assert_eq!(code, Some(1), "{errors}");
    assert!(errors.contains("cannot write to standard output"), "{errors}");
    let edges = std::fs::read_to_string(directory.path().join("r.jsonl")).expect("the records file").lines().count();
    assert!(edges < 10_000, "an edge each 200 ns: the run went on to 2 ms");
}

#[test]
fn the_shell_suspends_at_an_interrupt_and_continue_goes_on() {
    // LF-L6: the records of the two halves are those of the run never interrupted
    let manifest = "[package]\nname = \"live\"\nversion = \"0.1.0\"\n\n[run.long]\nanalysis = \"transient\"\nstop = 2e-3\nprint_step = 1e-4\nprint = [\"b\"]\n";
    let mut shell = Running::package(manifest, &["repl", "long"]);
    shell.say("run");
    let mut read = String::new();
    shell.read_until("edge", &mut read);
    shell.interrupt();
    shell.read_until("`continue` goes on", &mut read);
    shell.say("continue");
    let (left, _directory) = shell.end(read);
    assert_eq!(left.code, Some(0), "{}", left.errors);
    let edges = left.out.lines().filter(|line| line.contains("edge")).count();
    assert_eq!(edges, 10_000, "an edge each 200 ns to 2 ms, none lost or given twice");
    let times: Vec<f64> = left.out.lines().filter_map(|line| line.split_whitespace().next()?.parse().ok()).collect();
    assert_eq!(times.len(), 21, "each row of the grid once: {times:?}");
    assert!(times.windows(2).all(|pair| pair[0] < pair[1]), "{times:?}");
}

#[test]
fn an_interrupted_sweep_of_runs_writes_the_points_that_finished() {
    // LF-L5: the second point has an edge each picosecond, so the interrupt finds it running
    let mut run = Running::start(&LongRun::arguments(&["--sweeps", "osc.half=1e-5,1e-12", "--jobs", "1", "--csv", "f.csv"]));
    let mut read = String::new();
    run.read_until("edge", &mut read);
    run.interrupt();
    let (left, directory) = run.end(read);
    assert_eq!(left.code, Some(130), "{}", left.errors);
    let csv = std::fs::read_to_string(directory.path().join("f.csv")).expect("the CSV file");
    let rows: Vec<Vec<f64>> = csv.lines().skip(1).map(|line| line.split(',').map(|cell| cell.parse().expect("a number")).collect()).collect();
    assert!(csv.ends_with('\n') && rows.iter().all(|row| row.len() == 3 && row[0] == 1e-5), "{csv:.300}");
    assert_eq!(rows.last().map(|row| row[1]), Some(2e-3), "the finished point is whole");
    assert!(left.out.contains(&format!("wrote f.csv ({} rows)\ninterrupted: 1 of 2 points finished\nleft out, stopped in the middle of its run: ", rows.len())), "{}", left.out);
    assert!(left.out.lines().last().is_some_and(|line| line.contains("osc.half")), "{}", left.out);
}

#[test]
fn an_interrupt_at_the_idle_prompt_leaves_the_shell_and_its_run() {
    // LF-L6
    let manifest = "[package]\nname = \"idle\"\nversion = \"0.1.0\"\n\n[run.long]\nanalysis = \"transient\"\nstop = 2e-3\nprint_step = 1e-4\nprint = [\"b\"]\n";
    let mut shell = Running::package(manifest, &["repl", "long"]);
    let mut read = String::new();
    shell.read_until("run long:", &mut read);
    shell.interrupt();
    shell.read_until("to leave", &mut read);
    shell.say("run");
    shell.read_until("edge", &mut read);
    shell.interrupt();
    shell.read_until("`continue` goes on", &mut read);
    shell.interrupt();
    shell.read_until("to leave", &mut read);
    shell.say("continue");
    let (left, _directory) = shell.end(read);
    assert_eq!(left.code, Some(0), "{}", left.errors);
    assert_eq!(left.out.lines().filter(|line| line.contains("edge")).count(), 10_000, "the suspended run went on whole");
}

#[test]
fn an_interrupted_test_keeps_the_verdicts_so_far_and_runs_no_more() {
    // the second run of each form cannot end by itself: a single run, then a batch of one run
    for form in ["", "sweeps = [{ param = \"r1.r\", values = [1e3, 2e3] }]\n"] {
        let manifest = format!(
            "[package]\nname = \"stopped\"\nversion = \"0.1.0\"\n\n[run.a]\nanalysis = \"op\"\n\n[run.b]\nanalysis = \"transient\"\nstop = 1e3\n{form}\n[run.c]\nanalysis = \"op\"\n"
        );
        let mut run = Running::package(&manifest, &["test"]);
        let mut read = String::new();
        run.read_until("PASS a", &mut read);
        run.interrupt();
        let (left, _directory) = run.end(read);
        assert_eq!(left.code, Some(130), "{form}: {}", left.errors);
        assert!(left.out.ends_with("interrupted: run `b` has no verdict\n3 runs, 1 passed, 0 failed, 1 interrupted, 1 not run\n"), "{form}: {}", left.out);
    }
}

/// A clock whose edges are far more records than a pipe holds, and a target no search ever stops raising.
const SEARCH: &str = "module Clock(out clk: Bit = false) {}\n\
digital for Clock { on clk.changed() { clk <- !clk after 100n; } }\n\
module Counter(in clk: Bit) {}\n\
digital for Counter { on clk.rise() { emit(\"edge\", t: now()); } }\n\
module Goal() { weight: f64 = 1.0; }\n\
digital for Goal { on at(1u) { target(\"reach\", weight); } }\n\
module Search() {\n signal clk: Bit;\n let osc = Clock(clk);\n let counter = Counter(clk);\n let goal = Goal();\n}\n";

#[test]
fn an_interrupted_search_gives_the_best_of_the_candidates_finished() {
    // LF-L5: the first candidate blocks on its records, so the interrupt finds one finished
    let manifest = "[package]\nname = \"search\"\nversion = \"0.1.0\"\n\n[run.best]\nanalysis = \"transient\"\ntop = \"Search\"\nstop = 2e-3\noptimize = { vary = [\"goal.weight\"], objectives = [\"reach\"] }\n";
    let mut run = Running::sources(manifest, SEARCH, &["run", "best", "--jobs", "1"]);
    let mut read = String::new();
    run.read_until("edge", &mut read);
    run.interrupt();
    let (left, _directory) = run.end(read);
    assert_eq!(left.code, Some(130), "{}", left.errors);
    let end: Vec<&str> = left.out.lines().skip_while(|line| !line.starts_with("best: ")).collect();
    assert!(end.first().is_some_and(|best| best.contains("goal.weight = 1") && best.contains("reach")), "{end:?}");
    assert!(end.contains(&"best of the 1 candidate finished, search interrupted"), "{end:?}");
    assert!(!left.out.contains("interrupted: "), "said once: {}", left.out);
}

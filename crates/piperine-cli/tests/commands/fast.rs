//! LF-F8: every result the command line shows of a fast run says that it is one and at which step: the header, the closing
//! lines, the raw file's title, the plot, the verdict line of `test` and the shell.

use crate::interrupt::Running;

/// A package of one fast run and the same run left normal.
const MANIFEST: &str = "[package]\nname = \"speed\"\nversion = \"0.1.0\"\n\n\
[run.quick]\nanalysis = \"transient\"\nstop = 2e-6\nfast = true\nprint = [\"b\"]\n\n\
[run.slow]\nanalysis = \"transient\"\nstop = 2e-6\nfast = false\nprint = [\"b\"]\n\n\
[run.plain]\nanalysis = \"transient\"\nstop = 2e-6\nprint = [\"b\"]\n";

/// What a run fast at the step of `quick` says of it.
const SAID: &str = "fast (step 2 ns)";

#[test]
fn every_result_of_a_fast_run_says_it_is_fast() {
    let run = Running::package(MANIFEST, &["run", "quick", "--plot", "-", "--raw", "quick.raw", "--raw-format", "ascii"]);
    let (left, directory) = run.end(String::new());
    assert_eq!(left.code, Some(0), "{}", left.errors);
    let header = format!("run quick: transient, top Top, {SAID}");
    assert_eq!(left.out.lines().next(), Some(header.as_str()));
    assert!(left.out.lines().any(|line| line == SAID), "the plot: {}", left.out);
    let raw = std::fs::read_to_string(directory.path().join("quick.raw")).expect("the raw file");
    assert_eq!(raw.lines().next(), Some(format!("Title: {header}").as_str()));
    // the closing lines, on standard error alone: counts, and no verdict on the run
    let closing: Vec<&str> = left.errors.lines().skip_while(|line| !line.starts_with("fast: ")).collect();
    assert!(closing.len() == 2 && closing[0].contains(" steps untested (") && closing[1].contains(" step bounds raised; "), "{}", left.errors);
    assert!(!left.errors.contains("warning: "), "no pulse in this run: {}", left.errors);
    assert!(!left.out.contains("steps untested"), "{}", left.out);

    let (left, _) = Running::package(MANIFEST, &["test"]).end(String::new());
    assert!(left.out.lines().any(|line| line == format!("PASS quick (0 checks), {SAID}")), "{}", left.out);
    assert!(left.out.lines().any(|line| line == "PASS plain (0 checks)"), "{}", left.out);

    // a flag goes over the table's `fast = false`
    let (left, _) = Running::package(MANIFEST, &["run", "slow", "--fast-step", "1e-8"]).end(String::new());
    assert_eq!(left.out.lines().next(), Some("run slow: transient, top Top, fast (step 10 ns)"), "{}", left.errors);

    // the flags, and the shell, which chooses before `run` and no later
    let (left, _) = Running::package(MANIFEST, &["run", "plain", "--fast-step", "1e-8"]).end(String::new());
    assert_eq!(left.out.lines().next(), Some("run plain: transient, top Top, fast (step 10 ns)"));
    let mut shell = Running::package(MANIFEST, &["repl"]);
    for line in ["open plain", "fast 1e-8", "fast on", "fast off", "fast 1", "run", "fast on"] {
        shell.say(line);
    }
    let (left, _) = shell.end(String::new());
    let headers: Vec<&str> = left.out.lines().filter(|line| line.starts_with("run plain: ")).collect();
    assert_eq!(headers, ["run plain: transient, top Top", "run plain: transient, top Top, fast (step 10 ns)", "run plain: transient, top Top, fast (step 2 ns)", "run plain: transient, top Top"]);
    assert!(left.errors.contains("P0010: run `plain`: the fast step of `fast_step` is 1 s, above the largest step"), "{}", left.errors);
    assert!(left.errors.contains("P0012: the run has begun"), "{}", left.errors);
}

/// A pulse of 100 ns every 50 us on the node of a driver.
const PULSE: &str = r#"
module Clock(out q: Bit = false) { high: f64 = 100n; }
digital for Clock { on q.changed() { q <- !q after if q { high } else { 50u - high }; } }
module Drive(in d: Bit, y: Electrical) { let ramp = transition(if d { 5.0 } else { 0.0 }, 0.0, 1n, 1n); }
analog for Drive { i(y) +> (v(y) - ramp) / 50.0; }
pub module Top() { signal b: Electrical; signal q: Bit; let c = Clock(q); let d = Drive(q, b); }
digital for Top { on at(1u) { require("ran", true); } }
"#;

/// The pulse at a fast step of a microsecond, alone and at two widths.
const PULSED: &str = "[package]\nname = \"pulsed\"\nversion = \"0.1.0\"\n\n\
[run.narrow]\nanalysis = \"transient\"\nstop = 2e-4\nfast_step = 1e-6\nprint = [\"b\"]\n\n\
[run.widths]\nanalysis = \"transient\"\nstop = 2e-4\nfast_step = 1e-6\nprint = [\"b\"]\nsweeps = [{ param = \"c.high\", values = [1e-5, 1e-7] }]\n";

#[test]
fn a_verdict_and_the_shell_warn_of_the_pulses_a_fast_run_shows() {
    let warning = "pulses shorter than the fast step, first at 50 us on Top.b";
    let (left, _) = Running::sources(PULSED, PULSE, &["test"]).end(String::new());
    assert!(left.errors.lines().any(|line| line.starts_with("warning: run `narrow`: ") && line.ends_with(warning)), "{}", left.errors);
    assert!(left.errors.lines().any(|line| line.starts_with("warning: run `widths`: 1 point shows pulses") && line.contains("point 1: ") && line.ends_with(warning)), "{}", left.errors);
    assert!(left.out.lines().any(|line| line == "PASS widths (2 points), fast (step 1 us)"), "{}", left.out);
    let mut shell = Running::sources(PULSED, PULSE, &["repl"]);
    shell.say("open narrow");
    shell.say("run");
    let (left, _) = shell.end(String::new());
    assert!(left.errors.lines().any(|line| line.starts_with("fast: ")) && left.errors.lines().any(|line| line.starts_with("warning: ") && line.ends_with(warning)), "{}", left.errors);
}

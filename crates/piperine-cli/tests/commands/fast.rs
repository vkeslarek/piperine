//! LF-F8: every result the command line shows of a fast run says that it is one and at which step: the header, the closing
//! lines, the raw file's title, the plot, the verdict line of `test` and the shell.

use crate::interrupt::Running;

/// A package of one fast run and the same run left normal.
const MANIFEST: &str = "[package]\nname = \"speed\"\nversion = \"0.1.0\"\n\n\
[run.quick]\nanalysis = \"transient\"\nstop = 2e-6\nfast = true\nprint = [\"b\"]\n\n\
[run.plain]\nanalysis = \"transient\"\nstop = 2e-6\nprint = [\"b\"]\n";

/// What a run fast at the step of `quick` says of it.
const SAID: &str = "fast (step 2.000000e-9)";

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

    // the flags, and the shell, which chooses before `run` and no later
    let (left, _) = Running::package(MANIFEST, &["run", "plain", "--fast-step", "1e-8"]).end(String::new());
    assert_eq!(left.out.lines().next(), Some("run plain: transient, top Top, fast (step 1.000000e-8)"));
    let mut shell = Running::package(MANIFEST, &["repl"]);
    for line in ["open plain", "fast 1e-8", "fast on", "fast off", "fast 1", "run", "fast on"] {
        shell.say(line);
    }
    let (left, _) = shell.end(String::new());
    let headers: Vec<&str> = left.out.lines().filter(|line| line.starts_with("run plain: ")).collect();
    assert_eq!(headers, ["run plain: transient, top Top", "run plain: transient, top Top, fast (step 1.000000e-8)", "run plain: transient, top Top, fast (step 2.000000e-9)", "run plain: transient, top Top"]);
    assert!(left.errors.contains("P0010: run `plain`: the fast step of `fast_step` is 1e0 s, above the largest step"), "{}", left.errors);
    assert!(left.errors.contains("P0012: the run has begun"), "{}", left.errors);
}

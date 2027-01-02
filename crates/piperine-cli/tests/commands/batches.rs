//! `piperine run` and `piperine test` of a batch: what each prints and the exit code, on the project
//! `tests/projects/batches` (a swept RC low-pass, a Monte Carlo divider, the sizing of an RC and the centring of a threshold).

use std::process::Output;

use super::process::PiperineProcess;
use super::project_directories::ProjectDirectory;

/// The fixture project of the batches.
struct BatchProject;

impl BatchProject {
    /// `piperine <args>` in the project.
    fn piperine(args: &[&str]) -> Output {
        PiperineProcess::piperine_shared(&ProjectDirectory::fixture("batches"), args)
    }

    /// The header line of a shown run and the data rows of the table under it.
    fn table(out: &str) -> (Vec<String>, Vec<Vec<String>>) {
        let mut lines = out.lines().skip(1).map(|line| PiperineProcess::cells(line).into_iter().map(str::to_string).collect::<Vec<String>>());
        let header = lines.next().unwrap_or_else(|| panic!("no table in\n{out}"));
        (header, lines.collect())
    }

    /// The rows of a family whose first cell is `value`, without that cell.
    fn member(rows: &[Vec<String>], value: &str) -> Vec<Vec<String>> {
        rows.iter().filter(|row| row[0] == value).map(|row| row[1..].to_vec()).collect()
    }
}

#[test]
fn smo02_ac5_sweeps_flags_replace_the_key() {
    // SMO-02 AC 5: the flag list replaces the key `sweeps` of the run, so the three values of the key are gone
    let out = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "family", "--sweeps", "r1.r=5e3,6e3", "--jobs", "1"]));
    assert_eq!(out.lines().next(), Some("run family: ac, top Rc, 2 points, 1 at once"), "{out}");
    let (header, rows) = BatchProject::table(&out);
    assert!(header[0].ends_with("r1.r"), "{header:?}");
    let mut values: Vec<&str> = rows.iter().map(|row| row[0].as_str()).collect();
    values.dedup();
    // a real cell is written `{:.6e}` (CLI-05 AC 10)
    assert_eq!(values, ["5.000000e3", "6.000000e3"], "{out}");
}

#[test]
fn smo02_a_family_is_the_run_alone() {
    // SMO-02, Sweeps over several axes, independent test: each member of the family is the run at its value
    let family = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "family"]));
    let one = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "family", "--sweeps", "r1.r=2e3"]));
    let alone = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "family_alone", "--param", "r1.r=2e3"]));
    let (_, family) = BatchProject::table(&family);
    let (_, one) = BatchProject::table(&one);
    // a run alone has its records and an empty line between the header and the table
    let alone: Vec<Vec<String>> =
        alone.lines().skip_while(|line| !line.starts_with("freq")).skip(1).map(|line| PiperineProcess::cells(line).into_iter().map(str::to_string).collect()).collect();
    assert!(!alone.is_empty(), "the run alone has rows");
    assert_eq!(BatchProject::member(&family, "2.000000e3"), alone);
    assert_eq!(BatchProject::member(&one, "2.000000e3"), alone);
}

#[test]
fn smo08_ac16_test_fails_a_monte_carlo_with_a_failing_draw() {
    // SMO-08 AC 16: 1 % resistors give `out` a standard deviation of 3.5 mV against a window of 5 mV, so about 16 % of the
    // 64 draws of seed 7 miss it: `test` fails the run and says the yield
    let out = BatchProject::piperine(&["test", "yield"]);
    let text = PiperineProcess::text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}\n{}", PiperineProcess::text(&out.stderr));
    let first = text.lines().next().unwrap_or("");
    assert!(first.starts_with("FAIL yield (") && first.ends_with(" of 64 draws failed)"), "{text}");
    assert!(text.lines().any(|line| line.starts_with("yield: ") && line.ends_with(" of 64 draws)")), "{text}");
    assert!(text.ends_with("1 runs, 0 passed, 1 failed\n"), "{text}");
}

#[test]
fn smo13_ac11_one_line_per_candidate() {
    // SMO-13, Optimization AC 11: one line per candidate, with its values and margins, then the best and why it stopped
    let out = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "size_rc"]));
    assert_eq!(out.lines().next(), Some("run size_rc: transient, top SizeRc, optimize 2 params"), "{out}");
    let candidates: Vec<&str> = out.lines().filter(|line| line.starts_with("candidate ")).collect();
    for (index, line) in candidates.iter().enumerate() {
        assert!(line.starts_with(&format!("candidate {index}: ")), "{line}");
        assert!(line.contains("r = ") && line.contains("c = "), "{line}");
    }
    // the start: r = 2000, c = 2e-10, whose area margin is 1 - (2000 / 2e4 + 2e-10 / 2e-9) = 0.8
    assert!(candidates[0].contains("r = 2000, ") && candidates[0].contains("area_margin = 8.000000e-1") && candidates[0].ends_with(" | feasible"), "{}", candidates[0]);
    assert!(!candidates[0].contains("spare_margin"), "a target that is no objective and no constraint: {}", candidates[0]);
    assert!(out.lines().any(|line| line.starts_with("best: ")), "{out}");
    let stopped = out.lines().last().unwrap_or("");
    assert_eq!(stopped, format!("stopped: converged after {} candidates", candidates.len()), "{out}");
}

#[test]
fn a_failed_candidate_says_the_error_the_run_alone_gives() {
    // from `gain = -1` the search climbs past 0, where the solve has no root
    let alone = BatchProject::piperine(&["run", "stalled_alone"]);
    let error = "the transient analysis failed: E0505: Newton failed to converge after 500 iterations: node Stall.out";
    assert!(PiperineProcess::text(&alone.stderr).lines().any(|line| line == format!("error: {error}")), "{}", PiperineProcess::text(&alone.stderr));
    let out = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "stalled_search"]));
    let line = format!("candidate 8: Stall.gain = 0.15000000000000102 | failed: {error}");
    assert!(out.lines().any(|found| found == line), "{out}");
    // 8 iterations are 18 candidates, the failed ones counted among them
    assert_eq!(out.lines().last(), Some("stopped: max_iterations (8 iterations) after 18 candidates, 5 failed"), "{out}");
    let judged = PiperineProcess::stdout_of(&BatchProject::piperine(&["test", "stalled_search"]));
    assert_eq!(judged.lines().next(), Some("PASS stalled_search (18 candidates, 5 failed)"), "{judged}");
}

#[test]
fn a_search_on_a_flat_plateau_does_not_say_converged() {
    let out = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "flat"]));
    assert_eq!(out.lines().last(), Some("stopped: flat (no feasible candidate changed the objective) after 110 candidates"), "{out}");
}

#[test]
fn a_gradient_search_with_no_slope_at_its_start_says_flat() {
    let out = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "level"]));
    assert_eq!(out.lines().last(), Some("stopped: flat (the objective has no slope at the start) after 1 candidate"), "{out}");
}

#[test]
fn a_batch_nothing_of_which_can_fail_gives_its_table_and_no_yield() {
    let none = "nothing was judged (no require, fatal or constraint in the design)";
    for run in ["blind", "blind_sweep"] {
        let out = BatchProject::piperine(&["test", run]);
        let said = PiperineProcess::text(&out.stdout);
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(said.lines().any(|line| line == format!("FAIL {run} ({none})")), "{said}");
    }
    let out = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "blind"]));
    assert!(out.lines().any(|line| line == format!("yield: none, {none}")) && !out.contains('%'), "{out}");
    assert!(out.lines().any(|line| line.trim_start().starts_with("draw ")), "the table: {out}");
    // a yield search of it has no objective
    let search = BatchProject::piperine(&["run", "blind_search"]);
    assert!(!search.status.success() && PiperineProcess::text(&search.stderr).contains(none), "{search:?}");
}

#[test]
fn a_target_judges_only_when_constraints_names_it() {
    let alone = "nothing was judged (no require, fatal or constraint in the design; a `target` judges only when `constraints` names it)";
    let said = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "margin"]));
    assert!(said.lines().any(|line| line == format!("yield: none, {alone}")), "{said}");
    let held = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "margin_held"]));
    assert!(held.lines().any(|line| line == "yield: 100 % (8 of 8 draws)"), "{held}");
}

#[test]
fn a_batch_whose_checks_stand_at_some_points_alone_is_judged() {
    // `n = 0` builds no check, `n = 1` does: the batch passes by the second, and the first has no yield
    let said = PiperineProcess::stdout_of(&BatchProject::piperine(&["test", "count_sweep"]));
    assert_eq!(said.lines().next(), Some("PASS count_sweep (2 points; 1 of 2 points had nothing to judge)"), "{said}");
    let said = PiperineProcess::stdout_of(&BatchProject::piperine(&["test", "count_mc"]));
    assert_eq!(said.lines().next(), Some("PASS count_mc (8 draws; 1 of 2 points had nothing to judge)"), "{said}");
    assert!(said.lines().any(|line| line.starts_with("yield: none, nothing was judged")), "{said}");
    assert!(said.lines().any(|line| line == "yield: 100 % (8 of 8 draws)"), "{said}");
}

#[test]
fn the_draws_that_reached_no_check_are_told_with_the_yield() {
    // `early` stops before the instant of the check: every draw passes, and says it reached none
    let out = BatchProject::piperine(&["test", "early"]);
    let said = PiperineProcess::text(&out.stdout);
    assert!(said.lines().any(|line| line == "PASS early (8 draws; no check was reached in 8 of them)"), "{said}");
    assert!(said.lines().any(|line| line == "yield: 100 % (8 of 8 draws; no check was reached in 8 of them)"), "{said}");
    let warned = PiperineProcess::text(&out.stderr);
    assert_eq!(warned.matches("warning: run `early`: no check was reached in 8 draws").count(), 1, "{warned}");

    // a yield search fails no candidate for being quiet: each line says its count, and the warning counts them all
    let out = BatchProject::piperine(&["run", "quiet_search"]);
    let said = PiperineProcess::text(&out.stdout);
    let candidates: Vec<&str> = said.lines().filter(|line| line.starts_with("candidate ")).collect();
    assert!(!candidates.is_empty() && candidates.iter().all(|line| line.ends_with("| feasible; no check was reached in 4 of them")), "{said}");
    let best = said.lines().find(|line| line.starts_with("best: "));
    assert!(best.is_some_and(|line| line.ends_with("; no check was reached in 4 of its draws")), "{said}");
    let warned = PiperineProcess::text(&out.stderr);
    assert!(warned.contains(&format!("no check was reached in {} draws", 4 * candidates.len())), "{warned}");
}

#[test]
fn a_share_of_a_value_of_zero_is_refused() {
    let out = BatchProject::piperine(&["run", "gated", "--param", "x=0", "--vary", "x=normal,rel=0.1"]);
    assert!(!out.status.success() && PiperineProcess::text(&out.stderr).contains("which is 0, so every draw would be 0"), "{out:?}");
}

#[test]
fn a_yield_search_that_reaches_a_param_of_zero_goes_on_and_warns_once() {
    // nothing varies at `x = 0` and the yield there is well defined: every draw passes
    let out = BatchProject::piperine(&["run", "floor_search"]);
    let (said, warned) = (PiperineProcess::text(&out.stdout), PiperineProcess::text(&out.stderr));
    assert!(out.status.success() && said.lines().any(|line| line == "best: Floor.x = 0 | yield = 1.000000e0"), "{said}\n{warned}");
    assert_eq!(warned.matches("these did not vary: `Floor.x`").count(), 1, "{warned}");
}

#[test]
fn a_candidate_whose_margin_is_nan_fails_by_name() {
    // Book claim held here: sizing~692ffb30 (the line of a candidate whose margin is no number)
    // `room` is the root of a negative number past `x = 0.5`
    let out = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "reach"]));
    assert!(out.lines().any(|line| line == "candidate 3: Reach.x = 0.55 | failed: the margin of `room` is NaN"), "{out}");
    assert!(out.lines().any(|line| line == "best: Reach.x = 0.5 | reach = 5.000000e-1, room = 0.000000e0"), "{out}");
    assert_eq!(out.lines().last(), Some("stopped: converged after 80 candidates, 38 failed"), "{out}");
    let none = BatchProject::piperine(&["test", "past_reach"]);
    let text = PiperineProcess::text(&none.stdout);
    assert_eq!(none.status.code(), Some(1), "{text}");
    assert_eq!(text.lines().next(), Some("FAIL past_reach (the margin of `room` is NaN)"), "{text}");
}

#[test]
fn the_records_of_a_point_stand_under_its_header() {
    // the divider at r1 = 1 kOhm and 2 kOhm writes a `target` and a `require` at 1 us: at 2 kOhm `out` is 1/3 V, so the
    // check fails and shows; `run` does not fail for it, as a run alone does not
    let out = PiperineProcess::stdout_of(&BatchProject::piperine(&["run", "swept_divider", "--jobs", "1"]));
    let lines: Vec<&str> = out.lines().collect();
    for header in ["point 0 (", "point 1 ("] {
        let at = lines.iter().position(|line| line.starts_with(header) && line.ends_with("):")).unwrap_or_else(|| panic!("no `{header}` in\n{out}"));
        assert!(lines[at + 1].starts_with('@'), "a record under its header:\n{out}");
    }
}

#[test]
fn the_records_of_a_batch_go_to_the_file_named() {
    let (_tmp, dir) = ProjectDirectory::copy_of(&ProjectDirectory::fixture("batches"), "batches");
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_shared(&dir, &["run", "swept_divider", "--records", "points.jsonl"]));
    assert!(!out.lines().any(|line| line.starts_with('@') || line.starts_with("point ")), "no record on the terminal:\n{out}");
    // each of the two points writes its target and its require, a passing check included
    let written = ProjectDirectory::read(&dir.join("points.jsonl"));
    assert_eq!(written.lines().filter(|line| line.contains("vout_window")).count(), 2, "{written}");
    assert_eq!(written.lines().filter(|line| line.contains("vout_margin")).count(), 2, "{written}");
}

#[test]
fn a_sweep_plots_one_curve_for_each_point() {
    // three points of an AC run: three curves in the magnitude panel and three in the phase panel, each named by its value
    let (_tmp, dir) = ProjectDirectory::copy_of(&ProjectDirectory::fixture("batches"), "batches");
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_shared(&dir, &["run", "family", "--plot", "family.svg"]));
    assert_eq!(out.lines().last(), Some("wrote family.svg"), "{out}");
    let svg = ProjectDirectory::read(&dir.join("family.svg"));
    assert_eq!(svg.matches("<path class=\"series\"").count(), 6, "{svg}");
    for value in ["r1.r = 1000)", "r1.r = 2000)", "r1.r = 4000)"] {
        assert!(svg.contains(value), "`{value}` in\n{svg}");
    }
}

#[test]
fn a_batch_that_simulated_nothing_does_not_pass() {
    // `r1.r` has `where r > 0.0`, and every value given it is negative
    for run in ["refused_sweep", "refused_draws", "refused_swept_draws"] {
        let out = BatchProject::piperine(&["test", run]);
        let text = PiperineProcess::text(&out.stdout);
        assert_eq!(out.status.code(), Some(1), "{text}\n{}", PiperineProcess::text(&out.stderr));
        assert_eq!(text.lines().next(), Some(format!("FAIL {run} (nothing was simulated)").as_str()), "{text}");
        assert!(text.contains("E0802"), "each value is reported:\n{text}");
    }
}

#[test]
fn a_candidate_of_a_yield_shows_its_yield_and_whether_a_draw_passes() {
    // `centre` starts 10 mV off with a 10 mV offset, within the 15 mV window for some draws; `off_centre` starts 400 mV off,
    // 40 deviations away, where no draw passes
    let candidates = |run: &str| -> Vec<String> {
        let out = PiperineProcess::text(&BatchProject::piperine(&["run", run]).stdout);
        out.lines().filter(|line| line.starts_with("candidate ")).map(str::to_string).collect()
    };
    let near = candidates("centre");
    assert!(near[0].starts_with("candidate 0: ") && near[0].contains(" | yield = ") && near[0].ends_with(" | feasible"), "{near:?}");
    let far = candidates("off_centre");
    assert!(far[0].contains(" | yield = 0.000000e0 | infeasible"), "{far:?}");
    for line in near.iter().chain(&far) {
        assert_eq!(line.contains("yield = 0.000000e0"), line.ends_with(" | infeasible"), "{line}");
    }
    // one iteration from there finds no design that works, which the run says and `test` does not pass
    let out = BatchProject::piperine(&["test", "off_centre"]);
    assert_eq!(out.status.code(), Some(1), "{}", PiperineProcess::text(&out.stdout));
    assert!(PiperineProcess::text(&out.stderr).contains("`yield` is 0 at the best one"), "{}", PiperineProcess::text(&out.stderr));
}

#[test]
fn smo08_ac16_test_passes_good_draws_and_fails_a_fatal_and_a_draw_that_did_not_run() {
    let test = |run: &str| {
        let out = BatchProject::piperine(&["test", run]);
        (out.status.code(), PiperineProcess::text(&out.stdout).to_string())
    };
    // 1 ohm in 1 kohm moves `out` by 0.25 mV at most, well inside the 5 mV window
    let (code, text) = test("steady");
    assert_eq!((code, text.lines().next()), (Some(0), Some("PASS steady (4 draws)")), "{text}");
    assert!(text.lines().any(|line| line == "yield: 100 % (4 of 4 draws)") && text.ends_with("1 runs, 1 passed, 0 failed\n"), "{text}");
    // every draw calls `fatal`, its `require` passing; then every solve fails
    for (run, why) in [("breaking", "broken"), ("stalling", "point 0 (Brittle.gain = ")] {
        let (code, text) = test(run);
        assert_eq!((code, text.lines().next()), (Some(1), Some(format!("FAIL {run} (4 of 4 draws failed)").as_str())), "{text}");
        assert!(text.contains(why), "{text}");
    }
}

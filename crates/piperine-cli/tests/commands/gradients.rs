//! The gradients on the command line: the table `piperine run` prints after the run and the column `gradient` of `piperine info`.

use std::path::{Path, PathBuf};

use piperine_parity::contract::ToleranceContract;

use super::process::PiperineProcess;

/// A load with a param a contribution reads, one that only selects and one a `where` alone reads, on a source.
const REACH: &str = "module Vdc(p: Electrical) { dc: f64 = 1.0; }\nanalog for Vdc { v(p) +> dc; }\nmodule Load(p: Electrical) {\n    r: f64 = 1k where r > 0.0;\n    mode: f64 = 1.0;\n    rating: f64 = 5.0 where rating > 0.0;\n}\nanalog for Load {\n    if mode > 0.5 { i(p, gnd) +> v(p) / r; } else { i(p, gnd) +> v(p) / 2k; }\n}\nmodule Top() {\n    signal a: Electrical;\n    let source = Vdc(a);\n    let load = Load(a);\n}\n";

/// The gradient project of the end-to-end designs, and the table its runs print.
struct GradientRun;

impl GradientRun {
    /// `tests/e2e/gradients`.
    fn project() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/gradients")
    }

    /// The standard output of `piperine run <args>` in the gradient project.
    fn stdout(args: &[&str]) -> String {
        let args: Vec<&str> = ["run"].iter().chain(args).copied().collect();
        PiperineProcess::stdout_of(&PiperineProcess::piperine_shared(&Self::project(), &args))
    }

    /// The lines under the line `gradients`: the header, then one per entry.
    fn table(stdout: &str) -> Vec<&str> {
        let lines: Vec<&str> = stdout.lines().collect();
        let at = lines.iter().position(|line| *line == "gradients").unwrap_or_else(|| panic!("no gradient table in\n{stdout}"));
        assert_eq!(lines[at - 1], "", "an empty line before the table:\n{stdout}");
        lines[at + 1..].to_vec()
    }

    /// Holds the number `cell` to `expected` under the gradient contract.
    fn holds(cell: &str, expected: f64, line: &str) {
        let found: f64 = cell.parse().unwrap_or_else(|_| panic!("`{cell}` is no number in `{line}`"));
        assert!(ToleranceContract::GRADIENT.holds(expected, found), "{found:e} is not {expected:e} in `{line}`");
    }
}

#[test]
fn info_lists_the_gradient_of_each_param() {
    // GRD-02 AC 4: the last column of `params`: one param has a gradient, two have a reason
    let cache = tempfile::tempdir().expect("tmp");
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join("reach.msl"), REACH).expect("bench");
    let out = PiperineProcess::piperine_cached(dir.path(), cache.path(), &["info", "reach.msl"]);
    let stdout = PiperineProcess::stdout_of(&out);
    let lines: Vec<&str> = stdout.lines().collect();
    let row = |first: &str| PiperineProcess::cells(lines.iter().find(|line| PiperineProcess::cells(line).first() == Some(&first)).unwrap_or_else(|| panic!("no row {first} in\n{stdout}")));
    assert_eq!(row("path").last(), Some(&"gradient"), "{stdout}");
    assert!(row("Top.load.r").ends_with(&["false", "yes"]), "a contribution reads it: {stdout}");
    assert!(row("Top.load.mode").ends_with(&["false", "selects"]), "an `if` alone reads it: {stdout}");
    assert!(row("Top.load.rating").ends_with(&["false", "discrete", "only"]), "its `where` alone reads it: {stdout}");
    assert!(std::fs::read_dir(cache.path()).expect("cache").next().is_none(), "nothing was compiled");
}

#[test]
fn the_gradient_table_follows_the_run() {
    // GRD-12 AC 2 on `gradient_edge`: t* = vth / k = 0.6 ms at vth = 0.6 V and k = 1 kV/s, so dt*/dvth = 1/k = 1e-3 and
    // dt*/dk = -vth/k^2 = -6e-7. The record `edge` holds t*; the record `stamp`, 0.1 ms later, holds 3 t*, three times both.
    let stdout = GradientRun::stdout(&["edge", "--gradients", "comparator.vth", "--gradients", "source.k"]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines[0], "run edge: transient, top GradientEdge", "{stdout}");
    let header = lines.iter().position(|line| line.starts_with("time ")).unwrap_or_else(|| panic!("no result table in\n{stdout}"));
    let columns = PiperineProcess::cells(lines[header]);
    assert_eq!(&columns[..2], ["time", "GradientEdge.rail"], "{stdout}");
    assert_eq!(columns.len(), 4, "one column per param beside the signal: {stdout}");
    assert!(columns[2..].iter().all(|column| column.starts_with("d(GradientEdge.rail)/d(")), "{stdout}");
    let table = GradientRun::table(&stdout);
    assert!(lines.len() - table.len() > header + 11, "the table follows the eleven rows of the run:\n{stdout}");
    assert_eq!(PiperineProcess::cells(table[0]), ["record", "field", "param", "value"], "{stdout}");
    let want = [
        (6e-4, "edge", "t", "GradientEdge.comparator.vth", 1e-3),
        (6e-4, "edge", "t", "GradientEdge.source.k", -6e-7),
        (7e-4, "stamp", "value", "GradientEdge.comparator.vth", 3e-3),
        (7e-4, "stamp", "value", "GradientEdge.source.k", -1.8e-6),
    ];
    assert_eq!(table.len(), 1 + want.len(), "{stdout}");
    for (line, (time, stream, field, param, value)) in table[1..].iter().zip(want) {
        let cells = PiperineProcess::cells(line);
        assert_eq!(cells.len(), 6, "`{line}`");
        GradientRun::holds(cells[0].strip_prefix('@').unwrap_or_else(|| panic!("no time in `{line}`")), time, line);
        assert_eq!(&cells[1..5], ["GradientEdge", stream, field, param], "`{line}`");
        GradientRun::holds(cells[5], value, line);
    }
}

#[test]
fn a_grazing_crossing_prints_its_code_in_place_of_a_value() {
    // GRD-10 AC 1 on `gradient_parabola`: eps = peak - vth = 1e-4 V, so sqrt(eps / a) = 1 us is within `ttol` = 2 us of the
    // peak and the crossing at t0 - 1 us = 49 us has no defined derivative, nor has the carrier it writes, recorded at 90 us
    let stdout = GradientRun::stdout(&["parabola", "--gradients", "vth", "--param", "vth=0.9999", "--param", "ttol=2e-6"]);
    let table = GradientRun::table(&stdout);
    assert_eq!(table.len(), 3, "the header, the field `t` of `edge` and the field `value` of `seen`: {stdout}");
    for (line, (stream, field)) in table[1..].iter().zip([("edge", "t"), ("seen", "value")]) {
        let cells = PiperineProcess::cells(line);
        assert_eq!(&cells[1..5], ["GradientParabola", stream, field, "GradientParabola.vth"], "{stdout}");
        assert_eq!(cells[5], "E0807:", "{stdout}");
        assert!(line.contains("only touches its level at "), "the event is named with its time: {stdout}");
    }
}

#[test]
fn each_point_of_a_sweep_writes_its_own_gradient_table() {
    // GRD-12 AC 2 on a batch: `mid = dc r2 / (r1 + r2)` at dc = 1 V and r1 = 1k, so d(mid)/d(r1) = -dc r2 / (r1 + r2)^2 is
    // -3000/1.6e7 = -1.875e-4 at r2 = 3k and -1000/4e6 = -2.5e-4 at r2 = 1k
    let stdout = GradientRun::stdout(&["divider", "--gradients", "r1.r", "--sweeps", "r2.r=3e3,1e3", "--jobs", "1"]);
    let lines: Vec<&str> = stdout.lines().collect();
    let tables: Vec<usize> = lines.iter().enumerate().filter(|(_, line)| **line == "gradients").map(|(at, _)| at).collect();
    assert_eq!(tables.len(), 2, "one table for each point:\n{stdout}");
    let points: Vec<&str> = lines.iter().copied().filter(|line| line.starts_with("point ")).collect();
    assert_eq!(points.len(), 2, "each table is under the line of its point:\n{stdout}");
    assert!(points[0].starts_with("point 0 (") && points[1].starts_with("point 1 ("), "{stdout}");
    for (at, value) in tables.into_iter().zip([-1.875e-4, -2.5e-4]) {
        let line = lines[at + 2];
        let cells = PiperineProcess::cells(line);
        assert_eq!(&cells[1..5], ["GradientDivider", "ratio", "value", "GradientDivider.r1.r"], "{stdout}");
        GradientRun::holds(cells[5], value, line);
    }
}

#[test]
fn a_run_without_gradients_prints_no_gradient_table() {
    // GRD-11 AC 2: nothing is added to a run that names no param
    let stdout = GradientRun::stdout(&["edge"]);
    assert!(!stdout.lines().any(|line| line == "gradients"), "{stdout}");
    assert!(!stdout.contains("d(GradientEdge.rail)"), "{stdout}");
}

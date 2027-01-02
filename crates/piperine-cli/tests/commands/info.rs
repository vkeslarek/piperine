//! `piperine info`: the real binary elaborates the top of a run and prints its name,
//! then the tables `params`, `ports`, `streams`, `aliases`, `opvars`, `items` and `sites`, building nothing and simulating
//! nothing; a design that does not elaborate gets the diagnostics `piperine check` prints, exit 1.

use std::path::Path;
use super::process::PiperineProcess;

#[test]
fn info_prints_params_ports_and_streams() {
    // Book claims held here: cli~c7fd2d35
    // HII-11 AC 1: in `examples/rc`, the top, then the tables: `r` and `c`
    // of the low-pass are among the params; nothing was compiled
    let cache = tempfile::tempdir().expect("tmp");
    let rc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rc");
    let out = PiperineProcess::piperine_cached(&rc, cache.path(), &["info"]);
    assert_eq!(out.status.code(), Some(0), "stderr:\n{}", PiperineProcess::text(&out.stderr));
    let stdout = PiperineProcess::text(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines[0], "info op: top Step", "{stdout}");
    let at = |title: &str| lines.iter().position(|l| *l == title).unwrap_or_else(|| panic!("no `{title}` table in\n{stdout}"));
    let (params, ports, streams) = (at("params"), at("ports"), at("streams"));
    assert!(params < ports && ports < streams, "{stdout}");
    assert_eq!(PiperineProcess::cells(lines[params + 1]), ["path", "type", "value", "where", "origin", "structural", "gradient"]);
    let row = |path: &str| lines[params + 2..ports].iter().find(|l| PiperineProcess::cells(l).first() == Some(&path)).unwrap_or_else(|| panic!("no param {path} in\n{stdout}"));
    let r1 = PiperineProcess::cells(row("Step.r1.r"));
    assert_eq!(&r1[..3], ["Step.r1.r", "f64", "1.000000e3"], "{stdout}");
    assert!(r1.contains(&"where") || r1.iter().any(|c| *c == ">"), "the `where` text is shown: {r1:?}");
    assert_eq!(&r1[r1.len() - 2..], ["false", "yes"], "not structural, and it has a gradient: {r1:?}");
    assert!(PiperineProcess::cells(row("Step.c1.c")).contains(&"1.000000e-9"), "{stdout}");
    assert_eq!(PiperineProcess::cells(lines[ports + 1]), ["name", "direction", "type"]);
    assert_eq!(PiperineProcess::cells(lines[streams + 1]), ["stream", "fields"]);
    let aliases = at("aliases");
    assert!(streams < aliases, "{stdout}");
    assert_eq!(PiperineProcess::cells(lines[aliases + 1]), ["alias", "target", "bindings", "instances"]);
    let (items, sites) = (at("items"), at("sites"));
    assert!(aliases < items && items < sites, "{stdout}");
    assert_eq!(PiperineProcess::cells(lines[items + 1]), ["item", "kind", "type"]);
    assert_eq!(PiperineProcess::cells(lines[sites + 1]), ["site", "fields"]);
    assert!(PiperineProcess::cells(row("Step.r1.r")).contains(&"placement"), "a param the placement wrote has that origin: {stdout}");
    assert!(std::fs::read_dir(cache.path()).expect("cache").next().is_none(), "nothing was compiled");
}

#[test]
fn info_of_a_broken_design_prints_diagnostics_and_exits_1() {
    // Book claims held here: cli~e4cb970e
    // HII-11 AC 2: a design that does not elaborate: the diagnostics of `check`, exit 1, no table
    let cache = tempfile::tempdir().expect("tmp");
    let broken = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/projects/type_error");
    let out = PiperineProcess::piperine_cached(&broken, cache.path(), &["info"]);
    assert_eq!(out.status.code(), Some(1), "stdout:\n{}", PiperineProcess::text(&out.stdout));
    assert!(PiperineProcess::text(&out.stdout).is_empty(), "no table: {}", PiperineProcess::text(&out.stdout));
    let check = PiperineProcess::piperine_cached(&broken, cache.path(), &["check"]);
    let (shown, checked) = (PiperineProcess::text(&out.stderr), PiperineProcess::text(&check.stderr));
    let code = checked.lines().find(|l| l.trim().starts_with('E') || l.trim().starts_with('P')).unwrap_or_else(|| panic!("no code in\n{checked}")).trim().to_string();
    assert!(shown.contains(&code), "info reports the diagnostic `{code}` that check does:\n{shown}");
}

/// Two devices of a module whose `analog` block binds `id` and whose body binds `conducting`.
const VARIABLES: &str = "module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule G(d: Electrical, s: Electrical) { k: f64 = 2e-3; let conducting = k > 0.0; }\nanalog for G { let id = k * v(d, s) * v(d, s); i(d, s) +> id; }\nmodule Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.5 };\n    let g1 = G(a, gnd);\n    let g2 = G(a, gnd);\n}\n";

/// A source and a load whose modules bind nothing a `print` reads.
const NO_VARIABLES: &str = "module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule G(d: Electrical, s: Electrical) {}\nanalog for G { i(d, s) +> 1.0e-3 * v(d, s); }\nmodule Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd);\n    let g = G(a, gnd);\n}\n";

/// The lines of the `opvars` table of an `info` output: the header, then one per row.
struct VariableTable;

impl VariableTable {
    /// The lines under the heading `opvars`, which must follow the `aliases` table.
    fn of(stdout: &str) -> Vec<Vec<&str>> {
        let lines: Vec<&str> = stdout.lines().collect();
        let at = |title: &str| lines.iter().position(|l| *l == title).unwrap_or_else(|| panic!("no `{title}` table in\n{stdout}"));
        let opvars = at("opvars");
        assert!(at("aliases") < opvars, "{stdout}");
        // the table ends at the blank line before the next one (`items`)
        lines[opvars + 1..].iter().take_while(|line| !line.is_empty()).map(|line| PiperineProcess::cells(line)).collect()
    }
}

#[test]
fn info_prints_the_opvars_table_after_aliases() {
    // HAN-10 AC 3: the heading, the columns `path` and `type`, and a row per variable a `print` reads
    let cache = tempfile::tempdir().expect("tmp");
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join("g.msl"), VARIABLES).expect("bench");
    let out = PiperineProcess::piperine_cached(dir.path(), cache.path(), &["info", "g.msl"]);
    let stdout = PiperineProcess::stdout_of(&out);
    let table = VariableTable::of(&stdout);
    assert_eq!(table[0], ["path", "type"], "{stdout}");
    assert!(table.contains(&vec!["Top.g1.id", "f64"]), "{stdout}");
    assert_eq!(table.len(), 5, "the header and the four variables: {stdout}");
    assert!(std::fs::read_dir(cache.path()).expect("cache").next().is_none(), "nothing was compiled");
}

#[test]
fn info_lists_a_signal_whether_it_has_an_unknown_or_not() {
    // §21: `own` reads itself, so the solver holds an unknown for it, and `held` is its expression; a `print` reads both
    let cache = tempfile::tempdir().expect("tmp");
    let dir = tempfile::tempdir().expect("tmp");
    let source = "module Top() { k: f64 = 1.0; signal held: Tracked; signal own: Tracked; }\nanalog for Top { potential(held) +> 2.0 * k; potential(own) +> 0.5 * potential(own) + k; }\n";
    std::fs::write(dir.path().join("signals.msl"), source).expect("bench");
    let out = PiperineProcess::piperine_cached(dir.path(), cache.path(), &["info", "signals.msl"]);
    let stdout = PiperineProcess::stdout_of(&out);
    assert_eq!(VariableTable::of(&stdout), [["path", "type"], ["Top.held", "f64"], ["Top.own", "f64"]], "{stdout}");
}

#[test]
fn info_prints_an_empty_opvars_table() {
    // HAN-10 AC 5: a design with no `let` and no signal `analog` defines has no operating-point variable: the heading and the
    // header, no row
    let cache = tempfile::tempdir().expect("tmp");
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join("plain.msl"), NO_VARIABLES).expect("bench");
    let out = PiperineProcess::piperine_cached(dir.path(), cache.path(), &["info", "plain.msl"]);
    let stdout = PiperineProcess::stdout_of(&out);
    assert_eq!(VariableTable::of(&stdout), [["path", "type"]], "{stdout}");
}

/// A chain of live defaults (`g = 1 / r`, `g2 = 2 g`, the conductance being `g2`): `fed` takes `r` from the top's `k`,
/// `own` binds `g`, `both` binds nothing.
const LIVE_DEFAULTS: &str = "module R(a: Electrical) {\n    r: f64 = 2.0 where r > 0.0;\n    g: f64 = 1.0 / r where g < 10.0;\n    g2: f64 = 2.0 * g;\n}\nanalog for R { i(a, gnd) +> v(a, gnd) * g2; }\n\nmodule Top() {\n    k: f64 = 4.0;\n    signal x: Electrical;\n    let fed = R(x) { r: k };\n    let own = R(x) { g: 0.25 };\n    let both = R(x);\n}\nanalog for Top { i(x, gnd) +> -1.0; }\n";

/// A struct whose parts follow `r`; `g` weighs `p.b` by ten.
const PARTS_OF_A_DEFAULT: &str = "struct P { a: f64, b: f64 }\nmodule R(a: Electrical) {\n    r: f64 = 2.0;\n    p: P = P { a: r, b: 2.0 * r };\n    g: f64 = p.a + 10.0 * p.b;\n}\nanalog for R { i(a, gnd) +> v(a, gnd) * g; }\nmodule Top() { signal x: Electrical; let u = R(x); }\nanalog for Top { i(x, gnd) +> -1.0; }\n";

#[test]
fn info_of_a_live_default_prints_no_structural_param() {
    // LPD-01 AC 2: no default of the design is fixed at elaboration, so no param it reads is structural
    let cache = tempfile::tempdir().expect("tmp");
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join("chain.msl"), LIVE_DEFAULTS).expect("bench");
    let stdout = PiperineProcess::stdout_of(&PiperineProcess::piperine_cached(dir.path(), cache.path(), &["info", "chain.msl"]));
    let rows: Vec<Vec<&str>> = stdout.lines().map(PiperineProcess::cells).collect();
    let row = |path: &str| rows.iter().find(|cells| cells.first() == Some(&path)).unwrap_or_else(|| panic!("no param {path} in\n{stdout}")).clone();
    assert_eq!(row("Top.k"), ["Top.k", "f64", "4.000000e0", "-", "default", "false", "yes"], "{stdout}");
    assert_eq!(row("Top.fed.r"), ["Top.fed.r", "f64", "4.000000e0", "r", ">", "0.0", "placement", "false", "yes"], "{stdout}");
    assert_eq!(row("Top.fed.g"), ["Top.fed.g", "f64", "2.500000e-1", "g", "<", "10.0", "default", "false", "yes"], "{stdout}");
    assert_eq!(row("Top.both.r"), ["Top.both.r", "f64", "2.000000e0", "r", ">", "0.0", "default", "false", "yes"], "{stdout}");
    assert_eq!(row("Top.both.g"), ["Top.both.g", "f64", "5.000000e-1", "g", "<", "10.0", "default", "false", "yes"], "{stdout}");
}

#[test]
fn run_of_a_live_default_recomputes_it_from_the_param_flag() {
    // LPD-04: `both.r = 4` gives `g = 1/4` and `g2 = 1/2`; 1 A over 0.5 (fed) + 0.5 (own) + 0.5 (both) is 2/3 V
    let cache = tempfile::tempdir().expect("tmp");
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join("chain.msl"), LIVE_DEFAULTS).expect("bench");
    let args = ["run", "chain.msl", "--top", "Top", "--analysis", "op", "--print", "x", "--print", "both.g2", "--param", "both.r=4"];
    let stdout = PiperineProcess::stdout_of(&PiperineProcess::piperine_cached(dir.path(), cache.path(), &args));
    let row = |signal: &str| PiperineProcess::cells(stdout.lines().find(|line| line.starts_with(signal)).unwrap_or_else(|| panic!("no {signal} row in\n{stdout}")));
    assert_eq!(row("Top.x"), ["Top.x", "6.666667e-1"], "{stdout}");
    assert_eq!(row("Top.both.g2"), ["Top.both.g2", "5.000000e-1"], "{stdout}");
    // LPD-04: a part given with the param its default reads is that part alone, in either order: `p.b` follows `r = 5.5`
    std::fs::write(dir.path().join("parts.msl"), PARTS_OF_A_DEFAULT).expect("bench");
    for (first, second) in [("u.r=5.5", "u.p.a=7.0"), ("u.p.a=7.0", "u.r=5.5")] {
        let args = ["run", "parts.msl", "--top", "Top", "--analysis", "op", "--print", "u.g", "--param", first, "--param", second];
        let stdout = PiperineProcess::stdout_of(&PiperineProcess::piperine_cached(dir.path(), cache.path(), &args));
        assert!(stdout.contains("1.170000e2"), "{first} then {second}: {stdout}");
    }
}

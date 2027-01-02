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

#[test]
fn a_long_where_does_not_widen_the_table_of_params() {
    // a `where` of hundreds of characters is written whole and moves the rest of its own line alone
    let cache = tempfile::tempdir().expect("tmp");
    let dir = tempfile::tempdir().expect("tmp");
    let long = vec!["k > 0.0"; 40].join(" && ");
    let source = format!("module Top() {{ k: f64 = 1.0 where {long}; g: f64 = 2.0; }}\n");
    std::fs::write(dir.path().join("long.msl"), source).expect("bench");
    let out = PiperineProcess::piperine_cached(dir.path(), cache.path(), &["info", "long.msl"]);
    let stdout = PiperineProcess::stdout_of(&out);
    let line = |path: &str| stdout.lines().find(|line| line.starts_with(path)).unwrap_or_else(|| panic!("no {path} in\n{stdout}"));
    assert!(line("Top.k").contains(&long), "{stdout}");
    assert!(line("Top.g").len() < 120 && line("path").len() < 120, "{stdout}");
}

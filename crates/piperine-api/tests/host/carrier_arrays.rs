//! Arrays of carriers read by a host: `Top.mem[2]` reads one element of an array net as a scalar
//! cell, `Top.mem` every element as one array cell, `Top.bl[2]` one node of an array of nodes, an element no model committed
//! is the array's initial value, and a name that is no element of the array is `E0801`. The design is MSL written by the
//! test; an expected value is the one the model commits, cited at each assertion.
#![cfg(unix)]

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{TableCell, CompositeCell, Failure, RequestOverrides, ApiProject, Session, Table};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The slot `n` of `mem` takes `100 + n` at edge `n` (four edges), the others keep the initial value 9.
const DESIGN: &str = "pub module Osc(out clk: Bit = false) { f: f64 = 200M where f > 0.0; }\n\
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }\n\
module Memory(in clk: Bit) {\n    signal n: Bit<u8> = 0;\n    signal mem: [Bit<u8>; 6] = [9; 6];\n}\n\
digital for Memory { on clk.rise() { n <- n + 1; if n < 4 { mem[n] <- 100 + n; } } }\n\
module Ladder() { signal bl: [Electrical; 3]; }\n\
analog for Ladder { v(bl[0], gnd) +> 3.0; for k in 0..2 { i(bl[k], bl[k + 1]) +> v(bl[k], bl[k + 1]) / 1000.0; } i(bl[2], gnd) +> v(bl[2], gnd) / 1000.0; }\n\
module Bank(in lanes: [Bit; 4], out cells: [Bit<u8>; 2] = [0; 2]) { }\n\
module Wide() { n: u32 = 4; signal lanes: [Bit; n] = [false; n]; }\n\
module Gap() { signal none: [Bit<u8>; 0]; signal bl: [Electrical; 0]; }\n\
module Hoist() -> f64 { signal e: [Bit<u8>; 0]; 1.0 }\n\
module Bench() { signal clk: Bit; let osc = Osc(clk) { f: 1G }; let memory = Memory(clk); let ladder = Ladder(); let wide = Wide(); let gap = Gap(); let p = Hoist(); }\n";

/// The last row of the transient of `DESIGN` over the probes `print`.
struct Run;

impl Run {
    /// The table of the transient, 20 ns long, over `print`; an entry that names nothing is the failure.
    fn table(print: &[&str]) -> Result<Table, Failure> {
        Run::session(print)?.run(Rc::new(RefCell::new(Ignore)))
    }

    /// The session of the transient, 20 ns long, over `print`, opened and not run.
    fn session(print: &[&str]) -> Result<Session, Failure> {
        Run::session_of("Bench", print)
    }

    /// [`session`](Self::session) with `top` as the top module.
    fn session_of(top: &str, print: &[&str]) -> Result<Session, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("arrays.msl");
        std::fs::write(&file, DESIGN).expect("write the model");
        let project = ApiProject::file(&file)?;
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            top: Some(top.into()),
            stop: Some(2e-8),
            print_step: Some(5e-9),
            max_step: Some(1e-9),
            print: print.iter().map(|p| p.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides)?;
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// The last row of `table`.
    fn last(table: &Table) -> &Vec<TableCell> {
        table.rows.last().expect("a row")
    }
}

#[test]
fn array_probes_read_an_element_and_the_whole_array() {
    // CV-28 AC 1, AC 2: after the four edges `mem` is `[100, 101, 102, 103, 9, 9]`: `Bench.memory.mem[2]` is the scalar 102,
    // `Bench.memory.mem[5]` an element no edge committed (the initial 9), `Bench.memory.mem` the whole array; the node
    // `Bench.ladder.bl[2]` is one node of the node array
    let table = Run::table(&["Bench.memory.mem[2]", "Bench.memory.mem[5]", "Bench.memory.mem", "Bench.ladder.bl[2]"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[1..], ["Bench.memory.mem[2]", "Bench.memory.mem[5]", "Bench.memory.mem", "Bench.ladder.bl[2]"].map(String::from), "one column per entry");
    let row = Run::last(&table);
    assert_eq!(row[1], TableCell::Integer(102), "element 2 holds what edge 2 wrote");
    assert_eq!(row[2], TableCell::Integer(9), "an element no model commits reads the initial value");
    let TableCell::Composite(whole) = &row[3] else { panic!("the whole array is one composite cell: {:?}", row[3]) };
    let leaves: Vec<TableCell> = (0..6).map(|k| whole.leaf(&format!("[{k}]")).unwrap_or_else(|| panic!("element {k}"))).collect();
    assert_eq!(leaves, [100, 101, 102, 103, 9, 9].map(TableCell::Integer), "every element, in order");
    // the ladder is a chain of 1 kOhm resistors from 3 V: node 2 sits at 1 V (a divider of the end shunt)
    match row[4] {
        TableCell::Real(volts) => assert!((volts - 1.0).abs() < 1e-9, "`bl[2]` is 3 V * 1 kOhm / 3 kOhm = 1 V: {volts} V"),
        ref other => panic!("a node is a real: {other:?}"),
    }
}

#[test]
fn a_name_that_is_no_element_of_the_array_is_e0801() {
    // §5.1.8, the host's naming: `mem[6]` is past the end of six elements, so no net, node or param has that path
    match Run::table(&["Bench.memory.mem[6]"]) {
        Err(Failure::Host { code, message }) => {
            assert_eq!(code, "E0801", "{message}");
            assert!(message.contains("mem[6]"), "the entry is named: {message}");
        }
        other => panic!("an element past the end is refused: {other:?}"),
    }
}

#[test]
fn a_node_array_prints_one_column_per_node() {
    // CV-28 AC 3: the name of an array of nodes is one column per node, `bl[0]` to `bl[2]`, each the node's potential
    let table = Run::table(&["Bench.ladder.bl"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[1..], ["Bench.ladder.bl[0]", "Bench.ladder.bl[1]", "Bench.ladder.bl[2]"].map(String::from));
    let row = Run::last(&table);
    assert!(matches!(row[1], TableCell::Real(volts) if (volts - 3.0).abs() < 1e-9), "bl[0] is held at 3 V: {:?}", row[1]);
}

#[test]
fn a_set_of_a_param_an_array_length_reads_is_e0803() {
    // CV-36 AC 1 (§8.1.2, §23.1 rule 7): `Wide.n` is the length of `lanes`, so it is structural and a host `set` of it is
    // refused naming it, at any time; a param no length reads (`Osc.f`) is accepted
    let mut session = Run::session(&[]).unwrap_or_else(|f| panic!("{f}"));
    match session.set_at("wide.n", 8.0, 5e-9) {
        Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("wide.n"), "{message}"),
        other => panic!("E0803, found {other:?}"),
    }
    session.set_at("osc.f", 2e9, 5e-9).expect("a param no array length reads is not structural");
}

#[test]
fn the_metadata_lists_the_length_of_an_array_port() {
    // CV-28: a discrete port that is an array of carriers is listed with its length in the type, not as one element
    let session = Run::session_of("Bank", &[]).unwrap_or_else(|f| panic!("{f}"));
    let ports: Vec<(String, &str, String)> = session.metadata().ports.into_iter().map(|p| (p.name, p.direction, p.value_type)).collect();
    assert_eq!(ports, [("lanes".to_string(), "in", "[bool; 4]".to_string()), ("cells".to_string(), "out", "[u8; 2]".to_string())]);
}

#[test]
fn a_declared_empty_array_prints_as_the_empty_array() {
    // CV-28 AC 1 (§1.2.3: a length of 0 is legal): `Top.gap.none` of `[Bit<u8>; 0]` has no element, so it prints `[]` at
    // every row, and so does an array of no node; a name the design does not declare stays `E0801`
    let table = Run::table(&["Bench.gap.none", "Bench.gap.bl"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[1..], ["Bench.gap.none", "Bench.gap.bl"].map(String::from), "one column per entry");
    assert!(table.rows.len() > 1, "the run has rows");
    for row in &table.rows {
        for cell in &row[1..] {
            let TableCell::Composite(array) = cell else { panic!("an empty array is a composite cell: {cell:?}") };
            assert_eq!(**array, CompositeCell::Array(Vec::new()), "no element");
        }
    }
    match Run::table(&["Bench.gap.other"]) {
        Err(Failure::Host { code, .. }) => assert_eq!(code, "E0801"),
        other => panic!("a name nothing declares is refused: {other:?}"),
    }
}

#[test]
fn an_empty_array_of_a_hoisted_module_prints_under_the_placement() {
    // CV-28 AC 1 (finding 20): `Hoist` has a result, so its placement `p` joins the body of `Bench` under the prefix
    // `p.`; its empty array `e` is `Bench.p.e` and prints `[]` at every row
    let table = Run::table(&["Bench.p.e"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[1..], ["Bench.p.e"].map(String::from), "one column for the entry");
    for row in &table.rows {
        let TableCell::Composite(array) = &row[1] else { panic!("an empty array is a composite cell: {:?}", row[1]) };
        assert_eq!(**array, CompositeCell::Array(Vec::new()), "no element");
    }
}

/// A design whose `analog` block reads elements of an array of carriers: the elaborator's mirror of each is internal.
const MIRRORED: &str = "module Top() {\n    signal x: [Bit; 2] = [true, false];\n    signal a: Electrical;\n}\nanalog for Top { v(a) +> if x[0] && !x[1] { 2.0 } else { 0.0 }; }\n";

/// The operating point of `MIRRORED` over the default probes.
struct Mirrored;

impl Mirrored {
    /// The session of the operating point of `MIRRORED`, opened and not run.
    fn session() -> Session {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("mirror.msl");
        std::fs::write(&file, MIRRORED).expect("write the model");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }
}

#[test]
fn an_analog_read_of_an_element_lists_no_internal_net() {
    // §3.3.6, §21: the `analog` block reads `x[0]` and `x[1]` (2 V when `x` is `[true, false]`); the mirror the elaborator
    // makes for each is no name of the source, so the default probes, the op table and the metadata list only `Top.x` and
    // `Top.a`, and a host write cannot name it
    let mut session = Mirrored::session();
    let probes: Vec<String> = session.probes().iter().map(|probe| probe.label()).collect();
    assert_eq!(probes, ["Top.x", "Top.a"]);
    assert!(session.metadata().ports.is_empty(), "the top has no port");
    let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
    let signals: Vec<&TableCell> = table.rows.iter().map(|row| &row[0]).collect();
    assert_eq!(signals, [&TableCell::Text("Top.x".into()), &TableCell::Text("Top.a".into())], "the op table lists the source's names only");
    assert!(matches!(table.rows[1][1], TableCell::Real(v) if (v - 2.0).abs() < 1e-9), "{:?}", table.rows[1]);
}

#[test]
fn an_internal_net_is_no_name_a_probe_can_print() {
    // §21, part VIII: the mirror of `x[0]` the elaborator makes for the `analog` block is no name of the source, so a print
    // entry naming it (`x$analog[0]`, in full or relative to the top) names nothing: `E0801`, as for any other name
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("mirror.msl");
    std::fs::write(&file, MIRRORED).expect("write the model");
    let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
    for entry in ["x$analog[0]", "Top.x$analog[0]"] {
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec![entry.to_string()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        match Session::open(&project, &spec, &CompileCache::shared().settings()) {
            Err(Failure::Host { code: "E0801", message }) => assert_eq!(message, format!("`{entry}` names nothing in the design: no node, net, param, operating-point variable or `i(<instance>)` of that path")),
            other => panic!("{entry}: E0801 expected, found {:?}", other.map(|_| "a session")),
        }
    }
}

/// A design with generated arrays: `q` lacks the iterations 1 and 3, `g` is nested and whole, `n` is an array of nodes that lacks
/// iteration 1; `at` is 1 from the first edge on.
const GAPPED: &str = "module Load(a: Electrical) { }\nanalog for Load { i(a, gnd) +> v(a, gnd) / 1000.0 - 1m; }\n\
module Top() {\n    signal clk: Bit;\n    let osc = Osc(clk) { f: 1G };\n    signal at: Bit<u8> = 0;\n\
    for k in 0..4 { if k % 2 == 0 { signal q: Bit<u8> = (k as u8) + 10; } }\n\
    for i in 0..2 { for j in 0..2 { signal g: Bit<u8> = (i * 2 + j) as u8; } }\n\
    for k in 0..3 { if k != 1 { signal n: Electrical; let load = Load(n); } }\n}\n\
digital for Top { on clk.rise() { at <- 1; } }\n";

impl Run {
    /// The table of the transient, 20 ns long, of the `Top` of `source` over `print`.
    fn table_of_source(source: &str, print: &[&str]) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("gapped.msl");
        std::fs::write(&file, format!("pub module Osc(out clk: Bit = false) {{ f: f64 = 200M where f > 0.0; }}\ndigital for Osc {{ on clk.changed() {{ clk <- !clk after 0.5 / f; }} }}\n{source}")).expect("write the model");
        let project = ApiProject::file(&file)?;
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            top: Some("Top".into()),
            stop: Some(2e-8),
            print_step: Some(5e-9),
            max_step: Some(1e-9),
            print: print.iter().map(|p| p.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides)?;
        Session::open(&project, &spec, &CompileCache::shared().settings())?.run(Rc::new(RefCell::new(Ignore)))
    }
}

#[test]
fn a_generated_array_with_a_gap_is_named_by_its_iterations() {
    // GEN-01 (§8.2.7, §21 rule 2): `Top.q[2]` is the element of iteration 2 (its initial value 12), whatever place it is stored
    // at; the name of the array lists the elements there are, and so does that of an array of nodes (1 mA in 1 kOhm: 1 V)
    let table = Run::table_of_source(GAPPED, &["Top.q[2]", "Top.q", "Top.n", "Top.g[1][0]", "Top.g"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[1..], ["Top.q[2]", "Top.q[0]", "Top.q[2]", "Top.n[0]", "Top.n[2]", "Top.g[1][0]", "Top.g"].map(String::from));
    let row = Run::last(&table);
    assert_eq!(row[1..4], [12, 10, 12].map(TableCell::Integer));
    assert!(matches!(row[5], TableCell::Real(volts) if (volts - 1.0).abs() < 1e-9), "n[2] is 1 mA * 1 kOhm: {:?}", row[5]);
    assert_eq!(row[6], TableCell::Integer(2), "g[1][0] is 1 * 2 + 0");
    let TableCell::Composite(whole) = &row[7] else { panic!("the whole array is one composite cell: {:?}", row[7]) };
    assert_eq!(whole.leaf("[1][1]"), Some(TableCell::Integer(3)), "a nested array prints nested");
}

#[test]
fn an_absent_element_of_a_generated_array_is_no_name() {
    // §21 rule 2: a gap has no name; the refusal names the elements there are
    for (entry, elements) in [("Top.q[1]", "[0], [2]"), ("Top.q[4]", "[0], [2]"), ("Top.n[1]", "[0], [2]")] {
        match Run::table_of_source(GAPPED, &[entry]) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(entry) && message.contains(elements), "{message}"),
            other => panic!("{entry} is refused: {other:?}"),
        }
    }
}

#[test]
fn an_index_of_the_run_that_meets_a_gap_ends_the_run() {
    // GEN-01 AC 3 (§8.2.7): `z = q[at]` is 10 while `at` is 0; the first edge makes it 1, the iteration with no element: E0105
    let reading = GAPPED.replace("signal at: Bit<u8> = 0;", "signal at: Bit<u8> = 0;\n    signal z: Bit<u8>;\n    z = q[at];");
    match Run::table_of_source(&reading, &["Top.z"]) {
        Err(Failure::Host { code: "E0105", message }) => assert!(message.contains("the generated array `q` has no element at that index"), "{message}"),
        other => panic!("the run fails: {other:?}"),
    }
}

#[test]
fn an_index_of_the_run_past_an_inner_level_ends_the_run() {
    // §1 rule 11: `g[0][at + 1]` of a 2 x 2 array is 1 while `at` is 0; with `at` 1 it is past the inner level and ends the run
    // (E0105): it is not `g[1][0]`, the element stored next
    let reading = GAPPED.replace("signal at: Bit<u8> = 0;", "signal at: Bit<u8> = 0;\n    signal z: Bit<u8>;\n    z = g[0][at + 1];");
    match Run::table_of_source(&reading, &["Top.z"]) {
        Err(Failure::Host { code: "E0105", message }) => assert!(message.contains("the index is out of range for a level of 2 elements"), "{message}"),
        other => panic!("the run fails: {other:?}"),
    }
}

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

/// A counter `s` of the rising edges of a 2 ns clock (1, 3 and 5 ns) and arrays its reaction commits elements of, beside a net
/// of one carrier that takes the same values (`twin` and `ar[1]`). The reads of a reaction are of before the edge, so at the
/// edge `n` (from 0) it reads `s` = `n`.
const EDGES: &str = "#[derive(Repr, PartialEq)]\nstruct Pair { a: u8, b: bool }\n\
module Clk(out clk: Bit = false) { }\n\
digital for Clk { on clk.changed() { clk <- !clk after 1n; } }\n\
module Counting(in clk: Bit) {\n    signal s: Bit<u8> = 0;\n    signal ar: [Bit<u8>; 2] = [0; 2];\n    signal twin: Bit<u8> = 0;\n\
    signal pairs: [Bit<Pair>; 2] = [Pair { a: 1, b: false }; 2];\n    signal maybe: [Bit<Option<u8>>; 2] = [None; 2];\n    signal reals: [Bit<f64>; 2] = [0.5; 2];\n}\n\
digital for Counting {\n    on clk.rise() {\n        s <- s + 1;\n        ar[0] <- ar[0] + 1;\n        ar[(s % 2) as usize] <- 100 + s;\n        if s % 2 == 1 { twin <- 100 + s; }\n\
        pairs[1] <- Pair { a: 7 + s, b: true };\n        maybe[0] <- Some(s);\n        reals[1] <- 1.5 * (s as f64 + 1.0);\n    }\n}\n\
module Rail(a: Electrical) { }\n\
analog for Rail { i(a, gnd) +> v(a) - 1.0; }\n\
module Digital() { signal clk: Bit; let c = Clk(clk); let m = Counting(clk); }\n\
module Mixed() { signal e: Electrical; let r = Rail(e); signal clk: Bit; let c = Clk(clk); let m = Counting(clk); }\n";

/// A transient of `EDGES` on a print grid.
struct EdgeRun;

impl EdgeRun {
    /// The rows of the 6 ns transient of `top` every `print_step` over `print`, without the time.
    fn rows(top: &str, max_step: Option<f64>, print_step: f64, print: &[&str]) -> Vec<Vec<TableCell>> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("edges.msl");
        std::fs::write(&file, EDGES).expect("write the model");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            top: Some(top.into()),
            stop: Some(6e-9),
            print_step: Some(print_step),
            max_step,
            print: print.iter().map(|p| p.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
        table.rows.into_iter().map(|row| row[1..].to_vec()).collect()
    }

    /// The column `at` of `rows`.
    fn column(rows: &[Vec<TableCell>], at: usize) -> Vec<TableCell> {
        rows.iter().map(|row| row[at].clone()).collect()
    }

    /// The leaf `leaf` of the composite cells of the column `at` of `rows`.
    fn leaves(rows: &[Vec<TableCell>], at: usize, leaf: &str) -> Vec<TableCell> {
        rows.iter()
            .map(|row| match &row[at] {
                TableCell::Composite(whole) => whole.leaf(leaf).unwrap_or(TableCell::Absent),
                other => panic!("a composite cell: {other:?}"),
            })
            .collect()
    }
}

#[test]
fn a_row_shows_an_element_as_the_last_instant_before_it_left_it() {
    // LR-05 AC 4 for an array of carriers, in a design with no analog unknown (one step from 0 to the stop). At 1 ns `s` is 0:
    // `ar[0]` takes 0 + 1 and then 100 + 0, the last commit wins; at 3 ns `s` is 1: `ar[0]` = 101, `ar[1]` = 101; at 5 ns
    // `s` is 2: `ar[0]` = 102. Rows each 0.5 ns: two before the edge at 1 ns, four from it, four from 3 ns, three from 5 ns
    let rows = EdgeRun::rows("Digital", None, 5e-10, &["m.ar[0]", "m.ar[1]", "m.ar", "m.twin"]);
    let first = [0, 0, 100, 100, 100, 100, 101, 101, 101, 101, 102, 102, 102].map(TableCell::Integer);
    let second = [0, 0, 0, 0, 0, 0, 101, 101, 101, 101, 101, 101, 101].map(TableCell::Integer);
    assert_eq!(EdgeRun::column(&rows, 0), first);
    assert_eq!(EdgeRun::column(&rows, 1), second);
    assert_eq!(EdgeRun::leaves(&rows, 2, "[0]"), first, "the whole array shows the same");
    assert_eq!(EdgeRun::leaves(&rows, 2, "[1]"), second, "the whole array shows the same");
    assert_eq!(EdgeRun::column(&rows, 3), second, "the net of one carrier that takes the values of `ar[1]`");
}

#[test]
fn a_row_between_two_analog_steps_shows_an_element_of_before_the_next_edge() {
    // LR-05 AC 4 with an analog unknown and steps of up to 5 ns: the row at 2.5 ns is after the edge at 1 ns only
    // (`ar` = [100, 0]), the row at 5 ns is after the three edges ([102, 101])
    let rows = EdgeRun::rows("Mixed", Some(5e-9), 2.5e-9, &["m.ar[0]", "m.ar[1]", "m.ar", "m.twin"]);
    assert_eq!(EdgeRun::column(&rows, 0), [0, 100, 102].map(TableCell::Integer));
    assert_eq!(EdgeRun::column(&rows, 1), [0, 0, 101].map(TableCell::Integer));
    assert_eq!(EdgeRun::leaves(&rows, 2, "[0]"), [0, 100, 102].map(TableCell::Integer));
    assert_eq!(EdgeRun::leaves(&rows, 2, "[1]"), [0, 0, 101].map(TableCell::Integer));
    assert_eq!(EdgeRun::column(&rows, 3), [0, 0, 101].map(TableCell::Integer));
}

#[test]
fn a_row_shows_an_element_that_is_a_struct_an_option_or_a_real_as_it_was() {
    // LR-05 AC 4 for elements that are composite values: rows each 1 ns, the edges at 1, 3 and 5 ns read `s` = 0, 1, 2.
    // `pairs[1].a` is 1 and then 7 + s, `maybe[0]` is `None` and then `Some(s)` (its `value` absent while `None`),
    // `reals[1]` is 0.5 and then 1.5 (s + 1); the elements no edge commits keep their initial value
    let rows = EdgeRun::rows("Digital", None, 1e-9, &["m.pairs[1].a", "m.pairs", "m.maybe[0].value", "m.maybe", "m.reals[1]", "m.reals"]);
    let field = [1, 7, 7, 8, 8, 9, 9].map(TableCell::Integer);
    assert_eq!(EdgeRun::column(&rows, 0), field);
    assert_eq!(EdgeRun::leaves(&rows, 1, "[1].a"), field);
    assert_eq!(EdgeRun::leaves(&rows, 1, "[1].b"), [false, true, true, true, true, true, true].map(TableCell::Bool));
    assert!(EdgeRun::leaves(&rows, 1, "[0].a").iter().all(|cell| *cell == TableCell::Integer(1)), "{rows:?}");
    let mut payload = vec![TableCell::Absent];
    payload.extend([0, 0, 1, 1, 2, 2].map(TableCell::Integer));
    assert_eq!(EdgeRun::column(&rows, 2), payload);
    assert_eq!(EdgeRun::leaves(&rows, 3, "[0].value"), payload);
    assert!(EdgeRun::leaves(&rows, 3, "[1].some").iter().all(|cell| *cell == TableCell::Bool(false)), "{rows:?}");
    let real = [0.5, 1.5, 1.5, 3.0, 3.0, 4.5, 4.5].map(TableCell::Real);
    assert_eq!(EdgeRun::column(&rows, 4), real);
    assert_eq!(EdgeRun::leaves(&rows, 5, "[1]"), real);
    assert!(EdgeRun::leaves(&rows, 5, "[0]").iter().all(|cell| *cell == TableCell::Real(0.5)), "{rows:?}");
}

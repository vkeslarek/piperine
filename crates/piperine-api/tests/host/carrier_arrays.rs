//! Arrays of carriers read by a host: `Top.mem[2]` reads one element of an array net as a scalar
//! cell, `Top.mem` every element as one array cell, `Top.bl[2]` one node of an array of nodes, an element no model committed
//! is the array's initial value, and a name that is no element of the array is `E0801`. The design is MSL written by the
//! test; an expected value is the one the model commits, cited at each assertion.
#![cfg(unix)]

use piperine_api::{TableCell, CompositeCell, Failure, RequestOverrides, Project, Session, Table, At, HostValue};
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

/// Arrays written whole and by rows: edge `n` of the first two commits row `n` of `grid`, each edge the whole of `copy`; `row`
/// and `late` are defined by a row and by a whole array.
const WHOLE_ARRAYS: &str = "pub module Osc(out clk: Bit = false) { f: f64 = 200M where f > 0.0; }\n\
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }\n\
module Cells(in clk: Bit) {\n    signal n: Bit<u8> = 0;\n    signal grid: [[Bit<u8>; 2]; 2] = [[1, 2], [3, 4]];\n    signal still: [[Bit<u8>; 2]; 2] = [[1, 2], [3, 4]];\n\
    signal row: [Bit<u8>; 2]; row = grid[1];\n    signal late: [Bit<u8>; 2] = [0; 2]; late = row after 2n;\n    signal copy: [[Bit<u8>; 2]; 2] = [[0; 2]; 2];\n\
    signal copied: [Bit<u8>; 4]; copied = [copy[0][0], copy[0][1], copy[1][0], copy[1][1]];\n    signal started: [Bit<u8>; 4]; started = [still[0][0], still[0][1], still[1][0], still[1][1]];\n}\n\
digital for Cells { on clk.rise() { n <- n + 1; if n < 2 { grid[n] <- [10 + n, 20 + n]; } copy <- grid; } }\n\
module Bench() { signal clk: Bit; let osc = Osc(clk) { f: 1G }; let cells = Cells(clk); }\n";

/// The last row of the transient of `DESIGN` over the probes `print`.
struct Run;

impl Run {
    /// The table of the transient, 20 ns long, over `print`; an entry that names nothing is the failure.
    fn table(print: &[&str]) -> Result<Table, Failure> {
        Run::session(print)?.run(&mut Ignore)
    }

    /// The session of the transient, 20 ns long, over `print`, opened and not run.
    fn session(print: &[&str]) -> Result<Session, Failure> {
        Run::session_of("Bench", print)
    }

    /// The elements of the array cell `cell`, `count` of them, in order.
    fn elements(cell: &TableCell, count: usize) -> Vec<TableCell> {
        let TableCell::Composite(whole) = cell else { panic!("a whole array is one composite cell: {cell:?}") };
        (0..count).map(|k| whole.leaf(&format!("[{k}]")).unwrap_or_else(|| panic!("element {k}"))).collect()
    }

    /// [`session`](Self::session) with `top` as the top module.
    fn session_of(top: &str, print: &[&str]) -> Result<Session, Failure> {
        Run::session_over(DESIGN, top, print)
    }

    /// [`session_of`](Self::session_of) over the text `design`.
    fn session_over(design: &str, top: &str, print: &[&str]) -> Result<Session, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("arrays.msl");
        std::fs::write(&file, design).expect("write the model");
        let project = Project::file(&file)?;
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
fn own01_ac5_a_whole_array_and_a_row_are_written_element_by_element() {
    // §5.1.8, §8.2.10: the edges at 0.5 ns and 1.5 ns commit the rows `[10, 20]` and `[11, 21]` of `grid` at a run-time row, the
    // edge at 2.5 ns copies the whole of it, `row` is defined by its row 1, `late` by `row` 2 ns later; `still` keeps its nested
    // initial value, row by row
    let probes = ["Bench.cells.row", "Bench.cells.late", "Bench.cells.copied", "Bench.cells.started"];
    let session = Run::session_over(WHOLE_ARRAYS, "Bench", &probes).and_then(|mut session| session.run(&mut Ignore));
    let table = session.unwrap_or_else(|f| panic!("{f}"));
    let row = Run::last(&table);
    assert_eq!(Run::elements(&row[1], 2), [11, 21].map(TableCell::Integer));
    assert_eq!(Run::elements(&row[2], 2), [11, 21].map(TableCell::Integer));
    assert_eq!(Run::elements(&row[3], 4), [10, 20, 11, 21].map(TableCell::Integer));
    assert_eq!(Run::elements(&row[4], 4), [1, 2, 3, 4].map(TableCell::Integer));
}

/// Definitions that loop and call a closure: `n` counts four edges and stops.
const LOOPED: &str = "pub module Osc(out clk: Bit = false) { f: f64 = 200M where f > 0.0; }\n\
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }\n\
module Loops(in clk: Bit) {\n    signal n: Bit<u8> = 0;\n    signal xs: [Bit<u8>; 3] = [1, 2, 3];\n\
    signal sum: Bit<u8>; sum = { let t: u8 = 0; for x in xs { t = t + x; } t + n };\n\
    signal late: Bit<u8> = 0; late = { let t = n; while t < 20 { t = t + 3; } t } after 1n;\n\
    signal applied: Bit<u8>; applied = { let f = |x: u8| x + n; f(1) + f(2) };\n}\n\
digital for Loops { on clk.rise() { if n < 4 { n <- n + 1; } } }\n\
module Bench() { signal clk: Bit; let osc = Osc(clk) { f: 1G }; let loops = Loops(clk); }\n";

#[test]
fn a_definition_runs_a_loop_and_a_closure() {
    // §8.2.19: at `n = 0` the sum of `xs` is 6, the first of 0, 3, 6, .. that is 20 or more would be 21 and comes 1 ns later (the
    // start is the 0 written), and `(1 + 0) + (2 + 0)` is 3; at `n = 4` they are 6 + 4, 22 (4, 7, .., 22) and (1 + 4) + (2 + 4)
    let session = Run::session_over(LOOPED, "Bench", &["Bench.loops.sum", "Bench.loops.late", "Bench.loops.applied"]).and_then(|mut session| session.run(&mut Ignore));
    let table = session.unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows[0][1..], [6, 0, 3].map(TableCell::Integer), "at the start");
    assert_eq!(Run::last(&table)[1..], [10, 22, 11].map(TableCell::Integer), "after four edges");
}

/// An array of `2^32` slots beside one of 4.
const HUGE: &str = "module Bench() { signal huge: [Bit<u8>; 1 << 32] = [7; 1 << 32]; signal four: [Bit<u8>; 4] = [1; 4]; }\n";

#[test]
fn the_default_table_leaves_out_an_array_too_long_to_print_and_says_so() {
    // §5.1.8: nothing proportional to the declared length. The run names no probe: `four` is a column, `huge` is not, and the
    // warning names it; its element is still read by name
    let mut session = Run::session_over(HUGE, "Bench", &[]).unwrap_or_else(|f| panic!("{f}"));
    let warnings = session.warnings().to_vec();
    assert_eq!(warnings, ["warning: the default table leaves out `Bench.huge`, an array of 4294967296 elements (more than 1024): name it, or an element of it, with `print`".to_string()]);
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[1..], ["Bench.four".to_string()]);
    let named = Run::session_over(HUGE, "Bench", &["Bench.huge[1000000]"]).and_then(|mut session| session.run(&mut Ignore)).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Run::last(&named)[1], TableCell::Integer(7), "one element of the array is read, and no other");
    let named = Run::session_over(HUGE, "Bench", &["Bench.huge[1000000]"]).and_then(|mut session| session.run(&mut Ignore)).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(named.rows[0][1], TableCell::Integer(7));
}

/// An array of three nets that sum their drives, driven whole by `Fixed`, at one element by `One` and by the host's module, at a
/// run-time element by `Writer` (2 ns); `Reader` reads a run-time element and its own `others`.
const RESOLVED_ARRAYS: &str = "nature Total; impl Discrete<f64> for Total {}\n\
impl Resolve<f64> for Total { fn resolve<const N: usize>(d: [f64; N]) -> f64 { d.iter().sum() } }\n\
module Fixed(bus: [Total; 3]) { bus = [1.0, 2.0, 3.0]; }\n\
module One(a: Total) { a = 10.0; }\n\
module Writer(bus: [Total; 3] = [0.0, 0.0, 0.5]) { signal n: Bit<u8> = 0; }\n\
digital for Writer { on at(1n) { n <- 1; } on at(2n) { bus[n] <- 100.0; } }\n\
module Reader(bus: [Total; 3], out seen: Bit<f64>, out rest: Bit<f64>) { signal k: Bit<u8> = 1; seen = bus[k]; bus[1] = 1000.0; rest = bus[1].others(); }\n\
module Bench() { signal bus: [Total; 3]; signal seen: Bit<f64>; signal rest: Bit<f64>; bus[2] = 7.0;\n\
let fixed = Fixed(bus); let one = One(bus[1]); let writer = Writer(bus); let reader = Reader(bus, seen, rest); }\n";

#[test]
fn an_array_of_resolved_carriers_is_one_net_per_element() {
    // §5.1.8, §5.2.1: element 0 is 1 of `Fixed` + 0 of `Writer` = 1; element 1 is 2 + 10 of `One` + 1000 of `Reader` + 100 that
    // `Writer` commits at 2 ns through a run-time index = 1112; element 2 is 3 + 7 of `Bench` + 0.5 that `Writer` starts at = 10.5.
    // `Reader` reads element 1 at a run-time index, and what the others drive there, 1112 - 1000 = 112. The name of the array is
    // one column per element
    let session = Run::session_over(RESOLVED_ARRAYS, "Bench", &["Bench.bus", "Bench.seen", "Bench.rest"]).and_then(|mut session| session.run(&mut Ignore));
    let table = session.unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[1..], ["Bench.bus[0]", "Bench.bus[1]", "Bench.bus[2]", "Bench.seen", "Bench.rest"].map(String::from));
    assert_eq!(Run::last(&table)[1..], [1.0, 1112.0, 10.5, 1112.0, 112.0].map(TableCell::Real));
}

/// A generated array of nets that sum their drives, with no element 1: `Cells` drives element `k` with `k` and hands it to `One`,
/// reads and commits an element the run chooses, and `Bench` drives and reads elements of the array of its child.
const GAPPED_RESOLVED_ARRAY: &str = "nature Total; impl Discrete<f64> for Total {}\n\
impl Resolve<f64> for Total { fn resolve<const N: usize>(d: [f64; N]) -> f64 { d.iter().sum() } }\n\
module One(a: Total) { a = 10.0; }\n\
module Cells(out seen: Bit<f64>) { signal n: Bit<u8> = 3; for k in 0..4 { if k != 1 { pub signal net: Total; net = k as f64; let one = One(net); } } seen = net[n]; }\n\
digital for Cells { on at(2n) { n <- 2; } }\n\
module Bench() { signal seen: Bit<f64>; signal far: Bit<f64>; let cells = Cells(seen); cells.net[2] = 100.0; far = cells.net[3]; }\n";

#[test]
fn a_generated_array_of_resolved_carriers_with_a_gap_keeps_each_element_at_its_index() {
    // §8.2.7, §5.2.1: element 0 is 0 + 10 of `One` = 10, element 2 is 2 + 10 + 100 of `Bench` = 112, element 3 is 3 + 10 = 13.
    // `seen` reads the element 3, and from 2 ns the element 2; the name of the array is one column for each element there is
    let session = Run::session_over(GAPPED_RESOLVED_ARRAY, "Bench", &["Bench.cells.net", "Bench.seen", "Bench.far"]).and_then(|mut session| session.run(&mut Ignore));
    let table = session.unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[1..], ["Bench.cells.net[0]", "Bench.cells.net[2]", "Bench.cells.net[3]", "Bench.seen", "Bench.far"].map(String::from));
    assert_eq!(table.rows[0][1..], [10.0, 112.0, 13.0, 13.0, 13.0].map(TableCell::Real));
    assert_eq!(Run::last(&table)[1..], [10.0, 112.0, 13.0, 112.0, 13.0].map(TableCell::Real));
}

/// A pair whose fields are defined apart, one of them after a delay, an element of an array of pairs with a field defined, and a
/// net of drives of another type than it reads, driven after a delay.
const FIELD_DEFINITIONS: &str = "#[derive(Repr)] struct Pair { n: u8, m: u8 }\n\
#[derive(Repr, PartialEq)] enum Edge { Down, Up }\n\
nature Line; impl Discrete<bool> for Line {}\n\
impl Resolve<Edge, bool> for Line { fn resolve<const N: usize>(d: [Edge; N]) -> bool { d.iter().any(|e| e == Edge::Up) } }\n\
module Late(in go: Bit, a: Line = Edge::Down) { a = if go { Edge::Up } else { Edge::Down } after 1n; }\n\
module Bench() { signal x: Bit<u8> = 3; signal go: Bit = false; signal line: Line;\n\
signal st: Bit<Pair> = Pair { n: 1, m: 2 }; st.n = x; st.m = x after 2n;\n\
signal kept: Bit<Pair> = Pair { n: 1, m: 2 }; kept.m = x;\n\
signal many: [Bit<Pair>; 2] = [Pair { n: 5, m: 6 }; 2]; many[1].n = x;\n\
let late = Late(go, line); }\n\
digital for Bench { on at(5n) { x <- 9; go <- true; } }\n";

#[test]
fn definitions_of_fields_and_a_delayed_drive_keep_their_values() {
    // §8.2.20, §12.1.4: `x` is 3, then 9 from 5 ns, printed every 5 ns. `st.n` follows it at once and `st.m` 2 ns later, `kept.n`
    // keeps its initial value 1 and `many[1].m` its 6, and `line` is high once `Late` drives `Up`, 1 ns after `go`
    let probes = ["Bench.st.n", "Bench.st.m", "Bench.kept.n", "Bench.kept.m", "Bench.many[0].n", "Bench.many[1].n", "Bench.many[1].m", "Bench.line"];
    let session = Run::session_over(FIELD_DEFINITIONS, "Bench", &probes).and_then(|mut session| session.run(&mut Ignore));
    let table = session.unwrap_or_else(|f| panic!("{f}"));
    let row = |numbers: [i128; 7], line: bool| numbers.map(TableCell::Integer).into_iter().chain([TableCell::Bool(line)]).collect::<Vec<_>>();
    assert_eq!(table.rows[0][1..], row([3, 2, 1, 3, 5, 3, 6], false), "at 0: `st.m` starts at 2");
    assert_eq!(Run::last(&table)[1..], row([9, 9, 1, 9, 5, 9, 6], true), "at 20 ns");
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
    match session.set("wide.n", HostValue::Real(8.0), At::Time(5e-9)) {
        Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("wide.n"), "{message}"),
        other => panic!("E0803, found {other:?}"),
    }
    session.set("osc.f", HostValue::Real(2e9), At::Time(5e-9)).expect("a param no array length reads is not structural");
}

#[test]
fn the_metadata_lists_the_length_of_an_array_port() {
    // CV-28: a discrete port that is an array of carriers is listed with its length in the type, not as one element
    let session = Run::session_of("Bank", &[]).unwrap_or_else(|f| panic!("{f}"));
    let ports: Vec<(String, &str, String)> = session.metadata().ports.into_iter().map(|p| (p.name, p.direction, p.value_type)).collect();
    assert_eq!(ports, [("lanes".to_string(), "in", "[Bit; 4]".to_string()), ("cells".to_string(), "out", "[Bit<u8>; 2]".to_string())]);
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
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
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
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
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
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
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
        let project = Project::file(&file)?;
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
        Session::open(&project, &spec, &CompileCache::shared().settings())?.run(&mut Ignore)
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
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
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
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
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
    // `pairs[1].a` is 1 and then 7 + s, `maybe[0]` is `None` and then `Some(s)` (its `Some.0` absent while `None`, part VIII),
    // `reals[1]` is 0.5 and then 1.5 (s + 1); the elements no edge commits keep their initial value
    let rows = EdgeRun::rows("Digital", None, 1e-9, &["m.pairs[1].a", "m.pairs", "m.maybe[0].Some.0", "m.maybe", "m.reals[1]", "m.reals"]);
    let field = [1, 7, 7, 8, 8, 9, 9].map(TableCell::Integer);
    assert_eq!(EdgeRun::column(&rows, 0), field);
    assert_eq!(EdgeRun::leaves(&rows, 1, "[1].a"), field);
    assert_eq!(EdgeRun::leaves(&rows, 1, "[1].b"), [false, true, true, true, true, true, true].map(TableCell::Bool));
    assert!(EdgeRun::leaves(&rows, 1, "[0].a").iter().all(|cell| *cell == TableCell::Integer(1)), "{rows:?}");
    let mut payload = vec![TableCell::Absent];
    payload.extend([0, 0, 1, 1, 2, 2].map(TableCell::Integer));
    assert_eq!(EdgeRun::column(&rows, 2), payload);
    assert_eq!(EdgeRun::leaves(&rows, 3, "[0].Some.0"), payload);
    assert!(EdgeRun::leaves(&rows, 3, "[1]").iter().all(|cell| *cell == TableCell::Text("None".into())), "{rows:?}");
    let real = [0.5, 1.5, 1.5, 3.0, 3.0, 4.5, 4.5].map(TableCell::Real);
    assert_eq!(EdgeRun::column(&rows, 4), real);
    assert_eq!(EdgeRun::leaves(&rows, 5, "[1]"), real);
    assert!(EdgeRun::leaves(&rows, 5, "[0]").iter().all(|cell| *cell == TableCell::Real(0.5)), "{rows:?}");
}

/// Fields of a struct defined from one another, one after a delay, and a read of the whole value beside them.
const DEPENDENT_FIELDS: &str = "#[derive(Repr)] struct Triple { a: u8, b: u8, c: u8 }\n\
module Bench() { signal x: Bit<u8> = 3; signal st: Bit<Triple> = Triple { a: 0, b: 0, c: 40 }; signal sum: Bit<u8>;\n\
st.b = st.a + 1; st.a = x; st.c = st.b + 10 after 2n; sum = st.a + st.b + st.c;\n\
signal many: [Bit<Triple>; 2] = [Triple { a: 0, b: 0, c: 7 }; 2]; many[0].a = x; many[0].b = many[1].b + many[0].c; many[1].a = many[0].a; many[1].b = many[1].a * 2; }\n\
digital for Bench { on at(5n) { x <- 9; } }\n";

#[test]
fn definitions_of_fields_that_read_one_another_give_the_value_of_the_chain() {
    // §8.2.3: `x` is 3, then 9. `b = a + 1` follows at once, `c = b + 10` 2 ns later and starts at 40; `many[0].b` is `2x + 7`
    let probes = ["Bench.st.a", "Bench.st.b", "Bench.st.c", "Bench.sum", "Bench.many[0].b", "Bench.many[1].b"];
    let session = Run::session_over(DEPENDENT_FIELDS, "Bench", &probes).and_then(|mut session| session.run(&mut Ignore));
    let table = session.unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows[0][1..], [3, 4, 40, 47, 13, 6].map(TableCell::Integer), "at 0");
    assert_eq!(Run::last(&table)[1..], [9, 10, 20, 39, 25, 18].map(TableCell::Integer), "at the end");
}

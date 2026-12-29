//! Parts of an array of carriers given to the ports of instances (§5.1.8, §8.1.10): one element, a row, an element of an array of
//! bundles, handed on through any number of modules between, `in` and `out`, and beside them the elements of an array of nodes;
//! what the parent reads of the child's port, a chain of instances along one array, the same run fused and as its members, and the
//! port read by its own path (§21). Every expected value is worked out by hand from the definitions.
#![cfg(unix)]

use piperine_api::{Failure, Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;
use piperine_plan::FusionChoice;

/// The modules the designs place: `Follow` commits what it reads, `Not` defines it, and `Outer`, `Outermost` hand their ports on.
const PARTS: &str = "module Follow(in a: Bit, out q: Bit = false) { }
digital for Follow { on a.changed() { q <- a; } }
module Not(in a: Bit, out q: Bit) { q = !a; }
module Outer(in a: Bit, out q: Bit) { pub let inner = Follow(a, q); }
module Outermost(in a: Bit, out q: Bit) { let outer = Outer(a, q); }
";

/// A design whose operating point the host prints.
struct ArrayPorts;

impl ArrayPorts {
    /// The table of the operating point of `Top` of `PARTS` and `text`, over `print`, `fusion` as the host chose it.
    fn table(text: &str, print: &[&str], fusion: Option<FusionChoice>) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("array_ports.msl");
        std::fs::write(&file, format!("{PARTS}{text}")).expect("the design is written");
        let project = Project::file(&file)?;
        let overrides = RequestOverrides {
            analysis: Some("op".into()),
            top: Some("Top".into()),
            print: print.iter().map(|name| name.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let mut spec = project.request(None, &overrides)?;
        spec.options.fusion = fusion;
        Session::open(&project, &spec, &CompileCache::shared().settings())?.run(&mut Ignore)
    }

    /// The names and the values of the rows of the operating point over `print`.
    fn rows(text: &str, print: &[&str]) -> Vec<(String, TableCell)> {
        ArrayPorts::rows_of(&ArrayPorts::table(text, print, None).unwrap_or_else(|failure| panic!("{text}\n{failure}")))
    }

    /// The names and the values of the rows of `table`.
    fn rows_of(table: &Table) -> Vec<(String, TableCell)> {
        let named = |row: &Vec<TableCell>| match &row[0] {
            TableCell::Text(name) => (name.clone(), row[1].clone()),
            other => panic!("a row starts with its signal: {other:?}"),
        };
        table.rows.iter().map(named).collect()
    }

    /// The `bool` elements `name[0]`, `name[1]`, … of the array net `name`, `count` of them, in the operating point.
    fn flags(text: &str, name: &str, count: usize) -> Vec<bool> {
        let elements: Vec<String> = (0..count).map(|k| format!("{name}[{k}]")).collect();
        let print: Vec<&str> = elements.iter().map(String::as_str).collect();
        ArrayPorts::rows(text, &print).into_iter().map(|(_, value)| ArrayPorts::flag(&value)).collect()
    }

    /// The `bool` a cell holds.
    fn flag(cell: &TableCell) -> bool {
        match cell {
            TableCell::Bool(value) => *value,
            other => panic!("a `bool`, found {other:?}"),
        }
    }

    /// The real a cell holds.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }
}

#[test]
fn an_element_goes_down_and_comes_back_through_modules_between() {
    // `x` starts true, false, true; each element is followed three modules down into the element of `y` it is paired with
    let text = "module Top() {
    signal x: [Bit; 3] = [true, false, true];
    signal y: [Bit; 3];
    let a = Outermost(x[0], y[2]);
    let b = Outermost(x[1], y[1]);
    let c = Outer(x[2], y[0]);
}
";
    assert_eq!(ArrayPorts::flags(text, "y", 3), [true, false, true]);
}

#[test]
fn a_row_handed_on_whole_or_in_part_keeps_its_place() {
    // `Pair` drives both elements of the row it is given, by a definition and by a child two modules down: row 1 of `g` is
    // true, true, and no other element moves
    let text = "module Pair(out r: [Bit; 2], in a: Bit) { r[0] = a; let high = Outermost(a, r[1]); }
module Hand(out r: [Bit; 2], in a: Bit) { let pair = Pair(r, a); }
module Read(in r: [Bit; 2], out low: Bit, out high: Bit) { low = r[0]; high = r[1]; }
module HandRead(in r: [Bit; 2], out low: Bit, out high: Bit) { let read = Read(r, low, high); }
module Top() {
    signal g: [[Bit; 2]; 3] = [[false; 2]; 3];
    signal a: Bit = true;
    signal seen: [Bit; 6];
    signal low: Bit;
    signal high: Bit;
    signal low_after: Bit;
    signal high_after: Bit;
    let hand = Hand(g[1], a);
    let read = HandRead(g[1], low, high);
    let later = HandRead(g[2], low_after, high_after);
    seen[0] = g[0][0]; seen[1] = g[0][1]; seen[2] = g[1][0]; seen[3] = g[1][1]; seen[4] = g[2][0]; seen[5] = g[2][1];
}
";
    assert_eq!(ArrayPorts::flags(text, "seen", 6), [false, false, true, true, false, false]);
    let read: Vec<bool> = ArrayPorts::rows(text, &["low", "high", "low_after", "high_after"]).iter().map(|(_, value)| ArrayPorts::flag(value)).collect();
    assert_eq!(read, [true, true, false, false], "a row read two modules down");
}

/// The modules that drive a whole row through an `out` array port: `Bank` drives `base + 1` and `base + 2`, and `Plane` hands each of
/// its rows to a `Bank`, ten apart.
const ROWS: &str = "module Bank(out q: [Bit<u8>; 2]) { base: u8 = 0; q[0] = base + 1; q[1] = base + 2; }
module Plane(out p: [[Bit<u8>; 2]; 2]) { base: u8 = 0; for j in 0..2 { let b = Bank { base: base + 10 * (j as u8) }(p[j]); } }
struct Cable { out q: Bit<u8> }
module Cables(p: [Cable; 2]) { base: u8 = 0; p[0].q = base + 1; p[1].q = base + 2; }
";

#[test]
fn each_placement_of_a_loop_drives_the_row_it_is_given() {
    // row `k` of `row` and of `made` is 10 k + 1, 10 k + 2; row `i`, `j` of `cube` and of `handed` starts at 20 i + 10 j; `other` has its
    // row 1 defined by the parent, and `some` has no row 1
    let text = "module Top() {
    signal row: [[Bit<u8>; 2]; 2];
    signal other: [[Bit<u8>; 2]; 3];
    signal cube: [[[Bit<u8>; 2]; 2]; 2];
    signal handed: [[[Bit<u8>; 2]; 2]; 2];
    signal cables: [[[Cable; 2]; 2]; 2];
    for k in 0..2 { let a = Bank { base: 10 * (k as u8) }(row[k]); signal made: [Bit<u8>; 2]; let b = Bank { base: 10 * (k as u8) }(made); }
    for k in 0..3 {
        if k == 1 { other[k][0] = 70; other[k][1] = 71; } else { let c = Bank { base: 10 * (k as u8) }(other[k]); }
        if k != 1 { signal some: [Bit<u8>; 2]; let d = Bank { base: 10 * (k as u8) }(some); }
    }
    for i in 0..2 {
        let e = Plane { base: 20 * (i as u8) }(handed[i]);
        for j in 0..2 { let f = Bank { base: ((20 * i + 10 * j) as u8) }(cube[i][j]); let g = Cables { base: ((20 * i + 10 * j) as u8) }(cables[i][j]); }
    }
    signal y: [Bit<u8>; 22];
    y[0] = row[0][0]; y[1] = row[0][1]; y[2] = row[1][0]; y[3] = row[1][1];
    y[4] = made[0][1]; y[5] = made[1][0];
    y[6] = other[0][1]; y[7] = other[1][0]; y[8] = other[1][1]; y[9] = other[2][0]; y[10] = other[2][1];
    y[11] = some[0][0]; y[12] = some[2][1];
    y[13] = cube[0][0][1]; y[14] = cube[0][1][0]; y[15] = cube[1][0][1]; y[16] = cube[1][1][0];
    y[17] = handed[0][1][0]; y[18] = handed[1][0][1]; y[19] = handed[1][1][1];
    y[20] = cables[0][1][0].q; y[21] = cables[1][0][1].q;
}
";
    let expected: [i128; 22] = [1, 2, 11, 12, 2, 11, 2, 70, 71, 21, 22, 1, 22, 2, 11, 22, 31, 11, 22, 32, 11, 22];
    let names: Vec<String> = (0..expected.len()).map(|at| format!("y[{at}]")).collect();
    let print: Vec<&str> = names.iter().map(String::as_str).collect();
    for fusion in [None, Some(FusionChoice::Members)] {
        let table = ArrayPorts::table(&format!("{ROWS}{text}"), &print, fusion).unwrap_or_else(|failure| panic!("{fusion:?}: {failure}"));
        let found: Vec<TableCell> = ArrayPorts::rows_of(&table).into_iter().map(|(_, value)| value).collect();
        assert_eq!(found, expected.map(TableCell::Integer), "{fusion:?}");
    }
}

#[test]
fn a_row_given_to_two_placements_has_two_drivers() {
    let conflicts = [
        // iterations 0 and 1 are both given row 0
        "for k in 0..3 { let b = Bank(s[k / 2]); }",
        // the parent defines an element of a row a placement drives
        "for k in 0..2 { let b = Bank(s[k]); } s[1][1] = 3;",
    ];
    for items in conflicts {
        let text = format!("{ROWS}module Top() {{ signal s: [[Bit<u8>; 2]; 2]; {items} }}\n");
        match ArrayPorts::table(&text, &["s[0][0]"], None) {
            Err(Failure::Diagnostics { found, .. }) => assert_eq!(found.iter().map(|one| one.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0220"], "{items}"),
            Err(other) => panic!("{items}: {other}"),
            Ok(_) => panic!("accepted: {items}"),
        }
    }
}

#[test]
fn an_element_named_in_the_run_counts_from_the_row_the_port_is_given() {
    // `Write` commits 9 to element `at` = 1 of its row, which is `v[1][1]`; `Pick` reads element 1 of the row `v[2]`, 6
    let text = "module Write(out r: [Bit<u8>; 2] = [3, 4], in at: Bit<u8>) { }
digital for Write { on init() { r[at] <- 9; } }
module HandWrite(out r: [Bit<u8>; 2], in at: Bit<u8>) { let write = Write(r, at); }
module Pick(in r: [Bit<u8>; 2], in at: Bit<u8>, out q: Bit<u8>) { q = r[at]; }
module HandPick(in r: [Bit<u8>; 2], in at: Bit<u8>, out q: Bit<u8>) { let pick = Pick(r, at, q); }
module Top() {
    signal v: [[Bit<u8>; 2]; 3] = [[1, 2], [3, 4], [5, 6]];
    signal at: Bit<u8> = 1;
    signal picked: Bit<u8>;
    signal before: Bit<u8>;
    signal kept: Bit<u8>;
    signal written: Bit<u8>;
    let write = HandWrite(v[1], at);
    let pick = HandPick(v[2], at, picked);
    before = v[0][1];
    kept = v[1][0];
    written = v[1][1];
}
";
    let names = ["picked", "before", "kept", "written"];
    let expected: Vec<(String, TableCell)> = names.iter().zip([6, 2, 3, 9]).map(|(name, value)| (format!("Top.{name}"), TableCell::Integer(value))).collect();
    assert_eq!(ArrayPorts::rows(text, &names), expected);
}

#[test]
fn a_field_of_an_array_of_bundles_goes_down_through_modules_between() {
    // each lane's `b` follows its own `a`: lane 0 is false, lane 1 true; `wide.bits[1]`, an element of an array field, is true
    let text = "struct Lane { out a: Bit, in b: Bit }
struct Wide { out bits: [Bit; 2] }
module Raise(tx: Lane) { level: bool = true; tx.a = level; }
module HandRaise(tx: Lane) { level: bool = true; let raise = Raise(tx) { level: level }; }
module Echo(rx: flip Lane) { let follow = Outer(rx.a, rx.b); }
module HandEcho(rx: flip Lane) { let echo = Echo(rx); }
module Fill(wide: Wide) { signal high: Bit = true; wide.bits[0] = false; let follow = Outer(high, wide.bits[1]); }
module Top() {
    signal lanes: [Lane; 2];
    signal wide: Wide;
    signal low: Bit;
    signal high: Bit;
    signal bit: Bit;
    let raise_low = HandRaise(lanes[0]) { level: false };
    let raise_high = HandRaise(lanes[1]) { level: true };
    let echo_low = HandEcho(lanes[0]);
    let echo_high = HandEcho(lanes[1]);
    let fill = Fill(wide);
    let read_low = Outer(lanes[0].b, low);
    let read_high = Outer(lanes[1].b, high);
    let read_bit = Outer(wide.bits[1], bit);
}
";
    let read: Vec<bool> = ArrayPorts::rows(text, &["low", "high", "bit"]).iter().map(|(_, value)| ArrayPorts::flag(value)).collect();
    assert_eq!(read, [false, true, true]);
}

#[test]
fn an_element_of_an_array_of_nodes_goes_down_through_modules_between() {
    // nodes of 1, 2, 3 and 4 V, and 1 kOhm at the end of each path: the current of a load is its node's volts in milliamperes
    let text = "module Load(p: Electrical) { }
analog for Load { i(p) +> v(p) / 1000.0; }
module Middle(p: Electrical) { let load = Load(p); }
module Far(p: Electrical) { let middle = Middle(p); }
module Pair(p: [Electrical; 2]) { let far = Far(p[1]); let near = Load(p[0]); }
module Source(p: Electrical) { level: f64 = 1.0; }
analog for Source { v(p) +> level; }
module Top() {
    signal n: [[Electrical; 2]; 2];
    let a = Source(n[0][0]) { level: 1.0 };
    let b = Source(n[0][1]) { level: 2.0 };
    let c = Source(n[1][0]) { level: 3.0 };
    let d = Source(n[1][1]) { level: 4.0 };
    let pair = Pair(n[1]);
    let far = Far(n[0][1]);
}
";
    let currents = ArrayPorts::rows(text, &["i(pair.far.middle.load)", "i(pair.near)", "i(far.middle.load)"]);
    for ((name, value), expected) in currents.iter().zip([4e-3, 3e-3, 2e-3]) {
        assert!((ArrayPorts::real(value) - expected).abs() < 1e-12, "{name}: {value:?} is not {expected}");
    }
    // a port that is a node reads as the node it is connected to, and an array of them node by node
    let nodes = ArrayPorts::rows(text, &["pair.far.middle.load.p", "pair.p"]);
    let names: Vec<&str> = nodes.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Top.pair.far.middle.load.p", "Top.pair.p[0]", "Top.pair.p[1]"]);
    for ((name, value), expected) in nodes.iter().zip([4.0, 3.0, 4.0]) {
        assert!((ArrayPorts::real(value) - expected).abs() < 1e-9, "{name}: {value:?} is not {expected}");
    }
}

#[test]
fn a_row_of_a_nested_array_is_one_column_for_each_element() {
    // §21: a row has no value as a whole, so its name stands for its elements, as the port that is given it does: of a nested
    // array, of the field of an array of bundles, of an array of nodes (1 mA into 1 kOhm and 1.5 kOhm), of a port three levels deep
    // and of one the array is handed to whole. A row there is not names nothing.
    let text = "struct Lane { out bits: [Bit; 2] }
module Load(p: Electrical) { r: f64 = 1k; }
analog for Load { i(p, gnd) +> v(p, gnd) / r - 1m; }
module Whole(in w: [[Bit; 2]; 2], out seen: Bit) { seen = w[1][0]; }
module Plane(in p: [[Bit; 2]; 2], out seen: Bit) { seen = p[0][1]; }
module Top() {
    signal g: [[Bit; 2]; 2] = [[true, false], [false, true]];
    signal cube: [[[Bit; 2]; 2]; 2] = [[[false; 2]; 2], [[true, false], [true, true]]];
    signal lanes: [Lane; 2];
    signal n: [[Electrical; 2]; 2];
    signal a: Bit;
    signal b: Bit;
    for k in 0..2 { lanes[k].bits[0] = k == 1; lanes[k].bits[1] = true; }
    for i in 0..2 { for j in 0..2 { let load = Load(n[i][j]) { r: 1k + 500.0 * (j as f64) }; } }
    let whole = Whole(g, a);
    let plane = Plane(cube[1], b);
}
";
    let flags = [
        ("Top.g[1]", vec![("Top.g[1][0]", false), ("Top.g[1][1]", true)]),
        ("Top.cube[1]", vec![("Top.cube[1][0][0]", true), ("Top.cube[1][0][1]", false), ("Top.cube[1][1][0]", true), ("Top.cube[1][1][1]", true)]),
        ("Top.cube[1][0]", vec![("Top.cube[1][0][0]", true), ("Top.cube[1][0][1]", false)]),
        ("Top.lanes[1].bits", vec![("Top.lanes[1].bits[0]", true), ("Top.lanes[1].bits[1]", true)]),
        ("Top.whole.w[0]", vec![("Top.whole.w[0][0]", true), ("Top.whole.w[0][1]", false)]),
        ("Top.plane.p[0]", vec![("Top.plane.p[0][0]", true), ("Top.plane.p[0][1]", false)]),
    ];
    for (entry, expected) in flags {
        let read: Vec<(String, bool)> = ArrayPorts::rows(text, &[entry]).iter().map(|(name, value)| (name.clone(), ArrayPorts::flag(value))).collect();
        assert_eq!(read, expected.into_iter().map(|(name, value)| (name.to_string(), value)).collect::<Vec<_>>(), "{entry}");
    }
    let nodes = ArrayPorts::rows(text, &["Top.n[1]"]);
    assert_eq!(nodes.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["Top.n[1][0]", "Top.n[1][1]"]);
    for ((name, value), expected) in nodes.iter().zip([1.0, 1.5]) {
        assert!((ArrayPorts::real(value) - expected).abs() < 1e-6, "{name}: {value:?} is not {expected}");
    }
    for absent in ["Top.g[2]", "Top.whole.w[2]", "Top.n[2]"] {
        match ArrayPorts::table(text, &[absent], None) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(&format!("`{absent}`")), "{message}"),
            other => panic!("E0801 for `{absent}`, found {other:?}"),
        }
    }
}

#[test]
fn the_parent_reads_the_port_of_an_instance_on_an_element() {
    // `one.q` is `x[1]`, `two.inner.q` is `x[2]` two modules down, and `row.r[1]` is `g[1][1]`
    let text = "module Row(out r: [Bit; 2]) { r[0] = false; r[1] = true; }
module Top() {
    signal x: [Bit; 3] = [true, false, false];
    signal g: [[Bit; 2]; 2] = [[false; 2]; 2];
    signal one_seen: Bit;
    signal two_seen: Bit;
    signal low_seen: Bit;
    signal high_seen: Bit;
    let one = Follow(x[0], x[1]);
    let two = Outer(x[0], x[2]);
    let row = Row(g[1]);
    one_seen = one.q;
    two_seen = two.inner.q;
    low_seen = row.r[0];
    high_seen = row.r[1];
}
";
    let read: Vec<bool> = ArrayPorts::rows(text, &["one_seen", "two_seen", "low_seen", "high_seen"]).iter().map(|(_, value)| ArrayPorts::flag(value)).collect();
    assert_eq!(read, [true, true, false, true]);
}

#[test]
fn an_array_expression_at_an_in_port_is_defined_element_by_element() {
    // §1.5.9, §8.1.12: `x[1..3]` is the array of the values of `x[1]` and `x[2]`, true and false, and an array written in place, one
    // of rows included, is an expression too; each gives the port its elements, and follows them when they move
    let text = "fn both(a: bool) -> [bool; 2] { [a, !a] }
module Pair(in r: [Bit; 2], out low: Bit, out high: Bit) { low = r[0]; high = r[1]; }
module Hand(in r: [Bit; 2], out low: Bit, out high: Bit) { let pair = Pair(r, low, high); }
module Corner(in r: [[Bit; 2]; 2], out q: Bit) { q = r[1][0]; }
module Top() {
    signal x: [Bit; 4] = [false; 4];
    signal seen: [Bit; 9];
    signal one: Bit = true;
    let first = Follow(one, x[1]);
    let undo = Not(one, x[2]);
    let slice = Hand(x[1..3], seen[0], seen[1]);
    let tail = Pair(x[2..], seen[2], seen[3]);
    let written = Hand([x[2], !x[3]], seen[4], seen[5]);
    let rows = Corner([[x[0], x[0]], [x[1], x[0]]], seen[6]);
    let called = Hand(both(x[1]), seen[7], seen[8]);
}
";
    assert_eq!(ArrayPorts::flags(text, "seen", 9), [true, false, false, false, false, true, true, true, false]);
}

#[test]
fn a_chain_of_definitions_along_one_array_settles() {
    // each inverter reads the element the one before defines: true, false, true, false, true, whatever the order they stand in
    let forward = "module Top() { signal x: [Bit; 5]; x[0] = true; for k in 0..4 { let n = Not(x[k], x[k + 1]); } }\n";
    let backward = "module Top() { signal x: [Bit; 5]; let d = Not(x[3], x[4]); let c = Not(x[2], x[3]); let b = Not(x[1], x[2]); let a = Not(x[0], x[1]); x[0] = true; }\n";
    for text in [forward, backward] {
        assert_eq!(ArrayPorts::flags(text, "x", 5), [true, false, true, false, true], "{text}");
    }
}

#[test]
fn a_design_runs_the_same_fused_and_as_its_members() {
    // `mix` and `last` are on scalar nets and may fuse; `outer` is on an element. `x[1]` follows `x[0]`, true, and `z` is its
    // double negation
    let text = "module Top() {
    signal x: [Bit; 2] = [true, false];
    signal u: Bit;
    signal y: Bit;
    signal z: Bit;
    let outer = Outermost(x[0], x[1]);
    let tap = Outer(x[1], u);
    let mix = Not(u, y);
    let last = Not(y, z);
}
";
    let print = ["x[1]", "u", "y", "z"];
    let expected: Vec<(String, TableCell)> = print.iter().zip([true, true, false, true]).map(|(name, value)| (format!("Top.{name}"), TableCell::Bool(value))).collect();
    for fusion in [None, Some(FusionChoice::Members)] {
        let table = ArrayPorts::table(text, &print, fusion).unwrap_or_else(|failure| panic!("{fusion:?}: {failure}"));
        assert_eq!(ArrayPorts::rows_of(&table), expected, "{fusion:?}");
    }
}

#[test]
fn a_port_is_read_by_its_own_path() {
    // §21: every carrier of the elaborated netlist is read by its path. A port reads what it is connected to, and its column has
    // its own name: a whole net, one element, a row by its elements, and an element of a row
    let text = "module Row(in r: [Bit; 2], out q: Bit) { q = r[0]; }
module Top() {
    signal s: Bit = true;
    signal t: Bit;
    signal u: Bit;
    signal x: [Bit; 3] = [false, true, false];
    signal g: [[Bit; 2]; 2] = [[false, false], [false, true]];
    let whole = Outer(s, t);
    let element = Outermost(x[1], x[2]);
    let row = Row(g[1], u);
}
";
    let print = ["whole.a", "Top.element.a", "element.outer.inner.a", "element.outer.inner.q", "row.r", "row.r[1]"];
    let expected = [
        ("Top.whole.a", true),
        ("Top.element.a", true),
        ("Top.element.outer.inner.a", true),
        ("Top.element.outer.inner.q", true),
        ("Top.row.r[0]", false),
        ("Top.row.r[1]", true),
        ("Top.row.r[1]", true),
    ];
    let expected: Vec<(String, TableCell)> = expected.iter().map(|(name, value)| (name.to_string(), TableCell::Bool(*value))).collect();
    assert_eq!(ArrayPorts::rows(text, &print), expected);
    // an element the port has not, and a name that is no port, name nothing
    for entry in ["row.r[2]", "element.outer.inner.b"] {
        match ArrayPorts::table(text, &[entry], None) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(&format!("`{entry}`")), "{message}"),
            other => panic!("E0801 for `{entry}`, found {other:?}"),
        }
    }
}

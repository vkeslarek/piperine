//! What a carrier, or an element of an array of them, starts at when an `out` port of an instance holds its drive (§5.2.3,
//! §5.2.6): the initial value the port gives, never the `Default` of the type; an array's own value is that of the elements no
//! port holds. Values worked out by hand.
#![cfg(unix)]

use std::fs;

use piperine_api::{Advanced, Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_solver::prelude::{AnalysisContext, TransientAnalysisOptions};

/// A design, run for 3 us.
struct ElementStarts;

impl ElementStarts {
    /// The value of each of `nets`, a `Bit<f64>`, at the first point and at the last one of a transient of `text`.
    fn first_and_last(text: &str, nets: &[&str]) -> (Vec<f64>, Vec<f64>) {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("element_starts.msl");
        fs::write(&file, text).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
        let circuit = Advanced::circuit(&mut session).expect("a circuit");
        let mut analysis = circuit.transient(TransientAnalysisOptions::new(3e-6, 1e-7), AnalysisContext::default()).expect("a transient");
        let result = analysis.solve().unwrap_or_else(|error| panic!("{error}"));
        let times = [result.get(0), result.last()].map(|step| step.expect("a point").time());
        assert!(times[0] == 0.0 && (times[1] - 3e-6).abs() < 1e-12, "the points are the start and the stop: {times:?}");
        let at = |point: usize| {
            let step = result.get(point).expect("a point");
            let read = |net: &&str| {
                let bytes = step.digital_named(net).unwrap_or_else(|| panic!("the net `{net}` in the result"));
                f64::from_le_bytes(bytes.try_into().unwrap_or_else(|_| panic!("the net `{net}` holds a `f64`")))
            };
            nets.iter().map(read).collect()
        };
        (at(0), at(result.len() - 1))
    }
}

#[test]
fn an_out_port_gives_the_initial_value_of_its_element() {
    // 5 at the start, 5 + 1 after the rise at 1 us
    let text = "module Reg(in go: Bit, out q: Bit<f64> = 5.0) { }
digital for Reg { on go.rise() { q <- q + 1.0; } }
module Top() {
    signal go: Bit = false;
    signal arr: [Bit<f64>; 2];
    signal low: Bit<f64>;
    signal high: Bit<f64>;
    low = arr[0];
    high = arr[1];
    let a = Reg(go, arr[0]);
    let b = Reg(go, arr[1]);
}
digital for Top { on at(1u) { go <- true; } }
";
    assert_eq!(ElementStarts::first_and_last(text, &["Top.low", "Top.high"]), (vec![5.0, 5.0], vec![6.0, 6.0]));
}

#[test]
fn the_initial_value_of_the_array_is_that_of_the_elements_no_port_holds() {
    // of four elements that start at 3, the instance holds the second, which starts at 5
    let text = "module Reg(in go: Bit, out q: Bit<f64> = 5.0) { }
digital for Reg { on go.rise() { q <- q + 1.0; } }
module Top() {
    signal go: Bit = false;
    signal arr: [Bit<f64>; 4] = [3.0; 4];
    signal before: Bit<f64>;
    signal held: Bit<f64>;
    signal after_it: Bit<f64>;
    before = arr[0];
    held = arr[1];
    after_it = arr[2];
    let a = Reg(go, arr[1]);
}
digital for Top { on at(1u) { go <- true; } }
";
    assert_eq!(ElementStarts::first_and_last(text, &["Top.before", "Top.held", "Top.after_it"]), (vec![3.0, 5.0, 3.0], vec![3.0, 6.0, 3.0]));
}

#[test]
fn an_out_port_that_is_an_array_gives_the_initial_values_of_its_run() {
    // each instance holds one row of `grid`, which starts at 5, 6
    let text = "module Pair(in go: Bit, out q: [Bit<f64>; 2] = [5.0, 6.0]) { }
digital for Pair { on go.rise() { q[0] <- q[0] + 1.0; q[1] <- q[1] + 2.0; } }
module Top() {
    signal go: Bit = false;
    signal grid: [[Bit<f64>; 2]; 2];
    signal first: Bit<f64>;
    signal second: Bit<f64>;
    signal third: Bit<f64>;
    signal fourth: Bit<f64>;
    first = grid[0][0];
    second = grid[0][1];
    third = grid[1][0];
    fourth = grid[1][1];
    let a = Pair(go, grid[0]);
    let b = Pair(go, grid[1]);
}
digital for Top { on at(1u) { go <- true; } }
";
    let nets = ["Top.first", "Top.second", "Top.third", "Top.fourth"];
    assert_eq!(ElementStarts::first_and_last(text, &nets), (vec![5.0, 6.0, 5.0, 6.0], vec![6.0, 8.0, 6.0, 8.0]));
}

#[test]
fn the_analog_side_reads_the_initial_value_of_the_element() {
    // `volts` follows the element, so the first solve finds 5 V: `seen` holds what it found at 0.5 us
    let text = "module Reg(in go: Bit, out q: Bit<f64> = 5.0) { }
digital for Reg { on go.rise() { q <- q + 1.0; } }
module Follow(volts: Electrical, in level: Bit<f64>, out seen: Bit<f64> = 0.0) { }
analog for Follow { v(volts) +> level; }
digital for Follow { on at(0.5u) { seen <- v(volts); } }
module Top() {
    signal go: Bit = false;
    signal arr: [Bit<f64>; 2] = [1.0; 2];
    signal volts: Electrical;
    signal seen: Bit<f64>;
    let a = Reg(go, arr[1]);
    let f = Follow(volts, arr[1], seen);
}
digital for Top { on at(1u) { go <- true; } }
";
    let (_, last) = ElementStarts::first_and_last(text, &["Top.seen"]);
    assert!((last[0] - 5.0).abs() < 1e-9, "5 V, found {}", last[0]);
}

#[test]
fn a_row_handed_down_keeps_its_place_in_the_array() {
    // `Middle` holds the second row of `grid` and hands its second element to `Leaf`, which starts it at 5 and makes it 9 at
    // 1 us; `Middle` defines the first element as 2. The first row, which no port holds, stays at 7
    let text = "module Leaf(out q: Bit<f64> = 5.0) { }
digital for Leaf { on at(1u) { q <- 9.0; } }
module Middle(out row: [Bit<f64>; 2]) { row[0] = 2.0; let leaf = Leaf(row[1]); }
module Top() {
    signal grid: [[Bit<f64>; 2]; 2] = [[7.0; 2]; 2];
    signal first: Bit<f64>;
    signal second: Bit<f64>;
    signal third: Bit<f64>;
    signal fourth: Bit<f64>;
    first = grid[0][0];
    second = grid[0][1];
    third = grid[1][0];
    fourth = grid[1][1];
    let middle = Middle(grid[1]);
}
";
    let nets = ["Top.first", "Top.second", "Top.third", "Top.fourth"];
    assert_eq!(ElementStarts::first_and_last(text, &nets), (vec![7.0, 7.0, 2.0, 5.0], vec![7.0, 7.0, 2.0, 9.0]));
}

#[test]
fn the_value_an_out_port_writes_comes_before_the_default_of_the_type() {
    // the `Default` of an `Option` is `None`, which reads as 9: no carrier here starts there, for the port of `Source` gives
    // `Some(1.0)`. `d` has its reader placed before its driver; `e` is driven through `Relay`; `held` is one element
    let text = "module Read(in d: Bit<Option<f64>>, out r: Bit<f64>) { r = d.unwrap_or(9.0); }
module Source(out d: Bit<Option<f64>> = Some(1.0)) { }
digital for Source { on at(1u) { d <- Some(5.0); } }
module Relay(out d: Bit<Option<f64>>) { let s = Source(d); }
module Top() {
    signal d: Bit<Option<f64>>;
    signal e: Bit<Option<f64>>;
    signal held: [Bit<Option<f64>>; 2];
    signal direct: Bit<f64>;
    signal relayed: Bit<f64>;
    signal element: Bit<f64>;
    signal undriven: Bit<f64>;
    let read_d = Read(d, direct);
    let source = Source(d);
    let relay = Relay(e);
    let read_e = Read(e, relayed);
    let read_held = Read(held[1], element);
    let of_held = Source(held[1]);
    let read_other = Read(held[0], undriven);
}
";
    let nets = ["Top.direct", "Top.relayed", "Top.element", "Top.undriven"];
    assert_eq!(ElementStarts::first_and_last(text, &nets), (vec![1.0, 1.0, 1.0, 9.0], vec![5.0, 5.0, 5.0, 9.0]));
}

#[test]
fn an_element_after_a_resolved_port_is_bound_to_its_place() {
    // the resolved port is a port like any other: the one after it is the second, and holds `arr[1]`
    let text = "nature AndWire;
impl Discrete<bool> for AndWire {}
impl Resolve<bool, bool> for AndWire { fn resolve<const N: usize>(drives: [bool; N]) -> bool { drives.iter().all(|d| d) } }
module Leaf(bus: AndWire = true, out q: Bit<f64> = 5.0) { }
digital for Leaf { on at(1u) { q <- 8.0; bus <- false; } }
module Top() {
    signal bus: AndWire;
    signal arr: [Bit<f64>; 2] = [1.0; 2];
    signal other: Bit<f64>;
    signal held: Bit<f64>;
    other = arr[0];
    held = arr[1];
    let leaf = Leaf(bus, arr[1]);
}
";
    assert_eq!(ElementStarts::first_and_last(text, &["Top.other", "Top.held"]), (vec![1.0, 5.0], vec![1.0, 8.0]));
}

#[test]
fn an_element_reached_by_any_way_starts_at_the_port_that_holds_it() {
    // §5.2.6: `split[0]` is given to the port itself, `far[1]` through two modules between, `lanes[0].level` is a field of an
    // element of an array of bundles and `cube[1][0]` a row whose second element a module below holds. Each starts at 42, and
    // the element beside it, which no port holds, at the 7 of its array or the value its own definition gives
    let text = "struct Lane { out level: Bit<f64> }
module Source(out q: Bit<f64> = 42.0) { }
module Middle(out q: Bit<f64>) { let source = Source(q); }
module Far(out q: Bit<f64>) { let middle = Middle(q); }
module Row(out row: [Bit<f64>; 2]) { row[0] = 1.0; let far = Far(row[1]); }
module Top() {
    signal split: [Bit<f64>; 2] = [7.0; 2];
    signal far: [Bit<f64>; 2] = [7.0; 2];
    signal lanes: [Lane; 2];
    signal cube: [[[Bit<f64>; 2]; 2]; 2] = [[[7.0; 2]; 2]; 2];
    signal seen: [Bit<f64>; 8];
    let source = Source(split[0]);
    let through = Far(far[1]);
    let lane = Source(lanes[0].level);
    lanes[1].level = 3.0;
    let row = Row(cube[1][0]);
    seen = [split[0], split[1], far[0], far[1], lanes[0].level, lanes[1].level, cube[1][0][1], cube[1][1][1]];
    signal first: Bit<f64>; first = seen[0];
    signal second: Bit<f64>; second = seen[1];
    signal third: Bit<f64>; third = seen[2];
    signal fourth: Bit<f64>; fourth = seen[3];
    signal fifth: Bit<f64>; fifth = seen[4];
    signal sixth: Bit<f64>; sixth = seen[5];
    signal seventh: Bit<f64>; seventh = seen[6];
    signal eighth: Bit<f64>; eighth = seen[7];
}
";
    let nets = ["Top.first", "Top.second", "Top.third", "Top.fourth", "Top.fifth", "Top.sixth", "Top.seventh", "Top.eighth"];
    let expected = vec![42.0, 7.0, 7.0, 42.0, 42.0, 3.0, 42.0, 7.0];
    assert_eq!(ElementStarts::first_and_last(text, &nets), (expected.clone(), expected));
}

#[test]
fn an_element_is_read_before_the_run_at_the_value_its_port_gives() {
    // §5.2.6: each element of `held` starts at the 42 of the instance that holds it, and the array says nothing of its own
    let text = "module Source(out q: Bit<f64> = 42.0) { }
module Top() {
    signal held: [Bit<f64>; 2];
    let low = Source(held[0]);
    let high = Source(held[1]);
}
";
    let directory = tempfile::tempdir().expect("a directory");
    let file = directory.path().join("before_the_run.msl");
    fs::write(&file, text).expect("the design is written");
    let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
    let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
    let session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
    for element in ["held[0]", "held[1]"] {
        assert_eq!(session.read(element).unwrap_or_else(|failure| panic!("{failure}")), TableCell::Real(42.0), "{element}");
    }
}

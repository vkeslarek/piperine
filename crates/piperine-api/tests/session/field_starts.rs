//! What a bundle's field that writes a value starts at when an instance holds its drive (§7 rule 10): the field's value, for the
//! signal carries the field whoever drives it, and never the one the `out` port writes, in every shape the field has: alone, in an
//! element of an array of bundles, in a nested bundle, an array itself, handed down, given to a module with a result, of a type the
//! bundle takes. A field that writes none starts at the port's (§5.2.6). The values are worked out by hand.
#![cfg(unix)]

use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The runs of designs whose bundles give their fields values: `q` writes 9, `w` writes 5 and 6, the ports of the modules 3, or 1 and 2.
struct FieldStarts;

impl FieldStarts {
    /// The bundles and the modules every design uses.
    const ITEMS: &'static str = "struct Pipe { out q: Bit<u8> = 9, in d: Bit<u8> = 4 }
struct Bare { out q: Bit<u8> }
struct Lanes { out w: [Bit<u8>; 2] = [5, 6] }
struct Outer { inner: Pipe, lanes: Lanes }
struct Typed<T: Repr> { out q: Bit<T> = 9 }
struct Other { out q: Bit<u8> = 7 }
module Source(out p: Bit<u8> = 3) { }
module Pair(out p: [Bit<u8>; 2] = [1, 2]) { }
module Later(out p: Bit<u8> = 3) { }
digital for Later { on at(1n) { p <- p + 1; } }
module Via(p: Pipe) { let a = Source(p.q); }
module ViaBare(p: Bare) { let a = Source(p.q); }
module ViaOther(p: Other) { let a = Source(p.q); }
module Bank(p: [Pipe; 2]) { let a = Source(p[0].q); let b = Via(p[1]); }
module Shaped(out p: Bit<u8> = 3, x: f64) -> f64 { x }
module ShapedPair(out p: [Bit<u8>; 2] = [1, 2], x: f64) -> f64 { x }
module ShapedVia(p: Pipe, x: f64) -> f64 { let a = Source(p.q); x }
module ShapedBank(p: [Pipe; 2], x: f64) -> f64 { let a = Shaped(p[0].q, x); let b = Source(p[1].q); a }
";

    /// The value of the signals `y0`, `y1`, …, `count` of them, at the last point of the analysis `analysis` of the design whose items
    /// after the shared ones are `text`, a transient being of 4 ns.
    fn run(text: &str, analysis: &str, count: usize) -> Vec<TableCell> {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("field_starts.msl");
        std::fs::write(&file, format!("{}{text}", FieldStarts::ITEMS)).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{text}\n{failure}"));
        let stop = (analysis == "transient").then_some(4e-9);
        let overrides = RequestOverrides { analysis: Some(analysis.into()), top: Some("Top".into()), print: (0..count).map(|at| format!("y{at}")).collect(), stop, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{text}\n{failure}"));
        let table = Session::open(&project, &spec, &CompileCache::shared().settings()).and_then(|mut session| session.run(&mut Ignore)).unwrap_or_else(|failure| panic!("{text}\n{failure}"));
        match analysis {
            // an operating point is a row for each name
            "op" => table.rows.iter().map(|row| row[1].clone()).collect(),
            _ => table.rows.last().map(|row| row[row.len() - count..].to_vec()).unwrap_or_default(),
        }
    }

    /// `values` as the cells of a table.
    fn cells(values: impl IntoIterator<Item = u8>) -> Vec<TableCell> {
        values.into_iter().map(|value| TableCell::Integer(i128::from(value))).collect()
    }

    /// Asserts that each place of `starts`, in the module whose body is `body`, holds the value beside it at the operating point,
    /// where nothing has moved.
    fn assert(body: &str, starts: &[(&str, u8)]) {
        let reads: String = starts.iter().enumerate().map(|(at, (place, _))| format!(" signal y{at}: Bit<u8>; y{at} = {place};")).collect();
        let text = format!("module Top() {{ {body}{reads} }}\n");
        assert_eq!(FieldStarts::run(&text, "op", starts.len()), FieldStarts::cells(starts.iter().map(|(_, value)| *value)), "{starts:?}\n{text}");
    }
}

#[test]
fn a_field_starts_at_its_value_alone_and_in_an_element() {
    // `half` hands one element of two: the other is the declaring module's, and starts at the same value
    FieldStarts::assert(
        "signal s: Pipe; signal both: [Pipe; 2]; signal half: [Pipe; 2]; let a = Source(s.q); let b = Source(both[0].q); let c = Source(both[1].q); let d = Source(half[1].q);",
        &[("s.q", 9), ("both[0].q", 9), ("both[1].q", 9), ("half[0].q", 9), ("half[1].q", 9)],
    );
}

#[test]
fn a_field_that_writes_no_value_starts_at_that_of_the_port() {
    FieldStarts::assert(
        "signal s: Bare; signal both: [Bare; 2]; signal down: [Bare; 2]; signal shaped: [Bare; 2]; let a = Source(s.q); let b = Source(both[0].q); let c = Source(both[1].q);
         let d = ViaBare(down[0]); let e = ViaBare(down[1]); let f = Shaped(shaped[0].q, 1.0); let g = Shaped(shaped[1].q, 1.0);",
        &[("s.q", 3), ("both[0].q", 3), ("both[1].q", 3), ("down[0].q", 3), ("down[1].q", 3), ("shaped[0].q", 3), ("shaped[1].q", 3)],
    );
}

#[test]
fn a_field_of_a_nested_bundle_and_one_that_is_an_array_start_at_their_values() {
    FieldStarts::assert(
        "signal s: Outer; signal both: [Outer; 2]; signal whole: Lanes; signal rows: [Lanes; 2]; let a = Source(s.inner.q); let b = Source(s.lanes.w[1]); let c = Source(both[1].inner.q);
         let d = Pair(both[1].lanes.w); let e = Pair(whole.w); let f = Pair(rows[0].w); let g = Source(rows[1].w[1]);",
        &[
            ("s.inner.q", 9),
            ("s.lanes.w[0]", 5),
            ("s.lanes.w[1]", 6),
            ("both[1].inner.q", 9),
            ("both[1].lanes.w[0]", 5),
            ("both[1].lanes.w[1]", 6),
            ("whole.w[0]", 5),
            ("whole.w[1]", 6),
            ("rows[0].w[0]", 5),
            ("rows[0].w[1]", 6),
            ("rows[1].w[0]", 5),
            ("rows[1].w[1]", 6),
        ],
    );
}

#[test]
fn a_field_handed_down_starts_at_its_value() {
    // `Bank` hands one of its elements to a source, and the other to a module that hands it to one
    FieldStarts::assert(
        "signal s: Pipe; signal one: [Pipe; 2]; signal bank: [Pipe; 2]; signal grid: [[Pipe; 2]; 2]; let a = Via(s); let b = Via(one[1]); let c = Bank(bank); let d = Bank(grid[1]);",
        &[("s.q", 9), ("one[1].q", 9), ("bank[0].q", 9), ("bank[1].q", 9), ("grid[0][1].q", 9), ("grid[1][0].q", 9), ("grid[1][1].q", 9)],
    );
}

#[test]
fn a_field_given_to_a_module_with_a_result_starts_at_its_value() {
    FieldStarts::assert(
        "signal s: Pipe; signal one: [Pipe; 2]; signal rows: [Lanes; 2]; signal lane: Lanes; signal via: [Pipe; 2]; signal bank: [Pipe; 2]; let a = Shaped(s.q, 1.0); let b = Shaped(one[1].q, 1.0);
         let c = ShapedPair(rows[1].w, 1.0); let d = Shaped(lane.w[1], 1.0); let e = ShapedVia(via[0], 1.0); let f = ShapedBank(bank, 1.0);",
        &[
            ("s.q", 9),
            ("one[0].q", 9),
            ("one[1].q", 9),
            ("rows[1].w[0]", 5),
            ("rows[1].w[1]", 6),
            ("lane.w[0]", 5),
            ("lane.w[1]", 6),
            ("via[0].q", 9),
            ("bank[0].q", 9),
            ("bank[1].q", 9),
        ],
    );
}

#[test]
fn a_field_of_a_generic_bundle_and_of_one_made_in_a_loop_start_at_their_values() {
    FieldStarts::assert(
        "signal s: Typed<u8>; signal both: [Typed<u8>; 2]; let a = Source(s.q); let b = Source(both[0].q); let c = Source(both[1].q); for k in 0..2 { signal made: Pipe; let d = Source(made.q); }",
        &[("s.q", 9), ("both[0].q", 9), ("both[1].q", 9), ("made[0].q", 9), ("made[1].q", 9)],
    );
}

#[test]
fn a_field_given_a_carrier_by_a_literal_gives_its_value_unless_the_carrier_is_a_field_that_has_one() {
    // `x` and `row` write nothing, so the field of the port they are given to does; `s[1].q` is a field that writes 9
    FieldStarts::assert(
        "signal z: Bit<u8> = 1; signal x: Bit<u8>; signal row: [Bit<u8>; 2]; signal s: [Pipe; 2]; signal t: Pipe; let a = Via(Pipe { q: x, d: z }); let b = ViaOther(Other { q: row[0] });
         let c = Via(Pipe { q: row[1], d: z }); let d = ViaOther(Other { q: s[1].q }); let e = ViaOther(Other { q: t.q });",
        &[("x", 9), ("row[0]", 7), ("row[1]", 9), ("s[1].q", 9), ("t.q", 9)],
    );
}

#[test]
fn an_instance_that_commits_later_moves_the_field_from_its_value() {
    // `Later` adds 1 at 1 ns to what it finds: 9 at the start, 10 after, for the field alone and for the element
    let text = "module Top() { signal s: Pipe; signal both: [Pipe; 2]; let a = Later(s.q); let b = Later(both[1].q); signal y0: Bit<u8> = 0; signal y1: Bit<u8> = 0;
         signal y2: Bit<u8>; signal y3: Bit<u8>; signal y4: Bit<u8>; y2 = s.q; y3 = both[1].q; y4 = both[0].q; }
digital for Top { on init() { y0 <- s.q; y1 <- both[1].q; } }
";
    assert_eq!(FieldStarts::run(text, "transient", 5), FieldStarts::cells([9, 9, 10, 10, 9]));
}

#[test]
fn an_analog_block_reads_the_value_of_the_field_at_the_start() {
    // each node follows a field that writes 2.5 and is given to a port that writes 5: the first solve finds 2.5 V
    let text = "struct Level { out level: Bit<f64> = 2.5 }
module Drive(out p: Bit<f64> = 5.0) { }
module Down(p: Level) { let a = Drive(p.level); }
module Shape(out p: Bit<f64> = 5.0, x: f64) -> f64 { x }
module Follow(volts: Electrical, in level: Bit<f64>) { }
analog for Follow { v(volts) +> level; }
module Seen(volts: Electrical, out y: Bit<u8> = 0) { }
digital for Seen { on at(1n) { y <- if v(volts) > 2.4 && v(volts) < 2.6 { 1 } else { 2 }; } }
module Top() { signal s: Level; signal both: [Level; 2]; signal shaped: [Level; 2]; signal volts: [Electrical; 4]; signal y0: Bit<u8>; signal y1: Bit<u8>; signal y2: Bit<u8>; signal y3: Bit<u8>;
         let a = Drive(s.level); let b = Drive(both[0].level); let c = Down(both[1]); let d = Shape(shaped[1].level, 1.0);
         let e = Follow(volts[0], s.level); let f = Follow(volts[1], both[0].level); let g = Follow(volts[2], both[1].level); let h = Follow(volts[3], shaped[1].level);
         let i = Seen(volts[0], y0); let j = Seen(volts[1], y1); let k = Seen(volts[2], y2); let l = Seen(volts[3], y3); }
";
    assert_eq!(FieldStarts::run(text, "transient", 4), FieldStarts::cells([1, 1, 1, 1]));
}

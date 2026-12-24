//! What a carrier starts at when an `out` port of an instance holds its drive (§5.2.3, §5.2.6), for each form of carrier and each
//! type of value: the value the port writes, else the `Default` of the type (§3.3.4), which here is never the zero bytes. Every
//! design declares `want` beside `x`, a signal with the expected value written out, and the two are read alike.
#![cfg(unix)]

use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The type every carrier form is tried with, whose `Default` is its second variant, and the modules that hold a drive of it.
const PARTS: &str = "#[derive(Repr, PartialEq)] enum Mode { Off, On, Auto }
impl Default for Mode { fn default() -> Self { Mode::On } }
struct Lane { out mode: Bit<Mode> }
module Source(out d: Bit<Mode> = Mode::Auto) { }
module Silent(out d: Bit<Mode>) { }
module Later(in go: Bit, out d: Bit<Mode> = Mode::Auto) { }
digital for Later { on go.rise() { d <- Mode::Off; } }
module Pair(out r: [Bit<Mode>; 2] = [Mode::Auto, Mode::Off]) { }
module Producer(tx: Lane) { let source = Source(tx.mode); }
module Middle(out d: Bit<Mode>) { let source = Source(d); }
module Far(out d: Bit<Mode>) { let middle = Middle(d); }
module RowFar(out r: [Bit<Mode>; 2]) { let far = Far(r[1]); }
module Chosen<const N: usize>(out d: Bit<Mode> = if N == 2 { Mode::Auto } else { Mode::Off }) { }
module Shaped(out d: Bit<Mode> = Mode::Auto, x: f64) -> f64 { x }
module Unwritten(out d: Bit<Mode>, x: f64) -> f64 { x }
";

/// A design whose operating point holds what its carriers start at.
struct PortStart;

impl PortStart {
    /// Asserts that the net `net` of `Top`, whose body is `body`, starts at the value of its signal `want`.
    fn assert(items: &str, body: &str, net: &str) {
        let text = format!("{items}module Top() {{ {body} }}\n");
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("port_starts.msl");
        std::fs::write(&file, &text).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{text}\n{failure}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec![net.to_string(), "want".to_string()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{text}\n{failure}"));
        let table = Session::open(&project, &spec, &CompileCache::shared().settings()).and_then(|mut session| session.run(&mut Ignore)).unwrap_or_else(|failure| panic!("{text}\n{failure}"));
        let values: Vec<&TableCell> = table.rows.iter().map(|row| &row[1]).collect();
        assert_eq!(values.len(), 2, "{text}\n{:?}", table.rows);
        assert_eq!(values[0], values[1], "`{net}` against the value written\n{text}");
    }
}

#[test]
fn a_scalar_starts_at_its_value() {
    // a port that writes a value comes before the `Default` of the type, whether or not the instance ever commits
    PortStart::assert(PARTS, "signal x: Bit<Mode>; signal want: Bit<Mode> = Mode::Auto; let source = Source(x);", "x");
}

#[test]
fn a_port_the_instance_commits_later_starts_at_its_value() {
    // the instance commits `x` at an edge that does not come: until then `x` holds the port's value
    PortStart::assert(PARTS, "signal x: Bit<Mode>; signal want: Bit<Mode> = Mode::Auto; signal go: Bit = false; let later = Later(go, x);", "x");
}

#[test]
fn a_port_that_writes_no_value_starts_at_its_value() {
    // neither the port nor the signal writes a value, so the `Default` of the type stands
    PortStart::assert(PARTS, "signal x: Bit<Mode>; signal want: Bit<Mode> = Mode::On; let silent = Silent(x);", "x");
}

#[test]
fn an_element_starts_at_its_value() {
    // the element no port holds starts at the `Default` of the type
    PortStart::assert(PARTS, "signal x: [Bit<Mode>; 2]; signal want: [Bit<Mode>; 2] = [Mode::On, Mode::Auto]; let source = Source(x[1]);", "x");
}

#[test]
fn an_element_of_a_port_that_writes_no_value_starts_at_its_value() {
    // the `Default` of the type, not a zero byte
    PortStart::assert(PARTS, "signal x: [Bit<Mode>; 2]; signal want: [Bit<Mode>; 2] = [Mode::On; 2]; let low = Silent(x[0]); let high = Silent(x[1]);", "x");
}

#[test]
fn an_array_no_port_holds_starts_at_its_value() {
    // §3.3.4: the `Default` of the type, for each element
    PortStart::assert(PARTS, "signal x: [Bit<Mode>; 2]; signal want: [Bit<Mode>; 2] = [Mode::On; 2];", "x");
}

#[test]
fn a_row_starts_at_its_value() {
    // the port gives the row its own two values
    PortStart::assert(PARTS, "signal x: [[Bit<Mode>; 2]; 2]; signal want: [[Bit<Mode>; 2]; 2] = [[Mode::On, Mode::On], [Mode::Auto, Mode::Off]]; let pair = Pair(x[1]);", "x");
}

#[test]
fn a_whole_array_starts_at_its_value() {
    // the port gives every element
    PortStart::assert(PARTS, "signal x: [Bit<Mode>; 2]; signal want: [Bit<Mode>; 2] = [Mode::Auto, Mode::Off]; let pair = Pair(x);", "x");
}

#[test]
fn a_field_of_a_bundle_starts_at_its_value() {
    // a field of a bundle that writes none is a carrier like any other
    PortStart::assert(PARTS, "signal x: Lane; signal want: Bit<Mode> = Mode::Auto; let source = Source(x.mode);", "x.mode");
}

#[test]
fn a_bundle_handed_whole_starts_at_its_value() {
    // `Producer` hands the field on to `Source`
    PortStart::assert(PARTS, "signal x: Lane; signal want: Bit<Mode> = Mode::Auto; let producer = Producer(x);", "x.mode");
}

#[test]
fn a_field_of_an_array_of_bundles_starts_at_its_value() {
    // the field of the second element, through `Producer`
    PortStart::assert(PARTS, "signal x: [Lane; 2]; signal want: [Bit<Mode>; 2] = [Mode::On, Mode::Auto]; let producer = Producer(x[1]);", "x.mode");
}

#[test]
fn several_modules_down_starts_at_its_value() {
    // two modules between, which write no value
    PortStart::assert(PARTS, "signal x: Bit<Mode>; signal want: Bit<Mode> = Mode::Auto; let far = Far(x);", "x");
}

#[test]
fn an_element_several_modules_down_starts_at_its_value() {
    // two modules between, over one element
    PortStart::assert(PARTS, "signal x: [Bit<Mode>; 2]; signal want: [Bit<Mode>; 2] = [Mode::On, Mode::Auto]; let far = Far(x[1]);", "x");
}

#[test]
fn a_row_several_modules_down_starts_at_its_value() {
    // `RowFar` has the row and hands its second element on
    PortStart::assert(PARTS, "signal x: [[Bit<Mode>; 2]; 2]; signal want: [[Bit<Mode>; 2]; 2] = [[Mode::On, Mode::On], [Mode::On, Mode::Auto]]; let row = RowFar(x[1]);", "x");
}

#[test]
fn a_generic_module_starts_at_its_value() {
    // the value the port writes reads the parameter `N`
    PortStart::assert(PARTS, "signal x: Bit<Mode>; signal want: Bit<Mode> = Mode::Auto; let chosen = Chosen::<2>(x);", "x");
}

#[test]
fn instances_made_in_generation_starts_at_its_value() {
    // an instance for each of the first two elements
    PortStart::assert(PARTS, "signal x: [Bit<Mode>; 3]; signal want: [Bit<Mode>; 3] = [Mode::Auto, Mode::Auto, Mode::On]; for k in 0..2 { let source = Source(x[k]); }", "x");
}

#[test]
fn a_placement_with_a_result_starts_at_its_value() {
    // the module is placed in the body of `Top`, and its port is `x` itself
    PortStart::assert(PARTS, "signal x: Bit<Mode>; signal want: Bit<Mode> = Mode::Auto; let y = Shaped(x, 1.0);", "x");
}

#[test]
fn an_element_of_a_placement_with_a_result_starts_at_its_value() {
    // one port writes a value and the other none
    PortStart::assert(PARTS, "signal x: [Bit<Mode>; 2]; signal want: [Bit<Mode>; 2] = [Mode::On, Mode::Auto]; let y = Shaped(x[1], 1.0); let z = Unwritten(x[0], 1.0);", "x");
}

#[test]
fn a_value_of_every_type_starts_at_what_the_port_writes() {
    // each type has a `Default` that is not the value the port writes, and the written value is not the zero bytes either
    let items = "#[derive(Repr, PartialEq)] enum Shape { Empty, Dot(u8), Box { wide: u8, high: u8 } }
impl Default for Shape { fn default() -> Self { Shape::Dot(9) } }
#[derive(Repr, PartialEq)] struct Point { low: u8, high: bool }
impl Default for Point { fn default() -> Self { Point { low: 9, high: false } } }
";
    let cases = [
        ("u8", "42"),
        ("f64", "2.5"),
        ("bool", "true"),
        ("Option<u8>", "Some(1)"),
        ("Shape", "Shape::Box { wide: 2, high: 3 }"),
        ("Point", "Point { low: 4, high: true }"),
        ("(Point, Option<u8>)", "(Point { low: 5, high: true }, Some(6))"),
        ("[Option<u8>; 2]", "[Some(7), None]"),
        ("Logic<4>", "logic(\"10z1\")"),
    ];
    for (value_type, value) in cases {
        let source = format!("{items}module Source(out d: Bit<{value_type}> = {value}) {{ }}\n");
        PortStart::assert(&source, &format!("signal x: Bit<{value_type}>; signal want: Bit<{value_type}> = {value}; let source = Source(x);"), "x");
        let element = format!("signal x: [Bit<{value_type}>; 2]; signal want: [Bit<{value_type}>; 2] = [{value}, {value}]; let low = Source(x[0]); let high = Source(x[1]);");
        PortStart::assert(&source, &element, "x");
    }
}

#[test]
fn an_array_starts_at_the_default_of_a_type_with_a_written_layout() {
    // §3.3.4: the `Default` is held as the levels `encode` gives for it, one element as another
    let items = "#[derive(PartialEq)] enum Gray { A, B, C }
impl Repr for Gray { const WIDTH: u32 = 2; fn encode(self) -> [bool; 2] { match self { Gray::A => [false, false], Gray::B => [true, false], Gray::C => [true, true] } }
fn decode(levels: [bool; 2]) -> Option<Gray> { if levels[0] { if levels[1] { Some(Gray::C) } else { Some(Gray::B) } } else if levels[1] { None } else { Some(Gray::A) } } }
impl Default for Gray { fn default() -> Self { Gray::C } }
";
    PortStart::assert(items, "signal two: [Bit<Gray>; 2]; signal x: Bit; signal want: Bit = true; x = two[0] == Gray::C && two[1] == Gray::C;", "x");
}

#[test]
fn a_signal_starts_at_the_default_of_its_type_however_it_is_written() {
    // §3.3.4: a variant with fields, by position and by name, a `default` of more than one statement, and a type that holds one of these
    let items = "#[derive(Repr, PartialEq)] enum Dotted { Empty, Dot(u8) }
impl Default for Dotted { fn default() -> Self { Dotted::Dot(9) } }
#[derive(Repr, PartialEq)] enum Boxed { Empty, Box { wide: u8, high: u8 } }
impl Default for Boxed { fn default() -> Self { Boxed::Box { wide: 2, high: 3 } } }
#[derive(Repr, PartialEq)] struct Counted { n: u8 }
impl Default for Counted { fn default() -> Self { let n = 6; Counted { n } } }
#[derive(Repr, PartialEq, Default)] struct Around { dotted: Dotted, counted: Counted }
";
    let cases = [
        ("Dotted", "Dotted::Dot(9)"),
        ("Boxed", "Boxed::Box { wide: 2, high: 3 }"),
        ("Counted", "Counted { n: 6 }"),
        ("Around", "Around { dotted: Dotted::Dot(9), counted: Counted { n: 6 } }"),
        ("(Dotted, Counted)", "(Dotted::Dot(9), Counted { n: 6 })"),
    ];
    for (value_type, value) in cases {
        PortStart::assert(items, &format!("signal x: Bit<{value_type}>; signal want: Bit<{value_type}> = {value};"), "x");
        PortStart::assert(items, &format!("signal x: [Bit<{value_type}>; 2]; signal want: [Bit<{value_type}>; 2] = [{value}; 2];"), "x");
    }
}

#[test]
fn a_carrier_of_a_type_parameter_starts_at_the_default_of_the_type_given() {
    // §3.3.4: nothing drives `y` of `Hold`, so it keeps the `Default` of the type `T` the module is given, which
    // no carrier of `Top` needs: a written `impl` of an enum, of a struct and of the library's `Logic`
    let items = "#[derive(Repr, PartialEq)] struct Point { low: u8, high: bool }
impl Default for Point { fn default() -> Self { Point { low: 9, high: false } } }
module Hold<T: Repr + Default>(in x: Bit<T>) -> T { signal y: Bit<T>; y }
";
    let cases = [("Mode", "Mode::Auto", "Mode::On"), ("Point", "Point { low: 4, high: true }", "Point { low: 9, high: false }"), ("Logic", "Logic::H", "Logic::X")];
    for (value_type, initial, default) in cases {
        let source = format!("{PARTS}{items}");
        PortStart::assert(&source, &format!("signal x: Bit<{value_type}> = {initial}; signal want: Bit<{value_type}> = {default}; let late = Hold(x);"), "late");
    }
}

#[test]
fn a_type_parameter_handed_down_starts_at_the_default_of_the_type_given() {
    // `Outer` hands its `T` on to `Hold`, which alone has a carrier of it with no initial value: the type is given at `Top` only
    let items = "module Hold<T: Repr + Default>(in x: Bit<T>) -> T { signal y: Bit<T>; y }
module Outer<T: Repr + Default>(in x: Bit<T>) -> T { let inner = Hold(x); inner }
";
    PortStart::assert(&format!("{PARTS}{items}"), "signal x: Bit<Mode> = Mode::Auto; signal want: Bit<Mode> = Mode::On; let late = Outer(x);", "late");
}

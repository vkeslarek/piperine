//! A bundle signal written inside generation (§7 rule 7, §8.2.23): it stands for its fields in each iteration, a name inside the
//! `for`s is the iteration's bundle and a name outside is the array of them, whatever declares, drives, connects or reads it, and
//! a bundle of an arm that was not elaborated is `E0342` (§8.2.24). An array of bundles starts, element by element, as a bundle alone
//! does. The values are worked out by hand.
#![cfg(unix)]

use piperine_api::{Failure, Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The runs of designs with bundles declared inside generation.
struct GeneratedBundles;

impl GeneratedBundles {
    /// The bundles and the modules every design uses.
    const ITEMS: &'static str = "struct Pipe { out q: Bit<u8> = 9, in d: Bit<u8> = 4 }
struct Cable { out q: Bit<u8> }
struct Link { out q: Bit<u8>, in d: Bit<u8> }
module Feed(p: Link) { n: u8 = 0; p.q = n + p.d; }
module Echo(p: flip Link) { n: u8 = 0; p.d = n; }
module Watch(in p: Pipe) { }
module Bank(p: [Cable; 2]) { p[0].q = 21; p[1].q = 22; }
";

    /// The codes and messages of `failure`.
    fn message(failure: Failure) -> String {
        match failure {
            Failure::Diagnostics { found, .. } => found.iter().map(|one| format!("{}: {}", one.diagnostic.code, one.diagnostic.message)).collect::<Vec<_>>().join("\n"),
            other => other.to_string(),
        }
    }

    /// The session of a transient of 4 ns that prints `y0`, `y1`, … (`signals` of them) of the design whose items after the shared
    /// ones are `text`, or the text of its refusal.
    fn session(text: &str, signals: usize) -> Result<Session, String> {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("generated_bundles.msl");
        std::fs::write(&file, format!("{}{text}", GeneratedBundles::ITEMS)).expect("the design is written");
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), print: (0..signals).map(|at| format!("y{at}")).collect(), stop: Some(4e-9), ..RequestOverrides::default() };
        let project = Project::file(&file).map_err(GeneratedBundles::message)?;
        let spec = project.request(None, &overrides).map_err(GeneratedBundles::message)?;
        Session::open(&project, &spec, &CompileCache::shared().settings()).map_err(GeneratedBundles::message)
    }

    /// Checks the value of the signals `y0`, `y1`, … of the top of `text` after 4 ns.
    fn values(text: &str, expected: &[u8]) {
        let mut session = GeneratedBundles::session(text, expected.len()).unwrap_or_else(|refusal| panic!("{text}: {refusal}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{text}: {failure}"));
        let last = table.rows.last().expect("the last row");
        let found: Vec<TableCell> = last[last.len() - expected.len()..].to_vec();
        let expected: Vec<TableCell> = expected.iter().map(|value| TableCell::Integer(i128::from(*value))).collect();
        assert_eq!(found, expected, "{text}");
    }

    /// Checks that `text` is refused with `code`.
    fn refused(text: &str, code: &str) {
        match GeneratedBundles::session(text, 0) {
            Ok(_) => panic!("accepted: {text}"),
            Err(refusal) => assert!(refusal.contains(code), "{text}: {refusal}"),
        }
    }
}

#[test]
fn a_field_read_outside_the_loop_is_the_element_of_its_iteration() {
    GeneratedBundles::values("module Top() { for k in 0..2 { signal s: Pipe; } signal y0: Bit<u8>; signal y1: Bit<u8>; y0 = s[1].q; y1 = s[0].d; }", &[9, 4]);
}

#[test]
fn a_definition_inside_the_loop_drives_the_bundle_of_its_iteration() {
    GeneratedBundles::values(
        "module Top() { for k in 0..3 { signal s: Cable; signal t: Bit<u8>; s.q = (k as u8) + 10; t = s.q + 1; } signal y0: Bit<u8>; signal y1: Bit<u8>; signal y2: Bit<u8>; signal y3: Bit<u8>;
         y0 = s[0].q; y1 = s[1].q; y2 = s[2].q; y3 = t[2]; }",
        &[10, 11, 12, 13],
    );
}

#[test]
fn a_definition_outside_the_loop_drives_the_element_it_names() {
    GeneratedBundles::values(
        "module Top() { for k in 0..2 { signal s: Cable; } s[0].q = 5; s[1].q = 6; signal y0: Bit<u8>; signal y1: Bit<u8>; y0 = s[0].q; y1 = s[1].q; }",
        &[5, 6],
    );
}

#[test]
fn nested_loops_nest_the_array_of_bundles() {
    GeneratedBundles::values(
        "module Top() { for i in 0..2 { for j in 0..3 { signal s: Cable; s.q = ((10 * i + j) as u8); } signal w: Bit<u8>; w = s[2].q; }
         signal y0: Bit<u8>; signal y1: Bit<u8>; signal y2: Bit<u8>; signal y3: Bit<u8>; y0 = s[1][2].q; y1 = s[0][1].q; y2 = w[1]; y3 = w[0]; }",
        &[12, 1, 12, 2],
    );
}

#[test]
fn an_array_of_bundles_in_a_loop_has_its_own_levels_inside_those_of_the_loop() {
    GeneratedBundles::values(
        "module Top() { for i in 0..2 { signal s: [Cable; 3]; s[0].q = (i as u8) + 30; s[1].q = (i as u8) + 40; s[2].q = (i as u8) + 50; signal w: Bit<u8>; w = s[1].q; }
         signal y0: Bit<u8>; signal y1: Bit<u8>; signal y2: Bit<u8>; signal y3: Bit<u8>; y0 = s[1][2].q; y1 = s[0][0].q; y2 = w[1]; y3 = s[1][0].q; }",
        &[51, 30, 41, 31],
    );
}

#[test]
fn a_bundle_is_connected_inside_its_loop_and_outside() {
    // `q = n + d`, the consumer gives `d`
    GeneratedBundles::values(
        "module Top() { for k in 0..2 { signal s: Link; let f = Feed { n: (k as u8) + 1 }(s); let e = Echo { n: 10 * ((k as u8) + 1) }(s); }
         signal y0: Bit<u8>; signal y1: Bit<u8>; y0 = s[0].q; y1 = s[1].q; }",
        &[11, 22],
    );
    GeneratedBundles::values(
        "module Top() { for k in 0..2 { signal s: Link; } let f = Feed { n: 1 }(s[1]); let e = Echo { n: 10 }(s[1]); let g = Feed { n: 2 }(s[0]); let h = Echo { n: 4 }(s[0]);
         signal y0: Bit<u8>; signal y1: Bit<u8>; y0 = s[0].q; y1 = s[1].q; }",
        &[6, 11],
    );
    GeneratedBundles::values("module Top() { for k in 0..2 { signal s: Cable; } let b = Bank(s); signal y0: Bit<u8>; signal y1: Bit<u8>; y0 = s[0].q; y1 = s[1].q; }", &[21, 22]);
    GeneratedBundles::values("module Top() { for k in 0..2 { signal s: [Cable; 2]; let b = Bank(s); } signal y0: Bit<u8>; signal y1: Bit<u8>; y0 = s[1][0].q; y1 = s[0][1].q; }", &[21, 22]);
}

#[test]
fn an_element_of_an_array_of_bundles_starts_as_a_bundle_alone_does() {
    // `q` starts at 9 and `d` at 4 in `one` and in every element; the commit moves `s[1][0].q` alone; a field that is an array starts at its own
    GeneratedBundles::values(
        "struct Row { out w: [Bit<u8>; 2] = [5, 6], out v: Bit<u8> = 3 }
module Top() { signal one: Pipe; signal s: [[Pipe; 2]; 2]; signal r: [Row; 2];
         signal y0: Bit<u8>; signal y1: Bit<u8>; signal y2: Bit<u8>; signal y3: Bit<u8>; signal y4: Bit<u8>; signal y5: Bit<u8>; signal y6: Bit<u8>; signal y7: Bit<u8> = 0;
         y0 = one.q; y1 = s[1][0].q; y2 = s[1][1].q; y3 = s[0][1].d; y4 = r[1].w[0]; y5 = r[1].w[1]; y6 = r[0].v; }
digital for Top { on init() { y7 <- s[1][0].q; } on at(1n) { s[1][0].q <- 7; } }",
        &[9, 7, 9, 4, 5, 6, 3, 9],
    );
}

#[test]
fn a_reaction_commits_and_reads_the_element_it_names() {
    GeneratedBundles::values(
        "module Top() { for k in 0..2 { signal s: Pipe; } signal y0: Bit<u8> = 0; signal y1: Bit<u8>; signal y2: Bit<u8>; y1 = s[1].q; y2 = s[0].q; }
digital for Top { on at(1n) { s[1].q <- 7; } on at(2n) { y0 <- s[1].q + s[0].q; } }",
        &[16, 7, 9],
    );
}

#[test]
fn a_continuous_field_is_a_node_of_each_iteration() {
    GeneratedBundles::values(
        "struct Wire { p: Electrical }
module Hold(w: Wire) { e: f64 = 0.0; }
analog for Hold { v(w.p, gnd) +> e; }
module Top() { for k in 0..2 { signal s: Wire; let h = Hold { e: (k as f64) + 1.0 }(s); } signal y0: Bit<u8> = 0; signal y1: Bit<u8> = 0; }
digital for Top { on at(2n) { y0 <- if v(s[1].p) > 1.5 { 1 } else { 2 }; y1 <- if v(s[0].p) > 1.5 { 1 } else { 2 }; } }",
        &[1, 2],
    );
}

#[test]
fn a_bundle_of_a_taken_arm_is_one_bundle() {
    GeneratedBundles::values(
        "module Top() { wide: bool = true; if wide { signal s: Link; s.q = 3; let e = Echo { n: 8 }(s); } signal y0: Bit<u8>; signal y1: Bit<u8>; y0 = s.q; y1 = s.d; }",
        &[3, 8],
    );
}

#[test]
fn a_generated_bundle_of_a_placed_child_is_its_own() {
    GeneratedBundles::values(
        "module Inner(out o: Bit<u8>) { base: u8 = 0; for k in 0..2 { pub signal s: Cable; s.q = base + (k as u8); } o = s[1].q; }
module Top() { signal y0: Bit<u8>; signal y1: Bit<u8>; signal y2: Bit<u8>; let a = Inner { base: 60 }(y0); let b = Inner { base: 70 }(y1); y2 = b.s[0].q; }",
        &[61, 71, 70],
    );
}

#[test]
fn a_bundle_of_an_arm_that_was_not_elaborated_is_e0342() {
    let declared = "module Top() { wide: bool = false; if wide { signal s: Pipe; } signal y0: Bit<u8>;";
    GeneratedBundles::refused(&format!("{declared} y0 = s.q; }}"), "E0342");
    GeneratedBundles::refused(&format!("{declared} y0 = 1; let w = Watch(s); }}"), "E0342");
    GeneratedBundles::refused(&format!("{declared} y0 = 1; }}\ndigital for Top {{ on at(1n) {{ s.q <- 1; }} }}"), "E0342");
    GeneratedBundles::refused("module Top() { wide: bool = false; if wide { signal s: Cable; } s.q = 1; }", "E0342");
    GeneratedBundles::refused("module Top() { for k in 0..2 { signal s: Pipe; } signal y0: Bit<u8>; y0 = s[2].q; }", "E0342");
}

#[test]
fn a_field_of_one_iteration_has_one_driver() {
    GeneratedBundles::refused("module Top() { for k in 0..2 { signal s: Link; s.q = 1; let f = Feed(s); let e = Echo(s); } }", "E0220");
    GeneratedBundles::refused("module Top() { for k in 0..2 { signal s: Cable; s.q = 1; } s[1].q = 2; }", "E0335");
}

//! Live runs: the rows every analysis hands the host's sink as it makes them, what a stopped or failed run keeps of them,
//! and a transient suspended and gone on with beside one never suspended. One design serves every case.

mod sinks;
mod stopped;
mod suspended;

use piperine_api::{Project, RequestOverrides, RunSpec, Session, SessionState};
use piperine_parity::compile_cache::CompileCache;

use sinks::Live;

/// An RC low pass behind a source with a small-signal stimulus, a noisy resistor, and a clock whose edges are records; and two
/// designs beside it: the low pass with nothing digital, and one with no continuous unknown.
const DESIGN: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\n\
analog for Resistor { i(p, n) +> v(p, n) / r + white_noise(1.0e-18); }\n\
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }\n\
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n\
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\n\
analog for Vsource { v(p, n) +> dc + ac_stim(1.0); }\n\
module Clock(out clk: Bit = false) {}\n\
digital for Clock { on clk.changed() { clk <- !clk after 100n; } }\n\
module Counter(in clk: Bit) {}\n\
digital for Counter { on clk.rise() { emit(\"edge\", t: now()); } }\n\
module Top() {\n signal a: Electrical;\n signal b: Electrical;\n signal clk: Bit;\n signal pair: [Bit; 2] = [false; 2];\n\
 let v1 = Vsource(a, gnd);\n let r1 = Resistor(a, b) { r: 1k };\n let c1 = Capacitor(b, gnd) { c: 1n };\n\
 let osc = Clock(clk);\n let counter = Counter(clk);\n}\n\
module Rc() {\n signal a: Electrical;\n signal b: Electrical;\n\
 let v1 = Vsource(a, gnd);\n let r1 = Resistor(a, b) { r: 1k };\n let c1 = Capacitor(b, gnd) { c: 1n };\n}\n\
module Shift(out y: Bit = false) { n: u8 = 0; }\n\
digital for Shift { on y.changed() {} }\n\
module Logic() {\n signal y: Bit;\n let s = Shift(y);\n}\n";

/// The design on disk, and the sessions over it.
struct Bench {
    /// Where the design and the files the runs write are.
    directory: tempfile::TempDir,
    /// The project of the design.
    project: Project,
}

impl Bench {
    /// The design, written.
    fn new() -> Bench {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("live.msl");
        std::fs::write(&file, DESIGN).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        Bench { directory, project }
    }

    /// The request of `analysis` with `overrides`.
    fn request(&self, analysis: &str, overrides: RequestOverrides) -> RunSpec {
        let top = overrides.top.clone().unwrap_or_else(|| "Top".into());
        let overrides = RequestOverrides { top: Some(top), analysis: Some(analysis.into()), ..overrides };
        self.project.request(None, &overrides).unwrap_or_else(|f| panic!("{analysis}: {f}"))
    }

    /// A session of `spec`.
    fn open(&self, spec: &RunSpec) -> Session {
        Session::open(&self.project, spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The print list `entries`.
    fn print(entries: &[&str]) -> Vec<String> {
        entries.iter().map(|entry| entry.to_string()).collect()
    }

    /// Each analysis that is no transient, with the keys that make it run here.
    fn analyses() -> Vec<(&'static str, RequestOverrides)> {
        let print = || Bench::print(&["b"]);
        let sweep = || RequestOverrides { from: Some(1e3), to: Some(1e6), per_decade: Some(2), print: print(), ..RequestOverrides::default() };
        let transfer = || RequestOverrides { input: Some("v1".into()), output: Some("b".into()), ..RequestOverrides::default() };
        vec![
            ("op", RequestOverrides { print: print(), ..RequestOverrides::default() }),
            ("dc", RequestOverrides { sweep: Some("v1.dc".into()), from: Some(0.0), to: Some(4.0), step: Some(1.0), print: print(), gradients: vec!["r1.r".into()], ..RequestOverrides::default() }),
            ("ac", sweep()),
            ("noise", RequestOverrides { print: Vec::new(), output: Some("b".into()), input: Some("v1".into()), ..sweep() }),
            ("sp", RequestOverrides { print: Vec::new(), ports: Some(vec!["a".into(), "b".into()]), z0: Some(vec![50.0]), ..sweep() }),
            ("tf", transfer()),
            ("pz", transfer()),
            ("sens", RequestOverrides { print: print(), with_respect_to: vec!["r1.r".into(), "v1.dc".into()], ..RequestOverrides::default() }),
            ("pss", RequestOverrides { top: Some("Rc".into()), period: Some(200e-9), print: print(), ..RequestOverrides::default() }),
        ]
    }
}

#[test]
fn each_analysis_hands_the_rows_of_its_table() {
    // LF-L1, LF-L2: the columns once, then every row of the table, in order; the session holds the same table
    let bench = Bench::new();
    for (analysis, overrides) in Bench::analyses() {
        let mut session = bench.open(&bench.request(analysis, overrides));
        let mut sink = Live::default();
        let table = session.run(&mut sink).unwrap_or_else(|f| panic!("{analysis}: {f}"));
        assert!(!table.rows.is_empty(), "{analysis}");
        assert_eq!(sink.columns, vec![table.columns.clone()], "{analysis}");
        assert_eq!(sink.rows, table.rows, "{analysis}");
        assert_eq!(session.table(), &table, "{analysis}");
        assert!(matches!(session.state(), SessionState::Finished(_)), "{analysis}");
    }
}

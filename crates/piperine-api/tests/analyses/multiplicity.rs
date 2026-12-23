//! `InstanceMultiplicity` in an analysis (Part III §8.5.6): a `count` that is no number of copies ends it, and the unit a
//! `tf` or a `pz` run excites its input with is not multiplied (§8.3).

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `Top`: 1 mA into `r1`, a 1 kOhm resistor of `1 / share` copies.
const SOURCE: &str = "module Drive(p: Electrical) {}\nanalog for Drive { i(p, gnd) +> -1m; }\n\
    module R(p: Electrical) { share: f64 = 1.0; }\nimpl InstanceMultiplicity for R { fn count(self) -> f64 { 1.0 / self.share } }\nanalog for R { i(p, gnd) +> v(p, gnd) / 1k; }\n\
    module Top() {\n    signal a: Electrical;\n    let d1 = Drive(a);\n    let r1 = R(a);\n}\n";

/// `Top`: `copies` sources of 1 mA side by side into 1 kOhm and 1 uF to ground.
const PARALLEL_SOURCES: &str = "use std::spice::source::CurrentSource;\n\
    module Load(p: Electrical) { signal q: Charge; }\nanalog for Load { charge(q) +> 1u * v(p, gnd); i(p, gnd) +> v(p, gnd) / 1k + ddt(q); }\n\
    module Top() {\n    copies: f64 = 1.0;\n    signal a: Electrical;\n    let i1 = CurrentSource(gnd, a) { dc: Some(1m), m: Some(copies) };\n    let load = Load(a);\n}\n";

/// A run of `SOURCE` or of `PARALLEL_SOURCES`.
struct CountRun;

impl CountRun {
    /// The outcome of the operating point with `r1.share` set to `share`.
    fn outcome(share: f64) -> Result<(), Failure> {
        let overrides = RequestOverrides { analysis: Some("op".into()), print: vec!["a".into()], params: vec![("r1.share".into(), share)], ..RequestOverrides::default() };
        CountRun::table(SOURCE, overrides).map(|_| ())
    }

    /// The table of a run of the `Top` of `source`.
    fn table(source: &str, overrides: RequestOverrides) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("count.msl");
        std::fs::write(&file, source).expect("write");
        let project = ApiProject::file(&file)?;
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides })?;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(Rc::new(RefCell::new(Ignore)))
    }

    /// The numbers of the table of `analysis` over `PARALLEL_SOURCES` with `copies` sources, row by row.
    fn numbers(copies: f64, analysis: &str, asked: RequestOverrides) -> Vec<f64> {
        let overrides = RequestOverrides { analysis: Some(analysis.into()), params: vec![("Top.copies".into(), copies)], ..asked };
        let table = CountRun::table(PARALLEL_SOURCES, overrides).unwrap_or_else(|f| panic!("{analysis} of {copies} copies: {f}"));
        table.rows.iter().flatten().filter_map(|cell| if let TableCell::Real(value) = cell { Some(*value) } else { None }).collect()
    }
}

#[test]
fn inst01_ac6_count_not_finite_positive_run_e0105() {
    CountRun::outcome(0.5).unwrap_or_else(|f| panic!("two copies: {f}"));
    // -1 copies, and 1 / 0 of them
    for share in [-1.0, 0.0] {
        let failure = CountRun::outcome(share).expect_err("the run must fail");
        let text = failure.to_string();
        assert!(matches!(failure, Failure::Host { code: "E0105", .. }), "share {share}: {text}");
        assert!(text.contains("Top.r1"), "the instance: {text}");
        assert!(text.contains("InstanceMultiplicity"), "the cause: {text}");
    }
}

#[test]
fn the_unit_a_transfer_excites_a_current_source_with_is_not_multiplied() {
    // §8.3, T791: 1 A enters `a` whatever the number of copies, as `.tf` and `.pz` of ngspice-47 stamp 1 at the two nodes of the source
    // (`tfanal.c`, `cktpzld.c`; its `.tf` prints 1000 three times at `m=1` and at `m=3`): the gain and both resistances are 1 kOhm, and
    // the one pole is -1 / (1 kOhm * 1 uF)
    let transfer = || RequestOverrides { input: Some("i1".into()), output: Some("a".into()), ..RequestOverrides::default() };
    for copies in [1.0, 3.0] {
        // the copies do count in the circuit itself: 1 mA each into 1 kOhm
        let point = CountRun::numbers(copies, "op", RequestOverrides { print: vec!["a".into()], ..RequestOverrides::default() });
        assert!(point.len() == 1 && (point[0] - copies).abs() < 1e-6, "{copies} copies: {point:?}");
        let gains = CountRun::numbers(copies, "tf", transfer());
        assert!(gains.len() == 3 && gains.iter().all(|value| (value - 1e3).abs() < 1e-6), "{copies} copies: {gains:?}");
        let pole = CountRun::numbers(copies, "pz", transfer());
        assert!(pole.len() == 2 && (pole[0] + 1e3).abs() < 1e-6 && pole[1] == 0.0, "{copies} copies: {pole:?}");
    }
}

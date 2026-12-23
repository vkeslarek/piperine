//! The values of a param of closure type called in the `analog` block, each computed by hand, of a
//! commit to an element a run-time index chooses, and of a drive whose definition loops at run time.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, ApiRecordField, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::{Ignore, Kept};

/// A design written to a directory of its own and run.
struct WrittenDesign;

impl WrittenDesign {
    /// The outcome of running `source` under `overrides`, and the records it emitted.
    fn run(source: &str, overrides: RequestOverrides) -> (Result<Table, Failure>, Vec<f64>) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("design.msl");
        std::fs::write(&file, source).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let kept = Rc::new(RefCell::new(Kept(Vec::new())));
        let silent = Rc::new(RefCell::new(Ignore));
        let transient = overrides.analysis.as_deref() == Some("transient");
        let outcome = Session::open(&project, &spec, &CompileCache::shared().settings()).and_then(|mut session| match transient {
            true => session.run(kept.clone()),
            false => session.run(silent),
        });
        let values = kept.borrow().0.iter().flat_map(|record| record.fields.iter().map(|(_, field)| match field {
            ApiRecordField::Real(value) => *value,
            other => panic!("a real field, found {other:?}"),
        })).collect();
        (outcome, values)
    }
}

/// `v(o)` of the device whose `analog` block contributes `of` into a 1 ohm load, `c` held at 3 V and `k` at 2.
struct ClosureDevice;

impl ClosureDevice {
    fn output(of: &str) -> f64 {
        let source = format!(
            "module Dev<F: Fn(f64) -> f64>(o: Electrical, c: Electrical) {{ f: F; }}\nanalog<F> for Dev<F> {{ i(o) +> {of}; }}\n\
             module Load(p: Electrical) {{}}\nanalog for Load {{ i(p) +> v(p); }}\n\
             module Vsource(p: Electrical) {{ dc: f64 = 3.0; }}\nanalog for Vsource {{ v(p) +> dc; }}\n\
             module Top() {{ k: f64 = 2.0; signal c: Electrical; signal o: Electrical; let s = Vsource(c); let d = Dev(o, c) {{ f: |x: f64| k * x * x }}; let r = Load(o); }}\n"
        );
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["o".into()], ..RequestOverrides::default() };
        let table = WrittenDesign::run(&source, overrides).0.unwrap_or_else(|f| panic!("{f}"));
        match &table.rows[0][1] {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }
}

/// `i(o)` of the device and of the load sum to 0, so `v(o)` is the negated contribution: `-k x^2` = -18, and with the partial
/// `ddx(f(v(c)), v(c))` = `2 k x` = 12 contributed, -12.
#[test]
fn a_closure_param_called_with_a_probe_gives_its_value_and_its_partial() {
    for (of, wanted) in [("f(v(c))", -18.0), ("ddx(f(v(c)), v(c))", -12.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("closure param", of, Coordinate::OperatingPoint), wanted, ClosureDevice::output(of));
    }
}

/// `mem[addr as usize] <- 7` at `addr = 2` commits to element 2 alone (7), and an index past the array fails the run with
/// `E0105`, a literal one included.
#[test]
fn a_commit_through_a_run_time_index_writes_the_chosen_element() {
    let memory = |commit: &str| format!(
        "module Top() {{ signal addr: Bit<u8> = 2; signal mem: [Bit<u8>; 4] = [0; 4]; }}\n\
         digital for Top {{ on at(1u) {{ {commit} }} on at(2u) {{ emit(\"r\", g: mem[2] as f64 + 10.0 * mem[1] as f64); }} }}\n"
    );
    let overrides = || RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(3e-6), ..RequestOverrides::default() };
    let (outcome, records) = WrittenDesign::run(&memory("mem[addr as usize] <- 7;"), overrides());
    outcome.unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(records, [7.0]);
    for commit in ["mem[7] <- 7;", "mem[addr as usize + 2] <- 7;"] {
        let failure = WrittenDesign::run(&memory(commit), overrides()).0.err().unwrap_or_else(|| panic!("`{commit}` must fail"));
        assert!(matches!(&failure, Failure::Host { code, .. } if code.to_string() == "E0105"), "{failure}");
    }
}

/// A drive whose definition is a loop, run again when the signal it reads changes: at `a = 5` the `for` gives `0 + 1 + 2 + 5`
/// = 8 and the `loop` gives `a + 1` = 6; after `a <- 9`, 12 and 10.
#[test]
fn a_loop_inside_a_drive_runs_at_each_change_of_what_it_reads() {
    let source = "module Top() { signal a: Bit<u8> = 5; signal d: Bit<u8>; signal e: Bit<u8>;\n\
         d = { let s = 0u8; for k in 0u8..3u8 { s += k; } s + a };\n\
         e = { let i = 0u8; loop { i += 1u8; if i > a { break i; } } };\n}\n\
         digital for Top { on at(1u) { emit(\"r\", d: d as f64, e: e as f64); a <- 9; } on at(2u) { emit(\"r\", d: d as f64, e: e as f64); } }\n";
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(3e-6), ..RequestOverrides::default() };
    let (outcome, records) = WrittenDesign::run(source, overrides);
    outcome.unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(records, [8.0, 6.0, 12.0, 10.0]);
}

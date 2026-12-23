//! What a host reads through the path of an anonymous instance (§21 rule 3, GEN-03): the items of one that exists, and `E0801` for the
//! position of a placement a `const` choice pruned, which stays a gap.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `Top`: a 1 V source, and a load and an operator placed in each arm of a choice whose first arm is not taken.
const DESIGN: &str = "const FIRST: bool = false;\nmodule Source(p: Electrical) {}\nanalog for Source { v(p, gnd) +> 1.0; }\n\
    module Load(p: Electrical) { r: f64 = 1k; signal held: [Bit<u8>; 2] = [7, 9]; }\nanalog for Load { i(p, gnd) +> v(p, gnd) / r; }\n\
    module Gain(x: f64) -> f64 { signal y: State; potential(y) }\nanalog for Gain { flow(y) +> potential(y) - 2.0 * x; }\n\
    module Top() {\n    signal a: Electrical;\n    signal o: Electrical;\n    let source = Source(a);\n    let chosen = if FIRST { Load(a) } else { Load(a) { r: 2k } };\n}\n\
    analog for Top { let g = if FIRST { Gain(v(a)) } else { Gain(3.0 * v(a)) }; v(o, gnd) +> g; }\n";

/// A run of `DESIGN`.
struct GapRun;

impl GapRun {
    /// The cells of `print` at the operating point, with `param` set when it is given.
    fn cells(print: &[&str], param: Option<&str>) -> Result<Vec<TableCell>, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("gap.msl");
        std::fs::write(&file, DESIGN).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let params = param.map(|path| (path.to_string(), 2000.0)).into_iter().collect();
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: print.iter().map(|name| name.to_string()).collect(), params, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides)?;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        let table = session.run(Rc::new(RefCell::new(Ignore)))?;
        Ok(table.rows.into_iter().map(|mut row| row.remove(1)).collect())
    }

    /// The message of the `E0801` that refuses `print` with `param`.
    fn refusal(print: &[&str], param: Option<&str>) -> String {
        match GapRun::cells(print, param) {
            Err(Failure::Host { code: "E0801", message }) => message,
            other => panic!("E0801 for {print:?} {param:?}, found {other:?}"),
        }
    }
}

#[test]
fn gen03_ac4_placement_pruned_eval_06_k_stay_gap() {
    // GEN-03 AC 4: the arm taken keeps position 1: 1 V over 2 kOhm, 2 * 3 * 1 V at the node of the operator, a leaf of a carrier
    let cells = GapRun::cells(&["i(Load#[1])", "Gain#[1].y", "Top.Load#[1].held[1]"], None).unwrap_or_else(|f| panic!("{f}"));
    for (cell, expected) in cells[..2].iter().zip([0.5e-3, 6.0]) {
        assert!(matches!(cell, TableCell::Real(value) if (value - expected).abs() < 1e-9), "{cells:?}, expected {expected}");
    }
    assert_eq!(cells[2], TableCell::Integer(9));
    // position 0 is the pruned placement, whatever the host names below it
    for name in ["i(Load#[0])", "Gain#[0].y", "Top.Load#[0].held"] {
        let message = GapRun::refusal(&[name], None);
        assert!(message.contains("`const` choice") && message.contains("of `Top`"), "{message}");
    }
    let message = GapRun::refusal(&["a"], Some("Load#[0].r"));
    assert!(message.contains("`Load#[0]`") && message.contains("`const` choice"), "{message}");
    // a position no placement has is no gap
    let message = GapRun::refusal(&["Gain#[2].y"], None);
    assert!(!message.contains("`const` choice"), "{message}");
}

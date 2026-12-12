//! The `where` of a param that an inlined placement defers (GAPS L101, verification V3-2): a value over a param of the placer does
//! not fold, so the placement reads it in place, and its `where` is judged when the run starts (`E0317`), as the `where` of a
//! placement that keeps its body is judged at elaboration. A `--param` of the placer's param is judged before the run (`E0802`,
//! the write refused by the `where` condition).

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The source `u` of `dc` volts, the module `Scale` that has a result and a `where` on its param `k`, and `ScaleUser`, which places
/// it with `k` given as its own param `g`, whose default is `GAIN`.
struct ScaleDesign;

impl ScaleDesign {
    /// The design whose `ScaleUser` has `g = gain`.
    fn with(gain: &str) -> String {
        format!(
            "pub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}\nanalog for Vsource {{ v(p, n) +> dc; }}\n\
             module Scale(x: f64) -> f64 {{ k: f64 where k > 0.0; x * k }}\n\
             module ScaleUser(i: Electrical, o: Electrical) {{ g: f64 = {gain}; }}\n\
             analog for ScaleUser {{ v(o, gnd) +> Scale(v(i, gnd)) {{ k: g }}; }}\n\
             module Top() {{ signal a: Electrical; signal y: Electrical; let s = Vsource(a, gnd); let u = ScaleUser(a, y); }}\n"
        )
    }

    /// The design whose `Line` has `c = capacitance`: a `laplace_nd` whose denominator `[1.0, r * c]` must not end in zero.
    fn line(capacitance: &str) -> String {
        format!(
            "pub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}\nanalog for Vsource {{ v(p, n) +> dc; }}\n\
             module Line(i: Electrical, o: Electrical) {{ r: f64 = 1k; c: f64 = {capacitance}; let tau = r * c; }}\n\
             analog for Line {{ v(o, gnd) +> laplace_nd::<1, 2>(v(i, gnd)) {{ num: [1.0], den: [1.0, tau] }}; }}\n\
             module Top() {{ signal a: Electrical; signal y: Electrical; let s = Vsource(a, gnd); let line = Line(a, y); }}\n"
        )
    }

    /// The operating point of `design`'s `Top`, printing `y`, with the `--param` pairs `params`.
    fn run(design: &str, params: &[(&str, &str)]) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("deferred.msl");
        std::fs::write(&file, design).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let param_texts = params.iter().map(|(path, text)| (path.to_string(), text.to_string())).collect();
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["y".into()], param_texts, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(Rc::new(RefCell::new(Ignore)))
    }

    /// The value of `Top.y` in `table`.
    fn output(table: &Table) -> f64 {
        let row = table.rows.iter().find(|row| row[0] == TableCell::Text("Top.y".into())).unwrap_or_else(|| panic!("no row Top.y in {table:?}"));
        match &row[1] {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The text of the failure `result` is, which must name `needle`.
    fn failure_naming(result: Result<Table, Failure>, needle: &str) -> String {
        let text = result.expect_err("the run must be refused").to_string();
        assert!(text.contains("E0317") || text.contains("E0802"), "the `where` is the cause: {text}");
        assert!(text.contains(needle), "{needle} is named: {text}");
        text
    }
}

#[test]
fn v3_2_a_deferred_param_whose_where_is_false_refuses_the_run_with_e0317() {
    // `Scale(v(i)) { k: g }` with `g = -2`: `k > 0.0` is false, as for `Res { r: rr }` with `rr = -1` (E0317)
    let text = ScaleDesign::failure_naming(ScaleDesign::run(&ScaleDesign::with("-2.0"), &[]), "u.");
    assert!(text.contains("E0317"), "{text}");
}

#[test]
fn v3_2_a_deferred_param_whose_where_holds_runs() {
    let table = ScaleDesign::run(&ScaleDesign::with("3.0"), &[]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ScaleDesign::output(&table) - 3.0).abs() < 1e-9, "{table:?}");
}

#[test]
fn v3_2_a_param_flag_that_makes_a_deferred_where_false_is_refused_and_one_that_keeps_it_true_is_read() {
    // `--param u.g=-5` breaks `k > 0.0`; `--param u.g=5` reads in place: 5
    let design = ScaleDesign::with("3.0");
    ScaleDesign::failure_naming(ScaleDesign::run(&design, &[("u.g", "-5")]), "u.g");
    let table = ScaleDesign::run(&design, &[("u.g", "5")]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ScaleDesign::output(&table) - 5.0).abs() < 1e-9, "{table:?}");
}

#[test]
fn v3_2_a_laplace_denominator_that_ends_in_zero_is_refused() {
    // `den: [1.0, tau]` with `tau = r * c`: `den[D - 1] != 0.0` is false at `c = 0`, by default and by `--param line.c=0`
    ScaleDesign::failure_naming(ScaleDesign::run(&ScaleDesign::line("0.0"), &[]), "line.");
    let design = ScaleDesign::line("1.0e-9");
    let table = ScaleDesign::run(&design, &[]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ScaleDesign::output(&table) - 1.0).abs() < 1e-9, "{table:?}");
    ScaleDesign::failure_naming(ScaleDesign::run(&design, &[("line.c", "0")]), "line.c");
}

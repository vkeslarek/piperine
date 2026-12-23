//! The `where` of a param that an inlined placement defers (GAPS L101, verification V3-2): a value over a param of the placer does
//! not fold, so the placement reads it in place, and its `where` is judged at elaboration over the defaults of the placer's params
//! (`E0317`, naming the param whose `where` is false), as the `where` of a placement that keeps its body is. It is judged again
//! when a `--param` changes a param it reads (`E0802`, the write refused by the `where` condition).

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
        let failure = result.expect_err("the run must be refused");
        // an elaboration refusal carries its diagnostics; any other failure is told by its text
        let text = match &failure {
            Failure::Diagnostics { found, .. } => found.iter().map(|d| format!("{}: {}", d.diagnostic.code, d.diagnostic.message)).collect::<Vec<_>>().join("\n"),
            other => other.to_string(),
        };
        assert!(text.contains("E0317") || text.contains("E0802"), "the `where` is the cause: {text}");
        assert!(text.contains(needle), "{needle} is named: {text}");
        text
    }
}

#[test]
fn a_deferred_param_whose_where_is_false_refuses_the_run_with_e0317() {
    // `Scale(v(i)) { k: g }` with `g = -2`: `k > 0.0` is false, as for `Res { r: rr }` with `rr = -1` (E0317)
    // the message names the param whose `where` failed, `k` of `Scale`, and its value, not a param of the placer
    let text = ScaleDesign::failure_naming(ScaleDesign::run(&ScaleDesign::with("-2.0"), &[]), "ScaleUser.Scale#[0].k");
    assert!(text.contains("E0317") && text.contains("-2"), "{text}");
    assert!(!text.contains("check:"), "{text}");
}

#[test]
fn a_deferred_param_whose_where_holds_runs() {
    let table = ScaleDesign::run(&ScaleDesign::with("3.0"), &[]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ScaleDesign::output(&table) - 3.0).abs() < 1e-9, "{table:?}");
}

#[test]
fn a_param_flag_that_makes_a_deferred_where_false_is_refused_and_one_that_keeps_it_true_is_read() {
    // `--param u.g=-5` breaks `k > 0.0`; `--param u.g=5` reads in place: 5
    let design = ScaleDesign::with("3.0");
    // the refusal names the check by the param it judges, `k` of `Scale`, not by the placer's `g` or its first param
    let text = ScaleDesign::failure_naming(ScaleDesign::run(&design, &[("u.g", "-5")]), "u.g");
    assert!(text.contains("where condition Top.u.Scale#[0].k is false"), "{text}");
    let table = ScaleDesign::run(&design, &[("u.g", "5")]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ScaleDesign::output(&table) - 5.0).abs() < 1e-9, "{table:?}");
}

#[test]
fn a_laplace_denominator_that_ends_in_zero_is_refused() {
    // `den: [1.0, tau]` with `tau = r * c`: `den[D - 1] != 0.0` is false at `c = 0`, by default and by `--param line.c=0`
    let text = ScaleDesign::failure_naming(ScaleDesign::run(&ScaleDesign::line("0.0"), &[]), "laplace_nd#[0].den");
    assert!(text.contains("E0317") && !text.contains("check:"), "{text}");
    let design = ScaleDesign::line("1.0e-9");
    let table = ScaleDesign::run(&design, &[]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ScaleDesign::output(&table) - 1.0).abs() < 1e-9, "{table:?}");
    let text = ScaleDesign::failure_naming(ScaleDesign::run(&design, &[("line.c", "0")]), "line.c");
    assert!(text.contains("where condition Top.line.laplace_nd#[0].den is false") && !text.contains("where condition Top.line.r "), "{text}");
}

#[test]
fn a_denominator_two_params_give_through_functions_is_checked_for_each() {
    // the `where` of `den` reads `l` and `c`, so the check of each holds it as code of its own; `1 + pole s` at 0 is 1
    let design = "struct Term { pub poles: f64, }\n\
        fn first(term: Term, l: f64) -> f64 { -l / term.poles }\n\
        fn none(constant: f64) -> Term { Term { poles: constant } }\n\
        module Line(p: Electrical) { l: f64 = 1n; c: f64 = 1p; let line = none(c); let pole = first(line, l); }\n\
        analog for Line { i(p) +> laplace_nd::<1, 2>(v(p)) { num: [1.0], den: [1.0, pole] }; }\n\
        module Top() { signal y: Electrical; let line = Line(y); }\n\
        analog for Top { i(y) +> v(y) - 3.0; }\n";
    let table = ScaleDesign::run(design, &[]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ScaleDesign::output(&table) - 1.5).abs() < 1e-9, "{table:?}");
    let text = ScaleDesign::failure_naming(ScaleDesign::run(design, &[("line.l", "0")]), "line.l");
    assert!(text.contains("check:laplace_nd$0.den"), "{text}");
}

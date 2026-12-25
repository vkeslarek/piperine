//! The `where` of a param that an inlined placement defers (GAPS L101, verification V3-2): a value over a param of the placer does
//! not fold, so the placement reads it in place, and its `where` is judged at elaboration for each instance of the placer, over the
//! values its params have: what the placement gives, the default for the rest (`E0317`, naming the param whose `where` is false), as
//! the `where` of a placement that keeps its body is. It is judged again when a `--param` changes a param it reads (`E0802`, the write refused by the `where` condition).

use piperine_api::{Project, Failure, RequestOverrides, Session, Table, TableCell};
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

    /// `with`, whose `ScaleUser` is placed as `placements` write it.
    fn placed(gain: &str, placements: &str) -> String {
        Self::with(gain).replace("let u = ScaleUser(a, y);", placements)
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

    /// The design whose `Mid` has the key `n = count`, the length of its nets `t`, and is placed with `given`. It places `Gain`, whose
    /// `where` is `k > 4.0`, with `k` given as `h`, whose default is `n`. 10 A enter `y`, which holds `10 / k`.
    fn keyed(count: &str, given: &str) -> String {
        format!(
            "module Gain(x: f64) -> f64 {{ k: f64 = 9.0 where k > 4.0; x * k }}\n\
             module Mid(a: Electrical) {{ n: usize = {count}; h: f64 = n as f64; signal t: [Electrical; n]; }}\n\
             analog for Mid {{ i(a, gnd) +> Gain(v(a, gnd)) {{ k: h }}; for j in 0..n {{ i(t[j], gnd) +> v(t[j], gnd); }} }}\n\
             module Top() {{ signal y: Electrical; let m = Mid(y){given}; }}\n\
             analog for Top {{ i(y, gnd) +> -10.0; }}\n"
        )
    }

    /// `keyed` with the key on `Top` itself.
    fn keyed_top(count: &str) -> String {
        format!(
            "module Gain(x: f64) -> f64 {{ k: f64 = 9.0 where k > 4.0; x * k }}\n\
             module Top() {{ n: usize = {count}; g: f64 = 1.0; signal y: Electrical; signal t: [Electrical; n]; }}\n\
             analog for Top {{ i(y, gnd) +> Gain(v(y, gnd)) {{ k: g * (n as f64) }}; i(y, gnd) +> -10.0; for j in 0..n {{ i(t[j], gnd) +> v(t[j], gnd); }} }}\n"
        )
    }

    /// The operating point of `design`'s `Top`, printing `y`, with the `--param` pairs `params`.
    fn run(design: &str, params: &[(&str, &str)]) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("deferred.msl");
        std::fs::write(&file, design).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let params = params.iter().map(|(path, text)| (path.to_string(), piperine_api::HostValue::Text(text.to_string()))).collect();
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["y".into()], params, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)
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
fn a_deferred_where_is_judged_at_the_value_the_placement_gives() {
    // `g` given as 3 over the default -2 meets `k > 0.0`: y = 3; the same through a module between, whose own `h` is given
    let given = ScaleDesign::placed("-2.0", "let u = ScaleUser(a, y) { g: 3.0 };");
    let through = format!("{}module Outer(i: Electrical, o: Electrical) {{ h: f64 = -1.0; let u = ScaleUser(i, o) {{ g: h }}; }}\n", ScaleDesign::placed("-2.0", "let w = Outer(a, y) { h: 3.0 };"));
    for design in [given, through] {
        let table = ScaleDesign::run(&design, &[]).unwrap_or_else(|f| panic!("{design}: {f}"));
        assert!((ScaleDesign::output(&table) - 3.0).abs() < 1e-9, "{design}: {table:?}");
    }
}

#[test]
fn a_deferred_where_that_the_value_the_placement_gives_makes_false_is_refused() {
    // the default 3 meets `k > 0.0`; -2 does not, given to the one instance or to the second of two, which share a body
    let lone = ScaleDesign::placed("3.0", "let u = ScaleUser(a, y) { g: -2.0 };");
    let second = ScaleDesign::placed("3.0", "signal z: Electrical; let u = ScaleUser(a, y); let w = ScaleUser(a, z) { g: -2.0 };");
    for design in [lone, second] {
        let text = ScaleDesign::failure_naming(ScaleDesign::run(&design, &[]), "ScaleUser.Scale#[0].k");
        assert!(text.contains("E0317") && text.contains("-2"), "{design}: {text}");
        assert!(!text.contains("check:"), "{design}: {text}");
    }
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
    assert!(text.contains("where condition Top.line.laplace_nd#[0].den is false"), "{text}");
}

#[test]
fn a_deferred_where_is_judged_at_the_value_of_a_key_param_not_at_its_default() {
    // `n` is 5 in each run, given by the placement, by a `--param` of the child and by one of the top: `k > 4.0` holds and y = 10 / 5
    let runs = [
        ("the placement", ScaleDesign::keyed("2", " { n: 5 }"), vec![]),
        ("a param of the child", ScaleDesign::keyed("2", ""), vec![("m.n", "5")]),
        ("a param of the top", ScaleDesign::keyed_top("2"), vec![("n", "5")]),
    ];
    for (case, design, params) in runs {
        let table = ScaleDesign::run(&design, &params).unwrap_or_else(|f| panic!("{case}: {f}"));
        assert!((ScaleDesign::output(&table) - 2.0).abs() < 1e-9, "{case}: {table:?}");
    }
}

#[test]
fn a_deferred_where_that_the_value_of_a_key_param_makes_false_is_refused() {
    // `n` is 2 in each run: by default, given over a default of 5 that meets the `where`, and by a `--param` over that default
    let runs = [
        ("the default", ScaleDesign::keyed("2", ""), vec![]),
        ("the placement", ScaleDesign::keyed("5", " { n: 2 }"), vec![]),
        ("a param of the child", ScaleDesign::keyed("5", ""), vec![("m.n", "2")]),
        ("the default of the top", ScaleDesign::keyed_top("2"), vec![]),
    ];
    for (case, design, params) in runs {
        let text = ScaleDesign::failure_naming(ScaleDesign::run(&design, &params), ".k");
        assert!(text.contains("E0317") && text.contains("for the value 2"), "{case}: {text}");
    }
}

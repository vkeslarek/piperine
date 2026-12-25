//! A param an initial value reads (Part III §8.1.2, Part II §5.1.9, Part V §16.1): the initial value is the one of the params the
//! analysis starts with, a write during the run changes every other read of the param and commits no initial value again, and the param
//! is not structural. A write between the open and the start moves the initial value of a carrier or a node that starts at a param, and
//! is refused for one the design holds folded.

use piperine_api::{At, Failure, HostValue, Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The signal `a` starts at `p + 10`. The node `n` holds `p`; `o` holds `a`, and `a + 100` where `p > 2.5`, both by a flow, so the choice
/// fixes no structure; `k` holds the number of changes of `a`.
const TOP: &str = "module Top() { p: f64 = 1.0; signal a: Bit<f64> = p + 10.0; signal changes: Bit<u8> = 0;\n\
                   signal n: Electrical; signal o: Electrical; signal k: Electrical; }\n\
                   analog for Top { v(n) +> p; v(k) +> changes as f64;\n\
                   if p > 2.5 { i(o, gnd) +> v(o, gnd) - a - 100.0; } else { i(o, gnd) +> v(o, gnd) - a; } }\n\
                   digital for Top { on a.changed() { changes <- changes + 1; } }\n";

/// `TOP` with the signal in a child, whose param `q` the top gives as `p`.
const CHILD: &str = "module Cell(o: Electrical, k: Electrical) { q: f64 = 7.0; signal a: Bit<f64> = q + 10.0; signal changes: Bit<u8> = 0; }\n\
                     analog for Cell { v(k) +> changes as f64;\n\
                     if q > 2.5 { i(o, gnd) +> v(o, gnd) - a - 100.0; } else { i(o, gnd) +> v(o, gnd) - a; } }\n\
                     digital for Cell { on a.changed() { changes <- changes + 1; } }\n\
                     module Top() { p: f64 = 1.0; signal n: Electrical; signal o: Electrical; signal k: Electrical; let c = Cell(o, k) { q: p }; }\n\
                     analog for Top { v(n) +> p; }\n";

/// An operator whose param gives the initial value of its signal and is read beside it, given as `p + 10`.
const OPERATOR: &str = "module Keep(x: f64) -> f64 { start: f64 = 0.0; signal s: Bit<f64> = start; s + start + 0.0 * x }\n\
                        module Top() { p: f64 = 1.0; signal n: Electrical; signal o: Electrical; signal k: Electrical; }\n\
                        analog for Top { v(n) +> p; v(k) +> 1.0; v(o) +> Keep(v(n)) { start: p + 10.0 }; }\n";

/// The runs of a design whose param `p` an initial value reads.
struct InitialParam;

impl InitialParam {
    /// The request of a `dc` sweep of `p` over `from` to `to` by 1.
    fn sweep(from: f64, to: f64) -> RequestOverrides {
        RequestOverrides { analysis: Some("dc".into()), sweep: Some("p".into()), from: Some(from), to: Some(to), step: Some(1.0), ..RequestOverrides::default() }
    }

    /// A session of `source` for `request`, printing `n`, `o` and `k`.
    fn open(source: &str, request: RequestOverrides) -> Result<Session, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("initial_params.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), print: vec!["n".into(), "o".into(), "k".into()], ..request };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// The table of `source` run for `request`.
    fn run(source: &str, request: RequestOverrides) -> Table {
        Self::open(source, request).and_then(|mut session| session.run(&mut Ignore)).unwrap_or_else(|f| panic!("{source}: {f}"))
    }

    /// The reals of `row`.
    fn reals(row: &[TableCell]) -> Vec<f64> {
        row.iter().filter_map(|cell| if let TableCell::Real(value) = cell { Some(*value) } else { None }).collect()
    }

    /// Asserts that the last three columns of each row of `table` are `expected`: `n`, `o` and `k`.
    fn assert_points(table: &Table, expected: &[[f64; 3]]) {
        assert_eq!(table.rows.len(), expected.len(), "{table:?}");
        for (row, point) in table.rows.iter().zip(expected) {
            let found = Self::reals(row);
            for (value, wanted) in found[found.len() - 3..].iter().zip(point) {
                assert!((value - wanted).abs() < 1e-9, "{point:?}, found {found:?}");
            }
        }
    }

    /// Asserts that the last three columns of `row` are `expected`: `n`, `o` and `k`.
    fn assert_row(row: &[TableCell], expected: [f64; 3]) {
        let found = Self::reals(row);
        for (value, wanted) in found[found.len() - 3..].iter().zip(expected) {
            assert!((value - wanted).abs() < 1e-9, "{expected:?}, found {found:?}");
        }
    }

    /// The request of a transient to 1 us.
    fn transient() -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), max_step: Some(1e-7), ..RequestOverrides::default() }
    }

    /// `TOP` with the signal as the one element of an array, whose initial value the body folds.
    fn array() -> String {
        TOP.replace("signal a: Bit<f64> = p + 10.0;", "signal a: [Bit<f64>; 1] = [p + 10.0];").replace("- a", "- a[0]").replace("a.changed()", "a[0].changed()")
    }

    /// The code and the message of the refusal `failure` is.
    fn refusal(failure: Failure) -> (String, String) {
        match failure {
            Failure::Host { code, message } => (code.to_string(), message),
            Failure::Diagnostics { found, .. } => (found[0].diagnostic.code.to_string(), found[0].diagnostic.message.clone()),
            other => panic!("a coded refusal, found {other}"),
        }
    }
}

#[test]
fn a_dc_sweep_of_a_param_an_initial_value_reads_keeps_the_initial_value() {
    // p = 1, 2, 3 over n; the signal starts at 1 + 10 = 11 and stays, having changed once; at p = 3 the condition reads the point's
    // value, so o is 11 + 100
    for source in [TOP, CHILD] {
        let table = InitialParam::run(source, InitialParam::sweep(1.0, 3.0));
        InitialParam::assert_points(&table, &[[1.0, 11.0, 1.0], [2.0, 11.0, 1.0], [3.0, 111.0, 1.0]]);
    }
}

#[test]
fn a_sweep_starts_from_the_initial_value_of_its_first_point() {
    // §5.1.9: the params in force when the analysis starts are those of the first point, p = 2 and not the default 1 nor the 5 of the
    // request: 2 + 10 = 12
    for source in [TOP, CHILD] {
        let request = RequestOverrides { params: vec![("p".into(), 5.0)], ..InitialParam::sweep(2.0, 3.0) };
        InitialParam::assert_points(&InitialParam::run(source, request), &[[2.0, 12.0, 1.0], [3.0, 112.0, 1.0]]);
    }
}

#[test]
fn a_request_value_of_a_param_an_initial_value_reads_is_in_the_initial_value() {
    // p = 2 before the run: n = 2 and a = 12
    let request = RequestOverrides { analysis: Some("dc".into()), sweep: Some("unread".into()), from: Some(0.0), to: Some(0.0), step: Some(1.0), params: vec![("p".into(), 2.0)], ..RequestOverrides::default() };
    for source in [TOP, CHILD] {
        let source = source.replace("p: f64 = 1.0;", "p: f64 = 1.0; unread: f64 = 0.0;");
        InitialParam::assert_points(&InitialParam::run(&source, request.clone()), &[[2.0, 12.0, 1.0]]);
    }
}

#[test]
fn an_operator_reads_its_param_in_place_beside_the_initial_value_it_gives() {
    // `Keep` starts its signal at `start` = p + 10 = 11 and gives it plus `start` as it is at the point: 11 + 11, 11 + 12, 11 + 13
    let table = InitialParam::run(OPERATOR, InitialParam::sweep(1.0, 3.0));
    InitialParam::assert_points(&table, &[[1.0, 22.0, 1.0], [2.0, 23.0, 1.0], [3.0, 24.0, 1.0]]);
}

#[test]
fn a_set_before_the_start_moves_the_initial_value_and_one_during_the_run_does_not() {
    // §5.1.9: with p = 2 set before the run, `a` starts at 12 and n = 2; at 0.5 us p goes to 3, which commits no initial value again:
    // at the stop n = 3 and o = 12 + 100, `a` having changed once
    for source in [TOP, CHILD] {
        let mut session = InitialParam::open(source, InitialParam::transient()).unwrap_or_else(|f| panic!("{f}"));
        session.set("p", HostValue::Real(2.0), At::Start).unwrap_or_else(|f| panic!("{f}"));
        session.set("p", HostValue::Real(3.0), At::Time(5e-7)).unwrap_or_else(|f| panic!("{f}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        InitialParam::assert_row(table.rows.iter().next().expect("a row"), [2.0, 12.0, 1.0]);
        InitialParam::assert_row(table.rows.iter().last().expect("a row"), [3.0, 112.0, 1.0]);
    }
}

#[test]
fn a_set_before_the_start_of_a_param_a_folded_initial_value_reads_is_refused() {
    // the elements of an array start at values the body folds: a write before the start would leave them; one during the run is that of
    // any param. At 0.5 us p goes from 1 to 3: at the stop n = 3 and o = 11 + 100
    let source = InitialParam::array();
    let mut session = InitialParam::open(&source, InitialParam::transient()).unwrap_or_else(|f| panic!("{f}"));
    let (code, message) = InitialParam::refusal(session.set("p", HostValue::Real(3.0), At::Start).expect_err("a write the initial value would miss"));
    assert_eq!(code, "E0803", "{message}");
    assert!(message.contains("an initial value reads `Top.p`"), "{message}");
    session.set("p", HostValue::Real(3.0), At::Time(5e-7)).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    InitialParam::assert_row(table.rows.iter().last().expect("a row"), [3.0, 111.0, 1.0]);
    // the same param in a sweep: the first point's value starts the elements, whether the param or its default reaches them
    let points = [[2.0, 12.0, 1.0], [3.0, 112.0, 1.0]];
    InitialParam::assert_points(&InitialParam::run(&source, InitialParam::sweep(2.0, 3.0)), &points);
}

#[test]
fn a_default_follows_each_point_and_the_initial_value_that_reads_it_the_first() {
    // §8.1.16, §5.1.9: `q` = 2 p follows p; the carrier starts at q + 10 = 14 with the first point p = 2 and stays. o = a + q: 14 + 4, 14 + 6
    let live = "module Top() { p: f64 = 1.0; q: f64 = 2.0 * p; signal a: Bit<f64> = q + 10.0; signal n: Electrical; signal o: Electrical; signal k: Electrical; }\n\
                analog for Top { v(n) +> p; v(k) +> 1.0; v(o) +> a + q; }\n";
    let folded = live.replace("signal a: Bit<f64> = q + 10.0;", "signal a: [Bit<f64>; 1] = [q + 10.0];").replace("a + q;", "a[0] + q;");
    for source in [live, folded.as_str()] {
        InitialParam::assert_points(&InitialParam::run(source, InitialParam::sweep(2.0, 3.0)), &[[2.0, 18.0, 1.0], [3.0, 20.0, 1.0]]);
    }
}

#[test]
fn a_derivative_by_a_param_an_initial_value_reads_is_refused_and_never_given_without_its_share() {
    // §23.3 rule 6: a capacitor of 1 uF discharges into `r` = 1k from `v0`, so d v(1 ms)/d v0 = exp(-1), which a run without the share
    // of the initial value gives as 0 where `v0` is read elsewhere too; `o` = 2 s + 3 p of `BOTH` moves by 5, without it by 3
    const DISCHARGE: &str = "module Top() { v0: f64 = 2.0; r: f64 = 1000.0; signal n: Electrical = v0; signal o: Electrical; signal k: Electrical; }\n\
                             analog for Top { i(n) +> v(n) / r + 1e-6 * ddt(n); v(o) +> v(n) + 0.0 * v0; v(k) +> r; }\n";
    const BOTH: &str = "module Top() { v0: f64 = 1.0; r: f64 = 1.0; signal s: Bit<f64> = v0; signal n: Electrical; signal o: Electrical; signal k: Electrical; }\n\
                        analog for Top { v(n) +> r; v(o) +> 2.0 * s + 3.0 * v0; v(k) +> r; }\n";
    let analysis = |name: &str| RequestOverrides { analysis: Some(name.into()), ..RequestOverrides::default() };
    let transient = RequestOverrides { stop: Some(1e-3), max_step: Some(1e-5), ..analysis("transient") };
    let sweep = RequestOverrides { sweep: Some("r".into()), from: Some(1.0), to: Some(2.0), step: Some(1.0), ..analysis("dc") };
    let own = RequestOverrides { sweep: Some("v0".into()), ..sweep.clone() };
    for source in [DISCHARGE, BOTH] {
        for request in [analysis("op"), transient.clone(), sweep.clone(), own.clone()] {
            let asked = |param: &str| InitialParam::open(source, RequestOverrides { gradients: vec![param.into()], ..request.clone() });
            let (code, message) = InitialParam::refusal(asked("v0").map(drop).expect_err("a derivative that leaves out a share"));
            assert_eq!(code, "E0809", "{message}");
            assert!(message.contains("`Top.v0` has no gradient: an initial value reads it"), "{message}");
            // `r`, which no initial value reads, is differentiated by
            asked("r").unwrap_or_else(|f| panic!("{f}"));
        }
        let request = RequestOverrides { with_respect_to: vec!["v0".into()], ..analysis("sens") };
        let (code, message) = InitialParam::refusal(InitialParam::open(source, request).map(drop).expect_err("a sensitivity that leaves out a share"));
        assert_eq!(code, "E0809", "{message}");
        assert!(message.contains("`Top.v0` has no gradient: an initial value reads it"), "{message}");
    }
    // through a param a child or an operator derives from it; the operator's own param is fixed at elaboration
    let array = InitialParam::array();
    for (source, paths) in [(CHILD, &["Top.p", "Top.c.q"][..]), (OPERATOR, &["Top.p"]), (&array, &["Top.p"])] {
        let session = InitialParam::open(source, analysis("op")).unwrap_or_else(|f| panic!("{f}"));
        let params = session.metadata().params;
        for path in paths {
            let param = params.iter().find(|param| param.path == *path).unwrap_or_else(|| panic!("no param `{path}`"));
            assert_eq!(param.gradient.to_string(), "initial value", "{path}");
        }
    }
}

#[test]
fn a_point_whose_value_a_where_refuses_is_e0802_at_the_first_point_too() {
    // §23.1 rule 5: `p < 2.5` is false at p = 3, whether the sweep starts there or reaches it
    let source = TOP.replace("p: f64 = 1.0;", "p: f64 = 1.0 where p < 2.5;");
    for (from, to) in [(3.0, 4.0), (1.0, 3.0)] {
        let failure = InitialParam::open(&source, InitialParam::sweep(from, to)).and_then(|mut session| session.run(&mut Ignore)).expect_err("a refused point");
        let (code, message) = InitialParam::refusal(failure);
        assert_eq!(code, "E0802", "from {from}: {message}");
    }
}

#[test]
fn a_param_that_fixes_structure_stays_structural_whatever_initial_value_reads_it() {
    // `p` also decides the contribution of a potential, which fixes the branch: the sweep is refused
    let source = TOP.replace("v(n) +> p;", "if p > 1.5 { v(n) +> p; } else { i(n, gnd) +> v(n, gnd) - p; }");
    let (code, message) = InitialParam::refusal(InitialParam::open(&source, InitialParam::sweep(1.0, 3.0)).map(drop).expect_err("a structural param"));
    assert_eq!(code, "E0803", "{message}");
    assert!(message.contains("`Top.p` is a structural param"), "{message}");
}

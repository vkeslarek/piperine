//! `RawPlot`: the raw plot of a session's run.

use std::path::Path;

use piperine_api::{Failure, Project, RawKind, RawPlot, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::ToleranceContract;
use piperine_parity::sinks::Ignore;

/// The runs of `examples/rc`: a 1 V source into 1 kiloohm and 1 nF, `vout` held at 0 V at first.
struct RcRun;

impl RcRun {
    /// The session of the run `name` with `print`, not run yet.
    fn opened(name: &str, print: &[&str]) -> Session {
        let project = Project::at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rc")).unwrap_or_else(|f| panic!("{f}"));
        let flags = RequestOverrides { print: print.iter().map(|signal| signal.to_string()).collect(), ..RequestOverrides::default() };
        let spec = project.request(Some(name), &flags).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The names and the types of the variables of `plot`.
    fn variables(plot: &RawPlot) -> Vec<(&str, RawKind)> {
        plot.variables.iter().map(|variable| (variable.name.as_str(), variable.kind)).collect()
    }
}

#[test]
fn the_raw_plot_of_a_transient_has_the_tables_rows() {
    let mut session = RcRun::opened("step", &[]);
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let plot = RawPlot::of(&session).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!((plot.title.as_str(), plot.plot_name, plot.complex), ("run step: transient, top Step", "Transient Analysis", false));
    assert_eq!(RcRun::variables(&plot), [("time", RawKind::Time), ("v(Step.vin)", RawKind::Voltage), ("v(Step.vout)", RawKind::Voltage)]);
    // `stop = 5e-6` and `print_step = 1e-6`: six rows, the first at 0 with the capacitor discharged
    assert_eq!((table.rows.len(), plot.points.len()), (6, 6));
    let [time, vin, vout] = plot.points[0].as_slice() else { panic!("three values, found {:?}", plot.points[0]) };
    assert_eq!(time[0], 0.0);
    assert!(ToleranceContract::TRAN_VOLTAGE.holds(1.0, vin[0]) && ToleranceContract::TRAN_VOLTAGE.holds(0.0, vout[0]), "{:?}", plot.points[0]);
    for (row, point) in table.rows.iter().zip(&plot.points) {
        let cells: Vec<TableCell> = point.iter().map(|[real, _]| TableCell::Real(*real)).collect();
        assert_eq!(*row, cells);
        assert!(point.iter().all(|[_, imaginary]| *imaginary == 0.0), "{point:?}");
    }
}

#[test]
fn the_raw_plot_of_an_operating_point_has_one_point() {
    // CLP-06 AC 6: one point, one variable per printed signal, in the order of `print`
    let mut session = RcRun::opened("op", &["vin", "i(v1)"]);
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let plot = RawPlot::of(&session).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!((plot.title.as_str(), plot.plot_name), ("run op: op, top Step", "Operating Point"));
    assert_eq!(RcRun::variables(&plot), [("v(Step.vin)", RawKind::Voltage), ("i(Step.v1)", RawKind::Current)]);
    assert_eq!((plot.points.len(), plot.points[0].len()), (1, 2));
    assert!(ToleranceContract::DC_VOLTAGE.holds(1.0, plot.points[0][0][0]), "a 1 V source: {:?}", plot.points);
}

#[test]
fn no_raw_plot_before_the_run() {
    let session = RcRun::opened("op", &[]);
    match RawPlot::of(&session) {
        Err(Failure::Backend(message)) => assert!(message.contains("has not run"), "{message}"),
        other => panic!("a refusal, found {other:?}"),
    }
}

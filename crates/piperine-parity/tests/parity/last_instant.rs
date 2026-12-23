//! An analysis at the last instant of a transient against ngspice's own analysis of the same circuit (T26).

use piperine_api::{At, HostValue, Project, RequestAnalysis, RequestGrid, RequestOverrides, Session, SessionState, TableCell};
use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::host::HostRun;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::sinks::Ignore;

/// The circuit of the twin `tran_rc` with a unit AC stimulus on its source, swept by ngspice on the grid of the sweep
/// below. The circuit is linear, so the point ngspice linearizes around does not move the response.
struct LastInstantSweep;

impl LastInstantSweep {
    /// The netlist: `tran_rc.cir`'s elements, the source also carrying `AC 1`.
    const NETLIST: &'static str = "* tran_rc, its AC response\nV1 vin 0 DC 1 AC 1\nR1 vin out 1000\nC1 out 0 1.5915494309189535e-9\n.control\nac dec 10 1k 10Meg\nwrdata tran_rc_ac v(out)\n.endc\n.end\n";

    /// The name ngspice's run is reported under, and of its export.
    const EXPORT: &'static str = "tran_rc_ac";

    /// The 41 points of `ac dec 10 1k 10Meg`.
    const ROWS: usize = 41;

    /// Five time constants, RC = 1 kOhm * 1.5915494309189535 nF.
    const STOP: f64 = 5.0 * 1000.0 * 1.5915494309189535e-9;

    /// ngspice's run of the netlist.
    fn reference() -> NgspiceReference {
        let dir = tempfile::tempdir().expect("a directory");
        let netlist = dir.path().join("tran_rc_ac.cir");
        std::fs::write(&netlist, Self::NETLIST).expect("the netlist is written");
        Ngspice::from_environment().run_file(Self::EXPORT, &netlist)
    }

    /// The twin `tran_rc` opened for its transient to five time constants, its source given the unit AC stimulus, which
    /// the transient does not read.
    fn session() -> Session {
        let project = Project::file(&Bench::twin_path("tran_rc")).unwrap_or_else(|failure| panic!("tran_rc: {failure}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(Self::STOP), print: vec!["out".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("tran_rc: {failure}"));
        let mut session = Session::open(&project, &spec, &HostRun::settings()).unwrap_or_else(|failure| panic!("tran_rc: {failure}"));
        session.set("v1.ac", HostValue::Real(1.0), At::Start).unwrap_or_else(|failure| panic!("tran_rc: {failure}"));
        session
    }
}

#[test]
fn ac_at_the_last_instant_of_tran_rc_agrees_with_ngspice() {
    // HIII-12 AC 50 and 52: `ac` at the last instant of `tran_rc` at five time constants against ngspice's `.ac`, the
    // magnitude under AC_MAGNITUDE and the phase under AC_PHASE, on ngspice's own frequencies
    let reference = LastInstantSweep::reference();
    let mut session = LastInstantSweep::session();
    session.run(&mut Ignore).unwrap_or_else(|failure| panic!("tran_rc: {failure}"));
    assert!(matches!(session.state(), SessionState::Finished(_)), "{:?}", session.state());
    let analysis = RequestAnalysis::Ac { from: 1e3, to: 10e6, grid: RequestGrid::PerDecade(10) };
    let table = session.analyze_here(analysis, &[], &mut Ignore).unwrap_or_else(|failure| panic!("tran_rc: ac at the last instant: {failure}"));
    assert_eq!(table.columns, ["freq", "mag(TranRc.out)", "phase(TranRc.out)"]);
    assert_eq!(table.rows.len(), LastInstantSweep::ROWS);
    let NgspiceReference::Golden(golden) = &reference else { return };
    let rows = golden.complex(LastInstantSweep::EXPORT);
    golden.expect_rows(LastInstantSweep::EXPORT, &rows, LastInstantSweep::ROWS);
    let cells: Vec<[f64; 3]> = table.rows.iter().map(|row| [0, 1, 2].map(|column: usize| match &row[column] {
        TableCell::Real(value) => *value,
        other => panic!("a real number, found {other:?}"),
    })).collect();
    golden.same_grid(LastInstantSweep::EXPORT, &cells.iter().map(|cell| cell[0]).collect::<Vec<_>>());
    for ((frequency, wanted), [_, magnitude, degrees]) in rows.iter().zip(&cells) {
        let at = Point::new("tran_rc at its last instant", "|v(out)|", Coordinate::Frequency(*frequency)).with_ngspice(golden.version());
        ToleranceContract::AC_MAGNITUDE.assert(&at, wanted.magnitude(), *magnitude);
        if ToleranceContract::phase_applies(wanted.magnitude()) {
            let at = Point::new("tran_rc at its last instant", "arg v(out)", Coordinate::Frequency(*frequency)).with_ngspice(golden.version());
            // the table's phase is in degrees, the contract's in radians
            ToleranceContract::AC_PHASE.assert(&at, wanted.phase(), degrees.to_radians());
        }
    }
}

//! Each door a host asks a `let` or an explicit node through, asked before the session opens, against the closed form of
//! one circuit: 3 V behind 1 kOhm into a device whose current is `k v²`, so `v = 1 V` and its `gm = 2 k v = 4 mS`, a
//! derivative no term of the device reads. An explicit node is twice the potential of the device.

use piperine_api::{Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// The circuit of this module: `k` is 2 mA/V², the noise of the device has the density `gm`.
const CIRCUIT: &str = "\
module Source(p: Electrical, n: Electrical) { dc: f64 = 3.0; }\n\
analog for Source { v(p, n) +> dc + ac_stim(1.0); }\n\
module Resistor(p: Electrical, n: Electrical) { r: f64 = 1.0k; }\n\
analog for Resistor { i(p, n) +> v(p, n) / r; }\n\
module Square(p: Electrical, n: Electrical) { k: f64 = 2.0m; }\n\
analog for Square { let current = k * v(p, n) * v(p, n); let gm = ddx(current, v(p, n)); i(p, n) +> current; i(p, n) +> white_noise(gm); }\n\
module Top() {\n signal s: Electrical;\n signal o: Electrical;\n signal e: VSignal;\n\
 let v1 = Source(s, gnd);\n let r1 = Resistor(s, o);\n let sq = Square(o, gnd);\n}\n\
analog for Top { v(e) +> 2.0 * v(o, gnd); }\n";

/// The runs of [`CIRCUIT`].
struct LetDoors;

impl LetDoors {
    /// The session of `overrides`, which must name what it asks.
    fn open(overrides: RequestOverrides) -> Session {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("doors.msl");
        std::fs::write(&file, CIRCUIT).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), ..overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The table of a run.
    fn run(overrides: RequestOverrides) -> Table {
        LetDoors::open(overrides).run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The request of `analysis` that prints `print`.
    fn asking(analysis: &str, print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some(analysis.into()), print: print.iter().map(|path| path.to_string()).collect(), ..RequestOverrides::default() }
    }

    /// The real in `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The real in the column `name` of the first row of `table`.
    fn column(table: &Table, name: &str) -> f64 {
        let at = table.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column `{name}` in {table:?}"));
        LetDoors::real(&table.rows.iter().next().expect("a row")[at])
    }

    /// The real the operating-point table `table` gives the signal `signal` in its column `column`.
    fn of_signal(table: &Table, signal: &str, column: &str) -> f64 {
        let at = table.columns.iter().position(|held| held == column).unwrap_or_else(|| panic!("no column `{column}` in {table:?}"));
        let row = table.rows.iter().find(|row| row[0] == TableCell::Text(signal.into())).unwrap_or_else(|| panic!("no `{signal}` in {table:?}"));
        LetDoors::real(&row[at])
    }
}

#[test]
fn a_printed_let_and_explicit_node_hold_their_closed_form() {
    let table = LetDoors::run(LetDoors::asking("op", &["sq.gm", "e"]));
    ToleranceContract::DC_CURRENT.assert(&Point::new("doors", "sq.gm", Coordinate::Time(0.0)), 4e-3, LetDoors::of_signal(&table, "Top.sq.gm", "value"));
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("doors", "e", Coordinate::Time(0.0)), 2.0, LetDoors::of_signal(&table, "Top.e", "value"));
}

#[test]
fn a_read_of_an_asked_let_gives_its_value() {
    let overrides = RequestOverrides { stop: Some(1e-6), max_step: Some(1e-7), ..LetDoors::asking("transient", &["sq.gm"]) };
    let mut session = LetDoors::open(overrides);
    session.run_until(&[], Some(5e-7), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let read = LetDoors::real(&session.read("sq.gm").unwrap_or_else(|f| panic!("{f}")));
    ToleranceContract::DC_CURRENT.assert(&Point::new("doors", "sq.gm", Coordinate::Time(5e-7)), 4e-3, read);
}

#[test]
fn a_gradient_of_an_asked_let_is_its_closed_form() {
    // d gm / d k = 2 v + 2 k dv/dk, with dv/dk = -v² / (1/r + 2 k v) = -200
    let overrides = RequestOverrides { gradients: vec!["Top.sq.k".into()], ..LetDoors::asking("op", &["sq.gm"]) };
    let table = LetDoors::run(overrides);
    let slope = LetDoors::of_signal(&table, "Top.sq.gm", "d(value)/d(Top.sq.k)");
    ToleranceContract::GRADIENT.assert(&Point::new("doors", "d gm / d k", Coordinate::Time(0.0)), 1.2, slope);
}

#[test]
fn a_sensitivity_by_a_param_is_its_closed_form() {
    let overrides = RequestOverrides { with_respect_to: vec!["sq.k".into()], ..LetDoors::asking("sens", &["o"]) };
    let table = LetDoors::run(overrides);
    let slope = LetDoors::column(&table, "d(Top.o)");
    ToleranceContract::SENSITIVITY.assert(&Point::new("doors", "d v(o) / d k", Coordinate::Time(0.0)), -200.0, slope);
}

#[test]
fn the_noise_of_a_strength_that_reads_a_let_is_its_closed_form() {
    // the output impedance is 1 / (1/r + gm) = 200 Ohm, and the density of the current gm
    let overrides = RequestOverrides { output: Some("o".into()), from: Some(1e3), to: Some(1e3), points: Some(1), ..LetDoors::asking("noise", &[]) };
    let table = LetDoors::run(overrides);
    ToleranceContract::NOISE.assert(&Point::new("doors", "onoise", Coordinate::Frequency(1e3)), (4e-3_f64 * 200.0 * 200.0).sqrt(), LetDoors::column(&table, "onoise"));
}

#[test]
fn the_phasor_of_an_asked_explicit_node_is_its_closed_form() {
    // the node is a fifth of the stimulus, so the explicit node is two fifths
    let overrides = RequestOverrides { from: Some(1e3), to: Some(1e3), points: Some(1), ..LetDoors::asking("ac", &["e"]) };
    let table = LetDoors::run(overrides);
    let magnitude = LetDoors::real(&table.rows.iter().next().expect("a row")[1]);
    ToleranceContract::AC_MAGNITUDE.assert(&Point::new("doors", "e", Coordinate::Frequency(1e3)), 0.4, magnitude);
}

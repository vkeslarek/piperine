//! `Session::run` and the tables it gives: the operating point as
//! signal and value in print order, the divider of `tests/e2e/twins/divider.msl` and the RC of
//! `tests/e2e/twins/tran_rc.msl` as the compiled design. Expected values are computed here from the
//! circuit each source writes; the tolerances are the spec's (1e-9 for exact arithmetic, 1e-3
//! for the RC step). Sessions build into a cache directory of this target.

use std::path::{Path, PathBuf};

use piperine_api::{TableCell, Failure, RequestOverrides, Project, Session, Table};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A design of the analysis tests run as the compiled design: a twin file, a source text or the PSS file.
struct AnalysisRun;

impl AnalysisRun {
    fn twin(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins").join(name)
    }

    /// The run of the lone file `path` with `overrides`.
    fn run(path: &Path, overrides: RequestOverrides) -> Result<Table, Failure> {
        let project = Project::file(path).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)
    }

    /// The lone file `text` run with `overrides`: a source over a divider, `Top`.
    fn run_text(text: &str, overrides: RequestOverrides) -> Result<Table, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        AnalysisRun::run(&file, overrides)
    }

    fn message(failure: &Failure) -> String {
        format!("{failure}")
    }

    fn pss_file() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, PSS_RC).expect("write");
        (dir, file)
    }

    fn pss_run(overrides: RequestOverrides) -> Result<Table, Failure> {
        let (_dir, file) = AnalysisRun::pss_file();
        AnalysisRun::run(&file, overrides)
    }
}

/// The overrides that ask for one analysis.
struct AnalysisOverrides;

impl AnalysisOverrides {
    fn op(print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some("op".into()), print: print.iter().map(|s| s.to_string()).collect(), ..RequestOverrides::default() }
    }

    fn transient(stop: f64, print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), print: print.iter().map(|s| s.to_string()).collect(), ..RequestOverrides::default() }
    }

    fn dc(sweep: &str, from: f64, to: f64, step: f64, print: &[&str]) -> RequestOverrides {
        RequestOverrides {
            analysis: Some("dc".into()),
            sweep: Some(sweep.into()),
            from: Some(from),
            to: Some(to),
            step: Some(step),
            print: print.iter().map(|s| s.to_string()).collect(),
            ..RequestOverrides::default()
        }
    }

    fn ac(from: f64, to: f64, per_decade: Option<u32>, points: Option<u32>, print: &[&str]) -> RequestOverrides {
        RequestOverrides {
            analysis: Some("ac".into()),
            from: Some(from),
            to: Some(to),
            per_decade,
            points,
            print: print.iter().map(|s| s.to_string()).collect(),
            ..RequestOverrides::default()
        }
    }

    fn with_params(overrides: RequestOverrides, params: &[(&str, f64)]) -> RequestOverrides {
        RequestOverrides { params: params.iter().map(|(p, v)| (p.to_string(), piperine_api::HostValue::Real(*v))).collect(), ..overrides }
    }

    fn small_signal(analysis: &str) -> RequestOverrides {
        RequestOverrides { analysis: Some(analysis.into()), top: Some("Top".into()), ..RequestOverrides::default() }
    }

    /// The RC of `PSS_RC`: period 4 us, RC 1 us, high for the first half.
    fn pss(period: f64, tstab: f64, print_step: Option<f64>) -> RequestOverrides {
        RequestOverrides {
            analysis: Some("pss".into()),
            top: Some("PssRc".into()),
            period: Some(period),
            tstab: Some(tstab),
            print_step,
            // the source has 1 ps edges and no breakpoint: a step cap of 1 ns keeps the orbit true
            max_step: Some(1e-9),
            print: vec!["vout".into()],
            ..RequestOverrides::default()
        }
    }
}

/// The cells, times and columns of a table an analysis returned.
struct TableReading;

impl TableReading {
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(v) => *v,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The value of the row named `signal` of an operating point.
    fn value<'t>(table: &'t Table, signal: &str) -> &'t TableCell {
        let row = table.rows.iter().find(|r| r[0] == TableCell::Text(signal.into())).unwrap_or_else(|| panic!("no row `{signal}` in {table:?}"));
        &row[1]
    }

    fn times(table: &Table) -> Vec<f64> {
        table.rows.iter().map(|r| TableReading::real(&r[0])).collect()
    }

    fn column_of(table: &Table, name: &str) -> usize {
        table.columns.iter().position(|c| c == name).unwrap_or_else(|| panic!("no column `{name}` in {:?}", table.columns))
    }
}

#[test]
fn an_operating_point_is_signal_and_value_in_print_order() {
    // CLI-05 AC 1: divider.msl, 10 V over 1 kOhm then 3 kOhm
    let table = AnalysisRun::run(&AnalysisRun::twin("divider.msl"), AnalysisOverrides::op(&["mid", "vin", "i(v1)"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns, ["signal", "value"]);
    let names: Vec<&TableCell> = table.rows.iter().map(|r| &r[0]).collect();
    assert_eq!(names, [&TableCell::Text("Divider.mid".into()), &TableCell::Text("Divider.vin".into()), &TableCell::Text("i(Divider.v1)".into())]);
    assert!((TableReading::real(&table.rows[1][1]) - 10.0).abs() <= 1e-9, "vin is the source's 10 V");
    // the source drives 10 V / 4 kOhm = 2.5 mA; the sign of a branch flow is the solver's
    // convention, which the spec does not fix, so the magnitude is asserted
    assert!((TableReading::real(&table.rows[2][1]).abs() - 2.5e-3).abs() <= 1e-9, "{:?}", table.rows[2][1]);
    // a discrete net is decoded by its type: `flag` holds its initial `false`, the undriven
    // in-port `en` holds its zero bytes (spec edge 5)
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("mixed.msl");
    let text = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\nmodule Top(in en: Bit = false) {\n    signal a: Electrical;\n    signal flag: Bit = false;\n    let v1 = Vsource(a, gnd) { dc: 2.0 };\n    let r1 = Resistor(a, gnd) { r: 1k };\n}\n";
    std::fs::write(&file, text).expect("write");
    let overrides = RequestOverrides { top: Some("Top".into()), ..AnalysisOverrides::op(&["flag", "a", "en"]) };
    let table = AnalysisRun::run(&file, overrides).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows, [
        vec![TableCell::Text("Top.flag".into()), TableCell::Bool(false)],
        vec![TableCell::Text("Top.a".into()), table.rows[1][1].clone()],
        vec![TableCell::Text("Top.en".into()), TableCell::Bool(false)],
    ]);
    assert!((TableReading::real(&table.rows[1][1]) - 2.0).abs() <= 1e-9, "a is the source's 2 V");
}

#[test]
fn the_divider_mid_is_7_5() {
    // CLI-05 AC 7: 10 * 3k / (1k + 3k) = 7.5, within 1e-9 (exact arithmetic)
    let table = AnalysisRun::run(&AnalysisRun::twin("divider.msl"), AnalysisOverrides::op(&[])).unwrap_or_else(|f| panic!("{f}"));
    let mid = TableReading::real(TableReading::value(&table, "Divider.mid"));
    assert!((mid - 7.5).abs() <= 1e-9, "Divider.mid = {mid}");
}

#[test]
fn a_transient_has_one_row_per_accepted_step() {
    // CLI-05 AC 2: tran_rc.msl to 10 us, two printed signals
    let table = AnalysisRun::run(&AnalysisRun::twin("tran_rc.msl"), AnalysisOverrides::transient(10e-6, &["vin", "out"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns, ["time", "TranRc.vin", "TranRc.out"]);
    assert!(table.rows.iter().all(|r| r.len() == 3), "one cell per column");
    let t = TableReading::times(&table);
    assert!(t.len() > 2, "{} rows", t.len());
    assert_eq!(t[0], 0.0, "the first row is the operating point at 0");
    assert!(t.windows(2).all(|w| w[0] < w[1]), "times increase strictly");
    assert_eq!(t[t.len() - 1], 10e-6, "the last accepted step is `stop`");
    // the held node starts at 0 V (tran_rc.msl: `out = 0.0`)
    assert_eq!(table.rows[0][2], TableCell::Real(0.0));
}

#[test]
fn the_rc_step_follows_one_minus_exp() {
    // CLI-05 AC 8: R = 1 kOhm, C = 1.5915494309189535 nF; at the first row at or after RC,
    // `out` is within 1e-3 of 1 - exp(-t / RC)
    let rc = 1000.0 * 1.5915494309189535e-9;
    let table = AnalysisRun::run(&AnalysisRun::twin("tran_rc.msl"), AnalysisOverrides::transient(10e-6, &["out"])).unwrap_or_else(|f| panic!("{f}"));
    let row = table.rows.iter().find(|r| TableReading::real(&r[0]) >= rc).unwrap_or_else(|| panic!("no row at or after RC"));
    let (t, out) = (TableReading::real(&row[0]), TableReading::real(&row[1]));
    let expected = 1.0 - (-t / rc).exp();
    assert!((out - expected).abs() <= 1e-3, "out({t}) = {out}, expected {expected}");
}

#[test]
fn a_dc_sweep_has_one_row_per_point() {
    // CLI-09 AC 1: the first column is the swept param's full path, one row per `from + k*step`
    // while not past `to`: 0, 2.5, 5, 7.5, 10 on divider.msl; `mid` is 3k / (1k + 3k) of the source
    let table = AnalysisRun::run(&AnalysisRun::twin("divider.msl"), AnalysisOverrides::dc("v1.dc", 0.0, 10.0, 2.5, &["mid"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns, ["Divider.v1.dc", "Divider.mid"]);
    let swept: Vec<f64> = table.rows.iter().map(|r| TableReading::real(&r[0])).collect();
    assert_eq!(swept, [0.0, 2.5, 5.0, 7.5, 10.0]);
    for row in &table.rows {
        let (v, mid) = (TableReading::real(&row[0]), TableReading::real(&row[1]));
        assert!((mid - 0.75 * v).abs() <= 1e-9, "mid({v}) = {mid}");
    }
    // a step that does not divide the range stops before `to`: 0, 3, 6, 9
    let table = AnalysisRun::run(&AnalysisRun::twin("divider.msl"), AnalysisOverrides::dc("v1.dc", 0.0, 10.0, 3.0, &["mid"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 4);
    // a downward sweep: 10, 5, 0
    let table = AnalysisRun::run(&AnalysisRun::twin("divider.msl"), AnalysisOverrides::dc("v1.dc", 10.0, 0.0, -5.0, &["mid"])).unwrap_or_else(|f| panic!("{f}"));
    let swept: Vec<f64> = table.rows.iter().map(|r| TableReading::real(&r[0])).collect();
    assert_eq!(swept, [10.0, 5.0, 0.0]);
}

#[test]
fn the_diode_sweep_has_37_rows() {
    // CLI-09 AC 8: diode_iv.msl sweeps v1.dc from -1 to 0.8 by 0.05: (0.8 + 1) / 0.05 + 1 = 37
    let table = AnalysisRun::run(&AnalysisRun::twin("diode_iv.msl"), AnalysisOverrides::dc("v1.dc", -1.0, 0.8, 0.05, &["a"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 37);
    assert_eq!(TableReading::real(&table.rows[0][0]), -1.0);
    assert!((TableReading::real(&table.rows[36][0]) - 0.8).abs() <= 1e-9);
}

#[test]
fn a_sweep_of_no_param_is_e0801() {
    // CLI-09 AC 9: a path that names no param is E0801 naming it, at open: no analysis ran
    for sweep in ["v1.nothing", "nobody.dc", "dc"] {
        match AnalysisRun::run(&AnalysisRun::twin("divider.msl"), AnalysisOverrides::dc(sweep, 0.0, 1.0, 0.5, &[])) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(sweep), "{message}"),
            other => panic!("`{sweep}`: expected E0801, found {other:?}"),
        }
    }
}

#[test]
fn an_ac_sweep_has_magnitude_and_phase_in_degrees() {
    // CLI-09 AC 2: `freq`, then `mag(<path>)` and `phase(<path>)` per printed signal; ac_rc.msl
    // from 1e3 to 1e7 at 10 per decade is 41 rows, the first at 1e3 and the last at 1e7; far
    // below the corner the RC passes everything (mag 1, phase near 0), far above it the phase
    // heads for -90 degrees
    let table = AnalysisRun::run(&AnalysisRun::twin("ac_rc.msl"), AnalysisOverrides::ac(1e3, 1e7, Some(10), None, &["out", "vin"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns, ["freq", "mag(AcRc.out)", "phase(AcRc.out)", "mag(AcRc.vin)", "phase(AcRc.vin)"]);
    assert_eq!(table.rows.len(), 41);
    assert!((TableReading::real(&table.rows[0][0]) - 1e3).abs() <= 1e-6 && (TableReading::real(&table.rows[40][0]) - 1e7).abs() <= 1.0);
    let (mag, phase) = (TableReading::real(&table.rows[0][1]), TableReading::real(&table.rows[0][2]));
    assert!((mag - 1.0).abs() <= 1e-3, "|out| at 1 kHz = {mag}");
    // the RC of ac_rc.msl (1 kOhm, 1.5915494309189535 nF): phase -atan(2 pi f R C), in degrees,
    // -0.5729 at 1 kHz; the spec's tolerance, 1e-2 degrees
    let expected = -(2.0 * std::f64::consts::PI * TableReading::real(&table.rows[0][0]) * 1000.0 * 1.5915494309189535e-9).atan().to_degrees();
    assert!((expected + 0.5729).abs() <= 1e-4, "the analytic phase at 1 kHz is {expected}");
    assert!((phase - expected).abs() <= 1e-2, "phase {phase} degrees at 1 kHz, expected {expected}");
    assert!(TableReading::real(&table.rows[40][2]) < -85.0, "phase at 10 MHz");
    // the source is the 1 V stimulus: magnitude 1, phase 0
    assert!((TableReading::real(&table.rows[10][3]) - 1.0).abs() <= 1e-9 && TableReading::real(&table.rows[10][4]).abs() <= 1e-9);
}

#[test]
fn points_sweeps_linearly() {
    // CLI-09 AC 6: `points = 5` from 1e3 to 5e3 is 1e3, 2e3, 3e3, 4e3, 5e3
    let table = AnalysisRun::run(&AnalysisRun::twin("ac_rc.msl"), AnalysisOverrides::ac(1e3, 5e3, None, Some(5), &["out"])).unwrap_or_else(|f| panic!("{f}"));
    let freqs: Vec<f64> = table.rows.iter().map(|r| TableReading::real(&r[0])).collect();
    for (got, want) in freqs.iter().zip([1e3, 2e3, 3e3, 4e3, 5e3]) {
        assert!((got - want).abs() <= 1e-6, "{freqs:?}");
    }
    assert_eq!(freqs.len(), 5);
}

#[test]
fn the_rc_corner_is_minus_3_db_and_minus_45_degrees() {
    // CLI-09 AC 7: ac_rc.msl, 1e3 to 1e7 at 10 per decade, at 1e5 the magnitude is within 1e-3 of
    // 0.7071067811865476 and the phase within 1e-2 degrees of -45 (the corner is exactly 100 kHz)
    let table = AnalysisRun::run(&AnalysisRun::twin("ac_rc.msl"), AnalysisOverrides::ac(1e3, 1e7, Some(10), None, &["out"])).unwrap_or_else(|f| panic!("{f}"));
    let row = table.rows.iter().find(|r| (TableReading::real(&r[0]) / 1e5 - 1.0).abs() <= 1e-9).unwrap_or_else(|| panic!("no row at 1e5"));
    let (mag, phase) = (TableReading::real(&row[1]), TableReading::real(&row[2]));
    assert!((mag - 0.7071067811865476).abs() <= 1e-3, "mag {mag}");
    assert!((phase + 45.0).abs() <= 1e-2, "phase {phase}");
}

#[test]
fn params_are_set_in_order_table_then_flags() {
    // CLI-10 AC 1 and 4: divider.msl is 10 V over r1 = 1k then r2 = 3k; r2.r = 1000 gives
    // 10 * 1000 / (1000 + 1000) = 5 for `mid`; the entries apply in order, so a later write of
    // the same param wins: r2.r = 9000 then r2.r = 1000 is 5, and 1000 then 9000 is 10 * 9/10 = 9
    let mid = |params: &[(&str, f64)]| {
        let table = AnalysisRun::run(&AnalysisRun::twin("divider.msl"), AnalysisOverrides::with_params(AnalysisOverrides::op(&["mid"]), params)).unwrap_or_else(|f| panic!("{f}"));
        TableReading::real(TableReading::value(&table, "Divider.mid"))
    };
    assert!((mid(&[("r2.r", 1000.0)]) - 5.0).abs() <= 1e-9);
    assert!((mid(&[("r2.r", 9000.0), ("r2.r", 1000.0)]) - 5.0).abs() <= 1e-9);
    assert!((mid(&[("r2.r", 1000.0), ("r2.r", 9000.0)]) - 9.0).abs() <= 1e-9);
    // the full path names the same param
    assert!((mid(&[("Divider.r2.r", 1000.0)]) - 5.0).abs() <= 1e-9);
}

#[test]
fn a_param_path_that_names_nothing_is_e0801() {
    // CLI-10 AC 2: E0801 naming the path, for a missing instance, a missing param and a path
    // with no instance, which names no param of the top; a typo is found before anything compiles
    for path in ["r9.r", "r2.nothing", "r"] {
        match AnalysisRun::run(&AnalysisRun::twin("divider.msl"), AnalysisOverrides::with_params(AnalysisOverrides::op(&[]), &[(path, 1.0)])) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(path), "{message}"),
            other => panic!("`{path}`: expected E0801, found {other:?}"),
        }
    }
}

/// `Top`: 10 V over its own param `r` then 3 kOhm.
const PARAM_OF_THE_TOP: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Top() {\n    r: f64 = 1k;\n    signal vin: Electrical;\n    signal mid: Electrical;\n    let v1 = Vsource(vin, gnd) { dc: 10.0 };\n    let r1 = Resistor(vin, mid) { r: r };\n    let r2 = Resistor(mid, gnd) { r: 3k };\n}\n";

#[test]
fn a_param_of_the_top_is_its_bare_name_or_its_full_path() {
    // 23.1: `r` and `Top.r` are one param; `mid` is 10 * 3k / (r + 3k), so 5 V at 3 kOhm and 7.5 V at the default 1 kOhm
    let near = |found: f64, want: f64, at: &str| assert!((found - want).abs() <= 1e-9, "{at}: {found}, not {want}");
    for path in ["r", "Top.r"] {
        let numbers = AnalysisOverrides::with_params(AnalysisOverrides::op(&["mid"]), &[(path, 3000.0)]);
        let texts = RequestOverrides { params: vec![(path.into(), piperine_api::HostValue::Text("3000".into()))], ..AnalysisOverrides::op(&["mid"]) };
        for overrides in [numbers, texts] {
            let table = AnalysisRun::run_text(PARAM_OF_THE_TOP, overrides).unwrap_or_else(|f| panic!("{path}: {f}"));
            near(TableReading::real(TableReading::value(&table, "Top.mid")), 5.0, path);
        }
        let swept = AnalysisRun::run_text(PARAM_OF_THE_TOP, AnalysisOverrides::dc(path, 1000.0, 3000.0, 2000.0, &["mid"])).unwrap_or_else(|f| panic!("{path}: {f}"));
        let mid = TableReading::column_of(&swept, "Top.mid");
        near(TableReading::real(&swept.rows[0][mid]), 7.5, path);
        near(TableReading::real(&swept.rows[1][mid]), 5.0, path);
    }
    // a name that is nothing in the top
    match AnalysisRun::run_text(PARAM_OF_THE_TOP, AnalysisOverrides::with_params(AnalysisOverrides::op(&["mid"]), &[("mid", 1.0)])) {
        Err(Failure::Host { code: "E0801", message }) => assert!(message.contains("`mid`"), "{message}"),
        other => panic!("expected E0801, found {other:?}"),
    }
}

#[test]
fn a_refused_value_is_e0802_and_nothing_runs() {
    // CLI-10 AC 3: `Resistor`'s `r: f64 where r > 0.0` refuses -5: E0802 naming the path and the
    // value, and no table
    match AnalysisRun::run(&AnalysisRun::twin("divider.msl"), AnalysisOverrides::with_params(AnalysisOverrides::op(&[]), &[("r2.r", -5.0)])) {
        Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("r2.r") && message.contains("-5"), "{message}"),
        other => panic!("expected E0802, found {other:?}"),
    }
}

/// `Top`: 10 V over 1 kOhm then 3 kOhm, built from the shared parts.
const DIVIDER: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Top() {\n    signal vin: Electrical;\n    signal mid: Electrical;\n    let v1 = Vsource(vin, gnd) { dc: 10.0 };\n    let r1 = Resistor(vin, mid) { r: 1k };\n    let r2 = Resistor(mid, gnd) { r: 3k };\n}\n";

/// `Top`: 10 V over 1 kOhm into `mid`, where an instance `x` of a module with no `analog` block hangs to ground.
const OPEN_INPUT: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\npub module Open(p: Electrical, n: Electrical) {}\nmodule Top() {\n    signal vin: Electrical;\n    signal mid: Electrical;\n    let v1 = Vsource(vin, gnd) { dc: 10.0 };\n    let r1 = Resistor(vin, mid) { r: 1k };\n    let x = Open(mid, gnd);\n}\n";

#[test]
fn tf_input_is_a_voltage_source_or_an_instance_driven_by_a_unit_current() {
    // HII-04 AC 4, as Part III 8.3 and the Book's tf sentence now state: an input with no potential contribution is excited by a
    // unit current across its one flow contribution. `r1` has only that flow: the current leaves its `p` (held by `v1`) and enters
    // `mid`, which sees 1 kOhm in parallel with 3 kOhm, so gain, input and output resistance are all 750 Ohm (volts per ampere)
    let tf = |text: &str, input: &str| AnalysisRun::run_text(text, RequestOverrides { input: Some(input.into()), output: Some("mid".into()), ..AnalysisOverrides::small_signal("tf") });
    let table = tf(DIVIDER, "r1").unwrap_or_else(|f| panic!("r1: {f}"));
    for (quantity, wanted) in [("gain", 750.0), ("input_impedance", 750.0), ("output_impedance", 750.0)] {
        let got = TableReading::real(TableReading::value(&table, quantity));
        assert!((got - wanted).abs() <= 1e-9 * wanted, "r1: {quantity} = {got}, wanted {wanted}");
    }

    // an instance with neither a potential branch nor a flow contribution has no flow to drive: E0801, named
    let Err(Failure::Host { code, message }) = tf(OPEN_INPUT, "x") else { panic!("an instance with no branch is no input") };
    assert_eq!((code, message.as_str()), ("E0801", "`x` names nothing in the design: the instance has no potential branch and no flow contribution, so no flow to read"));

    // and a voltage source is accepted by its entry or by its design path alike: 10 V over 1 kOhm
    // then 3 kOhm gives gain 3/4, input resistance 4 kOhm, output resistance 750 Ohm
    for input in ["v1", "Top.v1"] {
        let table = tf(DIVIDER, input).unwrap_or_else(|f| panic!("{input}: {f}"));
        for (quantity, wanted) in [("gain", 0.75), ("input_impedance", 4000.0), ("output_impedance", 750.0)] {
            let got = TableReading::real(TableReading::value(&table, quantity));
            assert!((got - wanted).abs() <= 1e-9 * wanted, "{input}: {quantity} = {got}, wanted {wanted}");
        }
    }
}

#[test]
fn tf_output_naming_nothing_is_e0801() {
    // HII-04 AC 5, and an input that names no instance, are E0801 naming the entry
    let tf = |input: &str, output: &str| RequestOverrides { input: Some(input.into()), output: Some(output.into()), ..AnalysisOverrides::small_signal("tf") };
    for (input, output, named) in [("v1", "nowhere", "nowhere"), ("ghost", "mid", "ghost")] {
        let Err(Failure::Host { code, message }) = AnalysisRun::run_text(DIVIDER, tf(input, output)) else { panic!("{input}/{output} is refused") };
        assert_eq!(code, "E0801");
        assert!(message.contains(named), "{message}");
    }
}

#[test]
fn pz_of_a_circuit_without_poles_fails() {
    // HII-05 AC 3: a resistive divider has no finite pole: the solver's error, no table
    let pz = RequestOverrides { input: Some("v1".into()), output: Some("mid".into()), ..AnalysisOverrides::small_signal("pz") };
    let Err(failure) = AnalysisRun::run_text(DIVIDER, pz) else { panic!("a circuit with no poles gives no table") };
    assert!(matches!(&failure, Failure::Solver { analysis: "pz", .. }), "{failure:?}");
    assert!(AnalysisRun::message(&failure).contains("no finite poles"), "{failure}");
}

#[test]
fn sensitivity_with_respect_to_naming_nothing_is_e0801() {
    // HII-06 AC 4: a `wrt` entry that names no param is E0801 naming it
    for entry in ["r1.nope", "ghost.r"] {
        let sens = RequestOverrides { with_respect_to: vec![entry.into()], print: vec!["mid".into()], ..AnalysisOverrides::small_signal("sens") };
        let Err(Failure::Host { code, message }) = AnalysisRun::run_text(DIVIDER, sens) else { panic!("{entry} is refused") };
        assert_eq!(code, "E0801");
        assert!(message.contains(entry), "{message}");
    }
}

#[test]
fn sensitivity_of_a_discrete_net_is_refused() {
    // HII-06 AC 5: a printed discrete net has no sensitivity: P0010 naming it
    let sens = RequestOverrides { with_respect_to: vec!["r1.r".into()], print: vec!["mid".into(), "flag".into()], ..AnalysisOverrides::small_signal("sens") };
    let with_flag = DIVIDER.replace("    let v1", "    signal flag: Bit = false;\n    let v1");
    let Err(Failure::Host { code, message }) = AnalysisRun::run_text(&with_flag, sens) else { panic!("a discrete net is refused") };
    assert_eq!(code, "P0010");
    assert!(message.contains("Top.flag"), "{message}");
}

#[test]
fn sensitivity_with_respect_to_a_param_others_derive_from_is_that_of_the_chain() {
    // `Mid.rr` is the value its child's `r` derives from (the probe of GAPS S2): v(b) = 3k / (rr + 3k), so -3k / 16e6 at 1k
    let text = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Mid(a: Electrical, b: Electrical) {\n    rr: f64 = 1k;\n    let r = Resistor { r: rr }(a, b);\n}\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.0 };\n    let m = Mid(a, b);\n    let r2 = Resistor(b, gnd) { r: 3k };\n}\n";
    let sens = RequestOverrides { with_respect_to: vec!["m.rr".into()], print: vec!["b".into()], ..AnalysisOverrides::small_signal("sens") };
    let table = AnalysisRun::run_text(text, sens).unwrap_or_else(|f| panic!("{f}"));
    let TableCell::Real(found) = table.rows[0][1] else { panic!("{table:?}") };
    assert!((found / (-3e3 / 16e6) - 1.0).abs() < 1e-9, "{found}");
    // the child's own param is not derived from anything: it is accepted
    let own = RequestOverrides { with_respect_to: vec!["r2.r".into()], print: vec!["b".into()], ..AnalysisOverrides::small_signal("sens") };
    let table = AnalysisRun::run_text(text, own).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns, ["param", "d(Top.b)"]);
}

/// `Top` of `PssRc`: the pulse source of the `pss_rc` twin (period 4 us, high for 2 us, 1 ps
/// edges, reading `now()` and its params) over 1 kOhm and 1 nF, written here from its parts.
const PSS_RC: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\nmodule Pulse(p: Electrical) { amp: f64 = 1.0; width: f64 = 2u; period: f64 = 4u; edge: f64 = 1p; }\nanalog for Pulse {\n    let ph = now() - period * (now() / period).floor();\n    let level = if ph < edge { ph / edge } else if ph < width { 1.0 } else if ph < width + edge { 1.0 - (ph - width) / edge } else { 0.0 };\n    v(p) +> amp * level;\n}\nmodule PssRc() {\n    signal vin: Electrical;\n    signal vout: Electrical;\n    let src = Pulse(vin);\n    let r1 = Resistor { r: 1k }(vin, vout);\n    let c1 = Capacitor { c: 1n }(vout, gnd);\n}\n";

/// A sine of 1 V into an RC with 2 pi f R C = 1, so the steady state is `sin(2 pi f t - pi/4) / sqrt 2`.
struct SineRc;

impl SineRc {
    fn source(frequency: f64) -> String {
        let omega = 2.0 * std::f64::consts::PI * frequency;
        let capacitance = 1.0 / (omega * 1e3);
        format!("pub module Resistor(p: Electrical, n: Electrical) {{ r: f64 where r > 0.0; }}\nanalog for Resistor {{ i(p, n) +> v(p, n) / r; }}\npub module Capacitor(p: Electrical, n: Electrical) {{ signal q: Charge; c: f64 where c >= 0.0; }}\nanalog for Capacitor {{ charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }}\nmodule Sine(p: Electrical) {{ }}\nanalog for Sine {{ v(p) +> ({omega:e} * now()).sin(); }}\nmodule Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n    let s = Sine(a);\n    let r1 = Resistor {{ r: 1k }}(a, b);\n    let c1 = Capacitor {{ c: {capacitance:e} }}(b, gnd);\n}}\n")
    }
}

/// A sine of 1 V at 1 MHz into 1 kOhm, with what `body` adds at `a` and at `b`.
struct PastBench;

impl PastBench {
    const RESISTOR: &'static str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\nmodule Sine(p: Electrical) { }\nanalog for Sine { v(p) +> (6.283185307179586e6 * now()).sin(); }\n";

    fn run(body: &str) -> Result<Table, Failure> {
        PastBench::run_after(body, 0.0)
    }

    /// A tenth of a sine of `volts` and nine tenths of its own output one period before.
    fn echo(volts: f64) -> String {
        format!("module Echo(a: Electrical, b: Electrical) {{ }}\nanalog for Echo {{ v(b) +> {volts:e} * 0.1 * v(a) + 0.9 * delay(b, 1u); }}\nmodule Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n    let s = Sine(a);\n    let t = Echo(a, b);\n    let r2 = Resistor {{ r: 50.0 }}(b, gnd);\n}}\n")
    }

    /// [`PastBench::run`], the shooting starting after a warm-up of `tstab` seconds.
    fn run_after(body: &str, tstab: f64) -> Result<Table, Failure> {
        PastBench::run_in_steps(body, tstab, 2e-9)
    }

    /// [`PastBench::run_after`], in steps of at most `max_step` seconds.
    fn run_in_steps(body: &str, tstab: f64, max_step: f64) -> Result<Table, Failure> {
        let text = format!("{}{body}", PastBench::RESISTOR);
        let overrides = RequestOverrides { analysis: Some("pss".into()), top: Some("Top".into()), period: Some(1e-6), tstab: Some(tstab), max_step: Some(max_step), print_step: Some(2.5e-7), print: vec!["b".into()], ..RequestOverrides::default() };
        AnalysisRun::run_text(&text, overrides)
    }
}

/// A phase that is not wrapped grows by one turn each period and has no periodic value: it is named before shooting
/// moves it, which would send it where its sine is noise and events fire without end.
#[test]
fn pss_refuses_a_state_that_grows_each_period() {
    let grows = "module Top() { signal q: Bit = true; signal d: Bit = false; signal turns: VSignal; signal over: Tracked; signal y: VSignal; }\nanalog for Top { potential(turns) +> if is_static() { 0.0 } else { idt(1k, 0.0) }; potential(over) +> (2.0 * PI * v(turns)).sin(); potential(y) +> if d { 5.0 } else { 0.0 }; }\ndigital for Top { on above(over) { q <- true; } on q.changed() { d <- q after 1p; } }\n";
    let overrides = RequestOverrides { analysis: Some("pss".into()), top: Some("Top".into()), period: Some(1e-3), max_step: Some(2e-5), max_steps: Some(20_000), ..RequestOverrides::default() };
    let said = AnalysisRun::message(&AnalysisRun::run_text(grows, overrides).map(drop).expect_err("a phase that grows"));
    assert!(said.contains("E0514: `node Top.turns` grows by 1 each period: it never repeats"), "{said}");
}

#[test]
fn pss_solves_a_slow_leak_and_refuses_an_orbit_lost_in_rounding() {
    let parts = "module Res(p: Electrical, n: Electrical) { r: f64; }\nanalog for Res { i(p, n) +> v(p, n) / r; }\nmodule Cap(p: Electrical, n: Electrical) { c: f64; signal q: Charge; }\nanalog for Cap { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n";
    let run = |top: &str| {
        let overrides = RequestOverrides { analysis: Some("pss".into()), top: Some("Top".into()), print: vec!["b".into()], period: Some(1e-6), max_step: Some(1e-8), ..RequestOverrides::default() };
        AnalysisRun::run_text(&format!("{parts}{top}"), overrides)
    };
    // a time constant of a million periods moves alike in two periods, and has its orbit
    let leak = "module Source(p: Electrical) { }\nanalog for Source { v(p) +> 50.0 * (1.0 - (6.283185307179586e6 * now()).cos()); }\nmodule Top() { signal x: Electrical; signal b: Electrical; let s = Source(x); let r = Res { r: 1e6 }(x, b); let c = Cap { c: 1u }(b, gnd); }\n";
    run(leak).expect("a slow leak is solved for");
    // 5 nA on 1 nF with 1e15 ohm across it: near its orbit of 5 MV, a period moves it by less than the tolerance from half a
    // megavolt off. Beside it a node that starts at 1 GV and moves by less than the rounding of its value in a period
    let charger = "module Source(p: Electrical) { mean: f64; }\nanalog for Source { i(p) +> -(mean * (1.0 - (6.283185307179586e6 * now()).cos())); }\n";
    let high = "module High(p: Electrical) { }\nanalog for High { v(p) +> 1e9 + 0.5 * (1.0 - (6.283185307179586e6 * now()).cos()); }\nmodule Top() { signal x: Electrical; signal high: Electrical; signal b: Electrical; let h = High(x); let r = Res { r: 1k }(x, high); let c = Cap { c: 100u }(high, gnd); let i = Source { mean: 5n }(b); let cb = Cap { c: 1n }(b, gnd); let rb = Res { r: 1e15 }(b, gnd); }\n";
    let table = run(&format!("{charger}{high}")).unwrap_or_else(|f| panic!("{f}"));
    let found = TableReading::real(&table.rows[0][1]);
    assert!((found / 5e6 - 1.0).abs() < 1e-2, "{found} for 5e6");
    // a capacitor charged for ever: shooting carries it to where a period's charge no longer shows
    let charged = "module Top() { signal b: Electrical; let i = Source { mean: 5e-4 }(b); let c = Cap { c: 1u }(b, gnd); let r = Res { r: 1e15 }(b, gnd); }\n";
    let said = AnalysisRun::message(&run(&format!("{charger}{charged}")).expect_err("no orbit"));
    assert!(said.contains("E0514: `node Top.b"), "{said}");
}

#[test]
fn pss_refuses_a_past_that_a_shot_does_not_carry() {
    // §16.3, `E0513`: a lossless line of the library (a `delay`) and a `convolve`, each named by its instance
    let line = "use std::spice::line::lossless::LosslessTransmissionLine;\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    signal src: Electrical;\n    let s = Sine(src);\n    let r1 = Resistor { r: 50.0 }(src, a);\n    let t = LosslessTransmissionLine { z0: 50.0, td: Some(100n) }(a, gnd, b, gnd);\n    let r2 = Resistor { r: 50.0 }(b, gnd);\n}\n";
    let convolution = "module Smoother(a: Electrical, b: Electrical) { }\nanalog for Smoother { v(b) +> convolve(a, |t| 0.5 * t * t, 1.0, |w| (1.0, 0.0)); }\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let s = Sine(a);\n    let t = Smoother(a, b);\n    let r2 = Resistor { r: 50.0 }(b, gnd);\n}\n";
    for (body, term) in [(line, "the delay at"), (convolution, "the convolution at")] {
        let message = AnalysisRun::message(&PastBench::run(body).expect_err("a past a shot does not carry"));
        assert!(message.contains("E0513") && message.contains(term) && message.contains("in `Top.t`"), "{message}");
    }
    // a pulse the warm-up left in a delay, which no period makes again, would enter the orbit unseen
    let ghost = "module Once(b: Electrical) { signal w: Electrical; }\nanalog for Once { v(w) +> if now() > 1.9u && now() < 1.95u { 1.0 } else { 0.0 }; v(b) +> delay(w, 150n); }\nmodule Top() {\n    signal b: Electrical;\n    let t = Once(b);\n    let r2 = Resistor { r: 50.0 }(b, gnd);\n}\n";
    let message = AnalysisRun::message(&PastBench::run_after(ghost, 2e-6).expect_err("a past that does not repeat"));
    assert!(message.contains("E0513") && message.contains("in `Top.t`"), "{message}");
}

#[test]
fn pss_refuses_an_echo_that_has_not_settled_at_any_size_of_the_signal() {
    // §16.3 rule 4: an echo that keeps 0.9 of itself each period changes, 50 periods in, by less than the tolerance, and ten
    // times that is still to come; after 100 it is the sine. The circuit is linear, so 100 uV are judged as 1 V is
    for volts in [1.0, 1e-4] {
        let echo = PastBench::echo(volts);
        let message = AnalysisRun::message(&PastBench::run_in_steps(&echo, 50e-6, 1e-8).err().unwrap_or_else(|| panic!("{volts} V: a past that has not settled ran")));
        assert!(message.contains("E0513") && message.contains("in `Top.t`"), "{volts} V: {message}");
        let table = PastBench::run_in_steps(&echo, 100e-6, 1e-8).unwrap_or_else(|f| panic!("{volts} V: {f}"));
        assert!((TableReading::real(&table.rows[0][1]) / volts - 1.0).abs() < 1e-3, "{volts} V, a quarter of a period in: {table:?}");
    }
}

#[test]
fn pss_judges_a_past_only_on_an_orbit_it_found() {
    // §16.3 rule 4: the run's own error stays the answer when there is no orbit to judge
    let fault = "module Fault(a: Electrical, b: Electrical) { }\nanalog for Fault { v(b) +> delay(a, 100n) + if now() > 1.3u { 1.0 / (v(a) - v(a)) } else { 0.0 }; }\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let s = Sine(a);\n    let t = Fault(a, b);\n    let r2 = Resistor { r: 50.0 }(b, gnd);\n}\n";
    let message = AnalysisRun::message(&PastBench::run(fault).expect_err("an infinite contribution"));
    assert!(message.contains("E0507") && !message.contains("E0513"), "{message}");
}

#[test]
fn pss_runs_a_past_that_repeats() {
    // §16.3 rule 4: a delayed constant, and a delayed sine once the warm-up is longer than the delay
    let delayed = |source: &str| format!("module Line(a: Electrical, b: Electrical) {{ }}\nanalog for Line {{ v(b) +> delay(a, 100n); }}\nmodule Rail(p: Electrical) {{ }}\nanalog for Rail {{ v(p) +> 2.0; }}\nmodule Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n    let s = {source}(a);\n    let t = Line(a, b);\n    let r2 = Resistor {{ r: 50.0 }}(b, gnd);\n}}\n");
    // at a quarter of the period: the rail, and the sine 100 ns before
    for (source, tstab, followed) in [("Rail", 0.0, 2.0), ("Sine", 2e-6, (6.283185307179586 * 0.15_f64).sin())] {
        let table = PastBench::run_after(&delayed(source), tstab).unwrap_or_else(|f| panic!("{f}"));
        let found = TableReading::real(&table.rows[1][1]);
        assert!((found - followed).abs() < 1e-2, "{source}: {found} for {followed}");
    }
}

#[test]
fn pss_runs_a_delay_that_no_transient_reads() {
    // §16.3 rule 4, §14 rule 9: the site keeps zeros in a transient, so no past is dropped
    let idle = "module Phase(a: Electrical, b: Electrical) { }\nanalog for Phase { v(b) +> if !analysis(Analysis::Transient) { delay(a, 100n) } else { v(a) }; }\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let s = Sine(a);\n    let t = Phase(a, b);\n    let r2 = Resistor { r: 50.0 }(b, gnd);\n}\n";
    let table = PastBench::run(idle).unwrap_or_else(|f| panic!("{f}"));
    let followed: Vec<f64> = table.rows.iter().map(|row| TableReading::real(&row[1])).collect();
    assert!((followed[1] - 1.0).abs() < 1e-2, "{followed:?}");
}

#[test]
fn pss_refuses_a_commit_that_the_period_does_not_hand_on() {
    // §16.3 rule 4, `E0513`: the delayed commits of the first period fall in the second, and a shot starts with no queue of
    // its own
    let late = "module Late(f: Electrical, b: Electrical, out q: Bit = false) { signal over: Electrical; }\nanalog for Late { v(over) +> v(f) - 0.5; v(b) +> if q { 1.0 } else { 0.0 }; }\ndigital for Late { on cross(over) { q <- true after 950n; } on q.rise() { q <- false after 200n; } }\nmodule Top() {\n    signal f: Electrical;\n    signal b: Electrical;\n    signal q: Bit;\n    let s = Sine(f);\n    let k = Late(f, b, q);\n}\n";
    let message = AnalysisRun::message(&PastBench::run(late).expect_err("a commit a shot does not carry"));
    assert!(message.contains("E0513") && message.contains("`Top.q` by `Top.k`"), "{message}");
}

#[test]
fn pss_starts_a_held_value_from_the_steady_state() {
    // the hold keeps, over the first half of each period, the value the filtered sine had at the end of the last:
    // a shot takes it from its start, not from the warm-up, so `b` is at once what it is at the end of the period
    let hold = "module Hold(f: Electrical, b: Electrical) { }\nanalog for Hold { let phase = now() - 1e-6 * (now() / 1e-6).floor(); v(b) +> if phase >= 0.5e-6 { v(f) } else { last_accepted(b).unwrap_or(0.0) }; }\nmodule Capacitance(p: Electrical) { signal q: Charge; }\nanalog for Capacitance { charge(q) +> 1e-10 * v(p); i(p) +> ddt(q); }\nmodule Top() {\n    signal src: Electrical;\n    signal f: Electrical;\n    signal b: Electrical;\n    let s = Sine(src);\n    let r1 = Resistor { r: 1k }(src, f);\n    let c1 = Capacitance(f);\n    let h = Hold(f, b);\n}\n";
    let table = PastBench::run(hold).unwrap_or_else(|f| panic!("{f}"));
    let held: Vec<f64> = table.rows.iter().map(|row| TableReading::real(&row[1])).collect();
    // f = sin(wt - atan(wRC)) / sqrt(1 + (wRC)^2) at the end of a period
    let omega_rc = std::f64::consts::TAU * 0.1;
    let steady = -omega_rc / (1.0 + omega_rc * omega_rc);
    assert!((held[1] - held[4]).abs() < 1e-6 && (held[1] - steady).abs() < 1e-2, "{held:?}, steady {steady}");
}

#[test]
fn pss_solves_a_period_that_is_no_whole_number_of_ticks_and_ends_at_it() {
    // §16.3: the period is exact, not a tick. The orbit of the RC is the analytic one
    for frequency in [300e3, 3e6, 7e6, 13.56e6, 30e6, 300e6, 1e9, 2.4e9] {
        let period = 1.0 / frequency;
        // one frequency shoots after a warm-up that is no whole number of ticks either
        let tstab = if frequency == 13.56e6 { 10.0 * period } else { 0.0 };
        let overrides = RequestOverrides {
            analysis: Some("pss".into()),
            top: Some("Top".into()),
            period: Some(period),
            tstab: Some(tstab),
            print: vec!["b".into()],
            ..RequestOverrides::default()
        };
        let table = AnalysisRun::run_text(&SineRc::source(frequency), overrides).unwrap_or_else(|failure| panic!("{frequency:e} Hz: {failure}"));
        let times = TableReading::times(&table);
        let last = *times.last().expect("rows");
        assert!((last - tstab - period).abs() <= period * 1e-12, "{frequency:e} Hz: the period from {tstab:e} ends at {last:e}");
        for (time, value) in times.iter().zip(table.rows.iter().map(|row| TableReading::real(&row[1]))) {
            let expected = (2.0 * std::f64::consts::PI * frequency * time - std::f64::consts::FRAC_PI_4).sin() / 2f64.sqrt();
            assert!((value - expected).abs() < 2e-3, "{frequency:e} Hz at {time:e}: {value} is not {expected}");
        }
    }
}

/// A clock that toggles a bit every `T / divisions`, `divisions` even, beside the sine of `SineRc` or driving its RC.
struct ClockedRc;

impl ClockedRc {
    /// The modules of the clock, of the source the clock drives, and of the reader of the sine at each edge: `near`
    /// says whether the sine was within 0.1 uV of zero there.
    const MODULES: &str = "module Clock(out q: Bit = false) { half: f64; }\ndigital for Clock { on init() || q.changed() { q <- !q after half; } }\nmodule Driver(p: Electrical, in q: Bit) {}\nanalog for Driver { v(p) +> if q { 1.0 } else { 0.0 }; }\nmodule Reader(a: Electrical, in q: Bit, out near: Bit = true) {}\ndigital for Reader { on q.changed() { near <- v(a) < 1e-7 && v(a) > -1e-7; } }\n";

    /// `SineRc` with a clock beside it, driving nothing.
    fn beside(frequency: f64, divisions: f64) -> String {
        Self::with(&SineRc::source(frequency), &format!("signal q: Bit;\n    let k = Clock(q) {{ half: {:e} }};", 1.0 / frequency / divisions))
    }

    /// `beside`, with a reader of the sine at each edge.
    fn read(frequency: f64, divisions: f64) -> String {
        Self::beside(frequency, divisions).replace("signal q: Bit;", "signal q: Bit;\n    signal near: Bit;\n    let m = Reader(a, q, near);")
    }

    /// The RC of `SineRc` driven by the clock in place of the sine.
    fn driving(frequency: f64, divisions: f64) -> String {
        Self::beside(frequency, divisions).replace("let s = Sine(a);", "let s = Driver(a, q);")
    }

    /// `source` with `MODULES`, and with `parts` first in `Top`.
    fn with(source: &str, parts: &str) -> String {
        format!("{}{}", Self::MODULES, source.replace("module Top() {", &format!("module Top() {{\n    {parts}")))
    }

    /// The steady state of `driving` at `time`: an exponential from edge to edge, the source at 0 V first.
    fn driven_orbit(frequency: f64, divisions: f64, time: f64) -> f64 {
        let (half, tau) = (1.0 / frequency / divisions, 1.0 / (2.0 * std::f64::consts::PI * frequency));
        let edges = (time / half * (1.0 + 1e-12)).floor();
        let decay = (-(time - edges * half) / tau).exp();
        let high = 1.0 / (1.0 + (-half / tau).exp());
        if edges % 2.0 == 0.0 { high * decay } else { 1.0 - high * decay }
    }

    /// One period of `source` after `tstab`, `prints` in its columns; it ends at `tstab + 1 / frequency` itself.
    fn period(source: &str, frequency: f64, tstab: f64, prints: &[&str]) -> Table {
        let period = 1.0 / frequency;
        let overrides = RequestOverrides {
            analysis: Some("pss".into()),
            top: Some("Top".into()),
            period: Some(period),
            tstab: Some(tstab),
            print: prints.iter().map(|name| name.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let table = AnalysisRun::run_text(source, overrides).unwrap_or_else(|failure| panic!("{frequency:e} Hz after {tstab:e} s: {failure}"));
        assert_eq!(TableReading::times(&table).last(), Some(&(tstab + period)), "{frequency:e} Hz after {tstab:e} s");
        table
    }
}

#[test]
fn pss_keeps_its_period_with_a_clock_edge_on_the_last_tick() {
    // §15 T8, §16.3: with a clock of T/2 or T/4 the last edge of the period is due on the tick nearest T, or on one
    // before it, wherever T lies between two ticks. The clock drives nothing: the orbit is the RC's own
    let cases = [
        (7e6, 2.0), (13.56e6, 2.0), (15e6, 2.0), (21e6, 2.0), (27.12e6, 2.0), (33e6, 2.0), (70e6, 2.0), (130e6, 2.0), (433.92e6, 2.0),
        (13.56e6, 4.0), (21e6, 4.0), (27.12e6, 4.0), (130e6, 4.0), (433.92e6, 4.0),
    ];
    for (frequency, divisions) in cases {
        for tstab in [0.0, 1.0 / frequency, 4.0 / frequency] {
            let table = ClockedRc::period(&ClockedRc::beside(frequency, divisions), frequency, tstab, &["b"]);
            for row in &table.rows {
                let (time, value) = (TableReading::real(&row[0]), TableReading::real(&row[1]));
                let expected = (2.0 * std::f64::consts::PI * frequency * time - std::f64::consts::FRAC_PI_4).sin() / 2f64.sqrt();
                assert!((value - expected).abs() < 2e-3, "{frequency:e} Hz, T/{divisions}, at {time:e}: {value} is not {expected}");
            }
        }
    }
}

#[test]
fn pss_of_an_rc_a_clock_drives_is_the_analytic_orbit() {
    // §16.3: the clock's edges move the orbit. At 27.12 and 433.92 MHz two periods round to one tick more than twice
    // one: the edge at the end of the second period is still its last tick, so both ends hold the value before it
    for (frequency, divisions) in [(7e6, 2.0), (13.56e6, 2.0), (15e6, 2.0), (13.56e6, 4.0), (21e6, 4.0), (27.12e6, 4.0), (130e6, 4.0), (433.92e6, 4.0)] {
        for tstab in [0.0, 1.0 / frequency, 4.0 / frequency] {
            let table = ClockedRc::period(&ClockedRc::driving(frequency, divisions), frequency, tstab, &["b"]);
            for row in &table.rows {
                let (time, value) = (TableReading::real(&row[0]), TableReading::real(&row[1]));
                let expected = ClockedRc::driven_orbit(frequency, divisions, time);
                assert!((value - expected).abs() < 3e-3, "{frequency:e} Hz, T/{divisions}, at {time:e}: {value} is not {expected}");
            }
        }
    }
}

#[test]
fn a_reaction_on_the_last_tick_of_a_period_reads_the_solution_at_the_period_itself() {
    // §15 T8 at 433.92 MHz: T is 2304572.271 ticks and the sine is zero there, 0.74 uV off at the tick nearest T, where
    // the clock's second edge is due. The first edge, at half of that tick, reads 0.37 uV
    let frequency = 433.92e6;
    let table = ClockedRc::period(&ClockedRc::read(frequency, 2.0), frequency, 0.0, &["near", "q"]);
    let bits = |row: &[TableCell]| (row[1].clone(), row[2].clone());
    let (low, high) = (bits(&table.rows[0]).1, bits(&table.rows[0]).0);
    assert_ne!(low, high, "the clock starts low and `near` starts true");
    let last = table.rows.last().expect("rows");
    assert_eq!(bits(last), (high, low.clone()), "the second edge ran at T, where the sine is zero");
    let before = &table.rows[table.rows.len() - 2];
    assert_eq!(bits(before).0, low, "the first edge read the sine off its zero");
}

#[test]
fn pss_gives_one_period_of_rows() {
    // HII-07 AC 1: `time` first, one column per printed signal, rows from t0 to t0 + T
    let table = AnalysisRun::pss_run(AnalysisOverrides::pss(4e-6, 8e-6, None)).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[0], "time");
    assert_eq!(table.columns.len(), 2, "{:?}", table.columns);
    let t = TableReading::times(&table);
    assert!(t.len() > 4, "one row per accepted step: {}", t.len());
    assert!((t[0] - 8e-6).abs() < 1e-12, "starts at t0: {}", t[0]);
    assert!((t[t.len() - 1] - 12e-6).abs() < 1e-12, "ends at t0 + T: {}", t[t.len() - 1]);
    assert!(t.windows(2).all(|w| w[0] < w[1]), "time increases");
    // the orbit closes: the last row of the period is the first
    let v = TableReading::column_of(&table, &table.columns[1].clone());
    let (first, last) = (TableReading::real(&table.rows[0][v]), TableReading::real(&table.rows[table.rows.len() - 1][v]));
    assert!((first - last).abs() < 1e-3, "x(t0) = {first}, x(t0 + T) = {last}");
}

#[test]
fn pss_on_a_grid_gives_the_grid_rows() {
    // HII-07 AC 2: one row per t0 + k*h up to t0 + T (101 rows for h = T / 100)
    let table = AnalysisRun::pss_run(AnalysisOverrides::pss(4e-6, 8e-6, Some(4e-8))).unwrap_or_else(|f| panic!("{f}"));
    let t = TableReading::times(&table);
    assert_eq!(t.len(), 101, "{} rows", t.len());
    for (k, time) in t.iter().enumerate() {
        let want = 8e-6 + k as f64 * 4e-8;
        assert!((time - want).abs() < 1e-12, "row {k}: {time} against {want}");
    }
}

#[test]
fn pss_starts_its_orbit_at_tstab() {
    // HII-07 AC 3: `t0` is `tstab`, whatever it is: the first row is at `tstab`, the last at
    // `tstab + T`, and the orbit does not depend on it (the end of the high half, at 10 us, is
    // 1 / (1 + exp(-2)) of the 1 V drive, reached from a start at 8 us or at 9 us)
    let closed = 1.0 / (1.0 + (-2.0_f64).exp());
    for tstab in [8e-6, 9e-6] {
        let table = AnalysisRun::pss_run(AnalysisOverrides::pss(4e-6, tstab, Some(1e-7))).unwrap_or_else(|f| panic!("tstab {tstab}: {f}"));
        let t = TableReading::times(&table);
        assert!((t[0] - tstab).abs() < 1e-12 && (t[t.len() - 1] - (tstab + 4e-6)).abs() < 1e-12, "tstab {tstab}: {} to {}", t[0], t[t.len() - 1]);
        let row = table.rows.iter().find(|r| (TableReading::real(&r[0]) - 10e-6).abs() < 1e-12).unwrap_or_else(|| panic!("tstab {tstab}: no row at 10 us"));
        assert!((TableReading::real(&row[1]) - closed).abs() < 1e-3, "tstab {tstab}: {} against {closed}", TableReading::real(&row[1]));
    }
}

#[test]
fn pss_that_does_not_converge_fails() {
    // HII-07 AC 6: a period the drive does not have (4 us drive, period 3 us) has no orbit: the
    // solver's own error names the residual, and there is no table
    let Err(failure) = AnalysisRun::pss_run(AnalysisOverrides::pss(3e-6, 0.0, None)) else { panic!("a period the drive does not have gives no orbit") };
    assert!(matches!(&failure, Failure::Solver { analysis: "pss", .. }), "{failure:?}");
    let text = format!("{failure}");
    // the shot over 3 us of a 4 us drive lands a full volt off the next one: the residual named is 1
    assert!(text.contains("does not repeat: |x(2T) \u{2212} x(T)| = 1.000e0"), "{text}");
}

#[test]
fn a_pss_orbit_that_does_not_close_at_the_step_says_so() {
    // HII-07 AC 6 (F8): the drive is periodic, but with no step cap a step misplaces its 1 ps
    // edges and the orbit does not repeat; the error says the step is a possible cause instead
    // of blaming the drive alone, and there is no table
    let Err(failure) = AnalysisRun::pss_run(RequestOverrides { max_step: None, ..AnalysisOverrides::pss(4e-6, 8e-6, None) }) else { panic!("an uncapped step misplaces the edges of the twin's source") };
    let text = format!("{failure}");
    assert!(text.contains("does not repeat") && text.contains("misplaces") && text.contains("maximum step"), "{text}");
}

#[test]
fn a_pss_plot_draws_its_rows() {
    // HII-07 AC 7: the plot of a pss run is drawn from its table, as a transient's
    let (_dir, file) = AnalysisRun::pss_file();
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { plot: Some("p.svg".into()), ..AnalysisOverrides::pss(4e-6, 8e-6, Some(4e-8)) };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let plot = session.plot().unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 101);
    let points: usize = plot.panels.iter().flat_map(|p| &p.series).map(|s| s.runs.iter().map(Vec::len).sum::<usize>()).sum();
    assert_eq!(points, 101, "the panel draws the 101 rows of the table");
    assert_eq!(plot.panels[0].horizontal_axis.title, "time");
}

#[test]
fn pss_takes_the_sessions_step_budget() {
    // HII-02 AC 9 reaches every transient of the session, the shots of a pss among them: a
    // budget of 100 attempts cannot cover a period of 4000 steps of 1 ns
    let (period, budget) = (4e-6, 100);
    let Err(failure) = AnalysisRun::pss_run(RequestOverrides { max_steps: Some(budget), ..AnalysisOverrides::pss(period, 8e-6, None) }) else { panic!("{budget} attempts cannot cover a period") };
    assert!(matches!(&failure, Failure::Solver { analysis: "pss", .. }), "{failure:?}");
}

#[test]
fn a_where_holds_at_equality_and_reads_the_other_params() {
    // Part III 8.1 and §0.3: `x >= 0.0` takes 0; `v_release < v_pick` is checked against the
    // pick's value now. The entries of a table are one write (§23.1 rule 6): every value is in place
    // before each dependent `where` is judged, once
    // `fixtures/bounded_params.msl`: a `Thresh` with a param bounded below by a constant
    // (`x >= 0.0`) and one bounded by another param (`v_release < v_pick`); the CLI tests share it
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bounded_params.msl");
    let overrides = |params: &[(&str, f64)]| AnalysisOverrides::with_params(RequestOverrides { top: Some("Top".into()), ..AnalysisOverrides::op(&["a"]) }, params);
    for accepted in [&[("Top.t.x", 0.0)][..], &[("Top.t.v_release", 1.5)], &[("Top.t.v_release", 1.2)], &[("Top.t.v_release", 0.5), ("Top.t.v_pick", 1.0)], &[("Top.t.v_pick", 1.0), ("Top.t.v_release", 0.5)]] {
        AnalysisRun::run(&file, overrides(accepted)).unwrap_or_else(|f| panic!("{accepted:?}: {f}"));
    }
    for refused in [&[("Top.t.x", -1.0)][..], &[("Top.t.v_release", 2.0)], &[("Top.t.v_release", 2.5)], &[("Top.t.v_pick", 1.0)], &[("Top.t.v_pick", 1.0), ("Top.t.v_release", 1.5)], &[("Top.t.v_release", 1.5), ("Top.t.v_pick", 1.0)]] {
        match AnalysisRun::run(&file, overrides(refused)) {
            Err(Failure::Host { code: "E0802", .. }) => {}
            other => panic!("{refused:?}: expected E0802, found {other:?}"),
        }
    }
}

/// 1 V behind 1 kohm into 1 uF, with every step capped at 100 us by `bound_step`.
const BOUNDED: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Top() {
    signal a: Electrical;
    signal b: Electrical;
    let r = Resistor { r: 1k }(a, b);
    let c = Capacitor { c: 1u }(b, gnd);
}
analog for Top { v(a, gnd) +> 1.0; bound_step(1.0e-4); }
";

#[test]
fn a_bound_step_is_no_jump() {
    // Part IV §14.10.3: the cap holds (every step is at most 100 us) and no accepted step reads a jump, whose step the
    // integrator would restart short (Part V §15.2.6)
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, BOUNDED).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { top: Some("Top".into()), ..AnalysisOverrides::transient(1e-3, &["b"]) };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let times: Vec<f64> = table.rows.iter().map(|row| TableReading::real(&row[0])).collect();
    assert!(times.len() > 10, "{times:?}");
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] <= 1.0e-4 * (1.0 + 1.0e-9)), "the cap holds: {times:?}");
    let statistics = session.outcome().statistics.clone().expect("a transient leaves its statistics");
    assert_eq!(statistics.analog().jump_steps, 0, "a cap is no jump");
}

/// A divider whose two resistances sit on a bound of their `where`: `r1` on its lower one, `r2` on its upper one.
const ON_ITS_BOUND: &str = "module Src(a: Electrical) { dc: f64 = 1.0; }\n\
analog for Src { v(a) +> dc; }\n\
module Low(a: Electrical, b: Electrical) { r: f64 = 1.0 where r >= 1.0; }\n\
analog for Low { i(a, b) +> v(a, b) / r; }\n\
module High(a: Electrical, b: Electrical) { r: f64 = 3.0 where r <= 3.0; }\n\
analog for High { i(a, b) +> v(a, b) / r; }\n\
module Top() { signal a: Electrical; signal b: Electrical; let s = Src(a); let r1 = Low(a, b); let r2 = High(b, gnd); }\n";

#[test]
fn sens_of_a_param_on_the_bound_of_its_where_is_the_derivative_there() {
    // v(b) = r2 / (r1 + r2) at r1 = 1, r2 = 3: d/dr1 = -r2 / 16 and d/dr2 = r1 / 16; the other side of each is refused by its
    // `where`, which a derivative does not ask
    let overrides = RequestOverrides { analysis: Some("sens".into()), print: vec!["b".into()], with_respect_to: vec!["r1.r".into(), "r2.r".into()], ..RequestOverrides::default() };
    let table = AnalysisRun::run_text(ON_ITS_BOUND, overrides).unwrap_or_else(|f| panic!("{f}"));
    for (row, wanted) in [-3.0 / 16.0, 1.0 / 16.0].into_iter().enumerate() {
        let TableCell::Real(found) = table.rows[row][1] else { panic!("{table:?}") };
        assert!(((found - wanted) / wanted).abs() < 1e-5, "row {row}: {found} against {wanted}");
    }
}

/// A diode behind a resistor, and a node on a corner of `Top.k` beside one that is not.
const NONLINEAR: &str = "module Vs(p: Electrical) { dc: f64 = 1.0; }\n\
analog for Vs { v(p) +> dc; }\n\
module Res(a: Electrical, b: Electrical) { r: f64 = 1e3; }\n\
analog for Res { i(a, b) +> v(a, b) / r; }\n\
module Dio(a: Electrical) { is: f64 = 1e-14; }\n\
analog for Dio { i(a) +> is * ((v(a) / vt(300.15)).exp() - 1.0); }\n\
module Top() { k: f64 = 2.0; signal x: Electrical; signal d: Electrical; signal corner: Electrical; signal beside: Electrical; let s = Vs(x); let r = Res(x, d); let dd = Dio(d); }\n\
analog for Top { v(corner) +> (k - 2.0).abs(); v(beside) +> 3.0 * k; }\n";

#[test]
fn sens_gives_the_derivatives_and_the_codes_of_gradients() {
    let wrt = ["s.dc", "r.r", "dd.is", "k"];
    let print = ["d", "corner", "beside"];
    let texts = |entries: &[&str]| entries.iter().map(|entry| entry.to_string()).collect::<Vec<String>>();
    let of = |analysis: &str| RequestOverrides { analysis: Some(analysis.into()), print: texts(&print), ..RequestOverrides::default() };
    let sens = AnalysisRun::run_text(NONLINEAR, RequestOverrides { with_respect_to: texts(&wrt), ..of("sens") }).unwrap_or_else(|f| panic!("{f}"));
    let point = AnalysisRun::run_text(NONLINEAR, RequestOverrides { gradients: texts(&wrt), ..of("op") }).unwrap_or_else(|f| panic!("{f}"));
    for param in 0..wrt.len() {
        for signal in 0..print.len() {
            assert_eq!(sens.rows[param][signal + 1], point.rows[signal][param + 2], "d({})/d({})", print[signal], wrt[param]);
        }
    }
    assert_eq!(sens.rows[3][2], TableCell::Text("P0010".into()), "the corner");
    // (dc - v) / r = is (exp(v / vt) - 1), solved here by bisection
    let vt = 1.380649e-23 * 300.15 / 1.602176634e-19;
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for _ in 0..200 {
        let middle = 0.5 * (low + high);
        if (1.0 - middle) / 1e3 > 1e-14 * ((middle / vt).exp() - 1.0) { low = middle } else { high = middle }
    }
    let slope = 1e-14 * (low / vt).exp() / vt;
    let expected = 1e-3 / (1e-3 + slope);
    let TableCell::Real(found) = sens.rows[0][1] else { panic!("{sens:?}") };
    assert!((found / expected - 1.0).abs() < 1e-3, "{found} against {expected}");
}

/// Two derivatives of calls that emit, one of which takes a text the run chooses: `ddx(2x^2)` and `ddx(3x^2)` at `x` 0.75.
const DIFFERENTIATED_RECORDS: &str = "fn seen(x: f64) -> f64 { emit(\"seen\", x: x); 2.0 * x * x }\n\
fn tagged(tag: str, x: f64) -> f64 { emit(\"seen\", tag: tag, x: x); 3.0 * x * x }\n\
module S(a: Electrical) { }\n\
analog for S { v(a) +> 0.75; }\n\
module D(a: Electrical, b: Electrical, c: Electrical) { }\n\
analog for D { v(b) +> ddx(seen(v(a)), v(a)); v(c) +> ddx(tagged(if v(a) > 0.5 { \"high\" } else { \"low\" }, v(a)), v(a)); }\n\
module Top() { signal a: Electrical; signal b: Electrical; signal c: Electrical; let s = S(a); let d = D(a, b, c); }\n";

#[test]
fn a_call_that_emits_or_takes_a_text_of_the_run_has_its_derivative() {
    // §14.2, §14.5: `ddx(2 v^2, v)` is `4 v` = 3 and `ddx(3 v^2, v)` is `6 v` = 4.5 at `v` = 0.75
    let overrides = RequestOverrides { analysis: Some("op".into()), print: vec!["b".into(), "c".into()], ..RequestOverrides::default() };
    let table = AnalysisRun::run_text(DIFFERENTIATED_RECORDS, overrides).unwrap_or_else(|f| panic!("{f}"));
    for (row, wanted) in [3.0, 4.5].into_iter().enumerate() {
        let TableCell::Real(found) = table.rows[row][1] else { panic!("{table:?}") };
        assert!((found - wanted).abs() < 1e-9, "row {row}: {found} against {wanted}");
    }
}

/// Programs of the compatibility ledger that run: see the tests below.
struct CompatibilityRun;

impl CompatibilityRun {
    /// The reals of the operating point of `text` at each of `printed`.
    fn operating_point(text: &str, printed: &[&str]) -> Vec<f64> {
        let print = printed.iter().map(|path| path.to_string()).collect();
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print, ..RequestOverrides::default() };
        let table = AnalysisRun::run_text(text, overrides).unwrap_or_else(|f| panic!("{f}"));
        table.rows.iter().map(|row| match row[1] {
            TableCell::Real(value) => value,
            _ => panic!("a real: {table:?}"),
        }).collect()
    }
}

#[test]
fn a_ddx_is_an_operand_and_goes_through_f32() {
    // COMPAT-02, §14.2: at `v(a)` = 2, `1 + ddx(v^2, v)` is `1 + 4` = 5; the derivative of a conversion between floats is
    // that of its operand (§14.2.3, decided 2026-12-24: it was 0, which left a device that computes in `f32` with no slope), so 1
    let text = "module S(a: Electrical) { }\nanalog for S { v(a) +> 2.0; }\nmodule D(a: Electrical, b: Electrical, c: Electrical) { }\n\
                analog for D { v(b) +> 1.0 + ddx(v(a) * v(a), v(a)); v(c) +> ddx((v(a) as f32) as f64, v(a)); }\n\
                module Top() { signal a: Electrical; signal b: Electrical; signal c: Electrical; let s = S(a); let d = D(a, b, c); }\n";
    let found = CompatibilityRun::operating_point(text, &["b", "c"]);
    assert!((found[0] - 5.0).abs() < 1e-9 && (found[1] - 1.0).abs() < 1e-12, "{found:?}");
}

#[test]
fn a_carrier_an_undelayed_definition_drives_needs_no_initial_value() {
    // COMPAT-02: `x` has no initial value and `x = a` drives it: it is `a`, 5, from the start
    let text = "module Top() { signal a: Bit<u8> = 5; signal x: Bit<u8>; x = a; }\n";
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-9), print: vec!["x".into()], ..RequestOverrides::default() };
    let table = AnalysisRun::run_text(text, overrides).unwrap_or_else(|f| panic!("{f}"));
    assert!(table.rows.iter().all(|row| row[1] == TableCell::Integer(5)) && !table.rows.is_empty(), "{table:?}");
}

/// A quantity, a nature with a potential and a flow of the model, a discrete nature, the model's own probe function, a param of
/// closure type and a closure of the `analog` block that probe the carriers they take, and a module of two copies.
const MODEL_CAPABILITIES: &str = "pub struct Height;\n\
nature Level;\n\
impl Potential<Height> for Level { const UNITS: str = \"m\"; const ABSTOL: f64 = 1n; }\n\
impl Flow<Current> for Level { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n\
fn height<N: Potential<Height>>(a: N) -> f64 { potential(a) }\n\
nature Flag;\n\
impl Discrete<bool> for Flag {}\n\
fn call_it(f: fn(Electrical) -> f64, a: Electrical) -> f64 { f(a) }\n\
module Cell(a: Electrical, o: Electrical) { p: fn(Electrical) -> f64 = |x: Electrical| v(x); }\n\
analog for Cell { let twice = |x: Electrical| 2.0 * v(x); v(o) +> p(a) + call_it(twice, a); }\n\
module Stack(h: Level) {}\n\
impl InstanceMultiplicity for Stack { fn count(self) -> f64 { 2.0 } }\n\
analog for Stack { flow(h, gnd) +> height(h); }\n\
module Top() {\n\
    signal a: Electrical;\n\
    signal o: Electrical;\n\
    signal h: Level;\n\
    signal f: Flag = false;\n\
    let c = Cell(a, o);\n\
    let s = Stack(h);\n\
}\n\
analog for Top { v(a) +> 1.0; flow(gnd, h) +> 4.0; }\n\
";

#[test]
fn a_closure_over_carriers_and_a_models_own_impls_run() {
    // COMPAT-01: at `v(a)` = 1, `p(a) + twice(a)` is `1 + 2 v(a)` = 3; `Stack` is two copies (`count`), so 4 A into `h` is
    // `2 height(h)` and `h` = 2
    let found = CompatibilityRun::operating_point(MODEL_CAPABILITIES, &["o", "h"]);
    assert!((found[0] - 3.0).abs() < 1e-9 && (found[1] - 2.0).abs() < 1e-9, "{found:?}");
}

/// The operators that hold their own state, each called as written before amendment A4.
const STATEFUL_OPERATORS: &str = "module Top() {\n\
    signal a: Electrical;\n\
    signal o: Electrical;\n\
    let ramp = transition(1.0, Some(0.0), Some(1n), Some(1n));\n\
    let filtered = laplace_nd::<1, 2>(v(a)) { num: [1.0], den: [1.0, 1u] };\n\
}\n\
analog for Top {\n\
    v(a) +> 1.0;\n\
    v(o) +> idt(v(a), 0.0) + idtmod(v(a), Some(0.0), 1.0, Some(0.0)) + slew(v(a), 1M, 1M) + ramp + filtered;\n\
}\n\
";

#[test]
fn the_operators_that_hold_their_own_state_are_written_and_run_as_before() {
    // COMPAT-02: at the operating point `idt` and `idtmod` hold their initial value 0, `slew` and `transition` follow their
    // constant input 1, and the low-pass `laplace_nd` of `v(a)` = 1 has unit gain: 3
    let found = CompatibilityRun::operating_point(STATEFUL_OPERATORS, &["o"]);
    assert!((found[0] - 3.0).abs() < 1e-9, "{found:?}");
}

/// A delayed loop over a transient in the default largest step, 4 us for delays of 1 us: the rows are its accepted steps.
struct DelayedLoop;

impl DelayedLoop {
    /// The inverter of the loops and what drives it from rest: an RC on the way back.
    const PARTS: &'static str = "module Resistor(p: Electrical, n: Electrical) { }\nanalog for Resistor { i(p, n) +> v(p, n) / 1e6; }\nmodule Capacitor(p: Electrical) { signal q: Charge; }\nanalog for Capacitor { charge(q) +> 1e-12 * v(p); i(p) +> ddt(q); }\nmodule Source(p: Electrical) { }\nanalog for Source { v(p) +> 2.0; }\n";

    /// The times and the printed values of `body`, a `Top` and what it places, over 400 us.
    fn run(body: &str, printed: &str) -> Vec<(f64, f64)> {
        let text = format!("{}{body}", DelayedLoop::PARTS);
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(400e-6), print: vec![printed.into()], ..RequestOverrides::default() };
        let table = AnalysisRun::run_text(&text, overrides).unwrap_or_else(|f| panic!("{f}"));
        table.rows.iter().map(|row| (TableReading::real(&row[0]), TableReading::real(&row[1]))).collect()
    }

    /// The largest magnitude after 300 us.
    fn late_swing(rows: &[(f64, f64)]) -> f64 {
        rows.iter().filter(|(time, _)| *time > 300e-6).map(|(_, value)| value.abs()).fold(0.0, f64::max)
    }
}

#[test]
fn a_delayed_loop_keeps_its_swing_and_a_delay_at_rest_adds_no_step() {
    // §14.6.6: a step of four delays reads the delay inside itself, on a line to its own end, and an oscillation dies.
    // Behind an RC it starts from 0.1 uV; with no `ddt` no truncation test shortens its steps at all
    let filtered = "module Inverter(a: Electrical, x: Electrical) { }\nanalog for Inverter { v(x) +> (1e-7 * (-now() / 1u).exp() - 5.0 * delay(a, 1u)).tanh(); }\nmodule Top() {\n    signal x: Electrical;\n    signal a: Electrical;\n    let t = Inverter(a, x);\n    let r = Resistor(x, a);\n    let c = Capacitor(a);\n}\n";
    let bare = "module Inverter(x: Electrical) { }\nanalog for Inverter { v(x) +> (0.01 * (-now() / 1u).exp() - 5.0 * delay(x, 1u)).tanh(); }\nmodule Top() {\n    signal x: Electrical;\n    let t = Inverter(x);\n}\n";
    // the filtered one again at the half of a 5 V rail: its level is no part of its motion
    let biased = filtered.replace("(1e-7 * (-now() / 1u).exp() - 5.0 * delay(a, 1u)).tanh()", "2.5 + (1e-4 * (-now() / 1u).exp() - 5.0 * (delay(a, 1u) - 2.5)).tanh()");
    // the bare one again after a pulse of 48 V: how far it went once is no scale for what it does about zero
    let pulsed = bare.replace("v(x) +> (0.01 * (-now() / 1u).exp() - 5.0 * delay(x, 1u)).tanh();", "let pulse = 48.0 * (-((now() - 20u) / 3u) * ((now() - 20u) / 3u)).exp(); v(x) +> pulse + 0.2 * (0.01 * (-now() / 1u).exp() - 25.0 * (delay(x, 1u) - pulse)).tanh();");
    let loops = [(filtered, "a", 0.5, 0.6), (bare, "x", 0.9, 1.0), (biased.as_str(), "a", 3.0, 4.0), (pulsed.as_str(), "x", 0.19, 0.2)];
    for (body, printed, least, most) in loops {
        let swing = DelayedLoop::late_swing(&DelayedLoop::run(body, printed));
        assert!((least..=most).contains(&swing), "{printed}: {swing} V");
    }
    // a delayed rail moves nothing, so its delay of 1 us leaves the run in its steps of 4 us
    let resting = |read: &str| format!("module Follow(a: Electrical, y: Electrical) {{ }}\nanalog for Follow {{ v(y) +> {read}; }}\nmodule Top() {{\n    signal a: Electrical;\n    signal y: Electrical;\n    let s = Source(a);\n    let f = Follow(a, y);\n}}\n");
    let delayed = DelayedLoop::run(&resting("delay(a, 1u)"), "y");
    let direct = DelayedLoop::run(&resting("v(a)"), "y");
    assert_eq!(delayed.len(), direct.len(), "a delay at rest added steps");
    // §14 rule 9: a module placed outside any arm, with a `let` for its delay time, delays in an arm of its own
    let outside = "module Late(x: f64, k: f64) -> f64 { signal y: Electrical; if x > 0.3 { delay(y, k) } else { 0.0 } }\nanalog for Late { v(y) +> x; }\nmodule M(o: Electrical) {}\nanalog for M { let q = 1.0e-6; v(o) +> Late(now() * 1.0e6, q); }\nmodule Top() { signal o: Electrical; let m = M(o); }\n";
    let (time, value) = *DelayedLoop::run(outside, "o").last().expect("rows");
    assert!((value - (time * 1e6 - 1.0)).abs() < 1e-6, "{value} at {time}");
}

//! The Fourier tables of a transient and of a periodic run: the last period of each printed analog signal, whatever rows the run keeps.

use piperine_api::{Failure, Fourier, FourierRequest, FourierTable, Project, RequestOverrides, Session, Table};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// A 1 V, 1 kHz sine over two 1 kohm resistors in series, beside a `bit` net nothing writes.
const DIVIDER: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\nmodule Sine(p: Electrical) { }\nanalog for Sine { v(p) +> (6283.185307179586 * now()).sin(); }\nmodule Divider() {\n    signal vin: Electrical;\n    signal r#out: Electrical;\n    signal flag: Bit = false;\n    let s = Sine(vin);\n    let r1 = Resistor { r: 1k }(vin, r#out);\n    let r2 = Resistor { r: 1k }(r#out, gnd);\n}\n";

/// The `pss_rc` circuit: a 0 to 1 V square wave of period 4 us, high for its first half, with 1 ps edges, through 1 kohm
/// into 1 nF.
const PSS_RC: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\nmodule Pulse(p: Electrical) { amp: f64 = 1.0; width: f64 = 2u; period: f64 = 4u; edge: f64 = 1p; }\nanalog for Pulse {\n    let ph = now() - period * (now() / period).floor();\n    let level = if ph < edge { ph / edge } else if ph < width { 1.0 } else if ph < width + edge { 1.0 - (ph - width) / edge } else { 0.0 };\n    v(p) +> amp * level;\n}\nmodule PssRc() {\n    signal vin: Electrical;\n    signal vout: Electrical;\n    let src = Pulse(vin);\n    let r1 = Resistor { r: 1k }(vin, vout);\n    let c1 = Capacitor { c: 1n }(vout, gnd);\n}\n";

/// The runs of the Fourier tests.
struct FourierRun;

impl FourierRun {
    /// The transient of the divider to 3 ms in steps of 1 us, printing `print`, with the Fourier key at 1 kHz.
    fn divider(print: &[&str]) -> RequestOverrides {
        RequestOverrides {
            analysis: Some("transient".into()),
            stop: Some(3e-3),
            max_step: Some(1e-6),
            fourier: Some(1e3),
            print: print.iter().map(|entry| entry.to_string()).collect(),
            ..RequestOverrides::default()
        }
    }

    /// The periodic run of `PSS_RC` after 8 us, in steps of 1 ns, with the Fourier key at 250 kHz, printing `vout`.
    fn square_wave() -> RequestOverrides {
        RequestOverrides {
            analysis: Some("pss".into()),
            period: Some(4e-6),
            tstab: Some(8e-6),
            max_step: Some(1e-9),
            fourier: Some(250e3),
            print: vec!["vout".into()],
            ..RequestOverrides::default()
        }
    }

    /// The run of `source` with `overrides`: its table and its Fourier tables.
    fn run(source: &str, overrides: RequestOverrides) -> Result<(Table, Vec<FourierTable>), Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        let table = session.run(&mut Ignore)?;
        let tables = session.outcome().fourier.clone();
        Ok((table, tables))
    }

    /// The Fourier tables of the run of `source` with `overrides`, which must succeed.
    fn tables(source: &str, overrides: RequestOverrides) -> Vec<FourierTable> {
        FourierRun::run(source, overrides).unwrap_or_else(|failure| panic!("{failure}")).1
    }

    /// Holds `actual` to `wanted` under `AC_MAGNITUDE`.
    fn magnitude(quantity: &str, wanted: f64, actual: f64) {
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("fourier_runs", quantity, Coordinate::OperatingPoint), wanted, actual);
    }
}

#[test]
fn a_transient_with_fourier_gives_a_table_per_printed_analog_signal() {
    // HAN-05 AC 1: the divider halves the 1 V sine; both are pure, so their distortion is that of the steps alone
    let tables = FourierRun::tables(DIVIDER, FourierRun::divider(&["vin", "out"]));
    let signals: Vec<&str> = tables.iter().map(|table| table.signal.as_str()).collect();
    assert_eq!(signals, ["Divider.vin", "Divider.out"]);
    for (table, amplitude) in tables.iter().zip([1.0, 0.5]) {
        assert_eq!(table.harmonics.len(), 10);
        FourierRun::magnitude("fundamental", amplitude, table.harmonics[1].magnitude);
        assert!(table.thd < 0.1, "{}: thd {}", table.signal, table.thd);
    }
}

#[test]
fn print_step_from_and_a_table_file_do_not_change_a_harmonic() {
    // HAN-05 AC 3: the tables come from the accepted steps, not from the rows the run keeps
    let print = ["vin", "out"];
    let plain = FourierRun::tables(DIVIDER, FourierRun::divider(&print));
    let directory = tempfile::tempdir().expect("tmp");
    let others = [
        RequestOverrides { print_step: Some(1e-4), ..FourierRun::divider(&print) },
        RequestOverrides { from: Some(1e-3), ..FourierRun::divider(&print) },
        RequestOverrides { table_file: Some(directory.path().join("table.csv")), ..FourierRun::divider(&print) },
    ];
    for overrides in others {
        assert_eq!(FourierRun::tables(DIVIDER, overrides), plain);
    }
}

#[test]
fn a_discrete_carrier_and_a_param_get_no_table() {
    // HAN-05 AC 6
    let tables = FourierRun::tables(DIVIDER, FourierRun::divider(&["out", "flag", "r1.r"]));
    let signals: Vec<&str> = tables.iter().map(|table| table.signal.as_str()).collect();
    assert_eq!(signals, ["Divider.out"]);
}

#[test]
fn the_library_function_and_the_run_key_give_the_same_table() {
    // HAN-05 AC 7: the table of the run without the key holds every accepted step, which `Fourier::of` reads the same
    let without = RequestOverrides { fourier: None, ..FourierRun::divider(&["out"]) };
    let (table, _) = FourierRun::run(DIVIDER, without).unwrap_or_else(|failure| panic!("{failure}"));
    let library = Fourier::of(&table, "Divider.out", &FourierRequest::new(1e3)).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(FourierRun::tables(DIVIDER, FourierRun::divider(&["out"])), [library]);
}

#[test]
fn a_finish_inside_the_first_period_is_p0010() {
    // HAN-06 AC 16: the model ends the run at 200 us, a fifth of the period
    let source = DIVIDER.replace("    let s = Sine(vin);\n", "    let s = Sine(vin);\n    let stopper = Stopper();\n");
    let source = format!("module Stopper() {{}}\ndigital for Stopper {{ on at(200u) {{ finish(); }} }}\n{source}");
    match FourierRun::run(&source, RequestOverrides { top: Some("Divider".into()), ..FourierRun::divider(&["out"]) }) {
        Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`fourier`") && message.contains("before one period"), "{message}"),
        other => panic!("P0010, found {other:?}"),
    }
}

#[test]
fn a_run_that_prints_no_analog_signal_gives_no_table() {
    assert!(FourierRun::tables(DIVIDER, FourierRun::divider(&["flag"])).is_empty());
}

#[test]
fn a_pss_run_transforms_its_orbit() {
    // HAN-05 AC 4: the mean of the output is that of the square wave
    let tables = FourierRun::tables(PSS_RC, FourierRun::square_wave());
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].harmonics.len(), 10);
    FourierRun::magnitude("mean", 0.5, tables[0].harmonics[0].magnitude);
}

#[test]
fn the_pss_rc_orbit_has_the_harmonics_of_its_analytic_orbit() {
    // HAN-08 AC 6: the sums of the 200-point grid over the analytic orbit
    let tables = FourierRun::tables(PSS_RC, FourierRun::square_wave());
    for (row, magnitude) in [(1, 0.3419115728818938), (3, 0.044083342010661386), (5, 0.016114668102945873)] {
        FourierRun::magnitude("harmonic", magnitude, tables[0].harmonics[row].magnitude);
    }
    FourierRun::magnitude("hd3", 12.893199735561177, tables[0].hd3);
}

#[test]
fn a_fundamental_beside_the_orbit_of_a_pss_run_is_refused_with_its_frequency() {
    // the orbit of 4 us is 250 kHz: 300 kHz is 1.2 of it, and its window would cut the square wave
    let asked = |fundamental: f64| RequestOverrides { fourier: Some(fundamental), max_step: Some(1e-8), ..FourierRun::square_wave() };
    match FourierRun::run(PSS_RC, asked(3e5)) {
        Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("frequency of the orbit, 250000 Hz"), "{message}"),
        other => panic!("P0010, found {other:?}"),
    }
}

#[test]
fn a_multiple_of_the_orbit_frequency_is_read_over_the_whole_orbit() {
    let asked = |fundamental: f64| RequestOverrides { fourier: Some(fundamental), max_step: Some(1e-8), ..FourierRun::square_wave() };
    let orbit = FourierRun::tables(PSS_RC, asked(2.5e5));
    assert_eq!(orbit[0].warning(), None);
    // 500 kHz: its harmonic `k` is harmonic `2 k` of the orbit, and the odd harmonics of the orbit are told as not counted
    let twice = FourierRun::tables(PSS_RC, asked(5e5));
    let beside = twice[0].beside_component.expect("the fundamental of the square wave");
    assert_eq!((beside.frequency, beside.orbit_frequency), (2.5e5, 2.5e5));
    FourierRun::magnitude("beside_component", orbit[0].harmonics[1].magnitude, beside.magnitude);
    // the square wave holds no even harmonic: at 500 kHz there is next to nothing to read
    assert!(twice[0].harmonics[1].magnitude < 0.01 * beside.magnitude, "{:?}", twice[0].harmonics[1]);
    let warning = twice[0].warning().expect("a warning");
    assert!(warning.contains("250000 Hz") && warning.contains("the THD does not count it"), "{warning}");
}

#[test]
fn an_orbit_of_three_periods_of_the_drive_is_read_at_the_drive_without_a_warning() {
    let three = RequestOverrides { period: Some(12e-6), fourier: Some(2.5e5), ..FourierRun::square_wave() };
    let tables = FourierRun::tables(PSS_RC, three);
    assert_eq!(tables[0].warning(), None, "{:?}", tables[0].beside_component);
    FourierRun::magnitude("harmonic", 0.3419115728818938, tables[0].harmonics[1].magnitude);
}

/// 1 V behind 75 ohms into `a`, and from `a` to `gnd` 1 nF and a load that is 25 ohms where
/// `analysis(Analysis::Transient)` holds and 100 ohms elsewhere.
const TRANSIENT_LOAD: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\npub module Source(p: Electrical) {}\nanalog for Source { v(p) +> 1.0; }\npub module Load(p: Electrical) {}\nanalog for Load { i(p, gnd) +> if analysis(Analysis::Transient) { v(p) / 25.0 } else { v(p) / 100.0 }; }\nmodule Top() {\n    signal s: Electrical;\n    signal a: Electrical;\n    let v1 = Source(s);\n    let r1 = Resistor { r: 75.0 }(s, a);\n    let c1 = Capacitor { c: 1n }(a, gnd);\n    let d = Load(a);\n}\n";

#[test]
fn a_model_sees_transient_in_the_transient_of_a_distortion_and_in_a_pss_run() {
    // Part V §16.3: distortion is a transient and a Fourier analysis, a periodic steady state is transients; the model sees
    // `Transient` in both, so the load is 25 ohms and `a` holds 25 / (75 + 25) V, not the 4/7 V of 100 ohms
    let distortion = RequestOverrides { analysis: Some("transient".into()), stop: Some(12e-6), max_step: Some(1e-8), fourier: Some(250e3), print: vec!["a".into()], ..RequestOverrides::default() };
    let periodic = RequestOverrides { analysis: Some("pss".into()), period: Some(4e-6), tstab: Some(8e-6), max_step: Some(1e-8), fourier: Some(250e3), print: vec!["a".into()], ..RequestOverrides::default() };
    for overrides in [distortion, periodic] {
        let tables = FourierRun::tables(TRANSIENT_LOAD, RequestOverrides { top: Some("Top".into()), ..overrides });
        assert_eq!(tables.len(), 1);
        FourierRun::magnitude("mean", 0.25, tables[0].harmonics[0].magnitude);
    }
}

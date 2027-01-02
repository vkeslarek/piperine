//! The four analyses added by host-ii on the command line: `piperine run` prints the
//! header with the analysis named `tf`, `pz`, `sens` or `pss`, the table, and with `--csv` the
//! file, from a project whose runs are written with the new keys (`input`, `output`, `wrt`,
//! `period`, `tstab`). Every child gets one cache directory shared by this target.

use super::process::PiperineProcess;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};

/// The small designs the analysis tests run: a low-pass divider, a pulsed RC, and the project holding them.
struct SmallBench;

impl SmallBench {
    /// A 10 V source over 1 kOhm, then 3 kOhm in parallel with 1 uF: gain 3/4, one pole.
    fn lowpass() -> String {
        format!("{PARTS}module Top() {{\n    signal vin: Electrical;\n    signal vout: Electrical;\n    let v1 = Vsource(vin, gnd) {{ dc: 10.0 }};\n    let r1 = Resistor(vin, vout) {{ r: 1k }};\n    let r2 = Resistor(vout, gnd) {{ r: 3k }};\n    let c1 = Capacitor(vout, gnd) {{ c: 1u }};\n}}\n")
    }

    /// The square-wave RC of `tests/e2e/twins/pss_rc.msl`, period 4 us.
    fn pulsed() -> String {
        format!("{PARTS}module Pulse(p: Electrical) {{ amp: f64 = 1.0; width: f64 = 2u; period: f64 = 4u; edge: f64 = 1p; }}\nanalog for Pulse {{\n    let ph = now() - period * (now() / period).floor();\n    let level = if ph < edge {{ ph / edge }} else if ph < width {{ 1.0 }} else if ph < width + edge {{ 1.0 - (ph - width) / edge }} else {{ 0.0 }};\n    v(p) +> amp * level;\n}}\nmodule Steady() {{\n    signal vin: Electrical;\n    signal vout: Electrical;\n    let src = Pulse(vin);\n    let r1 = Resistor(vin, vout) {{ r: 1k }};\n    let c1 = Capacitor(vout, gnd) {{ c: 1n }};\n}}\n")
    }

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(dir.path().join("benches")).expect("mkdir");
        std::fs::create_dir_all(dir.path().join("src")).expect("mkdir");
        std::fs::write(dir.path().join("src/lib.msl"), "").expect("crate root");
        std::fs::write(dir.path().join("Piperine.toml"), MANIFEST).expect("manifest");
        std::fs::write(dir.path().join("benches/lowpass.msl"), SmallBench::lowpass()).expect("bench");
        std::fs::write(dir.path().join("benches/pulsed.msl"), SmallBench::pulsed()).expect("bench");
        dir
    }
}

/// The parts both benches share: a resistor, a capacitor and a voltage source.
const PARTS: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n";

const MANIFEST: &str = r#"[package]
name = "small"
version = "0.1.0"

[run.tf]
bench = "benches/lowpass.msl"
analysis = "tf"
input = "v1"
output = "vout"

[run.pz]
bench = "benches/lowpass.msl"
analysis = "pz"
input = "v1"
output = "vout"

[run.sens]
bench = "benches/lowpass.msl"
analysis = "sens"
wrt = ["r1.r", "r2.r"]
print = ["vout"]

[run.pss]
bench = "benches/pulsed.msl"
analysis = "pss"
period = 4e-6
tstab = 8e-6
max_step = 1e-9
print_step = 1e-6
print = ["vout"]
"#;

/// For each analysis: the run, the header's top, the first line of its table and its row count.
const RUNS: [(&str, &str, &[&str], usize); 4] = [
    ("tf", "Top", &["quantity", "value"], 3),
    ("pz", "Top", &["kind", "real", "imag"], 1),
    ("sens", "Top", &["param", "d(Top.vout)"], 2),
    ("pss", "Steady", &["time", "Steady.vout"], 5),
];

#[test]
fn each_new_analysis_prints_header_records_and_table() {
    // HII-08 AC 1: the header names the analysis, an empty line, then the table
    let dir = SmallBench::project();
    for (run, top, columns, rows) in RUNS {
        let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &["run", run]));
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[0], format!("run {run}: {run}, top {top}"), "{out}");
        let blank = lines.iter().position(|l| l.is_empty()).unwrap_or_else(|| panic!("no empty line in\n{out}"));
        assert!(lines[1..blank].iter().all(|l| l.starts_with('@')), "between the header and the empty line only records:\n{out}");
        assert_eq!(PiperineProcess::cells(lines[blank + 1]), columns, "{out}");
        assert_eq!(lines.len() - blank - 2, rows, "{run}: {out}");
    }
    // the values the analyses give: gain 3/4 and the pole at -(1/R1 + 1/R2)/C
    let tf = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &["run", "tf"]));
    let gain: f64 = tf.lines().find(|l| l.starts_with("gain")).and_then(|l| PiperineProcess::cells(l).get(1).and_then(|v| v.parse().ok())).unwrap_or_else(|| panic!("no gain in\n{tf}"));
    assert!((gain - 0.75).abs() < 1e-6, "{gain}");
}

#[test]
fn each_new_analysis_writes_csv() {
    // HII-08 AC 2: `--csv` writes the table as a file and says so, as for the other analyses
    let dir = SmallBench::project();
    for (run, _, columns, rows) in RUNS {
        let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &["run", run, "--csv", "out.csv"]));
        assert!(out.lines().any(|l| l == format!("wrote out.csv ({rows} rows)")), "{run}: {out}");
        let csv = std::fs::read_to_string(dir.path().join("out.csv")).expect("the csv");
        assert_eq!(csv.lines().next().expect("a header"), columns.join(","), "{run}");
        assert_eq!(csv.lines().count(), rows + 1, "{run}");
    }
}

#[test]
fn the_new_keys_have_flags() {
    // HII-08 AC 4: a flag gives the key a table gives, on a lone file too
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join("lp.msl"), SmallBench::lowpass()).expect("bench");
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &["run", "lp.msl", "--analysis", "tf", "--input", "v1", "--output", "vout"]));
    assert!(out.starts_with("run lp: tf, top Top"), "{out}");
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &["run", "lp.msl", "--analysis", "sens", "--wrt", "r1.r", "--print", "vout"]));
    assert!(out.starts_with("run lp: sens, top Top"), "{out}");
}

#[test]
fn a_noise_run_prints_one_row_per_frequency_then_the_total() {
    // AO-05 AC 1 on the command line: `--analysis noise` prints the header, the table `freq`,
    // `onoise` with one row per frequency (1 to 1e3 at 1 point per decade: round(1 * 3) + 1 = 4),
    // then the summary line `onoise_total  <value>`; the resistors and capacitor of the lowpass
    // have no noise source, so the density and the total are 0. CSV writes the rows only.
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join("lp.msl"), SmallBench::lowpass()).expect("bench");
    let args = ["run", "lp.msl", "--analysis", "noise", "--output", "vout", "--from", "1", "--to", "1e3", "--per-decade", "1"];
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &args));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "run lp: noise, top Top", "{out}");
    let blank = lines.iter().position(|l| l.is_empty()).unwrap_or_else(|| panic!("no empty line in\n{out}"));
    assert_eq!(PiperineProcess::cells(lines[blank + 1]), ["freq", "onoise"], "{out}");
    assert_eq!(lines.len() - blank - 2, 4 + 1, "four rows and the total: {out}");
    let total = PiperineProcess::cells(lines[lines.len() - 1]);
    assert_eq!(total[0], "onoise_total", "{out}");
    assert_eq!(total[1].parse::<f64>().expect("a number"), 0.0, "{out}");
    let mut with_csv = args.to_vec();
    with_csv.extend(["--csv", "noise.csv"]);
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &with_csv));
    assert!(out.lines().any(|l| l == "wrote noise.csv (4 rows)"), "{out}");
    assert!(!out.contains("onoise_total"), "CSV writes the rows only: {out}");
    let csv = std::fs::read_to_string(dir.path().join("noise.csv")).expect("the csv");
    assert_eq!(csv.lines().next(), Some("freq,onoise"));
    assert_eq!(csv.lines().count(), 5);
}

/// The runs of `sp` and of the `fourier` key.
struct HostAnalysisBench;

impl HostAnalysisBench {
    /// A directory holding the twin `sp_lpf` and the parts it declares.
    fn low_pass() -> tempfile::TempDir {
        let twins = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins");
        let dir = tempfile::tempdir().expect("tmp");
        for file in ["sp_lpf.msl", "devices.msl"] {
            std::fs::copy(twins.join(file), dir.path().join(file)).expect("a twin's source");
        }
        dir
    }

    /// A directory holding a 1 V, 1 kHz sine over two 1 kOhm resistors in series.
    fn sine_divider() -> tempfile::TempDir {
        let source = "pub module Sine(p: Electrical) { f: f64 = 1e3; }\nanalog for Sine { v(p) +> (6.283185307179586 * f * now()).sin(); }\n";
        let top = "module Top() {\n    signal vin: Electrical;\n    signal r#out: Electrical;\n    let v1 = Sine(vin);\n    let r1 = Resistor(vin, r#out) { r: 1k };\n    let r2 = Resistor(r#out, gnd) { r: 1k };\n}\n";
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("divider.msl"), format!("{PARTS}{source}{top}")).expect("bench");
        dir
    }

    /// The flags of the transient of the sine divider with its Fourier tables.
    fn fourier_run() -> Vec<&'static str> {
        vec!["run", "divider.msl", "--analysis", "transient", "--stop", "3e-3", "--max-step", "1e-6", "--print-step", "1e-4", "--print", "vin", "--print", "out", "--fourier", "1e3"]
    }

    /// Asserts that `lines` from `at` hold the block of `signal`, and returns the index of the line after it.
    fn block(lines: &[&str], at: usize, signal: &str) -> usize {
        assert_eq!(lines[at], "", "{lines:?}");
        assert_eq!(lines[at + 1], format!("fourier {signal}"), "{lines:?}");
        assert_eq!(PiperineProcess::cells(lines[at + 2]), ["harmonic", "freq", "mag", "phase", "norm_mag", "norm_phase"], "{lines:?}");
        for index in 0..10 {
            assert_eq!(PiperineProcess::cells(lines[at + 3 + index])[0], index.to_string(), "{lines:?}");
        }
        for (offset, measure) in ["thd", "hd2", "hd3"].into_iter().enumerate() {
            assert_eq!(PiperineProcess::cells(lines[at + 13 + offset])[0], measure, "{lines:?}");
        }
        at + 16
    }
}

#[test]
fn sp_prints_its_header_and_table_and_writes_the_csv() {
    // HAN-03 AC 16: the header names `sp`, then the table of the two ports over one point a decade
    let dir = HostAnalysisBench::low_pass();
    let args = ["run", "sp_lpf.msl", "--analysis", "sp", "--ports", "input,out", "--from", "1e3", "--to", "1e9", "--per-decade", "1"];
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &args));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "run sp_lpf: sp, top SpLpf", "{out}");
    let blank = lines.iter().position(|l| l.is_empty()).unwrap_or_else(|| panic!("no empty line in\n{out}"));
    let header = ["freq", "mag(S11)", "phase(S11)", "mag(S12)", "phase(S12)", "mag(S21)", "phase(S21)", "mag(S22)", "phase(S22)"];
    assert_eq!(PiperineProcess::cells(lines[blank + 1]), header, "{out}");
    assert_eq!(lines.len() - blank - 2, 7, "{out}");
    let mut with_csv = args.to_vec();
    with_csv.extend(["--csv", "s.csv"]);
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &with_csv));
    assert!(out.lines().any(|l| l == "wrote s.csv (7 rows)"), "{out}");
    let csv = std::fs::read_to_string(dir.path().join("s.csv")).expect("the csv");
    assert_eq!(csv.lines().count(), 8, "{csv}");
    assert_eq!(csv.lines().next(), Some(header.join(",").as_str()));
}

#[test]
fn a_fourier_run_prints_a_block_per_signal_after_the_table() {
    // HAN-05 AC 8: one block per printed signal, in print order, after the run's table
    let dir = HostAnalysisBench::sine_divider();
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &HostAnalysisBench::fourier_run()));
    let lines: Vec<&str> = out.lines().collect();
    let first = lines.iter().position(|l| l.starts_with("fourier ")).unwrap_or_else(|| panic!("no block in\n{out}")) - 1;
    let blank = lines.iter().position(|l| l.is_empty()).unwrap_or_else(|| panic!("no empty line in\n{out}"));
    assert_eq!(PiperineProcess::cells(lines[blank + 1]), ["time", "Top.vin", "Top.out"], "{out}");
    assert!(blank < first, "the table is before the blocks:\n{out}");
    let second = HostAnalysisBench::block(&lines, first, "Top.vin");
    assert_eq!(HostAnalysisBench::block(&lines, second, "Top.out"), lines.len(), "{out}");
}

#[test]
fn a_fourier_run_with_csv_prints_its_blocks_after_the_wrote_line() {
    // HAN-05 AC 8: with `--csv` the blocks follow the `wrote` line, and the file holds the run's rows alone
    let dir = HostAnalysisBench::sine_divider();
    let mut args = HostAnalysisBench::fourier_run();
    args.extend(["--csv", "run.csv"]);
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &args));
    let lines: Vec<&str> = out.lines().collect();
    let wrote = lines.iter().position(|l| l.starts_with("wrote run.csv (")).unwrap_or_else(|| panic!("no wrote line in\n{out}"));
    let second = HostAnalysisBench::block(&lines, wrote + 1, "Top.vin");
    assert_eq!(HostAnalysisBench::block(&lines, second, "Top.out"), lines.len(), "{out}");
    let csv = std::fs::read_to_string(dir.path().join("run.csv")).expect("the csv");
    assert_eq!(csv.lines().next(), Some("time,Top.vin,Top.out"));
    assert!(!csv.contains("fourier"), "{csv}");
}

#[test]
fn disto_is_refused_on_the_command_line() {
    // HAN-08 AC 5: `disto` is no analysis, and the refusal names the key that gives distortion
    let dir = HostAnalysisBench::sine_divider();
    let out = PiperineProcess::piperine_in(dir.path(), &["run", "divider.msl", "--analysis", "disto"]);
    let err = PiperineProcess::failed(&out, 1);
    for named in ["P0010", "disto", "fourier"] {
        assert!(err.contains(named), "{named}: {err}");
    }
}

#[test]
fn a_print_of_a_let_on_the_command_line_holds_its_closed_form() {
    // 3 V behind 1 kOhm into `k v²` of 2 mA/V²: v = 1 V and gm = 2 k v = 4 mS
    let dir = tempfile::tempdir().expect("tmp");
    let design = "module Source(p: Electrical, n: Electrical) {}\nanalog for Source { v(p, n) +> 3.0; }\n\
module Resistor(p: Electrical, n: Electrical) {}\nanalog for Resistor { i(p, n) +> v(p, n) / 1.0k; }\n\
module Square(p: Electrical, n: Electrical) {}\nanalog for Square { let current = 2.0m * v(p, n) * v(p, n); let gm = ddx(current, v(p, n)); i(p, n) +> current; }\n\
module Top() {\n signal s: Electrical;\n signal o: Electrical;\n let v1 = Source(s, gnd);\n let r1 = Resistor(s, o);\n let sq = Square(o, gnd);\n}\n";
    std::fs::write(dir.path().join("square.msl"), design).expect("write");
    let out = PiperineProcess::stdout_of(&PiperineProcess::piperine_in(dir.path(), &["run", "square.msl", "--analysis", "op", "--print", "sq.gm"]));
    let row = out.lines().find(|line| line.starts_with("Top.sq.gm")).unwrap_or_else(|| panic!("no row of `gm` in\n{out}"));
    let gm: f64 = PiperineProcess::cells(row)[1].parse().expect("a value");
    ToleranceContract::DC_CURRENT.assert(&Point::new("square", "sq.gm", Coordinate::Time(0.0)), 4e-3, gm);
}

#[test]
fn a_pss_run_refuses_a_fourier_beside_its_orbit() {
    let dir = SmallBench::project();
    let out = PiperineProcess::piperine_in(dir.path(), &["run", "pss", "--fourier", "3e5"]);
    let said = PiperineProcess::text(&out.stderr);
    assert!(!out.status.success() && said.contains("no whole multiple of the frequency of the orbit, 250000 Hz"), "{said}");
}

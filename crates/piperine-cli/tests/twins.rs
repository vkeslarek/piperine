//! The parity twins of `tests/e2e/twins/` from the command line (T2): each runs through the real binary with flags as the
//! compiled design, with the analysis and the grid its `.cir` names (the grids of
//! `piperine-parity/tests/parity_*.rs`), and its standard output is compared byte for byte
//! after the header line with the golden. A difference is a failure, never tolerated:
//! no number is compared here, so no tolerance is involved.
//! Every child process gets `PIPERINE_CACHE_DIR` set to a temporary directory shared by this
//! target. No test sets a variable of its own process.

use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use piperine_parity::corpus::Corpus;
use piperine_parity::compile_cache::CompileCache;

/// One twin through the binary: the arguments of its `<name>.command`, the scenario directory it
/// runs from.
struct Twin {
    name: String,
    arguments: Vec<String>,
    directory: PathBuf,
}

impl Twin {
    /// Every twin of the corpus with the command its `.command` file holds, by name.
    fn all() -> &'static Vec<Twin> {
        static TWINS: OnceLock<Vec<Twin>> = OnceLock::new();
        TWINS.get_or_init(|| {
            Corpus::of_repository()
                .twins()
                .into_iter()
                .map(|twin| Twin { name: twin.name().to_string(), arguments: twin.command_arguments(), directory: twin.directory().to_path_buf() })
                .collect()
        })
    }
}

/// The twins whose standard output was captured before the long run (`a5f23ea4`), each held to
/// `<name>.stdout` by `every_twin_prints_the_bytes_it_printed_before_the_long_run`.
const BEFORE_THE_LONG_RUN: [&str; 7] = ["divider", "isrc_r", "diode_series", "diode_iv", "diode_rev", "ac_rc", "tran_rc"];

/// What one command printed.
struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// The parity twins run through the binary.
struct TwinRuns;

impl TwinRuns {
    /// `piperine <the twin's command arguments>`, run from the twin's scenario directory.
    fn run(twin: &Twin) -> Ran {
        let cache = CompileCache::shared();
        let out = Command::new(env!("CARGO_BIN_EXE_piperine"))
            .args(&twin.arguments)
            .current_dir(&twin.directory)
            .env("PIPERINE_CACHE_DIR", cache.path())
            .output()
            .unwrap_or_else(|e| panic!("cannot run piperine: {e}"));
        Ran { code: out.status.code(), stdout: String::from_utf8_lossy(&out.stdout).into_owned(), stderr: String::from_utf8_lossy(&out.stderr).into_owned() }
    }

    /// Every twin, run once for the whole target.
    fn all() -> &'static Vec<(&'static str, Ran)> {
        static ALL: OnceLock<Vec<(&'static str, Ran)>> = OnceLock::new();
        ALL.get_or_init(|| Twin::all().iter().map(|twin| (twin.name.as_str(), TwinRuns::run(twin))).collect())
    }

    /// The run of the twin `name`.
    fn of(name: &str) -> &'static Ran {
        TwinRuns::all().iter().find(|(t, _)| *t == name).map(|(_, ran)| ran).unwrap_or_else(|| panic!("{name} ran"))
    }

    /// The runs of `names` each exited 0 and printed its header and a table.
    fn exit_0(names: &[&str]) {
        for (twin, ran) in TwinRuns::all().iter().filter(|(t, _)| names.contains(t)) {
            assert_eq!(ran.code, Some(0), "{twin}: stderr:\n{}", ran.stderr);
            let header = ran.stdout.lines().next().unwrap_or_default();
            assert!(header.starts_with(&format!("run {twin}: ")), "{twin}: header `{header}`");
            assert!(ran.stdout.lines().count() > 3, "{twin}: no table:\n{}", ran.stdout);
        }
    }
}

#[test]
fn the_three_op_twins_run() {
    // CLI-13 AC 1
    TwinRuns::exit_0(&["divider", "isrc_r", "diode_series"]);
}

#[test]
fn the_sweep_and_transient_twins_run() {
    // CLI-13 AC 2
    TwinRuns::exit_0(&["diode_iv", "diode_rev", "ac_rc", "tran_rc"]);
}

#[test]
fn the_sp_twin_runs() {
    // HAN-03, AC 16 (host-analyses C71): the `sp` run of `sp_lpf` prints its matrix, byte for byte. Its numbers were checked
    // before they were pinned. The circuit is R = 100 ohm in series from port 1 to port 2 and C = 1 nF from port 2 to
    // ground, ports of z0 = 50 ohm: with Y = j 2 pi f C, S11 = (2 + 50 Y) / (4 + 150 Y) and S21 = 2 / (4 + 150 Y).
    //   f        |S11|     arg S11     |S21|     arg S21 (degrees)
    //   1 kHz    0.500000  -0.00450    0.500000  -0.01350
    //   1 MHz    0.492641  -4.33113    0.486673  -13.25818
    //   1 GHz    0.333337  -0.12158    0.002122  -89.75683
    // Over the seven rows and the four parameters, what is pinned is within 8e-7 of the formula (the seven digits printed),
    // and ngspice-47's `.sp` of `sp_lpf.cir` is within 6e-10 of it.
    TwinRuns::exit_0(&["sp_lpf"]);
    let golden = std::fs::read_to_string(Corpus::of_repository().twin("sp_lpf").expected_stdout()).expect("the golden file");
    let after_header = TwinRuns::of("sp_lpf").stdout.split_once('\n').map(|(_, rest)| rest).unwrap_or_default();
    assert_eq!(after_header, golden, "sp_lpf prints other bytes than the golden");
}

#[test]
fn tran_rc_prints_the_bytes_it_printed_before_the_long_run() {
    // LR-14 AC 1: `tran_rc`'s standard output after the header line is the file
    // captured from the binary before the long run changed any code
    let golden = std::fs::read_to_string(Corpus::of_repository().twin("tran_rc").expected_stdout()).expect("the golden file");
    let after_header = TwinRuns::of("tran_rc").stdout.split_once('\n').map(|(_, rest)| rest).unwrap_or_default();
    assert_eq!(after_header, golden, "tran_rc prints other bytes than the golden");
}

#[test]
fn every_twin_prints_the_bytes_it_printed_before_the_long_run() {
    // LR-14 AC 1: each of the seven twins' standard output after the header line is the file captured from the binary of `a5f23ea4` (the commit before the long
    // run), through the same flags
    for twin in Twin::all().iter().filter(|twin| BEFORE_THE_LONG_RUN.contains(&twin.name.as_str())) {
        let golden = std::fs::read_to_string(Corpus::of_repository().twin(&twin.name).expected_stdout()).expect("the golden file");
        let after_header = TwinRuns::of(&twin.name).stdout.split_once('\n').map(|(_, rest)| rest).unwrap_or_default();
        assert_eq!(after_header, golden, "{} prints other bytes than the golden", twin.name);
    }
}

#[test]
fn every_twin_prints_the_bytes_it_printed_before_the_move() {
    // RE-04 AC 1 (feature `root-e2e`, T2): each of the sixteen twins' standard output after the
    // header line is the file captured from the binary at the
    // commit before `tests/e2e/twins/` moved, through the same flags (`tran_floor` fails `E0508`
    // by design, so its golden is empty)
    for twin in Twin::all() {
        let golden = std::fs::read_to_string(Corpus::of_repository().twin(&twin.name).expected_stdout()).expect("the golden file");
        let after_header = TwinRuns::of(&twin.name).stdout.split_once('\n').map(|(_, rest)| rest).unwrap_or_default();
        assert_eq!(after_header, golden, "{} prints other bytes than the golden", twin.name);
    }
}

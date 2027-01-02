//! The parity twins of `tests/e2e/twins/` from the command line (T2): each runs through the real binary with flags as the
//! compiled design, with the analysis and the grid its `.cir` names (the grids of
//! `piperine-parity/tests/parity_*.rs`), and its standard output is compared byte for byte
//! after the header line with the golden. A difference is a failure, never tolerated:
//! no number is compared there, so no tolerance is involved.
//! Seven of them also write a raw file, which ngspice loads and prints back: its values are those the run wrote, bit for bit
//! in the binary form and under the contract of each domain in the text form.
//! Every child process gets `PIPERINE_CACHE_DIR` set to a temporary directory shared by this
//! target. No test sets a variable of its own process.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use piperine_api::{Project, RawFormat, RawKind, RawPlot, Session};
use piperine_cli::{Cli, Invocation};
use piperine_parity::corpus::Corpus;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::ToleranceContract;
use piperine_parity::ngspice::{Ngspice, NgspiceReference, Printed};
use piperine_parity::sinks::Ignore;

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
    // run), through the same flags; `diode_iv` and `diode_rev` were captured again after the second solve on the compensated
    // remainder (517b9b63a), which brings them to the closed form of the diode with its gmin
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
    // by design, so its golden is empty); `diode_rs` and `noise_diode` were captured again after the strict check of a resting
    // solve (Part V §17.1), which brings them to the closed form: 1.0822158 V, as ngspice-47 at reltol 1e-9, and an input
    // noise at 100 kHz of sqrt(2 q I + kf I^af / f) = 1.797073e-11
    for twin in Twin::all() {
        let golden = std::fs::read_to_string(Corpus::of_repository().twin(&twin.name).expected_stdout()).expect("the golden file");
        let after_header = TwinRuns::of(&twin.name).stdout.split_once('\n').map(|(_, rest)| rest).unwrap_or_default();
        assert_eq!(after_header, golden, "{} prints other bytes than the golden", twin.name);
    }
}

/// The seven twins with the number of variables and of points of the raw file of each, from their netlists: the scale is a
/// variable, and an operating point has one point and no scale.
const RAW_SHAPES: [(&str, usize, usize); 7] = [
    ("divider", 2, 1),
    ("isrc_r", 1, 1),
    ("diode_series", 3, 1),
    ("diode_iv", 2, 37),
    ("diode_rev", 2, 20),
    ("ac_rc", 2, 41),
    ("tran_rc", 2, 101),
];

/// One twin run with `--raw`: the file the binary wrote and the plot the same request gives through the library.
struct RawTwin {
    /// The twin's name.
    name: &'static str,
    /// The form of the file.
    form: RawFormat,
    /// What the file holds, by the library's writer.
    plot: RawPlot,
    /// The directory of the file, removed with this value.
    directory: tempfile::TempDir,
}

/// One column ngspice prints and the values the run wrote in it.
struct RawColumn<'p> {
    /// The name ngspice prints, in lower case: its names are case-blind.
    printed: String,
    /// The vector of the plot it shows.
    variable: &'p str,
    /// The contract of the vector's domain; none for a scale, which is no result.
    contract: Option<ToleranceContract>,
    /// The values, by point.
    values: Vec<f64>,
}

/// The values ngspice printed: by column, then by point.
type PrintedColumns = BTreeMap<String, BTreeMap<usize, f64>>;

impl RawTwin {
    /// The twin `name` run through the binary with its own command and `--raw`, in the form `form`.
    fn run(name: &'static str, form: RawFormat) -> RawTwin {
        let twin = Corpus::of_repository().twin(name);
        let raw = RawTwin { name, form, plot: RawTwin::library_plot(&twin), directory: tempfile::tempdir().expect("tmp") };
        let mut arguments = twin.command_arguments();
        arguments.extend(["--raw".to_string(), raw.file().to_str().expect("a UTF-8 path").to_string()]);
        if form == RawFormat::Ascii {
            arguments.extend(["--raw-format".to_string(), "ascii".to_string()]);
        }
        let ran = TwinRuns::run(&Twin { name: name.to_string(), arguments, directory: twin.directory().to_path_buf() });
        assert_eq!(ran.code, Some(0), "{name}: stderr:\n{}", ran.stderr);
        raw
    }

    /// The raw file.
    fn file(&self) -> PathBuf {
        self.directory.path().join(format!("{}.raw", self.name))
    }

    /// The raw plot of the request `twin`'s command spells, run in this process.
    fn library_plot(twin: &piperine_parity::corpus::Twin) -> RawPlot {
        let name = twin.name();
        let command = std::iter::once("piperine".to_string()).chain(twin.command_arguments());
        let Ok(Invocation::Run { target: Some(target), overrides, .. }) = Cli::parse(command) else { panic!("{name}: the command is a run of a file") };
        let project = Project::file(&twin.directory().join(target)).unwrap_or_else(|f| panic!("{name}: {f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{name}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{name}: {f}"));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{name}: {f}"));
        RawPlot::of(&session).unwrap_or_else(|f| panic!("{name}: {f}"))
    }

    /// The columns the control deck prints: one per vector, and two for a complex one, its real and its imaginary part.
    fn columns(&self) -> Vec<RawColumn<'_>> {
        let parts = if self.plot.complex { 2 } else { 1 };
        let part = |index: usize, part: usize| {
            let variable = &self.plot.variables[index];
            let printed = if self.plot.complex { RawTwin::part_name(index, part) } else { variable.name.to_lowercase() };
            let values = self.plot.points.iter().map(|point| point[index][part]).collect();
            RawColumn { printed, variable: &variable.name, contract: self.contract(variable.kind), values }
        };
        (0..self.plot.variables.len()).flat_map(|index| (0..parts).map(move |k| (index, k))).map(|(index, k)| part(index, k)).collect()
    }

    /// The name the deck gives the real (`0`) or the imaginary part of the vector `index`: ngspice cuts a longer heading.
    fn part_name(index: usize, part: usize) -> String {
        format!("{}{index}", ["real", "imaginary"][part])
    }

    /// The contract of the domain of a vector of type `kind` in this plot, whose scale tells the analysis.
    fn contract(&self, kind: RawKind) -> Option<ToleranceContract> {
        match (self.plot.variables[0].kind, kind) {
            (RawKind::Frequency, RawKind::Voltage | RawKind::Current) => Some(ToleranceContract::AC_MAGNITUDE),
            (RawKind::Time, RawKind::Voltage) => Some(ToleranceContract::TRAN_VOLTAGE),
            (_, RawKind::Voltage) => Some(ToleranceContract::DC_VOLTAGE),
            (_, RawKind::Current) => Some(ToleranceContract::DC_CURRENT),
            (_, RawKind::Time | RawKind::Frequency | RawKind::NoType) => None,
        }
    }

    /// The control deck that loads the file and prints every vector with 17 digits, each by its name: `print all` heads the only
    /// vector of a plot `all`.
    fn deck(&self) -> String {
        let mut deck = format!("* the raw file of {}\n.control\nset numdgt=17\nload {}\n", self.name, self.file().display());
        if self.plot.complex {
            for (index, variable) in self.plot.variables.iter().enumerate() {
                let (real, imaginary) = (RawTwin::part_name(index, 0), RawTwin::part_name(index, 1));
                deck += &format!("let {real} = real({name})\nlet {imaginary} = imag({name})\n", name = variable.name);
            }
        }
        let names: Vec<String> = self.columns().into_iter().map(|column| if self.plot.complex { column.printed } else { column.variable.to_string() }).collect();
        deck + &format!("print {}\nquit\n.endc\n.end\n", names.join(" "))
    }

    /// Loads the file in ngspice and compares every value it prints with the one the run wrote: how many values were compared,
    /// or the first difference, by its vector and its point. `None` when the comparison is switched off (`PIPERINE_NGSPICE`);
    /// a missing ngspice fails.
    fn loaded(&self) -> Option<Result<usize, String>> {
        let deck = self.directory.path().join("load.cir");
        std::fs::write(&deck, self.deck()).expect("the deck");
        match Ngspice::from_environment().run_file(self.name, &deck) {
            NgspiceReference::Skipped => None,
            NgspiceReference::Golden(golden) => Some(RawTwin::printed(golden.stdout()).and_then(|printed| self.compared(printed))),
        }
    }

    /// The columns of `stdout`: `print` writes a table, a page at a time, each page under its own heading, or a line
    /// `name = value` for each vector of one point.
    fn printed(stdout: &str) -> Result<PrintedColumns, String> {
        let mut found = PrintedColumns::new();
        let mut heading: Vec<String> = Vec::new();
        for line in stdout.lines() {
            let mut fields = line.split_whitespace();
            let first = fields.next().unwrap_or_default();
            if first == "Index" {
                heading = fields.map(str::to_lowercase).collect();
            } else if let (false, Ok(point)) = (heading.is_empty(), first.parse::<usize>()) {
                let values = fields.map(str::parse::<f64>).collect::<Result<Vec<_>, _>>().map_err(|error| format!("`{line}`: {error}"))?;
                if values.len() != heading.len() {
                    return Err(format!("`{line}` holds {} values under {heading:?}", values.len()));
                }
                for (name, value) in heading.iter().zip(values) {
                    if found.entry(name.clone()).or_default().insert(point, value).is_some() {
                        return Err(format!("`{name}` is printed twice at point {point}"));
                    }
                }
            }
        }
        if heading.is_empty() {
            for (name, value) in Ngspice::print_lines(stdout) {
                let Printed::Real(value) = value else { return Err(format!("`{name}` is printed as a complex value")) };
                found.entry(name.to_lowercase()).or_default().insert(0, value);
            }
        }
        Ok(found)
    }

    /// Compares the values `printed` with those the run wrote, column by column, matched by name.
    fn compared(&self, mut printed: PrintedColumns) -> Result<usize, String> {
        let mut compared = 0;
        for column in self.columns() {
            let read = printed.remove(&column.printed).ok_or_else(|| format!("ngspice printed no `{}` (`{}`), but {:?}", column.variable, column.printed, printed.keys()))?;
            let points = read.keys().copied();
            if !points.eq(0..column.values.len()) {
                return Err(format!("`{}` has {} points in ngspice and {} in the run", column.variable, read.len(), column.values.len()));
            }
            for (point, (read, wrote)) in read.into_values().zip(&column.values).enumerate() {
                if !self.agrees(&column, *wrote, read) {
                    return Err(format!("`{}` at point {point}: the run wrote {wrote:e} and ngspice read {read:e}", column.variable));
                }
                compared += 1;
            }
        }
        if printed.is_empty() { Ok(compared) } else { Err(format!("ngspice printed vectors the run did not write: {:?}", printed.keys())) }
    }

    /// Whether `read` is `wrote`: bit for bit in the binary form. The text form holds 16 digits, so there `read` is the number
    /// those digits name, and it agrees with `wrote` under the contract of the column's domain.
    fn agrees(&self, column: &RawColumn, wrote: f64, read: f64) -> bool {
        let same = |left: f64, right: f64| left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan());
        match self.form {
            RawFormat::Binary => same(wrote, read),
            RawFormat::Ascii => {
                let named: f64 = format!("{wrote:.15e}").parse().expect("the text of a number");
                same(named, read) && (wrote.is_nan() || column.contract.is_none_or(|contract| contract.holds(read, wrote)))
            }
        }
    }

    /// The count the header line `label` of the file declares.
    fn declared(file: &Path, label: &str) -> usize {
        let bytes = std::fs::read(file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        let text = String::from_utf8_lossy(&bytes);
        let count = text.lines().find_map(|line| line.strip_prefix(label)).unwrap_or_else(|| panic!("{}: no `{label}`", file.display()));
        count.trim().parse().unwrap_or_else(|error| panic!("{}: `{label}{count}`: {error}", file.display()))
    }

    /// ngspice loads the raw file of every twin in the form `form`, and every value of every vector agrees.
    fn every_twin_is_loaded(form: RawFormat) {
        assert_eq!(RAW_SHAPES.map(|(name, _, _)| name), BEFORE_THE_LONG_RUN, "the seven twins");
        for (name, variables, points) in RAW_SHAPES {
            let twin = RawTwin::run(name, form);
            let declared = (RawTwin::declared(&twin.file(), "No. Variables:"), RawTwin::declared(&twin.file(), "No. Points:"));
            assert_eq!(declared, (variables, points), "{name}: the variables and the points of the file");
            let Some(compared) = twin.loaded() else { continue };
            let parts = if name == "ac_rc" { 2 } else { 1 };
            assert_eq!(compared, Ok(variables * points * parts), "{name}: every value is compared");
        }
    }

    /// Flips the lowest bit of the double `at` places after the header of the binary file.
    fn change_one_bit(&self, at: usize) {
        const MARK: &[u8] = b"\nBinary:\n";
        let mut bytes = std::fs::read(self.file()).expect("the raw file");
        let start = bytes.windows(MARK.len()).position(|window| window == MARK).expect("the values") + MARK.len();
        // little-endian: the first byte of a double holds its lowest bits
        bytes[start + 8 * at] ^= 1;
        std::fs::write(self.file(), bytes).expect("the changed file");
    }
}

#[test]
fn ngspice_loads_the_binary_raw_file_of_every_twin_bit_for_bit() {
    // CLP-07 AC 5: 17 digits name one double, so each value ngspice prints is the one the run wrote
    RawTwin::every_twin_is_loaded(RawFormat::Binary);
}

#[test]
fn ngspice_loads_the_ascii_raw_file_of_every_twin_within_its_contract() {
    // CLP-07 AC 5
    RawTwin::every_twin_is_loaded(RawFormat::Ascii);
}

#[test]
fn the_raw_oracle_fails_on_a_changed_value() {
    // one bit of one double, in each shape ngspice prints: the only point of `mid`, the voltage at point 40 of 101 (two doubles
    // a point), and the imaginary part of the output at point 7 (four doubles a point)
    for (name, at, vector, point) in [("divider", 1, "v(Divider.mid)", 0), ("tran_rc", 40 * 2 + 1, "v(TranRc.out)", 40), ("ac_rc", 7 * 4 + 3, "v(AcRc.out)", 7)] {
        let twin = RawTwin::run(name, RawFormat::Binary);
        let Some(whole) = twin.loaded() else { continue };
        assert!(whole.is_ok(), "{name}: {whole:?}");
        twin.change_one_bit(at);
        let difference = twin.loaded().expect("ngspice ran before").expect_err("a changed value is reported");
        assert!(difference.starts_with(&format!("`{vector}` at point {point}: ")), "{name}: {difference}");
    }
}

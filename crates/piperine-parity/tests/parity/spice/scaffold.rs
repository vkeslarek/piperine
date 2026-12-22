//! Scope: the scaffold of the SPICE parity (design §6.3, §6.4): the matrix reader, the completeness of a matrix, the
//! contract named by its constant, the gate on the version of the oracle and the walk of a matrix over a module of the
//! scaffold's own. The oracle of these tests is a stand-in script, so they need no ngspice: the first
//! family runs the real one.

use std::path::{Path, PathBuf};

use piperine_parity::contract::ToleranceContract;
use piperine_parity::ngspice::{Ngspice, NgspiceLookup};
use piperine_parity::spice::harmonics::RandomStatistics;
use piperine_parity::spice::matrix::{CellBody, ContractName, Matrix, TimeWindow};
use piperine_parity::spice::oracle::SpiceOracle;
use piperine_parity::spice::walker::MatrixWalker;

/// The matrix and twin of the scaffold's own: `tests/spice/scaffold/divider`.
struct ScaffoldModel;

impl ScaffoldModel {
    /// The directory of the model.
    fn directory() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/scaffold/divider")
    }
}

/// The cells of the scaffold that run each analysis against the real oracle: `tests/spice/scaffold/analyses`.
struct AnalysesModel;

impl AnalysesModel {
    /// The directory of the model.
    fn directory() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/scaffold/analyses")
    }

    /// A copy of the model in a scratch directory with only the cell of `case`, and the text `from` of `<case>.cir` replaced by
    /// `to`: the oracle then answers another circuit than the twin describes.
    fn changed(case: &str, from: &str, to: &str) -> tempfile::TempDir {
        Self::changed_file(case, &format!("{case}.cir"), from, to)
    }

    /// [`changed`](Self::changed) for the file `file` of the model.
    fn changed_file(case: &str, file: &str, from: &str, to: &str) -> tempfile::TempDir {
        let copy = tempfile::tempdir().expect("a scratch directory");
        for entry in std::fs::read_dir(Self::directory()).expect("the model directory").flatten() {
            std::fs::copy(entry.path(), copy.path().join(entry.file_name())).expect("copy a file of the model");
        }
        let netlist = copy.path().join(file);
        let text = std::fs::read_to_string(&netlist).expect("the case's netlist");
        assert!(text.contains(from), "`{file}` holds no `{from}`");
        std::fs::write(&netlist, text.replace(from, to)).expect("write the changed netlist");
        let matrix = std::fs::read_to_string(Self::directory().join("matrix.toml")).expect("the matrix");
        let cell = matrix.split("[[cell]]").find(|block| block.contains(&format!("case = \"{case}\""))).expect("a cell of the case");
        std::fs::write(copy.path().join("matrix.toml"), format!("[[cell]]{cell}")).expect("write the matrix of one cell");
        copy
    }

    /// A copy of the model in a scratch directory whose matrix is one transient cell of `case` that compares `quantity` under
    /// the contract named `contract`.
    fn with_cell(case: &str, quantity: &str, contract: &str) -> tempfile::TempDir {
        let copy = tempfile::tempdir().expect("a scratch directory");
        for entry in std::fs::read_dir(Self::directory()).expect("the model directory").flatten() {
            std::fs::copy(entry.path(), copy.path().join(entry.file_name())).expect("copy a file of the model");
        }
        let cell = format!("[[cell]]\ncondition = \"charging\"\nanalysis = \"tran\"\ncase = \"{case}\"\nquantities = [\"{quantity}\"]\ncontract = \"{contract}\"\n");
        std::fs::write(copy.path().join("matrix.toml"), cell).expect("write the matrix of one cell");
        copy
    }

    /// The error a walk of `directory` against the real oracle returns, which the walker reports without a comparison.
    fn refusal(directory: &Path) -> String {
        let walker = MatrixWalker::new(directory, Ngspice::from_environment()).expect("the matrix is complete");
        walker.walk().expect_err("the walk refuses the cell")
    }

    /// The text of the panic a walk of `directory` against the real oracle ends in; none when it passes.
    fn failure(directory: &Path) -> Option<String> {
        let walker = MatrixWalker::new(directory, Ngspice::from_environment()).expect("the matrix is complete");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| walker.walk()));
        let payload = result.err()?;
        Some(payload.downcast_ref::<String>().cloned().or_else(|| payload.downcast_ref::<&str>().map(|text| text.to_string())).expect("a text panic"))
    }

    /// Asserts that changing `from` to `to` in the netlist of `case` fails the walk naming the fixture, `quantity` and `place`.
    fn assert_fails(case: &str, from: &str, to: &str, quantity: &str, place: &str) {
        let copy = Self::changed(case, from, to);
        let found = Self::failure(copy.path()).unwrap_or_else(|| panic!("the walk of `{case}` passed against a changed circuit"));
        let fixture = format!("-{case} / {quantity} at {place}");
        assert!(found.contains("parity failure") && found.contains(&fixture), "the failure names the fixture, the quantity and the point `{fixture}`: {found}");
    }
}

/// A script that stands in for ngspice: it reports `version` and, run on a netlist, prints `printed`.
struct StandInOracle {
    _directory: tempfile::TempDir,
    binary: PathBuf,
}

impl StandInOracle {
    /// A stand-in whose `--version` prints `version` and whose run prints the line `printed`.
    fn reporting(version: &str, printed: &str) -> StandInOracle {
        let directory = tempfile::tempdir().expect("a scratch directory");
        let binary = directory.path().join("ngspice");
        let script = format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  echo '** {version} : Circuit level simulation program'\nelse\n  echo '{printed}'\nfi\n");
        std::fs::write(&binary, script).expect("write the stand-in");
        let mut permissions = std::fs::metadata(&binary).expect("the stand-in exists").permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
        std::fs::set_permissions(&binary, permissions).expect("make the stand-in executable");
        StandInOracle { _directory: directory, binary }
    }

    /// The oracle that runs the script.
    fn oracle(&self) -> Ngspice {
        Ngspice::new(NgspiceLookup::Binary(self.binary.clone()))
    }
}

#[test]
fn a_matrix_cell_with_no_twin_and_no_reason_fails_naming_the_cell() {
    let matrix = Matrix::parse("[[cell]]\ncondition = \"forward\"\nanalysis = \"op\"\n").expect("a cell may be empty: the gate judges it");
    let found = matrix.incomplete(&ScaffoldModel::directory());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("condition `forward`") && found[0].contains("analysis `op`") && found[0].contains("no twin and no recorded reason"), "{found:?}");
    let walked = MatrixWalker::new(&ScaffoldModel::directory().join("../nowhere"), Ngspice::new(NgspiceLookup::Skip));
    assert!(walked.is_err(), "a directory with no matrix is no walker");
}

#[test]
fn a_cell_with_a_twin_or_a_reason_is_complete_and_a_twin_with_a_file_missing_is_not() {
    let matrix = Matrix::read(&ScaffoldModel::directory()).expect("the scaffold's matrix");
    assert_eq!(matrix.cells().len(), 2);
    assert!(matrix.incomplete(&ScaffoldModel::directory()).is_empty());
    let missing = Matrix::parse("[[cell]]\ncondition = \"c\"\nanalysis = \"op\"\ncase = \"absent\"\nquantities = [\"v(mid)\"]\ncontract = \"DC_VOLTAGE\"\n").expect("parses");
    let found = missing.incomplete(&ScaffoldModel::directory());
    assert_eq!(found.len(), 2, "both files of the twin are missing: {found:?}");
    assert!(found.iter().all(|line| line.contains("`absent`")), "{found:?}");
}

#[test]
fn a_cell_names_a_contract_by_its_constant() {
    let matrix = Matrix::read(&ScaffoldModel::directory()).expect("the scaffold's matrix");
    let CellBody::Twin { contract, .. } = &matrix.cells()[0].body else { panic!("the first cell is a twin") };
    assert_eq!(contract.name(), "DC_VOLTAGE");
    assert_eq!((contract.contract().reltol(), contract.contract().abstol()), (ToleranceContract::DC_VOLTAGE.reltol(), ToleranceContract::DC_VOLTAGE.abstol()));
    let refused = ContractName::resolve("LOOSE").expect_err("a name that is no constant is refused");
    assert!(refused.message.contains("`LOOSE`") && refused.message.contains("DC_VOLTAGE"), "{refused}");
}

#[test]
fn a_number_in_a_matrix_is_refused() {
    let cell = |extra: &str| format!("[[cell]]\ncondition = \"c\"\nanalysis = \"op\"\ncase = \"op\"\nquantities = [\"v(mid)\"]\n{extra}\n");
    for (extra, key) in [("contract = 1e-3", "contract"), ("contract = \"DC_VOLTAGE\"\nreltol = 1e-3", "reltol"), ("contract = \"DC_VOLTAGE\"\nabstol = 1", "abstol")] {
        let refused = Matrix::parse(&cell(extra)).expect_err("a number is refused");
        assert!(refused.message.contains(&format!("`{key}` is a number")), "{refused}");
    }
    let unknown = Matrix::parse(&cell("contract = \"DC_VOLTAGE\"\ntolerance = \"loose\"")).expect_err("an unknown key is refused");
    assert!(unknown.message.contains("`tolerance` is no key"), "{unknown}");
}

#[test]
fn a_transient_cell_compares_the_windows_it_names() {
    let cell = |compared: &str| format!("[[cell]]\ncondition = \"c\"\nanalysis = \"tran\"\ncase = \"step\"\nquantities = [\"v(b)\"]\ncontract = \"TRAN_VOLTAGE\"\n{compared}\n");
    let matrix = Matrix::parse(&cell("compared = [[\"0\", \"2.4n\"], [\"3.1n\", \"3.9n\"]]")).expect("the windows parse");
    let CellBody::Twin { compared, .. } = &matrix.cells()[0].body else { panic!("the cell is a twin") };
    assert_eq!(compared.len(), 2);
    assert!(TimeWindow::admits(compared, 2.0e-9) && TimeWindow::admits(compared, 3.5e-9), "{compared:?}");
    assert!(!TimeWindow::admits(compared, 2.8e-9) && !TimeWindow::admits(compared, 4.0e-9), "{compared:?}");
    assert!(TimeWindow::admits(&[], 2.8e-9), "no window admits every time");
    for written in ["compared = [[\"3n\", \"1n\"]]", "compared = [[\"1n\"]]", "compared = []", "compared = [[\"1n\", \"two\"]]"] {
        let refused = Matrix::parse(&cell(written)).expect_err("a malformed window is refused");
        assert!(refused.message.contains("`compared`"), "{written}: {refused}");
    }
}

#[test]
fn the_reference_version_is_the_one_the_library_names() {
    assert_eq!(SpiceOracle::reference_version(), "ngspice-47");
    assert_eq!(SpiceOracle::check("** ngspice-47 : Circuit level simulation program"), Ok(()));
}

#[test]
fn with_another_ngspice_installed_the_target_says_so_and_does_not_pass() {
    let other = StandInOracle::reporting("ngspice-44.2", "v(mid) = 7.500000e-01");
    let walker = MatrixWalker::new(&ScaffoldModel::directory(), other.oracle()).expect("the matrix is complete");
    let refused = walker.walk().expect_err("another release is no oracle");
    assert!(refused.contains("ngspice-44.2") && refused.contains("ngspice-47"), "the refusal names both versions: {refused}");
    let message = SpiceOracle::check("ngspice 47 without a dash").expect_err("no version token");
    assert!(message.contains("reports no version"), "{message}");
}

#[test]
fn a_matrix_over_a_module_of_the_test_walks_against_the_oracle() {
    let oracle = StandInOracle::reporting("ngspice-47", "v(mid) = 7.500000e-01");
    let walker = MatrixWalker::new(&ScaffoldModel::directory(), oracle.oracle()).expect("the matrix is complete");
    let walked = walker.walk().expect("the walk");
    assert_eq!(walked.len(), 1, "one cell has a twin, the other a reason");
    assert_eq!((walked[0].condition.as_str(), walked[0].analysis.as_str()), ("divider", "op"));
    assert_eq!(walked[0].comparisons, 1, "one quantity");
}

#[test]
#[should_panic(expected = "parity failure")]
fn a_quantity_that_differs_from_the_oracle_fails_under_the_cells_contract() {
    let oracle = StandInOracle::reporting("ngspice-47", "v(mid) = 7.600000e-01");
    let walker = MatrixWalker::new(&ScaffoldModel::directory(), oracle.oracle()).expect("the matrix is complete");
    let _ = walker.walk();
}

#[test]
fn every_analysis_of_the_scaffold_runs_and_passes_against_the_oracle() {
    let walker = MatrixWalker::new(&AnalysesModel::directory(), Ngspice::from_environment()).expect("the matrix is complete");
    let walked = walker.walk().expect("the walk");
    let analyses: Vec<&str> = walked.iter().map(|cell| cell.analysis.as_str()).collect();
    for analysis in ["op", "dc", "ac", "tran", "noise", "tf", "pz", "sens", "distortion"] {
        assert!(analyses.contains(&analysis), "no cell of `{analysis}` was walked: {analyses:?}");
    }
    if Ngspice::from_environment().reported_version().is_some() {
        assert!(walked.iter().all(|cell| cell.comparisons > 0), "every cell compares something: {walked:?}");
    }
}

#[test]
fn a_changed_operating_point_fails_naming_the_quantity() {
    AnalysesModel::assert_fails("op", "R2 mid 0 3k", "R2 mid 0 4k", "v(mid)", "operating point");
}

#[test]
fn a_changed_dc_sweep_fails_naming_the_quantity_and_the_sweep_value() {
    AnalysesModel::assert_fails("dc", "R2 mid 0 3k", "R2 mid 0 4k", "i(v1)", "sweep value");
}

#[test]
fn a_changed_ac_response_fails_naming_the_quantity_and_the_frequency() {
    AnalysesModel::assert_fails("ac", "1.5915494309189535e-9", "3e-9", "arg v(out)", "frequency");
}

#[test]
fn a_changed_transient_fails_naming_the_quantity_and_the_time() {
    AnalysesModel::assert_fails("tran", "1.5915494309189535e-9", "3e-9", "v(out)", "time");
}

#[test]
fn a_changed_noise_run_fails_naming_the_quantity_and_the_frequency() {
    AnalysesModel::assert_fails("noise", "R1 in out 1000", "R1 in out 2000", "onoise", "frequency");
}

#[test]
fn a_changed_transfer_function_fails_naming_the_quantity() {
    AnalysesModel::assert_fails("tf", "R2 out 0 3k", "R2 out 0 6k", "gain", "operating point");
}

#[test]
fn a_changed_pole_zero_run_fails_naming_the_root() {
    AnalysesModel::assert_fails("pz", "R2 out 0 3k", "R2 out 0 6k", "pole(1) re", "operating point");
}

#[test]
fn a_changed_sensitivity_run_fails_naming_the_derivative() {
    AnalysesModel::assert_fails("sens", "R2 mid 0 3k", "R2 mid 0 6k", "d v(mid) / d r1.r", "operating point");
}

#[test]
fn a_cell_at_another_temperature_runs_both_sides_at_that_temperature() {
    // the deck states 75 C once: the oracle runs at it, and so does the twin, whose density reads `temperature()`
    let unchanged = AnalysesModel::changed("noise_hot", "temp=75", "temp=75");
    assert_eq!(AnalysesModel::failure(unchanged.path()), None, "the twin at 75 C agrees with the oracle at 75 C");
    // a twin that ignores the run's temperature (a fixed 27 C) is caught by the same deck
    let ignoring = AnalysesModel::changed_file("noise_hot", "devices.msl", "temperature().unwrap_or(AMBIENT_TEMPERATURE)", "300.15");
    let found = AnalysesModel::failure(ignoring.path()).expect("a twin at 27 C disagrees with the oracle at 75 C");
    assert!(found.contains("parity failure") && found.contains("-noise_hot / onoise at frequency"), "{found}");
}

#[test]
fn a_changed_clipper_fails_naming_the_harmonic() {
    AnalysesModel::assert_fails("distortion", "tanh(v(in))", "tanh(0.5*v(in))", "harmonic 1", "operating point");
}

#[test]
fn a_statistics_quantity_under_a_point_contract_is_refused() {
    let copy = AnalysesModel::with_cell("tran", "statistics(v(out))", "NOISE");
    let refused = AnalysesModel::refusal(copy.path());
    assert!(refused.contains("-tran: `v(out)` is compared under the class STATISTICAL if and only if"), "{refused}");
}

#[test]
fn a_point_quantity_under_the_statistical_contract_is_refused() {
    let copy = AnalysesModel::with_cell("tran", "v(out)", "STATISTICAL");
    let refused = AnalysesModel::refusal(copy.path());
    assert!(refused.contains("-tran: `v(out)` is compared under the class STATISTICAL if and only if"), "{refused}");
    let spectrum = AnalysesModel::with_cell("tran", "spectrum(v(out))", "TRAN_VOLTAGE");
    assert!(AnalysesModel::refusal(spectrum.path()).contains("STATISTICAL if and only if"), "a spectrum under a point contract is refused too");
}

/// A seeded sequence of samples, standing in for the waveform of a random source.
struct SeededSamples;

impl SeededSamples {
    /// `count` samples spread over [-`scale`, `scale`) by a linear congruence from `seed`.
    fn of(seed: u64, count: usize, scale: f64) -> Vec<f64> {
        let mut state = seed;
        (0..count)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0) * scale
            })
            .collect()
    }
}

#[test]
fn two_independent_seeded_waveforms_agree_and_a_louder_or_a_smoothed_one_fails() {
    let length = 1 << 20;
    let wanted = RandomStatistics::of(&SeededSamples::of(7, length, 1.0)).expect("statistics");
    let other = RandomStatistics::of(&SeededSamples::of(11, length, 1.0)).expect("statistics");
    assert_eq!(wanted.assert_consistent(&other, "independent"), 2 + RandomStatistics::BANDS);
    let louder = RandomStatistics::of(&SeededSamples::of(11, length, 2f64.sqrt())).expect("statistics");
    let failed = std::panic::catch_unwind(|| wanted.assert_consistent(&louder, "louder"));
    let text = failed.expect_err("twice the variance fails").downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(text.contains("louder / variance"), "the failure names the fixture and the statistic: {text}");
    let raw = SeededSamples::of(11, length, 1.0);
    let smoothed: Vec<f64> = raw.windows(4).map(|window| window.iter().sum::<f64>() / 2.0).collect();
    let coloured = RandomStatistics::of(&smoothed).expect("statistics");
    let failed = std::panic::catch_unwind(|| wanted.assert_consistent(&coloured, "smoothed"));
    assert!(failed.is_err(), "a sequence with the same mean and a different spectrum fails on its bands");
}

#[test]
fn a_correlated_run_holds_its_mean_by_its_zero_frequency_density_and_a_shifted_one_fails() {
    let correlated = |seed: u64, shift: f64| -> Vec<f64> { SeededSamples::of(seed, 1 << 20, 1.0).windows(4).map(|window| window.iter().sum::<f64>() / 2.0 + shift).collect() };
    let wanted = RandomStatistics::of(&correlated(7, 0.0)).expect("statistics");
    let other = RandomStatistics::of(&correlated(11, 0.0)).expect("statistics");
    assert_eq!(wanted.assert_correlated_consistent(&other, "correlated"), 1 + RandomStatistics::BANDS);
    let shifted = RandomStatistics::of(&correlated(11, 0.05)).expect("statistics");
    let failed = std::panic::catch_unwind(|| wanted.assert_correlated_consistent(&shifted, "shifted"));
    let text = failed.expect_err("a shifted mean fails").downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(text.contains("shifted / mean") && text.contains("(correlated)"), "the failure names the fixture and the mean: {text}");
}

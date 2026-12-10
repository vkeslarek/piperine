//! Scope: the scaffold of the SPICE parity (design §6.3, §6.4): the matrix reader, the completeness of a matrix, the
//! contract named by its constant, the gate on the version of the oracle and the walk of a matrix over a module of the
//! scaffold's own, on each backend. The oracle of these tests is a stand-in script, so they need no ngspice: the first
//! family runs the real one.

use std::path::{Path, PathBuf};

use piperine_parity::backend::BackendSelection;
use piperine_parity::contract::ToleranceContract;
use piperine_parity::ngspice::{Ngspice, NgspiceLookup};
use piperine_parity::spice::matrix::{CellBody, ContractName, Matrix};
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
fn the_reference_version_is_the_one_the_library_names() {
    assert_eq!(SpiceOracle::reference_version(), "ngspice-47");
    assert_eq!(SpiceOracle::check("** ngspice-47 : Circuit level simulation program"), Ok(()));
}

#[test]
fn with_another_ngspice_installed_the_target_says_so_and_does_not_pass() {
    let other = StandInOracle::reporting("ngspice-44.2", "v(mid) = 7.500000e-01");
    let walker = MatrixWalker::new(&ScaffoldModel::directory(), other.oracle()).expect("the matrix is complete");
    let refused = walker.walk(&BackendSelection::selected()).expect_err("another release is no oracle");
    assert!(refused.contains("ngspice-44.2") && refused.contains("ngspice-47"), "the refusal names both versions: {refused}");
    let message = SpiceOracle::check("ngspice 47 without a dash").expect_err("no version token");
    assert!(message.contains("reports no version"), "{message}");
}

#[test]
fn a_matrix_over_a_module_of_the_test_walks_each_backend_against_the_oracle() {
    let oracle = StandInOracle::reporting("ngspice-47", "v(mid) = 7.500000e-01");
    let walker = MatrixWalker::new(&ScaffoldModel::directory(), oracle.oracle()).expect("the matrix is complete");
    let backends = BackendSelection::selected();
    let walked = walker.walk(&backends).expect("the walk");
    assert_eq!(walked.len(), 1, "one cell has a twin, the other a reason");
    assert_eq!((walked[0].condition.as_str(), walked[0].analysis.as_str()), ("divider", "op"));
    assert_eq!(walked[0].comparisons, backends.len(), "one quantity on each backend");
}

#[test]
#[should_panic(expected = "parity failure")]
fn a_quantity_that_differs_from_the_oracle_fails_under_the_cells_contract() {
    let oracle = StandInOracle::reporting("ngspice-47", "v(mid) = 7.600000e-01");
    let walker = MatrixWalker::new(&ScaffoldModel::directory(), oracle.oracle()).expect("the matrix is complete");
    let _ = walker.walk(&BackendSelection::selected());
}

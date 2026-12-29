//! Scope: every cell of every matrix of `tests/spice`, walked against ngspice-47: the measurement the gate's covering sets
//! stand in the place of (`covering`). It takes hours, is run by name (`cargo test -p piperine-parity --test
//! measurements`, a family by `every_<family>_` after `--`) and is no part of a gate. Beside them is the one test of a line whose
//! device library cannot be built under the memory a gate run has.

use std::path::{Path, PathBuf};

use piperine_parity::deep_stack::DeepStack;
use piperine_parity::project::ParityProject;
use piperine_parity::spice::matrix::{CellBody, Matrix};
use piperine_parity::spice::matrix_walk::MatrixWalk;

/// The matrices of one family of `tests/spice`.
struct WholeFamily;

impl WholeFamily {
    /// The directories of the matrices of `family`.
    fn matrices(family: &str) -> Vec<PathBuf> {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice").join(family);
        let entries = std::fs::read_dir(&directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
        let mut found: Vec<PathBuf> = entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.join("matrix.toml").is_file()).collect();
        found.sort();
        found
    }

    /// Walks every matrix of `family`: each cell with a twin is compared, and no other number of cells passes.
    fn walk(family: &str) {
        let matrices = Self::matrices(family);
        assert!(!matrices.is_empty(), "`{family}` has no matrix");
        let mut failures = Vec::new();
        for directory in matrices {
            let name = format!("{family}/{}", directory.file_name().and_then(|name| name.to_str()).expect("a name"));
            let matrix = Matrix::read(&directory).unwrap_or_else(|refusal| panic!("{refusal}"));
            let twins = matrix.cells().iter().filter(|cell| matches!(cell.body, CellBody::Twin { .. })).count();
            let walk = MatrixWalk::new(Path::new(env!("CARGO_BIN_EXE_walk_matrix")), &name, &directory).unwrap_or_else(|refusal| panic!("{refusal}"));
            match walk.walk().totals() {
                Ok((cells, comparisons)) if cells == twins && comparisons >= cells => {}
                Ok((cells, comparisons)) => failures.push(format!("{name}: {comparisons} comparisons in {cells} of {twins} cells")),
                Err(failure) => failures.push(failure),
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}

#[test]
fn every_bipolar_cell_matches_ngspice() {
    WholeFamily::walk("bipolar");
}

#[test]
fn every_bsim_cell_matches_ngspice() {
    WholeFamily::walk("bsim");
}

#[test]
fn every_controlled_source_cell_matches_ngspice() {
    WholeFamily::walk("controlled");
}

#[test]
fn every_diode_cell_matches_ngspice() {
    WholeFamily::walk("diode");
}

#[test]
fn every_hisim_cell_matches_ngspice() {
    WholeFamily::walk("hisim");
}

#[test]
fn every_jfet_cell_matches_ngspice() {
    WholeFamily::walk("jfet");
}

#[test]
fn every_line_cell_matches_ngspice() {
    WholeFamily::walk("line");
}

#[test]
fn every_mesfet_cell_matches_ngspice() {
    WholeFamily::walk("mesfet");
}

#[test]
fn every_mosfet_cell_matches_ngspice() {
    WholeFamily::walk("mosfet");
}

#[test]
fn every_multiplicity_cell_matches_ngspice() {
    WholeFamily::walk("multiplicity");
}

#[test]
fn every_passive_cell_matches_ngspice() {
    WholeFamily::walk("passive");
}

#[test]
fn every_soi_cell_matches_ngspice() {
    WholeFamily::walk("soi");
}

#[test]
fn every_source_cell_matches_ngspice() {
    WholeFamily::walk("source");
}

#[test]
fn every_switch_cell_matches_ngspice() {
    WholeFamily::walk("switch");
}

#[test]
fn every_family_of_the_tree_has_its_walk() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice");
    let written = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/measurements/full_matrices.rs")).expect("this file");
    for entry in std::fs::read_dir(root).expect("the matrices").filter_map(Result::ok) {
        let family = entry.file_name().into_string().expect("a name");
        // the scaffold is the walk's own, and `temperature` holds no matrix
        if entry.path().is_dir() && family != "scaffold" && !WholeFamily::matrices(&family).is_empty() {
            assert!(written.contains(&format!("walk(\"{family}\")")), "no test walks `{family}`");
        }
    }
}

// Out of the gate, as it was in the `parity` target: the generated source of this line is 54 MB and `rustc` does not build
// it under 6 GB (GAPS V40, owner `analog-optimization`); it runs here by name, on a machine with the memory.
/// A bundle of eight coupled lines, the most the module admits: finding 74.
struct EightLines;

impl EightLines {
    /// The matrix whose entry `(i, j)` is `entry(i, j)`, in MSL.
    fn matrix(entry: impl Fn(usize, usize) -> f64) -> String {
        let row = |i: usize| (0..8).map(|j| format!("{:e}", entry(i, j))).collect::<Vec<_>>().join(", ");
        format!("[{}]", (0..8).map(|i| format!("[{}]", row(i))).collect::<Vec<_>>().join(", "))
    }

    /// The bundle, 0.3 m long, its resistances `scale` times 5 to 12 ohm/m on the diagonal and 1 ohm/m between lines.
    fn scaled(scale: f64) -> String {
        let r = Self::matrix(|i, j| scale * if i == j { 5.0 + i as f64 } else { 1.0 });
        let l = Self::matrix(|i, j| if i == j { 3e-7 } else { 6e-8 / i.abs_diff(j) as f64 });
        let c = Self::matrix(|i, j| match i.abs_diff(j) {
            0 => 1.2e-10,
            1 => -1e-11,
            _ => -1e-12,
        });
        let g = Self::matrix(|_, _| 0.0);
        let ends = |side: &str| (1..=8).map(|line| format!("{side}{line}")).collect::<Vec<_>>().join(", ");
        format!("let p1 = CoupledTransmissionLines::<8> {{ r: {r}, l: {l}, g: {g}, c: {c}, length: 0.3 }}([{}], [{}]);", ends("a"), ends("b"))
    }

    /// Holds that the line of `placement`, between terminated nodes, is set up and has an operating point.
    fn runs(placement: &str) {
        let scratch = tempfile::tempdir().expect("a scratch directory");
        let path = scratch.path().join("refusal.msl");
        let signals: String = (1..=8).map(|line| format!("signal a{line}: Electrical; signal b{line}: Electrical; let ra{line} = Resistor {{ r: 50.0 }}(a{line}, gnd); let rb{line} = Resistor {{ r: 50.0 }}(b{line}, gnd); ")).collect();
        let text = format!("use std::spice::line::{{CoupledTransmissionLines, SingleLossyTransmissionLine}};\nuse std::spice::passive::Resistor;\nmodule Top() {{ {signals}{placement} }}\n");
        std::fs::write(&path, text).expect("the design is written");
        let outcome = ParityProject::new(&path).operating_point("Top");
        assert!(outcome.is_ok(), "{placement}\nrefused with:\n{}", outcome.unwrap_err());
    }
}

#[test]
fn eight_lines_with_a_coupled_loss_are_set_up_within_the_step_limit() {
    DeepStack::run(|| {
        // finding 74: the setup of a coupled loss of eight lines, ten times the resistance of a cable, ends within Appendix C.2
        EightLines::runs(&EightLines::scaled(10.0));
    });
}

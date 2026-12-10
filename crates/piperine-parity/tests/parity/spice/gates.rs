//! Scope: the gates of the SPICE parity (design §6.4) that read the matrices: matrix completeness and parameter coverage.
//! Each is shown on a violating input and a clean one, and then run over `tests/spice/` as it is.

use std::path::{Path, PathBuf};

use piperine_parity::spice::matrix::Matrix;

/// A model's coverage: the params of its module and the text of its twins.
struct Coverage {
    model: String,
    params: Vec<String>,
    cards: Vec<String>,
}

impl Coverage {
    /// The params no twin sets: a param is set when a `.cir` names it as `name=` on a card or an instance.
    fn uncovered(&self) -> Vec<&str> {
        let texts: Vec<String> = self.cards.iter().map(|card| card.to_ascii_lowercase().split_whitespace().collect::<Vec<_>>().join("")).collect();
        self.params.iter().map(String::as_str).filter(|param| !texts.iter().any(|text| text.contains(&format!("{}=", param.to_ascii_lowercase())))).collect()
    }

    /// The sentence a model that has more uncovered params than its ceiling is refused with.
    fn exceeds(&self, ceiling: usize) -> Option<String> {
        let uncovered = self.uncovered();
        (uncovered.len() > ceiling).then(|| format!("{}: {} params are set by no twin and the ceiling is {ceiling}: {}", self.model, uncovered.len(), uncovered.join(", ")))
    }
}

/// The matrices of `tests/spice/`.
struct MatrixTree;

impl MatrixTree {
    /// The directory of the data of the SPICE parity.
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice")
    }

    /// Every directory that holds a `matrix.toml`, a family and a model below the root.
    fn models() -> Vec<PathBuf> {
        let mut found = Vec::new();
        for family in MatrixTree::directories(&MatrixTree::root()) {
            for model in MatrixTree::directories(&family) {
                if model.join("matrix.toml").is_file() {
                    found.push(model);
                }
            }
        }
        found.sort();
        found
    }

    /// The directories directly inside `directory`.
    fn directories(directory: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(directory).map(|entries| entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_dir()).collect()).unwrap_or_default()
    }
}

#[test]
fn a_cell_with_neither_a_twin_nor_a_reason_fails_the_gate_naming_the_model_and_the_cell() {
    let directory = MatrixTree::root().join("scaffold/divider");
    let violating = Matrix::parse("[[cell]]\ncondition = \"cold\"\nanalysis = \"ac\"\n").expect("parses");
    let found = violating.incomplete(&directory);
    assert!(found.len() == 1 && found[0].contains("condition `cold`") && found[0].contains("analysis `ac`"), "{found:?}");
    assert!(Matrix::read(&directory).expect("the scaffold's matrix").incomplete(&directory).is_empty());
}

#[test]
fn every_matrix_of_the_tree_is_complete() {
    let mut found = Vec::new();
    for directory in MatrixTree::models() {
        let model = directory.strip_prefix(MatrixTree::root()).expect("under the root").display().to_string();
        match Matrix::read(&directory) {
            Ok(matrix) => found.extend(matrix.incomplete(&directory).into_iter().map(|line| format!("{model}: {line}"))),
            Err(refusal) => found.push(format!("{model}: {refusal}")),
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn a_param_no_twin_sets_is_listed_and_a_model_over_its_ceiling_fails() {
    let coverage = Coverage { model: "dio".into(), params: vec!["is".into(), "n".into(), "rs".into()], cards: vec!["D1 a k dm\n.model dm D(is=1e-14 n = 1.2)\n".into()] };
    assert_eq!(coverage.uncovered(), vec!["rs"]);
    assert!(coverage.exceeds(1).is_none(), "the ceiling holds the uncovered param");
    let found = coverage.exceeds(0).expect("over the ceiling");
    assert!(found.starts_with("dio:") && found.contains("rs") && found.contains("ceiling is 0"), "{found}");
}

#[test]
fn a_model_with_a_twin_that_sets_every_param_has_no_uncovered_param() {
    let coverage = Coverage { model: "res".into(), params: vec!["resistance".into(), "tc1".into()], cards: vec!["R1 a b 1k resistance=1k tc1=0.002\n".into()] };
    assert!(coverage.uncovered().is_empty());
}

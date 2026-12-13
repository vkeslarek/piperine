//! Scope: the gates of the SPICE parity (design §6.4) that read the matrices: matrix completeness and parameter coverage.
//! Each is shown on a violating input and a clean one, and then run over `tests/spice/` as it is.

use std::path::{Path, PathBuf};

use piperine_language::pom::Reflect;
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

    /// The params no MSL twin sets: a param is set when a twin writes `name:` in a placement.
    fn uncovered_in_msl(&self) -> Vec<&str> {
        self.params.iter().map(String::as_str).filter(|param| !self.cards.iter().any(|text| text.contains(&format!("{param}:")) || text.contains(&format!("{param} :")))).collect()
    }

    /// The params with a default that every twin sets to that default: a twin must set one to another value (design §6.4); the
    /// sentence naming them, or none.
    fn defaulted_only(&self, defaults: &[(String, String)]) -> Option<String> {
        let only: Vec<&str> = defaults.iter().filter(|(name, default)| self.sets_only(name, default)).map(|(name, _)| name.as_str()).collect();
        (!only.is_empty()).then(|| format!("{}: params every twin sets to their default: {}", self.model, only.join(", ")))
    }

    /// Whether some twin sets `name`, and every setting is the text `default`.
    fn sets_only(&self, name: &str, default: &str) -> bool {
        let values: Vec<String> = self.cards.iter().flat_map(|text| Self::values_of(text, name)).collect();
        !values.is_empty() && values.iter().all(|value| value == default)
    }

    /// The values `name:` is given in `text`, each up to the next `,` or `}` at its own depth.
    fn values_of(text: &str, name: &str) -> Vec<String> {
        let mut values = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find(&format!("{name}:")) {
            let value = &rest[at + name.len() + 1..];
            let mut depth = 0i32;
            let end = value.find(|c: char| match c {
                '(' | '[' | '{' => { depth += 1; false }
                ')' | ']' => { depth -= 1; false }
                '}' => { depth -= 1; depth < 0 }
                ',' => depth == 0,
                _ => false,
            }).unwrap_or(value.len());
            values.push(value[..end].trim().to_string());
            rest = &value[end..];
        }
        values
    }

    /// The sentence a model whose MSL twins leave more params unset than its ceiling is refused with.
    fn exceeds_in_msl(&self, ceiling: usize) -> Option<String> {
        let uncovered = self.uncovered_in_msl();
        (uncovered.len() > ceiling).then(|| format!("{}: {} params are set by no twin and the ceiling is {ceiling}: {}", self.model, uncovered.len(), uncovered.join(", ")))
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

/// The modules of `std::spice` each matrix of the tree covers, and how many of their params its twins may leave unset: the
/// ceiling of design §6.4, a ratchet that only goes down. Read from `tests/spice/coverage.tsv`.
struct CoverageCeilings;

impl CoverageCeilings {
    /// The rows of the table: the matrix directory below `tests/spice`, its modules (none for a matrix of shared functions) and its ceiling.
    fn rows() -> Vec<(String, Vec<String>, usize)> {
        let path = MatrixTree::root().join("coverage.tsv");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        text.lines()
            .skip(1)
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.split('\t').collect::<Vec<_>>())
            .map(|cells| (cells[0].to_string(), cells[1].split(',').filter(|name| !name.is_empty()).map(str::to_string).collect(), cells[2].parse().expect("a ceiling is a number")))
            .collect()
    }

    /// The params of the library module `module` of `family`, as the POM of the embedded library holds them.
    fn params(family: &str, module: &str) -> Vec<(String, Option<String>)> {
        let top = format!("use std::spice::{family}::{module};\n");
        let design = piperine_language::pom::Design::builder().source("top.msl", top).build();
        let spice = design.std_crate().find("spice").and_then(|found| found.as_namespace()).expect("std declares `spice`");
        let namespace = spice.submodules().into_iter().find(|inner| inner.name().map(|name| name.to_string()).as_deref() == Some(family)).unwrap_or_else(|| panic!("`std::spice::{family}` is a namespace"));
        let mut places = vec![namespace];
        places.extend(namespace.submodules());
        let declared = places
            .into_iter()
            .flat_map(|place| place.items())
            .filter_map(piperine_language::pom::Declaration::as_module)
            .find(|declared| declared.name().map(|name| name.to_string()).as_deref() == Some(module))
            .unwrap_or_else(|| panic!("`{family}::{module}` is a module"));
        declared.params().into_iter().filter_map(|param| param.name().map(|name| (name.to_string(), param.default().map(|default| default.text().trim().to_string())))).collect()
    }

    /// `text` without its `//` comments: a `name:` written in one sets nothing.
    fn without_comments(text: &str) -> String {
        text.lines().map(|line| line.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n")
    }

    /// The text of the MSL twins of a matrix directory, `devices.msl` aside: the places a param is set.
    fn twins(directory: &Path) -> Vec<String> {
        let mut texts = Vec::new();
        for entry in std::fs::read_dir(directory).expect("the matrix directory").filter_map(Result::ok) {
            let path = entry.path();
            let is_twin = path.extension().is_some_and(|extension| extension == "msl") && path.file_name().is_some_and(|name| name != "devices.msl");
            if is_twin {
                texts.push(std::fs::read_to_string(&path).expect("a twin"));
            }
        }
        texts
    }
}

#[test]
fn every_matrix_of_the_tree_sets_the_params_of_its_modules_up_to_its_ceiling() {
    let mut found = Vec::new();
    let mut named = Vec::new();
    for (matrix, modules, ceiling) in CoverageCeilings::rows() {
        named.push(matrix.clone());
        let directory = MatrixTree::root().join(&matrix);
        let family = matrix.split('/').next().expect("a family").to_string();
        let params: Vec<(String, Option<String>)> = modules.iter().flat_map(|module| CoverageCeilings::params(&family, module)).collect();
        let cards = CoverageCeilings::twins(&directory);
        let coverage = Coverage { model: matrix.clone(), params: params.iter().map(|(name, _)| name.clone()).collect(), cards: cards.iter().map(|card| CoverageCeilings::without_comments(card)).collect() };
        let defaulted: Vec<(String, String)> = params.iter().filter_map(|(name, default)| default.clone().map(|text| (name.clone(), text))).collect();
        if let Some(sentence) = coverage.defaulted_only(&defaulted) {
            found.push(sentence);
        }
        if let Some(sentence) = coverage.exceeds_in_msl(ceiling) {
            found.push(sentence);
        }
    }
    let unlisted: Vec<String> = MatrixTree::models().iter().map(|directory| directory.strip_prefix(MatrixTree::root()).expect("under the root").display().to_string()).filter(|matrix| !matrix.starts_with("scaffold") && !named.contains(matrix)).collect();
    assert!(unlisted.is_empty(), "matrices with no row in coverage.tsv: {}", unlisted.join(", "));
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn a_param_an_msl_twin_sets_is_covered_and_one_it_leaves_out_is_listed() {
    let coverage = Coverage { model: "cap".into(), params: vec!["c".into(), "tc1".into(), "m".into()], cards: vec!["module T() { let c1 = Capacitor { c: 1n, m: Some(2.0) }(a, gnd); }".into()] };
    assert_eq!(coverage.uncovered_in_msl(), vec!["tc1"]);
    assert!(coverage.exceeds_in_msl(1).is_none());
    assert!(coverage.exceeds_in_msl(0).expect("over the ceiling").contains("tc1"));
}

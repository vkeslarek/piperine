//! The rule of the covering set (`spice::covering`): what a case is read to exercise, that the set holds every feature of
//! its matrix, that a feature no walked case has is named, and how the cases of one compile are walked together.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use piperine_parity::spice::compile_keys::CompileKeys;
use piperine_parity::spice::covering::{CoveringSet, Feature};
use piperine_parity::spice::library_devices::LibraryDevices;
use piperine_parity::spice::matrix::Matrix;
use piperine_parity::spice::matrix_walk::WalkSlot;
use piperine_parity::spice::shared_twin::SharedTwin;
use piperine_parity::spice::twin_facts::TwinFacts;

/// Cases made of their features alone, for the choice.
struct Cases {
    features: BTreeMap<String, BTreeSet<Feature>>,
    keys: BTreeMap<String, String>,
}

impl Cases {
    /// `compiles` compiles of `of_each` cases; the cases of a compile move the same `CoveringSet::MANY` params.
    fn of(compiles: usize, of_each: usize) -> Cases {
        let mut features = BTreeMap::new();
        let mut keys = BTreeMap::new();
        for compile in 0..compiles {
            for number in 0..of_each {
                let case = format!("case{compile:03}_{number}");
                features.insert(case.clone(), (0..CoveringSet::MANY).map(|param| Feature::Param(format!("p{compile}_{param}"))).collect());
                keys.insert(case, format!("compile{compile}"));
            }
        }
        Cases { features, keys }
    }

    /// The set of these cases.
    fn chosen(&self) -> CoveringSet {
        CoveringSet::choose(self.features.clone(), &self.keys, &BTreeSet::new())
    }
}

#[test]
fn a_set_keeps_the_cases_that_move_many_features_and_no_case_for_one() {
    let mut cases = Cases::of(30, 5);
    cases.features.get_mut("case007_4").expect("the case").insert(Feature::Selected { param: "comod".into(), value: "2.0".into() });
    let set = cases.chosen();
    assert_eq!(set.sizes(), (150, 30, 30, 30));
    assert!(set.cases().contains(&"case007_4"));
    let without: Vec<&str> = set.cases().into_iter().filter(|case| *case != "case007_4").collect();
    assert_eq!(set.missing(without).len(), CoveringSet::MANY + 1);
    cases.features.insert("one".into(), BTreeSet::from([Feature::Param("alone".into())]));
    assert!(!cases.chosen().cases().contains(&"one"));
    cases.features.insert("hot".into(), BTreeSet::from([Feature::Temperature("150".into())]));
    assert!(cases.chosen().cases().contains(&"hot"));
}

#[test]
fn an_older_version_leaves_what_a_newer_one_holds() {
    let cases = Cases::of(30, 5);
    let held = cases.features["case000_0"].clone();
    let older = CoveringSet::choose(cases.features.clone(), &cases.keys, &held);
    assert_eq!((older.sizes().2, older.feature_count()), (29, 29 * CoveringSet::MANY));
}

#[test]
fn the_same_cases_give_the_same_set() {
    let cases = Cases::of(40, 4);
    assert_eq!(cases.chosen().cases(), cases.chosen().cases());
}

/// A twin of one transistor of the library, written as the twins of a matrix are.
struct Transistor;

impl Transistor {
    /// The facts of a twin with `card` in an alias, `instance` at the placement and `deck` beside it.
    fn facts(case: &str, card: &str, instance: &str, deck: &str) -> TwinFacts {
        let twin = format!("use std::spice::bsim::{{Bsim4, MosfetPolarity}};\nalias Card = Bsim4 {{ polarity: MosfetPolarity::Nmos, {card} }};\nmodule T() {{\n    signal d: Electrical;\n    let m1 = Card {{ {instance} }}(d, d, gnd, gnd);\n}}\n");
        TwinFacts::of(case, &twin, deck).unwrap_or_else(|refusal| panic!("{refusal}"))
    }

    /// The features of each twin of `twins`, by case.
    fn features(twins: &[TwinFacts]) -> Vec<Vec<String>> {
        let library = LibraryDevices::of(twins);
        let usual = TwinFacts::usual_values(twins, &library);
        twins.iter().map(|twin| twin.features(&library, &usual).iter().map(Feature::to_string).collect()).collect()
    }

    /// A deck of an `.op` with the drain at `volts`, at `options`.
    fn deck(volts: &str, options: &str) -> String {
        format!("* a transistor\nVD d 0 DC {volts}\nM1 d d 0 0 m\n.model m nmos level=14\n{options}\n.op\n.end\n")
    }
}

#[test]
fn a_param_counts_when_it_is_not_the_usual_value_and_a_selector_at_every_value() {
    let usual = Transistor::facts("a", "vth0: Some(0.4), capmod: 2", "l: 1e-7", &Transistor::deck("1.0", ""));
    let other = Transistor::facts("c", "vth0: Some(0.5), capmod: 0", "l: 1e-7", &Transistor::deck("1.0", ""));
    let features = Transistor::features(&[usual.clone(), usual, other]);
    assert!(features[0].contains(&"selector capmod = 2.0".to_string()) && !features[0].iter().any(|feature| feature.starts_with("param ")), "{:?}", features[0]);
    assert!(features[2].contains(&"param vth0".to_string()) && features[2].contains(&"param capmod".to_string()) && features[2].contains(&"selector capmod = 0.0".to_string()), "{:?}", features[2]);
}

#[test]
fn a_temperature_is_a_feature() {
    let twin = Transistor::facts("a", "vth0: Some(0.4)", "", &Transistor::deck("-0.5", ".options temp=150.0"));
    let features = &Transistor::features(&[twin])[0];
    assert!(features.contains(&"temperature 150".to_string()), "{features:?}");
}

/// The matrix of the scaffold's analyses.
struct Scaffold;

impl Scaffold {
    /// Its directory.
    fn directory() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/scaffold/analyses")
    }
}

#[test]
fn the_cases_of_one_compiled_text_are_walked_together_the_largest_group_first() {
    let matrix = Matrix::read(&Scaffold::directory()).expect("the matrix");
    let cases: Vec<String> = matrix.cases().into_iter().map(String::from).collect();
    let keys = CompileKeys::of(&Scaffold::directory(), &matrix, cases.iter().map(String::as_str)).expect("keys");
    let groups = keys.groups(&cases);
    assert_eq!(groups.iter().map(Vec::len).sum::<usize>(), cases.len());
    assert!(groups.windows(2).all(|pair| pair[0].len() >= pair[1].len()), "{groups:?}");
    for group in &groups {
        assert!(group.iter().all(|case| keys.by_case()[case] == keys.by_case()[&group[0]]), "{group:?}");
    }
}

#[test]
fn twins_that_differ_only_in_numbers_have_one_compiled_text() {
    let without = |value: &str| {
        let scratch = tempfile::tempdir().expect("a scratch directory");
        std::fs::write(scratch.path().join("a.msl"), format!("module A() {{\n    let v1 = Source {{ dc: {value} }}(d, gnd);\n    let r1 = Load {{ r: 2.0 }}(d, gnd);\n}}\n")).expect("the twin");
        SharedTwin::read(scratch.path(), "a").expect("a twin").compiled_text()
    };
    assert_eq!(without("1.0"), without("-3.5"));
    assert!(without("-1.5e-07").contains("let v1 = Source { dc: 0 }") && without("1.0").contains("r: 0"));
}

#[test]
fn the_parts_that_run_at_once_follow_the_processors_and_the_free_memory() {
    let gibibytes = |number: u64| Some(number * 1024 * 1024);
    assert_eq!(WalkSlot::of(12, gibibytes(20)), 6);
    assert_eq!(WalkSlot::of(12, gibibytes(3)), 2);
    assert_eq!(WalkSlot::of(1, gibibytes(20)), 1);
    assert_eq!(WalkSlot::of(8, gibibytes(0)), 1);
    assert_eq!(WalkSlot::of(8, None), 4);
}

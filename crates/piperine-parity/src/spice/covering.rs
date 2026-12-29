//! The covering set of a matrix: the cases the gate walks in the place of the whole matrix. It is computed from the files of
//! the matrix, never written by hand. A case is kept for what it exercises (a [`Feature`]): first the fullest case of each
//! analysis of each polarity, which moves most params at once, then one case for each temperature and for a circuit of
//! several stages (the cheapest of the matrix) and for each shape of transmission line in each analysis, then every case that still moves [`CoveringSet::MANY`] features or more.
//! An older version of a model keeps one case of each polarity, and of the rest only what no newer version has.
//!
//! What this leaves out is named: a param or a selector value that only cases moving fewer than `MANY` new features have
//! is not walked by the gate, nor is any ring or chain but the cheapest. `full_matrices` walks every cell.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::spice::compile_keys::CompileKeys;
use crate::spice::library_devices::LibraryDevices;
use crate::spice::matrix::{CellBody, Matrix};
use crate::spice::twin_facts::TwinFacts;

/// What a case exercises, and a covering set keeps in at least one of its cases.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Feature {
    /// A param of a library device given a value other than the usual one of the matrix in that polarity; when no case gives
    /// another, given at all.
    Param(String),
    /// A value of a selector: a param the library declares of an integer, a truth or an enumerated type.
    Selected {
        /// The param.
        param: String,
        /// The value, as the twin writes it.
        value: String,
    },
    /// An analysis of a polarity.
    Analysis {
        /// The analysis, as the matrix names it.
        analysis: String,
        /// The model types of the deck.
        polarity: String,
    },
    /// A transmission line of one shape in one analysis: the shape selects the equations the line is solved by.
    Line {
        /// The quantities the line is given a value other than zero.
        shape: String,
        /// The analysis, as the matrix names it.
        analysis: String,
    },
    /// The temperature of the run.
    Temperature(String),
    /// A circuit of several transistors, one driving the next: a ring or a chain.
    Stages,
}

impl std::fmt::Display for Feature {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Feature::Param(name) => write!(formatter, "param {name}"),
            Feature::Selected { param, value } => write!(formatter, "selector {param} = {value}"),
            Feature::Analysis { analysis, polarity } => write!(formatter, "analysis {analysis} ({polarity})"),
            Feature::Line { shape, analysis } => write!(formatter, "a line of {shape} in {analysis}"),
            Feature::Temperature(temperature) => write!(formatter, "temperature {temperature}"),
            Feature::Stages => formatter.write_str("a circuit of several stages"),
        }
    }
}

/// The features of each case, by name.
pub type CaseFeatures = BTreeMap<String, BTreeSet<Feature>>;

/// A covering set while it is chosen.
struct Choice<'a> {
    features: &'a CaseFeatures,
    keys: &'a BTreeMap<String, String>,
    /// The features asked that no case kept has.
    left: BTreeSet<&'a Feature>,
    kept: BTreeSet<String>,
    /// The compiles of the cases kept.
    built: BTreeSet<String>,
    /// The features asked that a case kept has.
    asked: BTreeSet<Feature>,
}

impl<'a> Choice<'a> {
    /// The compile of `case`.
    fn key(&self, case: &String) -> String {
        self.keys.get(case).unwrap_or(case).clone()
    }

    /// The features of `held` still to be had.
    fn gain(&self, held: &BTreeSet<Feature>) -> usize {
        held.iter().filter(|feature| self.left.contains(*feature)).count()
    }

    /// Whether `held` has a temperature, the stages or a line's shape still to be had, which a set holds however few they are.
    fn holds_a_run(&self, held: &BTreeSet<Feature>) -> bool {
        held.iter().any(|feature| matches!(feature, Feature::Temperature(_) | Feature::Stages | Feature::Line { .. }) && self.left.contains(feature))
    }

    /// Keeps `case`.
    fn keep(&mut self, case: &String, held: &BTreeSet<Feature>) {
        for feature in held {
            if self.left.remove(feature) {
                self.asked.insert(feature.clone());
            }
        }
        self.built.insert(self.key(case));
        self.kept.insert(case.clone());
    }

    /// Keeps the case that has one of `wanted` and moves most features, unless a case kept has one already.
    fn keep_largest(&mut self, wanted: &BTreeSet<Feature>) {
        let has = |held: &BTreeSet<Feature>| held.iter().any(|feature| wanted.contains(feature));
        if self.kept.iter().any(|case| has(&self.features[case])) {
            return;
        }
        let features = self.features;
        // of equals, one whose design a case kept already builds, then the first by name
        let best = features.iter().rev().filter(|(_, held)| has(held)).max_by_key(|(case, held)| (self.gain(held), self.built.contains(&self.key(case))));
        if let Some((case, held)) = best {
            self.keep(case, held);
        }
    }

    /// Keeps the next case that holds a temperature or the stages, or moves many features; false when none does.
    fn keep_next(&mut self) -> bool {
        let features = self.features;
        let best = features.iter().rev().max_by_key(|(case, held)| (self.holds_a_run(held), self.gain(held), self.built.contains(&self.key(case))));
        let Some((case, held)) = best.filter(|(_, held)| self.holds_a_run(held) || self.gain(held) >= CoveringSet::MANY) else { return false };
        self.keep(case, held);
        true
    }
}

/// The covering set of one matrix.
#[derive(Debug)]
pub struct CoveringSet {
    /// The features of every case of the matrix.
    features: CaseFeatures,
    /// The features the set is held to: all of them but those a newer version of the model holds.
    asked: BTreeSet<Feature>,
    /// The cases kept, by name.
    kept: BTreeSet<String>,
    /// The compiles of the matrix.
    compiles: usize,
    /// The compiles of the cases kept.
    kept_compiles: usize,
}

impl CoveringSet {
    /// The new features a case moves from which the set keeps it for them alone.
    pub const MANY: usize = 5;

    /// The covering set of the matrix in `directory`, the cases `apart`, which tests of their own walk, left out; `newer`
    /// are the matrices of later versions of the same model, whose features this one does not repeat.
    pub fn of(directory: &Path, apart: &[&str], newer: &[&Path]) -> Result<CoveringSet, String> {
        let (features, keys) = Self::features_of(directory, apart)?;
        let mut held_newer = BTreeSet::new();
        for matrix in newer {
            held_newer.extend(Self::features_of(matrix, &[])?.0.into_values().flatten());
        }
        let mut features = features;
        if held_newer.contains(&Feature::Stages) {
            features.retain(|_, held| !held.contains(&Feature::Stages));
        }
        Ok(CoveringSet::choose(features, &keys, &held_newer))
    }

    /// The features of each case of the matrix in `directory` but those of `apart`, and the compile of each case.
    fn features_of(directory: &Path, apart: &[&str]) -> Result<(CaseFeatures, BTreeMap<String, String>), String> {
        let matrix = Matrix::read(directory).map_err(|refusal| refusal.to_string())?;
        let mut twins = Vec::new();
        for case in matrix.cases().into_iter().filter(|case| !apart.contains(case)) {
            twins.push(TwinFacts::read(directory, case)?);
        }
        let devices = LibraryDevices::of(&twins);
        // one circuit of several stages for a matrix, the cheapest: the others are no candidates of the set
        let cheapest = twins.iter().filter_map(|twin| Some((twin.staged_cost(&devices)?, twin.case()))).min_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(other.1))).map(|(_, case)| case.to_string());
        twins.retain(|twin| twin.staged_cost(&devices).is_none() || Some(twin.case()) == cheapest.as_deref());
        let usual = TwinFacts::usual_values(&twins, &devices);
        let mut features: CaseFeatures = twins.iter().map(|twin| (twin.case().to_string(), twin.features(&devices, &usual))).collect();
        Self::add_params_every_case_agrees_on(&twins, &devices, &mut features);
        for cell in matrix.cells() {
            let CellBody::Twin { case, .. } = &cell.body else { continue };
            let Some(twin) = twins.iter().find(|twin| twin.case() == case) else { continue };
            let shapes = twin.line_shapes(&devices).into_iter().map(|shape| Feature::Line { shape, analysis: cell.analysis.clone() });
            features.entry(case.clone()).or_default().extend(shapes);
            features.entry(case.clone()).or_default().insert(Feature::Analysis { analysis: cell.analysis.clone(), polarity: twin.polarity().to_string() });
        }
        let keys = CompileKeys::of(directory, &matrix, twins.iter().map(TwinFacts::case))?;
        Ok((features, keys.by_case().clone()))
    }

    /// The covering set of the cases `features`, whose compiles are told apart by `keys`. `held_newer` holds what the
    /// newer versions of the model have: none of it is asked, and a set with any keeps one case of each polarity.
    pub fn choose(features: CaseFeatures, keys: &BTreeMap<String, String>, held_newer: &BTreeSet<Feature>) -> CoveringSet {
        let key = |case: &'_ String| keys.get(case).unwrap_or(case).clone();
        let left: BTreeSet<&Feature> = features.values().flatten().filter(|feature| !held_newer.contains(*feature)).collect();
        let mut set = Choice { features: &features, keys, left, kept: BTreeSet::new(), built: BTreeSet::new(), asked: BTreeSet::new() };
        for wanted in Self::wanted_first(&features, !held_newer.is_empty()) {
            set.keep_largest(&wanted);
        }
        while set.keep_next() {}
        let Choice { kept, built, asked, .. } = set;
        let compiles = features.keys().map(key).collect::<BTreeSet<_>>().len();
        CoveringSet { features, asked, kept, compiles, kept_compiles: built.len() }
    }

    /// The analyses a set starts from, each as the features that stand for it: for the newest version each analysis of
    /// each polarity, for an older one the analyses of a polarity together.
    fn wanted_first(features: &CaseFeatures, older: bool) -> Vec<BTreeSet<Feature>> {
        let mut wanted: BTreeMap<(String, String), BTreeSet<Feature>> = BTreeMap::new();
        for feature in features.values().flatten() {
            if let Feature::Analysis { analysis, polarity } = feature {
                let analysis = if older { String::new() } else { analysis.clone() };
                wanted.entry((polarity.clone(), analysis)).or_default().insert(feature.clone());
            }
        }
        wanted.into_values().collect()
    }

    /// A param no case gives another value than the usual one is held by the cases that give it.
    fn add_params_every_case_agrees_on(twins: &[TwinFacts], devices: &LibraryDevices, features: &mut BTreeMap<String, BTreeSet<Feature>>) {
        let held: BTreeSet<Feature> = features.values().flatten().cloned().collect();
        for twin in twins {
            for param in twin.given(devices) {
                let feature = Feature::Param(param);
                if !held.contains(&feature) {
                    features.entry(twin.case().to_string()).or_default().insert(feature);
                }
            }
        }
    }

    /// The cases kept, by name.
    pub fn cases(&self) -> Vec<&str> {
        self.kept.iter().map(String::as_str).collect()
    }

    /// The number of features of the matrix.
    pub fn feature_count(&self) -> usize {
        self.asked.len()
    }

    /// The features the set is held to that none of the cases `walked` has, by name.
    pub fn missing<'a>(&self, walked: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let held: BTreeSet<&Feature> = walked.into_iter().filter_map(|case| self.features.get(case)).flatten().collect();
        let every: BTreeSet<&Feature> = self.asked.iter().collect();
        every.difference(&held).map(|feature| feature.to_string()).collect()
    }

    /// The cases of the matrix and its compiles, then those kept.
    pub fn sizes(&self) -> (usize, usize, usize, usize) {
        (self.features.len(), self.compiles, self.kept.len(), self.kept_compiles)
    }
}

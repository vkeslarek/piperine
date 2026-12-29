//! The covering set of a matrix: the cases the gate walks in the place of the whole matrix. It is computed from the files of
//! the matrix, never written by hand. A case is kept for the features it has (a [`Feature`]), the features of the matrix are
//! all of those of its cases, and the set holds every one of them: greedily, the compile that adds the most features first,
//! then, at no compile more, further cases of those compiles until each serves [`CoveringSet::CASES_PER_COMPILE`]. The same
//! files give the same set. A matrix of at most [`CoveringSet::WHOLE_UP_TO_COMPILES`] compiles is kept whole.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::spice::compile_keys::CompileKeys;
use crate::spice::library_devices::LibraryDevices;
use crate::spice::matrix::{CellBody, Matrix};
use crate::spice::run::Quantity;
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
    /// A selector value under an analysis: what a selector switches on, a node or a source of noise, each analysis solves
    /// in its own way.
    Solved {
        /// The analysis, as the matrix names it.
        analysis: String,
        /// The model types of the deck.
        polarity: String,
        /// The param.
        param: String,
        /// The value of a selector; empty for a param under `ac`.
        value: String,
    },
    /// An analysis of a polarity.
    Analysis {
        /// The analysis, as the matrix names it.
        analysis: String,
        /// The model types of the deck.
        polarity: String,
    },
    /// The temperature of the run.
    Temperature(String),
    /// How the circuit is built: a device's terminal list, a binned card, several devices.
    Structure(String),
    /// A variable a device reports and a cell compares.
    Reported(String),
    /// The sign of what a source of the deck is set to: a reverse or forward bias.
    Bias {
        /// The model types of the deck.
        polarity: String,
        /// The source.
        source: String,
        /// Whether the value is below zero.
        negative: bool,
    },
}

impl std::fmt::Display for Feature {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Feature::Param(name) => write!(formatter, "param {name}"),
            Feature::Selected { param, value } => write!(formatter, "selector {param} = {value}"),
            Feature::Solved { analysis, polarity, param, value } if value.is_empty() => write!(formatter, "param {param} under {analysis} ({polarity})"),
            Feature::Solved { analysis, polarity, param, value } => write!(formatter, "selector {param} = {value} under {analysis} ({polarity})"),
            Feature::Analysis { analysis, polarity } => write!(formatter, "analysis {analysis} ({polarity})"),
            Feature::Temperature(temperature) => write!(formatter, "temperature {temperature}"),
            Feature::Structure(structure) => write!(formatter, "structure {structure}"),
            Feature::Reported(variable) => write!(formatter, "reported {variable}"),
            Feature::Bias { polarity, source, negative } => write!(formatter, "bias of {source} {} zero ({polarity})", if *negative { "below" } else { "above" }),
        }
    }
}

/// The cases of one compile, each with its features.
#[derive(Debug)]
struct CompileGroup {
    cases: Vec<(String, BTreeSet<Feature>)>,
}

impl CompileGroup {
    /// The features of the cases of the group together.
    fn features(&self) -> BTreeSet<&Feature> {
        self.cases.iter().flat_map(|(_, features)| features).collect()
    }

    /// Takes cases until every feature of `needed` the group has is held, the one holding the most first; what each took.
    fn take(&self, needed: &BTreeSet<Feature>) -> Vec<usize> {
        let mut left: BTreeSet<&Feature> = self.features().into_iter().filter(|feature| needed.contains(*feature)).collect();
        let mut taken = Vec::new();
        while !left.is_empty() {
            let gain = |at: usize| self.cases[at].1.iter().filter(|feature| left.contains(*feature)).count();
            let Some(best) = (0..self.cases.len()).rev().max_by_key(|at| gain(*at)) else { break };
            for feature in &self.cases[best].1 {
                left.remove(feature);
            }
            taken.push(best);
        }
        taken
    }

    /// `taken` and, while they are fewer than `number`, the other cases with the most features, the first of equals first.
    fn filled(&self, mut taken: Vec<usize>, number: usize) -> Vec<usize> {
        let mut others: Vec<usize> = (0..self.cases.len()).filter(|at| !taken.contains(at)).collect();
        others.sort_by_key(|at| std::cmp::Reverse(self.cases[*at].1.len()));
        taken.extend(others.into_iter().take(number.saturating_sub(taken.len())));
        taken
    }
}

/// The covering set of one matrix.
#[derive(Debug)]
pub struct CoveringSet {
    /// The features of every case of the matrix.
    features: BTreeMap<String, BTreeSet<Feature>>,
    /// The cases kept, by name.
    kept: BTreeSet<String>,
    /// The compiles of the matrix.
    compiles: usize,
    /// The compiles of the cases kept.
    kept_compiles: usize,
}

impl CoveringSet {
    /// A matrix of at most this many compiles is walked whole: there is little to save and a set of it would drop most of
    /// its interactions.
    pub const WHOLE_UP_TO_COMPILES: usize = 24;
    /// The cases each compile of a set serves, when its compile has that many.
    pub const CASES_PER_COMPILE: usize = 3;

    /// The covering set of the matrix in `directory`, the cases `apart`, which tests of their own walk, left out.
    pub fn of(directory: &Path, apart: &[&str]) -> Result<CoveringSet, String> {
        let matrix = Matrix::read(directory).map_err(|refusal| refusal.to_string())?;
        let mut twins = Vec::new();
        for case in matrix.cases().into_iter().filter(|case| !apart.contains(case)) {
            twins.push(TwinFacts::read(directory, case)?);
        }
        let devices = LibraryDevices::of(&twins);
        let usual = TwinFacts::usual_values(&twins, &devices);
        let mut features: BTreeMap<String, BTreeSet<Feature>> = twins.iter().map(|twin| (twin.case().to_string(), twin.features(&devices, &usual))).collect();
        Self::add_params_every_case_agrees_on(&twins, &devices, &mut features);
        for cell in matrix.cells() {
            let CellBody::Twin { case, quantities, .. } = &cell.body else { continue };
            let Some(twin) = twins.iter().find(|twin| twin.case() == case) else { continue };
            let held = features.entry(case.clone()).or_default();
            held.insert(Feature::Analysis { analysis: cell.analysis.clone(), polarity: twin.polarity().to_string() });
            let solved: Vec<Feature> = held
                .iter()
                .filter_map(|feature| match feature {
                    Feature::Param(param) if cell.analysis == "ac" => Some(Feature::Solved { analysis: cell.analysis.clone(), polarity: twin.polarity().to_string(), param: param.clone(), value: String::new() }),
                    Feature::Selected { param, value } => {
                        // a value that is not the usual one, what a card switches on, is solved in each polarity
                        let polarity = if held.contains(&Feature::Param(param.clone())) && cell.analysis == "ac" { twin.polarity().to_string() } else { String::new() };
                        Some(Feature::Solved { analysis: cell.analysis.clone(), polarity, param: param.clone(), value: value.clone() })
                    }
                    _ => None,
                })
                .collect();
            held.extend(solved);
            for variable in Quantity::observed(quantities) {
                held.insert(Feature::Reported(variable.rsplit('.').next().unwrap_or(&variable).to_string()));
            }
        }
        let keys = CompileKeys::of(directory, &matrix, twins.iter().map(TwinFacts::case))?;
        Ok(CoveringSet::choose(features, keys.by_case()))
    }

    /// The covering set of the cases `features`, whose compiles are told apart by `keys`.
    pub fn choose(features: BTreeMap<String, BTreeSet<Feature>>, keys: &BTreeMap<String, String>) -> CoveringSet {
        let mut by_key: BTreeMap<&str, CompileGroup> = BTreeMap::new();
        for (case, held) in &features {
            let key = keys.get(case).map(String::as_str).unwrap_or(case);
            by_key.entry(key).or_insert_with(|| CompileGroup { cases: Vec::new() }).cases.push((case.clone(), held.clone()));
        }
        let mut groups: Vec<CompileGroup> = by_key.into_values().collect();
        // by the first name of each: the order does not follow the text of a key
        groups.sort_by(|one, other| one.cases[0].0.cmp(&other.cases[0].0));
        let compiles = groups.len();
        let mut kept = BTreeSet::new();
        let kept_compiles;
        if compiles <= Self::WHOLE_UP_TO_COMPILES {
            kept = features.keys().cloned().collect();
            kept_compiles = compiles;
        } else {
            let mut left: BTreeSet<Feature> = features.values().flatten().cloned().collect();
            let mut chosen: BTreeSet<usize> = BTreeSet::new();
            while !left.is_empty() {
                let gain = |at: usize| groups[at].features().into_iter().filter(|feature| left.contains(*feature)).count();
                // of equals, the one with the fewest cases, then the first by name
                let best = (0..groups.len()).filter(|at| !chosen.contains(at)).max_by_key(|at| (gain(*at), std::cmp::Reverse(groups[*at].cases.len()), std::cmp::Reverse(*at)));
                let Some(best) = best else { break };
                chosen.insert(best);
                let group = &groups[best];
                let taken = group.filled(group.take(&left), Self::CASES_PER_COMPILE);
                for at in taken {
                    let (case, held) = &group.cases[at];
                    kept.insert(case.clone());
                    for feature in held {
                        left.remove(feature);
                    }
                }
            }
            kept_compiles = chosen.len();
        }
        CoveringSet { features, kept, compiles, kept_compiles }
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
        self.features.values().flatten().collect::<BTreeSet<_>>().len()
    }

    /// The features of the matrix none of the cases `walked` has, by name.
    pub fn missing<'a>(&self, walked: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let held: BTreeSet<&Feature> = walked.into_iter().filter_map(|case| self.features.get(case)).flatten().collect();
        let every: BTreeSet<&Feature> = self.features.values().flatten().collect();
        every.difference(&held).map(|feature| feature.to_string()).collect()
    }

    /// The cases of the matrix and its compiles, then those kept.
    pub fn sizes(&self) -> (usize, usize, usize, usize) {
        (self.features.len(), self.compiles, self.kept.len(), self.kept_compiles)
    }
}

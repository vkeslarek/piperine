//! What tells the compiled text of one case of a matrix from that of another: the text its twin is compiled from, the values
//! of its sources left out, and the variables its cells observe, which the device library writes. Cases of one key are one
//! library of the compile cache, as far as the texts tell: they are walked one after another in one process.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::spice::matrix::{CellBody, Matrix};
use crate::spice::run::Quantity;
use crate::spice::shared_twin::SharedTwin;

/// The key of each case of a matrix.
#[derive(Clone, Debug, Default)]
pub struct CompileKeys {
    by_case: BTreeMap<String, String>,
}

impl CompileKeys {
    /// The keys of the cases `cases` of `matrix`, whose files are in `directory`. A case whose text is no twin's has its
    /// name for a key: its walk says why.
    pub fn of<'a>(directory: &Path, matrix: &Matrix, cases: impl IntoIterator<Item = &'a str>) -> Result<CompileKeys, String> {
        let mut observed: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        for cell in matrix.cells() {
            if let CellBody::Twin { case, quantities, .. } = &cell.body {
                observed.entry(case).or_default().extend(Quantity::observed(quantities));
            }
        }
        let by_case = cases.into_iter().map(|case| {
            let variables = observed.get(case).map(|variables| variables.iter().cloned().collect::<Vec<_>>().join(",")).unwrap_or_default();
            let text = SharedTwin::read(directory, case).map_or_else(|_| case.to_string(), |twin| twin.compiled_text());
            (case.to_string(), format!("{variables}\n{text}"))
        });
        Ok(CompileKeys { by_case: by_case.collect() })
    }

    /// The key of each case.
    pub fn by_case(&self) -> &BTreeMap<String, String> {
        &self.by_case
    }

    /// `cases` gathered by their keys, the groups with the most cases first and of equals the one that comes first in
    /// `cases`.
    pub fn groups(&self, cases: &[String]) -> Vec<Vec<String>> {
        let mut groups: Vec<(Option<&String>, Vec<String>)> = Vec::new();
        let mut places: BTreeMap<Option<&String>, usize> = BTreeMap::new();
        for case in cases {
            let key = self.by_case.get(case);
            let place = *places.entry(key).or_insert_with(|| {
                groups.push((key, Vec::new()));
                groups.len() - 1
            });
            groups[place].1.push(case.clone());
        }
        groups.sort_by_key(|(_, group)| std::cmp::Reverse(group.len()));
        groups.into_iter().map(|(_, group)| group).collect()
    }
}

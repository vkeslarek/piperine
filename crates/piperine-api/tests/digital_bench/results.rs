//! What a bench run left: the measurements of the cases that ran, and the reason of each case that did not.

use std::collections::BTreeMap;

use crate::measure::BenchMeasurement;

/// The measurements and the skips of one run of the bench.
#[derive(Clone, Debug, Default)]
pub struct BenchResults {
    measurements: BTreeMap<String, BenchMeasurement>,
    skips: BTreeMap<String, String>,
}

impl BenchResults {
    /// Records the measurement of a case that ran.
    pub fn measured(&mut self, measurement: BenchMeasurement) {
        self.measurements.insert(measurement.name.clone(), measurement);
    }

    /// Records a case that did not run, with the reason (`budget: estimated 900 s`).
    pub fn skipped(&mut self, name: &str, reason: String) {
        self.skips.insert(name.to_string(), reason);
    }

    /// The measurement of a case, if it ran.
    pub fn measurement(&self, name: &str) -> Option<&BenchMeasurement> {
        self.measurements.get(name)
    }

    /// Why the first of `names` that has no measurement has none: its skip reason, or that it was not selected.
    pub fn reason_missing(&self, names: &[&str]) -> String {
        let missing = names.iter().find(|name| !self.measurements.contains_key(**name));
        missing.map_or("every case ran".to_string(), |name| self.skips.get(*name).cloned().unwrap_or_else(|| format!("{name} not selected")))
    }

    /// The measurements in name order.
    pub fn all(&self) -> impl Iterator<Item = &BenchMeasurement> {
        self.measurements.values()
    }
}

//! The run before the feature: `baseline.tsv`, read so each case prints its factor against it.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// The baseline figures of one case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BaselineRow {
    /// Nanoseconds per cycle of the run before the feature.
    pub ns_per_cycle: f64,
    /// Nanoseconds per device call of that run.
    pub ns_per_call: f64,
}

/// The rows of `.specs/features/digital-performance/baseline.tsv` (case, ns/cycle, ns/call), tab separated, `#` comments.
#[derive(Clone, Debug, Default)]
pub struct BenchBaseline {
    rows: BTreeMap<String, BaselineRow>,
}

impl BenchBaseline {
    /// The file of record.
    pub fn path() -> PathBuf {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.specs/features/digital-performance/baseline.tsv"))
    }

    /// The baseline of the file of record; empty when there is none yet.
    pub fn read() -> BenchBaseline {
        BenchBaseline::parse(&std::fs::read_to_string(BenchBaseline::path()).unwrap_or_default())
    }

    /// The baseline a text holds: a row is a case, and two numbers; a line that is not is ignored.
    pub fn parse(text: &str) -> BenchBaseline {
        let rows = text.lines().filter(|line| !line.starts_with('#')).filter_map(BenchBaseline::row).collect();
        BenchBaseline { rows }
    }

    /// The row a line holds, `None` when its figures are not numbers (the header, a blank line).
    fn row(line: &str) -> Option<(String, BaselineRow)> {
        let mut fields = line.split('\t');
        let name = fields.next()?.trim();
        let ns_per_cycle = fields.next()?.trim().parse().ok()?;
        let ns_per_call = fields.next()?.trim().parse().ok()?;
        Some((name.to_string(), BaselineRow { ns_per_cycle, ns_per_call }))
    }

    /// The row of a case.
    pub fn row_of(&self, name: &str) -> Option<BaselineRow> {
        self.rows.get(name).copied()
    }

    /// The factor `baseline / now` text for a case, `n/a` when the baseline has no row.
    pub fn factor_text(&self, name: &str, ns_per_cycle: f64) -> String {
        self.row_of(name).map_or("n/a".to_string(), |row| format!("{:.2}", row.ns_per_cycle / ns_per_cycle))
    }

    /// The baseline ns/cycle text for a case, `n/a` when the baseline has no row.
    pub fn ns_per_cycle_text(&self, name: &str) -> String {
        self.row_of(name).map_or("n/a".to_string(), |row| format!("{:.0}", row.ns_per_cycle))
    }
}

#[cfg(test)]
mod tests {
    use super::BenchBaseline;

    #[test]
    fn a_case_without_a_baseline_row_has_no_factor() {
        let baseline = BenchBaseline::parse("# a comment\ncase\tns/cycle\tns/call\ncounter64\t10000\t900\n");
        assert_eq!(baseline.factor_text("counter64", 5_000.0), "2.00");
        assert_eq!(baseline.factor_text("fsm", 5_000.0), "n/a");
    }
}

//! The suite report: `suite-report.md` of the code-clarity feature holds the census and the run time
//! of the suite before and after, the same rows in both, and the difference per crate.

use std::collections::BTreeMap;

use piperine_repository_guards::{SourceTree, SuiteCensus};

/// One row of a report table: the crate, then its numbers.
struct ReportRow {
    numbers: Vec<i64>,
}

/// The tables of `suite-report.md`.
struct SuiteReport {
    text: String,
}

impl SuiteReport {
    /// Reads the report of the code-clarity feature.
    fn read() -> SuiteReport {
        let path = SourceTree::workspace_root().join(".specs/features/code-clarity/suite-report.md");
        SuiteReport { text: std::fs::read_to_string(path).expect("suite-report.md") }
    }

    /// The rows of the first table under a `## ` heading, by crate label.
    fn table(&self, heading: &str) -> BTreeMap<String, ReportRow> {
        let mut rows = BTreeMap::new();
        let mut inside = false;
        let mut seen_table = false;
        for line in self.text.lines() {
            if let Some(title) = line.strip_prefix("## ") {
                inside = title.trim() == heading;
                seen_table = false;
                continue;
            }
            if !inside {
                continue;
            }
            if !line.starts_with('|') {
                if seen_table {
                    break;
                }
                continue;
            }
            seen_table = true;
            let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
            let numbers: Vec<i64> = cells[1..].iter().filter_map(|cell| cell.replace(['*', '+', ' '], "").replace('\u{2212}', "-").parse().ok()).collect();
            if numbers.len() == cells.len() - 1 {
                rows.insert(Self::label(cells[0]), ReportRow { numbers });
            }
        }
        rows
    }

    /// The crate label of a first cell: without backticks and the `(root)` note, with the crate rename of the feature applied.
    fn label(cell: &str) -> String {
        let name = cell.replace('`', "").replace("(root)", "").replace('*', "").trim().to_string();
        match name.as_str() {
            "piperine-lang" => "piperine-language".to_string(),
            _ => name,
        }
    }
}

impl SuiteReport {
    /// Checks that each column of the `total` row of `table` is the sum of the same column of its crate rows.
    fn assert_total_is_the_sum(title: &str, table: &BTreeMap<String, ReportRow>) {
        let total = &table["total"];
        for column in 0..total.numbers.len() {
            let sum: i64 = table.iter().filter(|(name, _)| *name != "total").map(|(_, row)| row.numbers[column]).sum();
            assert_eq!(total.numbers[column], sum, "the {title} total of column {column} is the sum of its rows");
        }
    }
}

#[test]
fn the_suite_report_has_before_and_after() {
    let report = SuiteReport::read();
    let before = report.table("Before");
    let after = report.table("After");
    let difference = report.table("Difference");
    assert!(before.contains_key("total") && after.contains_key("total"), "both tables end in a total row");
    for (name, row) in &before {
        assert_eq!(row.numbers.len(), 6, "{name}: before holds targets, tests, unit tests, small targets, lines and run seconds");
        let Some(later) = after.get(name) else { panic!("`{name}` is a row of the before table and not of the after table") };
        assert_eq!(later.numbers.len(), 6, "{name}: the after row has the same columns");
        let delta = difference.get(name).unwrap_or_else(|| panic!("`{name}` has no row in the difference table"));
        let expected: Vec<i64> = [0usize, 1, 5].iter().map(|&column| later.numbers[column] - row.numbers[column]).collect();
        assert_eq!(delta.numbers, expected, "{name}: the difference is after minus before (targets, tests, run seconds)");
    }
    let census = SuiteCensus::take();
    for crate_census in census.crates() {
        let Some(row) = after.get(&crate_census.crate_name) else { panic!("`{}` has no row in the after table", crate_census.crate_name) };
        let counted = [crate_census.targets, crate_census.integration_tests, crate_census.unit_tests, crate_census.small_targets, crate_census.test_lines];
        let written: Vec<usize> = row.numbers[..5].iter().map(|&value| value as usize).collect();
        assert_eq!(written, counted, "{}: the after row is the census of the sources", crate_census.crate_name);
    }
    for (title, table) in [("before", &before), ("after", &after), ("difference", &difference)] {
        SuiteReport::assert_total_is_the_sum(title, table);
    }
}

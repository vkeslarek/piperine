//! What must be so once a case's run has ended: its checks ran and passed, those a module of `std` writes included, and its claims hold.

use std::collections::BTreeSet;

use piperine_api::Verdict;

use crate::run_claim::{RunClaim, RunObservation};

/// A `require` a module of `std` writes with a name of its own (`setup`, `hold`, `min_pulse`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryCheck {
    /// The item its passing proves, when the header says so.
    pub item: Option<String>,
    /// The name the module gives it.
    pub name: String,
}

impl LibraryCheck {
    /// The check written `setup`, or `22.5.5/2 setup` when it proves an item of `items`.
    fn parse(text: &str, items: &[String]) -> LibraryCheck {
        let named = items.iter().find_map(|item| text.strip_prefix(item.as_str())?.strip_prefix(' ').map(|name| (item.clone(), name.trim().to_string())));
        match named {
            Some((item, name)) => LibraryCheck { item: Some(item), name },
            None => LibraryCheck { item: None, name: text.to_string() },
        }
    }
}

/// What a header expects of a run that ends.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct RunExpectation {
    /// The names of the case's own `require` checks, each after its item.
    pub checks: Vec<String>,
    /// The checks the modules of `std` the case places write.
    pub library_checks: Vec<LibraryCheck>,
    /// The claims on its table and its records.
    pub claims: Vec<RunClaim>,
}

impl RunExpectation {
    /// The verdict of a run that did all of it.
    pub const HELD: &str = "every check ran and passed";

    /// The checks `checks:` and `std_checks:` list and the claims of the `row:` and `record:` entries, for a case of `items`.
    pub fn parse(checks: Vec<String>, library_checks: &[String], rows: &[&str], records: &[&str], items: &[String]) -> Result<RunExpectation, String> {
        let library_checks = library_checks.iter().map(|text| LibraryCheck::parse(text, items)).collect();
        let claims = rows.iter().map(|text| RunClaim::of_row(text)).chain(records.iter().map(|text| RunClaim::of_record(text))).collect::<Result<_, _>>()?;
        Ok(RunExpectation { checks, library_checks, claims })
    }

    /// The streams its claims name: a run delivers a trace only of a stream it is asked for, and refuses a name that is no stream of the design, so a claim
    /// that nothing was written is never of a stream that does not exist.
    pub fn streams(&self) -> Vec<String> {
        let named: BTreeSet<&str> = self.claims.iter().filter_map(RunClaim::stream).collect();
        named.into_iter().map(str::to_string).collect()
    }

    /// Whether it expects nothing.
    pub fn is_empty(&self) -> bool {
        self.checks.is_empty() && self.library_checks.is_empty() && self.claims.is_empty()
    }

    /// Whether each check and each claim is of one of `items`, each item has one, and no check said to be of `std` is written in `text`, the case itself;
    /// the fault otherwise.
    pub fn hold_items(&self, items: &[String], text: &str) -> Result<(), String> {
        let names = |check: &str, item: &str| check.strip_prefix(item).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '));
        if let Some(check) = self.checks.iter().find(|check| !items.iter().any(|item| names(check, item))) {
            return Err(format!("the check `{check}` is named after none of the items"));
        }
        if let Some(claim) = self.claims.iter().find(|claim| !items.contains(&claim.item)) {
            return Err(format!("the claim of `{}` is of none of the items", claim.item));
        }
        if let Some(check) = self.library_checks.iter().find(|check| text.contains(&format!("\"{}\"", check.name))) {
            return Err(format!("the check `{}` is written by the case and not by `std`: name it after an item", check.name));
        }
        let named = |item: &String| self.checks.iter().any(|check| names(check, item)) || self.library_checks.iter().any(|check| check.item.as_ref() == Some(item)) || self.claims.iter().any(|claim| claim.item == *item);
        match items.iter().find(|item| !named(item)) {
            Some(item) => Err(format!("the item `{item}` has no check")),
            None => Ok(()),
        }
    }

    /// [`RunExpectation::HELD`], or what did not hold in `run`: a check that never ran, one that did not pass, a `require` the header does not list, any
    /// other check that failed, a claim that is not so.
    pub fn judged(&self, run: &RunObservation) -> String {
        let mut faults = self.unheld(&run.verdict);
        faults.extend(self.claims.iter().filter_map(|claim| claim.fault(run)));
        if faults.is_empty() { RunExpectation::HELD.to_string() } else { faults.join("; ") }
    }

    /// The faults of the checks.
    fn unheld(&self, verdict: &Verdict) -> Vec<String> {
        let mut listed: Vec<&str> = self.checks.iter().map(String::as_str).collect();
        for check in &self.library_checks {
            // two items may be proved by one check
            if !listed.contains(&check.name.as_str()) {
                listed.push(&check.name);
            }
        }
        let ran: BTreeSet<&str> = verdict.requires().iter().map(|(name, _)| name.as_str()).collect();
        let mut faults: Vec<String> = listed.iter().filter(|check| !ran.contains(*check)).map(|check| format!("`{check}` did not run")).collect();
        faults.extend(verdict.requires().iter().filter(|(_, passed)| !passed).map(|(name, _)| format!("`{name}` did not pass")));
        faults.extend(ran.iter().filter(|name| !listed.contains(name)).map(|name| format!("`{name}` ran and is not in the header")));
        if faults.is_empty() && !verdict.passed() {
            faults.push(format!("another check failed: {:?} {:?}", verdict.failed(), verdict.fatal()));
        }
        faults
    }
}

#[cfg(test)]
mod tests {
    use piperine_api::{Record, RecordField, Table, TableRows};

    use super::*;

    /// Judges a run that wrote checks and has an empty table.
    struct CheckedRun;

    impl CheckedRun {
        /// The run that wrote a `require` of each name, with whether it passed.
        fn observed(checks: &[(&str, bool)]) -> RunObservation {
            let record = |(name, passed): &(&str, bool)| Record {
                time: Some(0.0),
                point: None,
                microstep: 0,
                instance: "Top".to_string(),
                stream: "checks".to_string(),
                fields: vec![
                    ("kind".to_string(), RecordField::Text("require".to_string())),
                    ("name".to_string(), RecordField::Text(name.to_string())),
                    ("pass".to_string(), RecordField::Bool(*passed)),
                ],
                iteration: None,
                analysis: None,
            };
            let records: Vec<Record> = checks.iter().map(record).collect();
            RunObservation { table: Table { columns: Vec::new(), rows: TableRows::default() }, verdict: Verdict::judge(&records), records }
        }

        /// What a case of the item `1.1`, which lists `setup` of `std` beside its own check, says of the run that wrote `checks`.
        fn judged(checks: &[(&str, bool)]) -> String {
            let items = ["1.1".to_string()];
            let expected = RunExpectation::parse(vec!["1.1".to_string()], &["setup".to_string()], &[], &["1.1: trace count 0"], &items).expect("an expectation");
            expected.hold_items(&items, "module Top() {}").expect("no fault");
            expected.judged(&CheckedRun::observed(checks))
        }
    }

    #[test]
    fn a_listed_check_of_the_library_is_held_like_one_of_the_case() {
        assert_eq!(CheckedRun::judged(&[("1.1", true), ("setup", true)]), RunExpectation::HELD);
        assert_eq!(CheckedRun::judged(&[("1.1", true)]), "`setup` did not run");
        assert_eq!(CheckedRun::judged(&[("1.1", true), ("setup", false)]), "`setup` did not pass");
    }

    #[test]
    fn a_check_of_the_library_the_header_does_not_list_breaks_the_case() {
        assert_eq!(CheckedRun::judged(&[("1.1", true), ("setup", true), ("hold", true)]), "`hold` ran and is not in the header");
    }

    #[test]
    fn a_run_is_asked_for_each_stream_its_claims_name_once() {
        let items = ["1.1".to_string()];
        let expected = RunExpectation::parse(Vec::new(), &[], &["1.1: value at Top.a is 5"], &["1.1: trace count 2", "1.1: trace[0].on is true", "1.1: held count 0"], &items).expect("an expectation");
        assert_eq!(expected.streams(), ["held", "trace"]);
    }

    #[test]
    fn a_claim_that_is_not_so_is_reported_after_the_checks() {
        let items = ["1.1".to_string()];
        let expected = RunExpectation::parse(Vec::new(), &[], &[], &["1.1: checks count 2"], &items).expect("an expectation");
        assert_eq!(expected.judged(&CheckedRun::observed(&[("2.2", true)])), "`2.2` ran and is not in the header; 1.1: the run wrote 1 records of `checks`, not 2");
    }
}

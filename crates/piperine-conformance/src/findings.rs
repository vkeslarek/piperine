//! The findings of the feature `conformance`: `SortedFindings` reads `findings/sorted.md`, where each entry of the fix queue has one row, and names every
//! row that says too little: no rule, no program or behaviour, no crate, a repair with no commit, an open defect with no owner, a form with no row in `GAPS.md`.

use std::collections::BTreeSet;

use crate::inventory::SpecInventory;
use crate::ledger::ProofSources;

/// What the last cells of a table of findings must say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FindingState {
    /// Closed by a repair: a commit.
    Closed,
    /// Still open in the tree the file was written on: an owner, or a repair that waits for its merge.
    Open,
    /// A form of a later feature: its row in `GAPS.md` and that row's owner.
    Later,
}

/// One table of findings.
struct FindingTable {
    /// The number its section title starts with.
    section: &'static str,
    /// How many cells each row has.
    cells: usize,
    /// What its rows must say of their state.
    state: FindingState,
}

impl FindingTable {
    /// The tables of findings, in the order of the file.
    const ALL: [FindingTable; 4] = [
        FindingTable { section: "1", cells: 6, state: FindingState::Closed },
        FindingTable { section: "2", cells: 6, state: FindingState::Closed },
        FindingTable { section: "3", cells: 6, state: FindingState::Open },
        FindingTable { section: "4", cells: 4, state: FindingState::Later },
    ];
}

/// The text of `findings/sorted.md`.
#[derive(Clone, Debug)]
pub struct SortedFindings {
    text: String,
}

impl SortedFindings {
    /// How the state of an open defect starts: what is known of its repair, or who has it.
    const OPEN_STATES: [&'static str; 5] = ["repaired, ", "written, ", "under way, ", "given to ", "the coordinator"];

    /// The findings written `text`.
    pub fn of_text(text: &str) -> SortedFindings {
        SortedFindings { text: text.to_string() }
    }

    /// The findings of the workspace.
    pub fn of_workspace() -> SortedFindings {
        let path = SpecInventory::workspace_root().join(".specs/features/conformance/findings/sorted.md");
        SortedFindings { text: std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())) }
    }

    /// Every fault of the file: a row that says too little, and a number of the queue with no entry.
    pub fn faults(&self, sources: &dyn ProofSources) -> Vec<String> {
        let mut faults = Vec::new();
        for table in &FindingTable::ALL {
            let rows = self.rows(table.section);
            if rows.is_empty() && table.state != FindingState::Open {
                faults.push(format!("section {} has no row", table.section));
            }
            faults.extend(rows.iter().filter_map(|row| SortedFindings::row_fault(table, row, sources).map(|fault| format!("section {}, finding {}: {fault}", table.section, row[0]))));
        }
        let numbers = self.numbers();
        let last = numbers.last().copied().unwrap_or(0);
        faults.extend((1..=last).filter(|number| !numbers.contains(number)).map(|number| format!("finding {number} has no entry")));
        faults
    }

    /// The fault of one row of `table`.
    fn row_fault(table: &FindingTable, row: &[String], sources: &dyn ProofSources) -> Option<String> {
        if row.len() != table.cells {
            return Some(format!("{} cells where a row has {}", row.len(), table.cells));
        }
        if let Some(empty) = row.iter().position(String::is_empty) {
            return Some(format!("cell {} is empty", empty + 1));
        }
        let state = &row[table.cells - 1];
        match table.state {
            FindingState::Closed => (!SortedFindings::names_a_commit(state)).then(|| format!("`{state}` names no commit")),
            FindingState::Open => (!SortedFindings::OPEN_STATES.iter().any(|start| state.starts_with(start))).then(|| format!("`{state}` names no owner")),
            FindingState::Later => {
                let owner = state.trim_matches('`').to_string();
                let owners = sources.gap_owners(&row[2]).unwrap_or_default();
                (!owners.contains(&owner)).then(|| format!("the entry `{}` of GAPS.md does not name `{owner}` as its owner", row[2]))
            }
        }
    }

    /// Whether `text` holds the short hash of a commit.
    fn names_a_commit(text: &str) -> bool {
        text.split(|letter: char| !letter.is_ascii_alphanumeric()).any(|word| word.len() >= 7 && word.chars().all(|letter| letter.is_ascii_hexdigit()) && word.chars().any(|letter| letter.is_ascii_digit()))
    }

    /// The rows of the tables of the section `section`, without their heads, each as its trimmed cells.
    fn rows(&self, section: &str) -> Vec<Vec<String>> {
        let title = format!("## {section}. ");
        let lines = self.text.lines().skip_while(|line| !line.starts_with(&title)).skip(1).take_while(|line| !line.starts_with("## "));
        // an escaped bar belongs to its cell
        let cells = |line: &str| line.replace("\\|", "\u{1}").trim().trim_matches('|').split('|').map(|cell| cell.replace('\u{1}', "|").trim().to_string()).collect::<Vec<_>>();
        let mut rows = Vec::new();
        for line in lines.filter(|line| line.starts_with('|')) {
            if line.starts_with("| ---") {
                // the line before the rule is the head
                rows.pop();
                continue;
            }
            rows.push(cells(line));
        }
        rows
    }

    /// The numbers of the queue the file has an entry for: the first cell of a row of findings, and the withdrawn ones (`queue 31, …`).
    fn numbers(&self) -> BTreeSet<usize> {
        let mut numbers = BTreeSet::new();
        // `structure 8.5.13` is an item of a lane and no number of the queue
        for row in FindingTable::ALL.iter().flat_map(|table| self.rows(table.section)).filter(|row| row[0].starts_with(|letter: char| letter.is_ascii_digit())) {
            // `3, 23, 23b`; `10.2 to 10.6`: the number of an entry is what stands before its letter or its part
            numbers.extend(row[0].split([',', ' ']).filter_map(SortedFindings::leading_number));
        }
        let withdrawn = self.rows("6").into_iter().filter_map(|row| SortedFindings::leading_number(row[0].strip_prefix("queue ")?));
        numbers.extend(withdrawn);
        numbers
    }

    /// The number `text` starts with.
    fn leading_number(text: &str) -> Option<usize> {
        let end = text.find(|letter: char| !letter.is_ascii_digit()).unwrap_or(text.len());
        text[..end].parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use crate::ledger::{CitedCase, GapEntries};

    use super::*;

    /// A file of findings with one row in each table.
    const PLANTED: &str = "# Findings\n\n## 1. Silent wrong values\n\n| # | Rule | What was wrong | Seen at | Crate | Repaired by |\n| --- | --- | --- | --- | --- | --- |\n\
        | 1 | §3 | `a \\| b` gave 1 for 2 | x.msl | language | db29b3246, join |\n\n## 2. Loud\n\n| # | Rule | What was wrong | Seen at | Crate | Repaired by |\n| --- | --- | --- | --- | --- | --- |\n\
        | 2.1, 3b | §4 | refused | y.msl | plan | 2c8da83fc |\n\n## 3. Open\n\n| # | Rule | What is wrong | Crate | Task | Owner and state |\n| --- | --- | --- | --- | --- | --- |\n\
        | 5 | §5 | gives 2 for 3 | solver | T62 | given to `lane` |\n\n## 4. Later\n\n| # | Form | `GAPS.md` | Owner |\n| --- | --- | --- | --- |\n| 6 | gradients | H8 | `gradients` |\n\n\
        ## 6. Wrong cases\n\n| What | Why it was wrong | Repaired by |\n| --- | --- | --- |\n| queue 4, a case | misread | withdrawn |\n";

    /// The entries of a `GAPS.md` with one row.
    struct OneGap(GapEntries);

    impl OneGap {
        /// The row H8, owned by `gradients`.
        fn new() -> OneGap {
            OneGap(GapEntries::of_text("| H8 | gradients; owner `gradients` |\n"))
        }
    }

    impl ProofSources for OneGap {
        fn holds_test(&self, _: &str, _: &str, _: &str) -> bool {
            false
        }

        fn case(&self, _: &str) -> Option<CitedCase> {
            None
        }

        fn holds_row(&self, _: &str, _: &str) -> bool {
            false
        }

        fn gap_owners(&self, id: &str) -> Option<Vec<String>> {
            self.0.owners(id)
        }
    }

    #[test]
    fn a_finding_that_says_too_little_is_named() {
        let faults = |replaced: &str, written: &str| SortedFindings::of_text(&PLANTED.replacen(replaced, written, 1)).faults(&OneGap::new());
        assert_eq!(faults("", ""), Vec::<String>::new());
        assert_eq!(faults("| §3 |", "| |"), ["section 1, finding 1: cell 2 is empty"]);
        assert_eq!(faults("db29b3246, join", "the lane"), ["section 1, finding 1: `the lane` names no commit"]);
        assert_eq!(faults("given to `lane`", "open"), ["section 3, finding 5: `open` names no owner"]);
        assert_eq!(faults("| H8 | `gradients` |", "| H9 | `gradients` |"), ["section 4, finding 6: the entry `H9` of GAPS.md does not name `gradients` as its owner"]);
        assert_eq!(faults("queue 4, a case", "a case"), ["finding 4 has no entry"]);
        assert_eq!(faults(" | plan | 2c8da83fc |", " | 2c8da83fc |"), ["section 2, finding 2.1, 3b: 5 cells where a row has 6"]);
    }
}

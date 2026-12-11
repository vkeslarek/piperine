//! Scope: the ledger of the text decisions of spec-closure (`tests/support/text_decisions.tsv`). Each row names a decision, the
//! page of `docs/spec/`, the heading it sits under and the sentence that states it; the guard finds the sentence under the heading and
//! no sentence the row lists as contradicting it anywhere in the page. A row with a sixth cell, a task id, is **held**: the spec is never
//! ahead of the code, so its sentence must not stand yet, and the task that lands it deletes the cell.

use std::path::Path;

use piperine_language_fixtures::spec_tables::SpecTables;

/// One row of the ledger.
struct TextDecision {
    decision: String,
    file: String,
    heading: String,
    sentence: String,
    forbidden: Vec<String>,
    /// The task whose landing the sentence waits for, when the row is held.
    held_until: Option<String>,
}

impl TextDecision {
    /// The decisions the ledger must name, read from `tests/support/text_decisions_required.txt`.
    fn required() -> Vec<String> {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/text_decisions_required.txt")).expect("the list is readable");
        text.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).map(|line| line.trim().to_string()).collect()
    }

    /// The rows of a text of five or six tab-separated cells per line (the fifth may be empty); a malformed line fails loud.
    fn rows_of(text: &str) -> Vec<TextDecision> {
        text.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).map(Self::parse).collect()
    }

    /// One line: decision, file, heading, sentence, forbidden sentences separated by `;;`, and the task that lands a held row.
    fn parse(line: &str) -> TextDecision {
        let cells: Vec<&str> = line.split('\t').collect();
        assert!((5..=6).contains(&cells.len()), "a row has five cells (decision, file, heading, sentence, forbidden) and may add the task it is held until: {line}");
        assert!(cells[..4].iter().all(|cell| !cell.trim().is_empty()), "a row has an empty decision, file, heading or sentence: {line}");
        let forbidden = cells[4].split(";;").map(str::trim).filter(|sentence| !sentence.is_empty()).map(str::to_string).collect();
        let held_until = cells.get(5).map(|cell| cell.trim().to_string()).filter(|cell| !cell.is_empty());
        TextDecision { decision: cells[0].into(), file: cells[1].into(), heading: cells[2].into(), sentence: cells[3].into(), forbidden, held_until }
    }

    /// `text` with every run of whitespace as one space.
    fn flat(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// What is wrong with this row against the text of its page, or nothing. `tasks` is the text of the task list.
    fn fault_in(&self, page: &str, tasks: &str) -> Option<String> {
        if let Some(task) = &self.held_until {
            return self.held_fault_in(page, tasks, task);
        }
        if !page.lines().any(|line| line.starts_with(&self.heading)) {
            return Some(format!("{}: {} has no heading `{}`", self.decision, self.file, self.heading));
        }
        let section = Self::flat(&SpecTables::section(page, &self.heading));
        if !section.contains(&Self::flat(&self.sentence)) {
            return Some(format!("{}: {} under `{}` does not hold: {}", self.decision, self.file, self.heading, self.sentence));
        }
        let whole = Self::flat(page);
        self.forbidden.iter().find(|sentence| whole.contains(&Self::flat(sentence))).map(|sentence| format!("{}: {} still holds the contradicting sentence: {sentence}", self.decision, self.file))
    }

    /// The text of the task `task` (its heading line down to the next task), or nothing when the list has no such task.
    fn task_text(tasks: &str, task: &str) -> Option<String> {
        let heading = format!("#### {task}:");
        let mut lines = tasks.lines().skip_while(|line| !line.starts_with(&heading));
        lines.next()?;
        Some(lines.take_while(|line| !line.starts_with("#### T")).collect::<Vec<_>>().join("\n"))
    }

    /// What is wrong with a held row: the task `task` does not exist, or its What does not say "held back from phase 0" (it is not the
    /// task that lands the text), or the sentence stands before the task that changes the code.
    fn held_fault_in(&self, page: &str, tasks: &str, task: &str) -> Option<String> {
        let Some(text) = Self::task_text(tasks, task) else {
            return Some(format!("{}: the held row names no task `{task}`", self.decision));
        };
        let what = text.lines().find(|line| line.starts_with("**What**:")).unwrap_or_default();
        if !what.contains("held back from phase 0") {
            return Some(format!("{}: the What of {task} does not say it lands the text, held back from phase 0", self.decision));
        }
        Self::flat(page).contains(&Self::flat(&self.sentence)).then(|| format!("{}: {} states `{}` before {task} changes the code", self.decision, self.file, self.sentence))
    }

    /// The required decisions that no row names.
    fn undecided(rows: &[TextDecision]) -> Vec<String> {
        Self::required().into_iter().filter(|required| !rows.iter().any(|row| row.decision == *required)).collect()
    }

    /// The faults of every row against the pages of `docs/spec/`.
    fn faults(rows: &[TextDecision]) -> Vec<String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec");
        let tasks = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.specs/features/spec-closure/tasks.md")).expect("the task list is readable");
        rows.iter()
            .filter_map(|row| match std::fs::read_to_string(root.join(&row.file)) {
                Ok(page) => row.fault_in(&page, &tasks),
                Err(error) => Some(format!("{}: {}: {error}", row.decision, row.file)),
            })
            .collect()
    }
}

#[test]
fn text01_ac1_feature_merges_docs_spec_state_text_decisions() {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/text_decisions.tsv")).expect("the ledger is readable");
    let rows = TextDecision::rows_of(&text);
    assert_eq!(TextDecision::undecided(&rows), Vec::<String>::new(), "every required text decision has a row");
    assert_eq!(TextDecision::faults(&rows), Vec::<String>::new(), "every sentence is under its anchor and no contradicting sentence stands");
}

#[test]
fn a_row_finds_its_sentence_and_refuses_a_contradiction() {
    let page = "# Title\n\n## 1. Rules\n\nThe cat sits\non the mat.\n\n## 2. Other\n\nA dog barks.\n";
    let tasks = "#### T1: Lands it\n\n**What**: Does it. Lands the text of the rule, held back from phase 0.\n\n#### T2: Does not\n\n**What**: Does something else.\n\n#### T3: Last\n\n**What**: Nothing held back here.\n";
    let row = |heading: &str, sentence: &str, forbidden: &str| TextDecision::parse(&format!("X-1\tp.md\t{heading}\t{sentence}\t{forbidden}"));
    assert_eq!(row("## 1. Rules", "The cat sits on the mat.", "").fault_in(page, tasks), None);
    assert!(row("## 1. Rules", "A dog barks.", "").fault_in(page, tasks).is_some_and(|fault| fault.contains("does not hold")), "a sentence under another heading is not found");
    assert!(row("## 3. Missing", "A dog barks.", "").fault_in(page, tasks).is_some_and(|fault| fault.contains("no heading")));
    assert!(row("## 1. Rules", "The cat sits on the mat.", "A dog barks.").fault_in(page, tasks).is_some_and(|fault| fault.contains("contradicting")));
    let held = |sentence: &str, task: &str| TextDecision::parse(&format!("X-1\tp.md\t## 1. Rules\t{sentence}\t\t{task}"));
    assert!(held("The cat sits on the mat.", "T1").fault_in(page, tasks).is_some_and(|fault| fault.contains("before T1")), "a held sentence that stands is ahead of its code");
    assert_eq!(held("A bird sings.", "T1").fault_in(page, tasks), None);
    assert!(held("A bird sings.", "T99999").fault_in(page, tasks).is_some_and(|fault| fault.contains("names no task")));
    assert!(held("A bird sings.", "T2").fault_in(page, tasks).is_some_and(|fault| fault.contains("does not say it lands the text")), "a task that does not land the text is not a receiver");
    assert!(held("A bird sings.", "T3").fault_in(page, tasks).is_some_and(|fault| fault.contains("does not say")), "the phrase must be the one of the What, not a near one");
    assert_eq!(TextDecision::undecided(&[]).len(), TextDecision::required().len());
}

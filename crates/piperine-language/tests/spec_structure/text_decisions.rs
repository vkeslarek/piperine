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

    /// Whether the text of a task holds a ticked box and no open one: the task is done, and what it lands is no longer held.
    fn task_is_complete(task_text: &str) -> bool {
        let boxes = |mark: &str| task_text.lines().filter(|line| line.trim_start().starts_with(mark)).count();
        boxes("- [x]") > 0 && boxes("- [ ]") == 0
    }

    /// What is wrong with a held row: the task `task` does not exist, or its What is not the one of the task that lands this row's text
    /// (see `receiver_fault`), or the sentence stands before the task that changes the code.
    fn held_fault_in(&self, page: &str, tasks: &str, task: &str) -> Option<String> {
        let Some(text) = Self::task_text(tasks, task) else {
            return Some(format!("{}: the held row names no task `{task}`", self.decision));
        };
        let what = text.lines().find(|line| line.starts_with("**What**:")).unwrap_or_default();
        if let Some(fault) = self.receiver_fault(what) {
            return Some(format!("{}: the What of {task} {fault}", self.decision));
        }
        if Self::task_is_complete(&text) {
            return Some(format!("{}: the task {task} is ticked, so its held row must be released: the spec states what the code now does", self.decision));
        }
        Self::flat(page).contains(&Self::flat(&self.sentence)).then(|| format!("{}: {} states `{}` before {task} changes the code", self.decision, self.file, self.sentence))
    }

    /// Why the What `what` is not the one of the task that lands this row's text, or nothing. The receiver says it `Lands` the text,
    /// held back from phase 0, does not open by saying it lands none of it ("None of"), and names the row's evidence: an error code of
    /// the sentence, or both the draft of the row's page (`amendment/<page>`) and the section label of the row's heading (`14.2`,
    /// `H.2`, `C.1.2`). The label tells two receivers of one draft apart. A task that only says the phrase, or lands another row, is
    /// no receiver.
    fn receiver_fault(&self, what: &str) -> Option<&'static str> {
        let body = what.trim_start_matches("**What**:").trim_start();
        if body.starts_with("None of") {
            return Some("says it lands none of the text");
        }
        if !what.contains("Lands") || !what.contains("held back from phase 0") {
            return Some("does not say it lands the text, held back from phase 0");
        }
        let names_code = self.codes().iter().any(|code| what.contains(code.as_str()));
        if names_code {
            return None;
        }
        if !what.contains(&format!("amendment/{}", self.file)) {
            return Some("names neither a code of the row's sentence nor its draft");
        }
        (!self.heading_label().is_some_and(|label| Self::names_label(what, &label))).then_some("names its draft but not the section label of the row's heading")
    }

    /// The section label of the row's heading: the first word after the `#`s, without its closing dot (`### 14.2 `ddx`` is `14.2`,
    /// `## 21. Metadata` is `21`, `## H.2 Float types` is `H.2`), or nothing when the heading opens with no label.
    fn heading_label(&self) -> Option<String> {
        let word = self.heading.trim_start_matches('#').split_whitespace().next()?;
        let label = word.trim_end_matches('.');
        label.chars().next().is_some_and(|first| first.is_ascii_digit() || first.is_ascii_uppercase()).then(|| label.to_string())
    }

    /// Whether `what` names the section `label` as a whole token: the character before it is neither a letter, a digit nor a dot, and the
    /// character after is not a letter or a digit, so a subsection counts (`14.2` is found in `§14.2.3`) but `14.2` is not found in `14.25` or `E0314.2`, and `21` not in `E0321`.
    fn names_label(what: &str, label: &str) -> bool {
        what.match_indices(label).any(|(start, _)| {
            let before = what[..start].chars().next_back();
            let after = what[start + label.len()..].chars().next();
            let before_ok = before.is_none_or(|character| !character.is_alphanumeric() && character != '.');
            let after_ok = after.is_none_or(|character| !character.is_alphanumeric());
            before_ok && after_ok
        })
    }

    /// The error and warning codes (`Ennnn`, `Wnnnn`) the row's sentence names.
    fn codes(&self) -> Vec<String> {
        let characters: Vec<char> = self.sentence.chars().collect();
        characters
            .windows(5)
            .filter(|window| matches!(window[0], 'E' | 'W') && window[1..].iter().all(char::is_ascii_digit))
            .map(|window| window.iter().collect())
            .collect()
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
    let tasks = concat!(
        "#### T1: Lands it\n\n**What**: Does it. Lands the text of §1 (draft `amendment/p.md`), held back from phase 0.\n\n",
        "#### T2: Does not\n\n**What**: Does something else.\n\n",
        "#### T3: Near\n\n**What**: Nothing held back here.\n\n",
        "#### T4: Another row\n\n**What**: Lands the text of `E0999` (draft `amendment/q.md`), held back from phase 0.\n\n",
        "#### T5: None\n\n**What**: None of the page lands here: it lands with T1 (draft `amendment/p.md`), held back from phase 0. Lands nothing.\n\n",
        "#### T6: By code\n\n**What**: Raises it. Lands the row `E0123`, held back from phase 0.\n\n",
        "#### T7: Same draft, other section\n\n**What**: Lands the text of §2 and of §11.5 (draft `amendment/p.md`), held back from phase 0.\n",
    );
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
    assert!(held("A bird sings.", "T4").fault_in(page, tasks).is_some_and(|fault| fault.contains("names neither")), "a task that lands another row is not this row's receiver");
    assert!(held("A bird sings.", "T5").fault_in(page, tasks).is_some_and(|fault| fault.contains("lands none")), "a task that says it lands none of the text is no receiver");
    assert!(held("A bird sings.", "T6").fault_in(page, tasks).is_some_and(|fault| fault.contains("names neither")), "a code the sentence does not name is no evidence");
    assert!(held("A bird sings.", "T7").fault_in(page, tasks).is_some_and(|fault| fault.contains("not the section label")), "a task that lands another section of the same draft is no receiver");
    assert_eq!(held("The row `E0123` bites.", "T6").fault_in(page, tasks), None, "the code of the sentence is the evidence");
    let ticked = concat!("#### T8: Done\n\n**What**: Lands the text of §1 (draft `amendment/p.md`), held back from phase 0.\n\n**Done when**:\n\n- [x] C1: a test passes\n\n");
    assert!(held("A bird sings.", "T8").fault_in(page, ticked).is_some_and(|fault| fault.contains("is ticked")), "a held row whose receiving task is ticked is a fault");
    assert_eq!(TextDecision::undecided(&[]).len(), TextDecision::required().len());
}

#[test]
fn eval09_ac2_name_three_exposures_remain_powi_cached_device() {
    // EVAL-09 AC 2 (P3.10): Appendix C.2.4 names the three exposures that remain between elaboration and a run, and only them: `powi`,
    // a cached device library under another `libm`, and a literal argument the compiler folds; it says `f64` goes through the
    // `float_row` path the other formats take
    let page = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/appendix_c_implementation.md")).expect("Appendix C is readable");
    let section = TextDecision::flat(&SpecTables::section(&page, "### C.2.4 Where elaboration and a run may differ in the last bit"));
    assert!(section.contains("`f64` goes through the `float_row` path of the other float formats"), "{section}");
    assert!(section.contains("Three exposures remain, named here:"), "{section}");
    let exposures: Vec<&str> = ["1. **`powi`**", "2. **A cached device library reused under another `libm`**", "3. **The compiler folding a literal argument**"].into();
    for exposure in &exposures {
        assert!(section.contains(exposure), "C.2.4 names {exposure}: {section}");
    }
    assert!(!section.contains("4. **"), "C.2.4 names three exposures, no fourth: {section}");
}

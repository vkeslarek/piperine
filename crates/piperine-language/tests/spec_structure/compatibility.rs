//! Scope: the compatibility ledger of spec-closure (`tests/support/compat_ledger.tsv`). It holds one row per row of the four tables
//! of spec.md's "Changes to programs accepted today" and one per program of "Not a change": the row's text, the phase that
//! changes it and the test that pins it (empty until that phase). A filled row names a test that exists in the tree.

use std::path::{Path, PathBuf};

use piperine_language_fixtures::spec_tables::SpecTables;

/// One row of the ledger.
struct CompatibilityRow {
    kind: String,
    phase: String,
    test: String,
    text: String,
}

/// The ledger, read from its file or from a given text.
struct CompatibilityLedger {
    rows: Vec<CompatibilityRow>,
}

impl CompatibilityLedger {
    /// The four tables of the specification, in the order the ledger names them.
    const TABLE_KINDS: [(&'static str, &'static str); 4] = [
        ("removed", "### Removed from the language"),
        ("refused-after", "### Accepted today, refused after"),
        ("behaves-otherwise", "### Runs today, behaves otherwise after"),
        ("legal-after", "### Refused today, legal after"),
    ];

    /// The repository root, two levels above this crate.
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The ledger of the repository.
    fn read() -> Self {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/compat_ledger.tsv")).expect("the ledger is readable");
        Self::of(&text)
    }

    /// The ledger of a text of four tab-separated cells per line; a malformed line fails loud.
    fn of(text: &str) -> Self {
        let rows = text.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).map(Self::parse).collect();
        Self { rows }
    }

    /// One line: kind, phase, test (may be empty), text.
    fn parse(line: &str) -> CompatibilityRow {
        let cells: Vec<&str> = line.split('\t').collect();
        assert_eq!(cells.len(), 4, "a ledger row has four cells (kind, phase, test, text): {line}");
        assert!(!cells[0].trim().is_empty() && !cells[1].trim().is_empty() && !cells[3].trim().is_empty(), "a ledger row has an empty kind, phase or text: {line}");
        CompatibilityRow { kind: cells[0].into(), phase: cells[1].into(), test: cells[2].trim().into(), text: cells[3].into() }
    }

    /// The text of the specification of this feature.
    fn specification() -> String {
        let path = Self::root().join(".specs/features/spec-closure/spec.md");
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// The first cell of every row of a table of the section, whitespace flattened.
    fn table_texts(specification: &str, heading: &str) -> Vec<String> {
        let section = SpecTables::section(specification, heading);
        SpecTables::table_rows(&section).into_iter().map(|row| Self::flat(&row[0])).collect()
    }

    /// `text` with every run of whitespace as one space.
    fn flat(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The sentences of the "Not a change" section, each ending with its full stop.
    fn not_a_change_sentences(specification: &str) -> Vec<String> {
        let section = Self::flat(&SpecTables::section(specification, "### Not a change"));
        let body = section.split_once("### Not a change").map_or(section.clone(), |(_, rest)| rest.trim().trim_end_matches("---").trim().to_string());
        body.split_inclusive(". ").map(|sentence| sentence.trim().to_string()).filter(|sentence| !sentence.is_empty()).collect()
    }

    /// The texts of the rows of one kind.
    fn texts_of(&self, kind: &str) -> Vec<String> {
        self.rows.iter().filter(|row| row.kind == kind).map(|row| row.text.clone()).collect()
    }

    /// What does not match the specification: rows of a table the ledger lacks or has twice, and rows no sentence of the section holds.
    fn faults_against(&self, specification: &str) -> Vec<String> {
        let mut faults = Vec::new();
        for (kind, heading) in Self::TABLE_KINDS {
            let mut expected = Self::table_texts(specification, heading);
            let mut found = self.texts_of(kind);
            expected.sort();
            found.sort();
            if expected != found {
                faults.push(format!("{kind}: the ledger holds {} rows, the table {}; they differ", found.len(), expected.len()));
            }
        }
        faults.extend(self.not_a_change_faults(specification));
        faults.extend(self.rows.iter().filter(|row| !Self::kind_is_known(&row.kind)).map(|row| format!("unknown kind {}", row.kind)));
        faults
    }

    /// Whether a kind is one the ledger knows.
    fn kind_is_known(kind: &str) -> bool {
        kind == "not-a-change" || Self::TABLE_KINDS.iter().any(|(known, _)| *known == kind)
    }

    /// The "Not a change" faults: a row whose text is not in the section, a sentence no row sits in.
    fn not_a_change_faults(&self, specification: &str) -> Vec<String> {
        let sentences = Self::not_a_change_sentences(specification);
        let texts = self.texts_of("not-a-change");
        let mut faults: Vec<String> = texts.iter().filter(|text| !sentences.iter().any(|sentence| sentence.contains(text.as_str()))).map(|text| format!("not-a-change row is in no sentence: {text}")).collect();
        faults.extend(sentences.iter().filter(|sentence| !texts.iter().any(|text| sentence.contains(text.as_str()))).map(|sentence| format!("not-a-change sentence has no row: {sentence}")));
        faults
    }

    /// The filled rows whose test does not exist: `path::function` from the repository root, the file holding `fn function`.
    fn missing_tests(&self, root: &Path) -> Vec<String> {
        self.rows.iter().filter(|row| !row.test.is_empty()).filter(|row| !Self::test_exists(root, &row.test)).map(|row| format!("{}: {}", row.test, row.text)).collect()
    }

    /// The rows of a kind `of` accepts that name no test.
    fn unheld(&self, of: impl Fn(&str) -> bool) -> Vec<String> {
        self.rows.iter().filter(|row| of(&row.kind) && row.test.is_empty()).map(|row| row.text.clone()).collect()
    }

    /// Whether `path::function` names a function in an existing file.
    fn test_exists(root: &Path, test: &str) -> bool {
        let Some((path, function)) = test.split_once("::") else { return false };
        std::fs::read_to_string(root.join(path)).is_ok_and(|text| text.contains(&format!("fn {function}(")))
    }
}

#[test]
fn every_filled_row_names_a_test_that_exists() {
    let ledger = CompatibilityLedger::read();
    assert_eq!(ledger.missing_tests(&CompatibilityLedger::root()), Vec::<String>::new(), "each filled row names `path::function` that exists");
    let violating = CompatibilityLedger::of("removed\t6c\tcrates/piperine-language/tests/spec_structure/compatibility.rs::nowhere\tx\nremoved\t6c\tno-separator\ty\nremoved\t6c\t\tz");
    assert_eq!(violating.missing_tests(&CompatibilityLedger::root()).len(), 2);
    let filled = CompatibilityLedger::of("removed\t6c\tcrates/piperine-language/tests/spec_structure/compatibility.rs::every_filled_row_names_a_test_that_exists\tx");
    assert!(filled.missing_tests(&CompatibilityLedger::root()).is_empty());
}

#[test]
fn the_ledger_has_a_row_per_row_of_the_spec() {
    let specification = CompatibilityLedger::specification();
    let ledger = CompatibilityLedger::read();
    assert_eq!(ledger.faults_against(&specification), Vec::<String>::new(), "the ledger is one row per row of the four tables and per program of \"Not a change\"");
    assert!(ledger.rows.iter().all(|row| row.phase.chars().next().is_some_and(|first| first.is_ascii_digit())), "every row names the phase that changes or pins it");
    let spec = "### Removed from the language\n\n| Change | By | Req |\n| --- | --- | --- |\n| a | x | y |\n| b | x | y |\n\n### Accepted today, refused after\n\n| Change | By | Req |\n| --- | --- | --- |\n\n### Runs today, behaves otherwise after\n\n| Change | By | Req |\n| --- | --- | --- |\n\n### Refused today, legal after, with no decision\n\n| Change | By | Req |\n| --- | --- | --- |\n\n### Not a change\n\nOne stays. Two stays.\n";
    let short = CompatibilityLedger::of("removed\t6c\t\ta\nnot-a-change\t6b\t\tOne stays.");
    assert_eq!(short.faults_against(spec).len(), 2, "a missing table row and a sentence with no row are both found");
    let whole = CompatibilityLedger::of("removed\t6c\t\ta\nremoved\t6c\t\tb\nnot-a-change\t6b\t\tOne stays.\nnot-a-change\t6b\t\tTwo stays.");
    assert!(whole.faults_against(spec).is_empty());
}

#[test]
fn compat01_ac1_hold_row_four_tables_below_test_source() {
    // COMPAT-01 AC 1: every row of the four tables names a test, one that exists
    let ledger = CompatibilityLedger::read();
    assert_eq!(ledger.unheld(|kind| kind != "not-a-change"), Vec::<String>::new());
    assert_eq!(ledger.missing_tests(&CompatibilityLedger::root()), Vec::<String>::new());
    assert_eq!(CompatibilityLedger::of("removed\t6c\t\tx").unheld(|kind| kind != "not-a-change"), ["x"]);
}

#[test]
fn compat02_ac1_keep_outcome_program_not_change_list_below() {
    // COMPAT-02 AC 1: every program of "Not a change" names a test, one that exists
    let ledger = CompatibilityLedger::read();
    assert_eq!(ledger.unheld(|kind| kind == "not-a-change"), Vec::<String>::new());
    assert_eq!(ledger.missing_tests(&CompatibilityLedger::root()), Vec::<String>::new());
    assert_eq!(CompatibilityLedger::of("not-a-change\t6b\t\ty").unheld(|kind| kind == "not-a-change"), ["y"]);
}

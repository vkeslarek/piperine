//! The decisions the Book states: `tests/book/decisions.tsv`, one row per sentence of the Book that
//! says what a decision of spec-closure settled, so a sentence that is rewritten without its decision
//! is found by the decision's name.

use std::collections::BTreeSet;
use std::path::Path;

use super::book::Book;

/// One row: a decision, the chapter that states it and the sentence that does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub name: String,
    pub chapter: String,
    pub sentence: String,
}

/// The rows of `decisions.tsv`, in order.
pub struct Decisions(Vec<Decision>);

impl Decisions {
    /// The rows of this repository.
    pub fn read() -> Decisions {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/book/decisions.tsv");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: the decisions are unreadable: {error}", path.display()));
        Decisions::parse(&text)
    }

    /// The rows of `text`: `decision<TAB>chapter<TAB>sentence`, with `#` lines as comments.
    pub fn parse(text: &str) -> Decisions {
        let row = |line: &str| match line.split('\t').collect::<Vec<_>>().as_slice() {
            [name, chapter, sentence] => Decision { name: name.to_string(), chapter: chapter.to_string(), sentence: sentence.to_string() },
            fields => panic!("a decision row has 3 fields, not {}: {line}", fields.len()),
        };
        Decisions(text.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).map(row).collect())
    }

    /// The numbers of the decisions that have a row: the digits after the prefix `CD-`.
    pub fn numbers(&self) -> BTreeSet<u32> {
        let number = |decision: &Decision| -> u32 { decision.name.strip_prefix("CD-").and_then(|digits| digits.parse().ok()).unwrap_or_else(|| panic!("`{}` is no decision `CD-<n>`", decision.name)) };
        self.0.iter().map(number).collect()
    }

    /// The rows whose sentence their chapter of `book` does not have, one line each.
    pub fn rows_that_are_no_sentence(&self, book: &Book) -> Vec<String> {
        let chapters = book.chapters();
        let stated = |decision: &&Decision| chapters.contains(&decision.chapter) && book.sentences(&decision.chapter).iter().any(|sentence| sentence.text() == decision.sentence);
        self.0.iter().filter(|decision| !stated(decision)).map(|decision| format!("{}: the chapter `{}` does not say: {}", decision.name, decision.chapter, decision.sentence)).collect()
    }
}

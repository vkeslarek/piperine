//! Scope: a block or a claim that moved keeps its row and its test. A move changes the text's id and nothing
//! else, so `Inventory::moves` finds it by fingerprint. When it finds one, this target fails and names it;
//! run with `PIPERINE_BOOK_MOVES=write` it writes the new ids in `tests/book/inventory.tsv` and in the ids the
//! tests of `tests/book/` cite.

use std::path::{Path, PathBuf};

use crate::support;

use support::book::Book;
use support::inventory::{Inventory, Move, Row};

/// The files that cite rows by id: the inventory and the sources of the `book` target.
struct Citations;

impl Citations {
    /// The inventory and every `.rs` file directly in `tests/book/`.
    fn files() -> Vec<PathBuf> {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/book");
        let entries = std::fs::read_dir(&directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
        let mut files: Vec<PathBuf> = entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|extension| extension == "rs") && !path.ends_with("moves.rs")).collect();
        files.push(directory.join("inventory.tsv"));
        files.sort();
        files
    }

    /// Rewrites every mention of a moved id.
    fn write(moves: &[Move]) {
        for path in Self::files() {
            let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            let rewritten = Move::rewrite(moves, &text);
            if rewritten != text {
                std::fs::write(&path, rewritten).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            }
        }
    }
}

#[test]
fn the_inventory_follows_its_blocks() {
    let moves = Inventory::read().moves(&Book::read());
    if moves.is_empty() {
        return;
    }
    let listed = moves.iter().map(|one| format!("{} is now {}", one.from, one.to)).collect::<Vec<_>>().join("\n  ");
    if std::env::var("PIPERINE_BOOK_MOVES").is_ok_and(|value| value == "write") {
        Citations::write(&moves);
        return;
    }
    panic!("texts moved; run with PIPERINE_BOOK_MOVES=write:\n  {listed}");
}

#[test]
fn a_planted_move_keeps_its_row_and_its_test() {
    let before = Book::from_html("<section id=\"a\" class=\"chapter\"><pre data-lang=\"msl\">one</pre><pre data-lang=\"msl\">two</pre></section><section id=\"b\" class=\"chapter\"></section>".to_string());
    let rows: Vec<Row> = before.blocks().iter().map(Row::first_of).collect();
    let inventory = Inventory::parse(&rows.iter().map(Row::line).collect::<Vec<_>>().join("\n"));
    assert_eq!(inventory.moves(&before), vec![], "a Book as its rows have it has no move");

    let after = Book::from_html("<section id=\"a\" class=\"chapter\"><pre data-lang=\"msl\">two</pre></section><section id=\"b\" class=\"chapter\"><pre data-lang=\"msl\">one</pre></section>".to_string());
    let moves = inventory.moves(&after);
    assert_eq!(moves, vec![Move { from: "a#1".to_string(), to: "b#1".to_string() }, Move { from: "a#2".to_string(), to: "a#1".to_string() }]);
    assert_eq!(Move::rewrite(&moves, "run(\"a#1\", \"a#2\"); // a#10 aa#1"), "run(\"b#1\", \"a#1\"); // a#10 aa#1", "a chain is rewritten once, and only whole ids");
}

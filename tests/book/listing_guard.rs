//! Scope: the guards over the Book's chapters that teach the device ABI. A `rust` block of the Book that carries `data-listing="<file>#<region>"` prints a region of a file under
//! `tests/book/listings/`, which is a module of this target, so what the Book prints compiled; its test uses that
//! module. A block that carries `data-held="<path>"` prints lines of a file another test pins. In the chapters of
//! `ListingGuard::CHAPTERS` every block runs or is held, none is only shown, and no sentence talks down to the
//! reader. Each rule is a method that returns what breaks it, and the tests that hold each rule on the Book and on a
//! planted chapter that breaks it are in `abi` and `device_authoring`. This module links no workspace crate.

use std::path::Path;

use crate::support;

use support::book::{Block, Book};
use support::inventory::{Coverage, Inventory, Row, Verdict};
use support::rust_listing::RustListing;

/// The rules over the listings and the tone of the chapters `chapters` of `book`, in the repository at `root`.
pub struct ListingGuard<'a> {
    pub book: &'a Book,
    pub inventory: &'a Inventory,
    pub coverage: &'a Coverage,
    pub root: &'a Path,
    pub chapters: &'a [&'a str],
}

impl ListingGuard<'_> {
    /// The chapters that teach the device ABI: a chapter joins the list in the task that settles its listings.
    pub const CHAPTERS: [&'static str; 2] = ["abi", "device-authoring"];

    /// The phrases the chapters never use, in lower case.
    pub const PHRASES: [&'static str; 9] = ["for dummies", "dummies", "obviously", "of course", "trivial", "as you know", "same as rust", "as in rust", "like rust"];

    /// The blocks of the guarded chapters.
    pub fn blocks(&self) -> Vec<&Block> {
        self.book.blocks().iter().filter(|block| self.chapters.contains(&block.id().chapter.as_str())).collect()
    }

    /// The blocks of the guarded chapters whose row is neither `run` nor `held`: a listing that is only shown, waits
    /// or is refused is a listing nothing holds.
    pub fn listings_only_shown(&self) -> Vec<String> {
        let mut offences = Vec::new();
        for block in self.blocks() {
            let id = block.id().to_string();
            match self.inventory.row(&id).map(|row| row.verdict) {
                None => offences.push(format!("{id}: the block has no row")),
                Some(Verdict::Run | Verdict::Held) => {}
                Some(verdict) => offences.push(format!("{id}: the `{}` block is `{}`; a listing of this chapter runs or is held", block.language(), verdict.word())),
            }
        }
        offences
    }

    /// The sentences and the blocks of the guarded chapters that use a forbidden phrase, whatever its case.
    pub fn condescending_phrases(&self) -> Vec<String> {
        let mut offences = Vec::new();
        for chapter in self.chapters {
            let sentences = self.book.sentences(chapter);
            let prose = sentences.iter().map(|sentence| (format!("{chapter}: the sentence \"{}\"", sentence.text()), sentence.text().to_lowercase()));
            let blocks = self.book.blocks().iter().filter(|block| block.id().chapter == *chapter).map(|block| (format!("{}: the block", block.id()), block.text().to_lowercase()));
            for (place, text) in prose.chain(blocks) {
                for phrase in Self::PHRASES.iter().filter(|phrase| text.contains(**phrase)) {
                    offences.push(format!("{place} says \"{phrase}\""));
                }
            }
        }
        offences
    }

    /// Every `rust` block of the guarded chapters names a region or a pinned file; every block of the Book that
    /// names a region prints that region, from a file that is a module of this target; every block that names a
    /// pinned file names one that exists.
    pub fn listings_that_are_no_region(&self) -> Vec<String> {
        let mut offences = Vec::new();
        for block in self.blocks().into_iter().filter(|block| block.language() == "rust") {
            if block.attribute("data-listing").is_none() && block.attribute("data-held").is_none() {
                offences.push(format!("{}: the `rust` block names no region (`data-listing`) and no pinned file (`data-held`)", block.id()));
            }
        }
        let target = std::fs::read_to_string(self.root.join("tests/book/listings.rs")).unwrap_or_default();
        for block in self.book.blocks() {
            if let Some(name) = block.attribute("data-listing") {
                match RustListing::read(self.root, name) {
                    Err(message) => offences.push(format!("{}: {message}", block.id())),
                    Ok(listing) if listing.text() != block.text() => offences.push(format!("{}: the block is not the region `{}`: {}", block.id(), listing.name(), Self::first_difference(listing.text(), block.text()))),
                    Ok(listing) if listing.is_crate_source() => {}
                    Ok(listing) if !target.contains(&format!("pub mod {};", listing.module())) => offences.push(format!("{}: `{}` is no module of the `book` target: `tests/book/listings.rs` has no `pub mod {};`", block.id(), listing.name(), listing.module())),
                    Ok(_) => {}
                }
            }
            if let Some(path) = block.attribute("data-held").filter(|path| !self.root.join(path).is_file()) {
                offences.push(format!("{}: the pinned file `{path}` does not exist", block.id()));
            }
        }
        offences
    }

    /// The first line at which a region and a block differ, with what each holds.
    pub fn first_difference(region: &str, block: &str) -> String {
        let (left, right): (Vec<&str>, Vec<&str>) = (region.lines().collect(), block.lines().collect());
        let line = (0..left.len().max(right.len())).find(|line| left.get(*line) != right.get(*line)).unwrap_or(0);
        format!("line {}: the file has {:?}, the Book has {:?}", line + 1, left.get(line).unwrap_or(&"<end>"), right.get(line).unwrap_or(&"<end>"))
    }

    /// The `run` rows of `rust` blocks whose test does not name the row or does not use the module of the listing
    /// file (`listings::<module>::`), and the `held` rows of pinned blocks whose test does not name the row or does
    /// not compare the block with its file through `HeldText`.
    pub fn rows_whose_test_does_not_hold_the_listing(&self) -> Vec<String> {
        let mut offences = Vec::new();
        for block in self.book.blocks() {
            let id = block.id().to_string();
            let Some(row) = self.inventory.row(&id) else { continue };
            let wanted = match (row.verdict, block.attribute("data-listing").and_then(RustListing::parse_name), block.attribute("data-held")) {
                (Verdict::Run, Some((file, _)), _) if file.starts_with(RustListing::CRATES) => (RustListing::read(self.root, block.attribute("data-listing").unwrap_or_default()).map(|listing| listing.crate_path()).unwrap_or_default(), "use the crate its listing is a region of"),
                (Verdict::Run, Some((file, _)), _) => (format!("listings::{}::", file.trim_end_matches(".rs").replace('/', "::")), "use the module its listing is a region of"),
                (Verdict::Held, _, Some(_)) => ("HeldText::".to_string(), "compare the block with its file through `HeldText`"),
                _ => continue,
            };
            match self.coverage.resolve(&row.covered_by) {
                Err(message) => offences.push(format!("{id}: {message}")),
                Ok(test) => {
                    if !test.body().contains(&id) {
                        offences.push(format!("{id}: its test `{}` never names the row", row.covered_by));
                    }
                    if !test.body().contains(&wanted.0) {
                        offences.push(format!("{id}: its test `{}` does not {}", row.covered_by, wanted.1));
                    }
                }
            }
        }
        offences
    }

    /// Fails listing `offences`, one per line, under the rule `rule`.
    pub fn expect_none(rule: &str, offences: Vec<String>) {
        assert!(offences.is_empty(), "{rule}:\n  {}", offences.join("\n  "));
    }
}

/// The Book, the inventory and the listing files as they stand in this repository.
pub struct Tree {
    pub book: Book,
    inventory: Inventory,
    coverage: Coverage,
}

impl Tree {
    /// The repository's Book, inventory and tests.
    pub fn read() -> Tree {
        Tree { book: Book::read(), inventory: Inventory::read(), coverage: Coverage::of_repository() }
    }

    /// The rules over this tree and the chapters that teach the device ABI.
    pub fn guard(&self) -> ListingGuard<'_> {
        ListingGuard { book: &self.book, inventory: &self.inventory, coverage: &self.coverage, root: Path::new(env!("CARGO_MANIFEST_DIR")), chapters: &ListingGuard::CHAPTERS }
    }
}

/// A planted repository: a chapter `demo` of four blocks, the listing file two of them print, the golden file one
/// of them prints lines of, and the test that holds them.
pub struct Planted {
    pub root: tempfile::TempDir,
    pub book: Book,
    pub rows: Vec<Row>,
}

impl Planted {
    /// The listing file: a device type and its one method, each a region.
    pub const LISTING: &'static str = "//! A planted listing file.\n\n// listing type\n/// A gate.\npub struct Gate;\n// end listing\n\nimpl Gate {\n    // listing level\n    /// The level.\n    pub fn level(&self) -> f64 {\n        0.5\n    }\n    // end listing\n}\n";

    /// The chapter: the two regions, two lines of the golden file, and a command.
    pub const CHAPTER: &'static str = "<section id=\"demo\" class=\"chapter\"><p>A gate is a type. Its level is a method.</p>\n\
         <pre data-lang=\"rust\" data-listing=\"gate.rs#type\">/// A gate.\npub struct Gate;</pre>\n\
         <pre data-lang=\"rust\" data-listing=\"gate.rs#level\">/// The level.\npub fn level(&amp;self) -&gt; f64 {\n    0.5\n}</pre>\n\
         <pre data-lang=\"rust\" data-held=\"golden/gate.expanded.rs\">const LEVEL: u32 = 0;\nfn declare() {}</pre>\n\
         <pre data-lang=\"sh\">cargo test</pre></section>";

    /// The planted tree with the chapter `chapter`.
    pub fn with_chapter(chapter: &str) -> Planted {
        let root = tempfile::tempdir().expect("a temporary tree");
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
            std::fs::write(path, text).expect("a planted file");
        };
        write("Cargo.toml", "[package]\nname = \"demo\"\n\n[[test]]\nname = \"book\"\npath = \"tests/book/main.rs\"\n");
        write("tests/book/main.rs", "mod demo;\nmod listings;\n");
        write("tests/book/listings.rs", "pub mod gate;\n");
        write("tests/book/listings/gate.rs", Self::LISTING);
        write("golden/gate.expanded.rs", "impl Gate {\n    const LEVEL: u32 = 0;\n    fn declare() {}\n}\n");
        write(
            "tests/book/demo.rs",
            "#[test]\nfn the_gate_is_half_open() {\n    // demo#1 demo#2\n    assert_eq!(listings::gate::Gate.level(), 0.5);\n}\n\n#[test]\nfn the_expansion_is_the_golden_file() {\n    // demo#3\n    HeldText::read_line_in(root, path, text);\n}\n\n#[test]\nfn says_nothing() {\n    let x = 1;\n}\n",
        );
        let book = Book::from_html(chapter.to_string());
        let mut rows: Vec<Row> = book.blocks().iter().map(Row::first_of).collect();
        for (row, (verdict, test)) in rows.iter_mut().zip([(Verdict::Run, "the_gate_is_half_open"), (Verdict::Run, "the_gate_is_half_open"), (Verdict::Held, "the_expansion_is_the_golden_file")]) {
            row.verdict = verdict;
            row.covered_by = format!("piperine/book::demo::{test}");
        }
        Planted { root, book, rows }
    }

    /// The planted tree as a settled chapter.
    pub fn clean() -> Planted {
        Planted::with_chapter(Self::CHAPTER)
    }

    /// What `rule` finds in the planted tree with the rows `rows`, over the chapter `demo`.
    pub fn judged(&self, rows: &[Row], rule: &dyn Fn(&ListingGuard) -> Vec<String>) -> Vec<String> {
        let inventory = Inventory::parse(&rows.iter().map(Row::line).collect::<Vec<_>>().join("\n"));
        let coverage = Coverage::at(self.root.path());
        rule(&ListingGuard { book: &self.book, inventory: &inventory, coverage: &coverage, root: self.root.path(), chapters: &["demo"] })
    }
}

//! Scope: the Book's inventory guard: the Book,
//! assembled in the order of `docs/book/order.txt`, is read into chapters, blocks and sentences, and every block has a
//! row of `tests/book/inventory.tsv` naming the test that holds it. This target links no workspace
//! crate: it is a repository-policy proof over the Book's text, the shape `ROOT_TARGET_EXEMPTIONS`
//! of `suite_hygiene.rs` registers.

use std::collections::BTreeMap;
use std::path::Path;

use crate::support;

use support::book::{Block, BlockId, Book, Fingerprint};
use support::decisions::Decisions;
use support::gaps::Gaps;
use support::inventory::{Coverage, Inventory, Kind, Row, ShellCommands, Verdict};

/// The inventory rules, each a method that returns what breaks it, one line per offence, so a
/// failure names the block and a test can hold the rule on planted input.
struct Guard<'a> {
    book: &'a Book,
    inventory: &'a Inventory,
    coverage: &'a Coverage,
    gaps: &'a Gaps,
}

impl Guard<'_> {
    /// The verdicts whose rows `GAPS.md` section 11 lists: the Book's claim the binary does not meet.
    const LISTED_VERDICTS: [Verdict; 4] = [Verdict::Refused, Verdict::Diverges, Verdict::Unraised, Verdict::Disputed];

    /// The row of `block`'s chapter and position, as it would be written.
    fn corrected(&self, id: &BlockId) -> String {
        Row::first_of(self.book.block(id)).line()
    }

    /// Every block of the Book has one block row with its fingerprint; a row names a block that
    /// the Book has. A failure prints the corrected row, ready to paste.
    fn rows_against_blocks(&self) -> Vec<String> {
        let mut offences = Vec::new();
        let rows = self.inventory.blocks();
        for block in self.book.blocks() {
            let id = block.id().to_string();
            let found: Vec<&&Row> = rows.iter().filter(|row| row.id == id).collect();
            match found.as_slice() {
                [] => offences.push(format!("{id}: the block has no row; add\n{}", self.corrected(block.id()))),
                [row] if row.fingerprint != block.fingerprint().to_string() => offences.push(format!("{id}: the block changed or moved (fingerprint {} in its row, {} in the Book); the row is now\n{}", row.fingerprint, block.fingerprint(), self.corrected(block.id()))),
                [_] => {}
                _ => offences.push(format!("{id}: the block has {} rows", found.len())),
            }
        }
        for row in rows {
            if BlockId::parse(&row.id).is_none_or(|id| !self.book.blocks().iter().any(|block| *block.id() == id)) {
                offences.push(format!("{}: a row names a block the Book does not have; remove it", row.id));
            }
        }
        offences
    }

    /// Every `covered_by` names a test that exists: a function of a target, or, for a fragment, a
    /// block row that runs or is refused.
    fn tests_that_do_not_exist(&self) -> Vec<String> {
        let mut offences = Vec::new();
        // a `refused` claim names the block it is about, which `book_claims` holds
        let named_tests = |row: &&Row| row.covered_by != "-" && !(row.kind == Kind::Claim && row.verdict == Verdict::Refused);
        for row in self.inventory.rows().iter().filter(named_tests) {
            if row.verdict == Verdict::Fragment && self.language_of(&row.id).as_deref() == Some("sh") {
                offences.extend(self.command_offences(row));
            } else if row.verdict == Verdict::Fragment {
                let whole = self.inventory.row(&row.covered_by);
                if whole.is_none_or(|whole| !matches!(whole.verdict, Verdict::Run | Verdict::Refused)) {
                    offences.push(format!("{}: a fragment names `{}`, which is not a `run` or `refused` block row", row.id, row.covered_by));
                }
            } else if let Err(message) = self.coverage.resolve(&row.covered_by) {
                offences.push(format!("{}: {message}", row.id));
            }
        }
        offences
    }

    /// The language of the block `id`, if the Book has it.
    fn language_of(&self, id: &str) -> Option<String> {
        self.block_of(id).map(|block| block.language().to_string())
    }

    /// The block `id`, if the Book has it.
    fn block_of(&self, id: &str) -> Option<&Block> {
        BlockId::parse(id).and_then(|id| self.book.blocks().iter().find(|block| *block.id() == id))
    }

    /// What is wrong with the `sh` fragment `row`: it names a `held` listing whose command is one of its own, and
    /// every other command of `piperine` it holds is the command of a listing of its chapter, so none runs nowhere.
    fn command_offences(&self, row: &Row) -> Vec<String> {
        let Some(block) = self.block_of(&row.id) else { return Vec::new() };
        let commands = ShellCommands::of(block.text());
        let held = self.inventory.row(&row.covered_by).filter(|whole| whole.verdict == Verdict::Held);
        let printed = held.and_then(|whole| self.block_of(&whole.id)).and_then(|whole| whole.attribute("data-cli-output"));
        let Some(printed) = printed.filter(|printed| commands.include(printed)) else {
            return vec![format!("{}: an `sh` fragment names `{}`, which is not a `held` listing of one of its commands", row.id, row.covered_by)];
        };
        let listed = |command: &str| {
            command == printed || self.book.blocks().iter().filter(|other| other.id().chapter == block.id().chapter).filter_map(|other| other.attribute("data-cli-output")).any(|output| ShellCommands::of(output).include(command))
        };
        commands.of_piperine().filter(|command| !listed(command)).map(|command| format!("{}: `{command}` is the command of no listing of the chapter", row.id)).collect()
    }

    /// Every block row's verdict fits the block's language and attributes.
    fn verdicts_that_do_not_fit(&self) -> Vec<String> {
        let mut offences = Vec::new();
        for row in self.inventory.blocks() {
            let Some(block) = BlockId::parse(&row.id).and_then(|id| self.book.blocks().iter().find(|block| *block.id() == id)) else { continue };
            if !row.verdict.fits(block) {
                offences.push(format!("{}: the verdict `{}` does not fit a `{}` block", row.id, row.verdict.word(), block.language()));
            }
        }
        offences
    }

    /// The test of a `run` row of an `msl` block names the row and runs the model. A `rust` block that runs is a
    /// region of a compiled file, and `listing_guard` holds its test to the module of that file.
    fn run_tests_that_do_not_run(&self) -> Vec<String> {
        self.rows_whose_test_lacks(Verdict::Run, ".run(", "run the model with `.run(`")
    }

    /// The test of a `refused` row names the row and asserts the refusal.
    fn refusals_that_are_not_expected(&self) -> Vec<String> {
        self.rows_whose_test_lacks(Verdict::Refused, "Refusal::expect(", "assert the refusal with `Refusal::expect(`")
    }

    /// The rows of `verdict` over `msl` blocks whose covering test does not name the row's id or does not contain
    /// `call`; `what` says what the test must do.
    fn rows_whose_test_lacks(&self, verdict: Verdict, call: &str, what: &str) -> Vec<String> {
        let mut offences = Vec::new();
        for row in self.inventory.blocks().into_iter().filter(|row| row.verdict == verdict) {
            let block = BlockId::parse(&row.id).and_then(|id| self.book.blocks().iter().find(|block| *block.id() == id));
            let Ok(test) = self.coverage.resolve(&row.covered_by) else { continue };
            if block.is_some_and(|block| block.language() != "msl") {
                continue;
            }
            if !test.body().contains(&row.id) {
                offences.push(format!("{}: its test `{}` never names the row", row.id, row.covered_by));
            }
            if !test.body().contains(call) {
                offences.push(format!("{}: its test `{}` does not {what}", row.id, row.covered_by));
            }
        }
        offences
    }

    /// The blocks one `cli-file` path joins into a model are held by one test: their `run` and
    /// `refused` rows name the same one.
    fn models_split_across_tests(&self) -> Vec<String> {
        let mut by_file: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
        for block in self.book.blocks() {
            let (Some(path), Some(row)) = (block.file(), self.inventory.row(&block.id().to_string())) else { continue };
            if matches!(row.verdict, Verdict::Run | Verdict::Refused) {
                by_file.entry(path).or_default().push(row);
            }
        }
        by_file
            .into_iter()
            .filter(|(_, rows)| rows.iter().any(|row| row.covered_by != rows[0].covered_by))
            .map(|(path, rows)| format!("{path}: the blocks {} join one model but name different tests", rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>().join(", ")))
            .collect()
    }

    /// `GAPS.md` section 11 and the inventory agree: every block or claim row that is `refused`,
    /// `diverges`, `unraised` or `disputed` under a gap has one row of the section with the same gap
    /// and an owner, and the section has no other row. A `refused` row with no gap is a refusal the
    /// Book teaches (a faulty model shown to be refused) and has no row; any other verdict needs its
    /// gap. The gap is an entry of the file.
    fn section_eleven_disagreements(&self) -> Vec<String> {
        let mut offences: Vec<String> = self.gaps.malformed_rows().into_iter().map(|line| format!("section 11 has a line that is not a four-cell row: {line}")).collect();
        let section = self.gaps.rows();
        let listed: Vec<&Row> = self.inventory.rows().iter().filter(|row| Self::LISTED_VERDICTS.contains(&row.verdict) && (row.gap != "-" || row.verdict != Verdict::Refused)).collect();
        for row in &listed {
            if row.gap == "-" {
                offences.push(format!("{}: a `{}` row names its gap; the row has none", row.id, row.verdict.word()));
                continue;
            }
            match section.iter().filter(|line| line.book == row.id).collect::<Vec<_>>().as_slice() {
                [] => offences.push(format!("{}: section 11 has no row; add\n| {} | {} | <owner> | <what the binary does today> |", row.id, row.id, row.gap)),
                [line] => {
                    if line.gap != row.gap {
                        offences.push(format!("{}: the row says gap {}, section 11 says {}", row.id, row.gap, line.gap));
                    }
                    if line.owner.is_empty() || line.today.is_empty() {
                        offences.push(format!("{}: section 11 gives no owner or no `Today`", row.id));
                    }
                }
                _ => offences.push(format!("{}: section 11 has the row twice", row.id)),
            }
            if !self.gaps.has_entry(&row.gap) {
                offences.push(format!("{}: the gap {} is no entry of GAPS.md", row.id, row.gap));
            }
        }
        for line in &section {
            if !listed.iter().any(|row| row.id == line.book) {
                offences.push(format!("{}: section 11 lists a row the inventory does not hold as refused, diverging, unraised or disputed; remove it", line.book));
            }
        }
        offences
    }

    /// Every `refused` or `unraised` row of section 11 names an owner feature that has a spec under
    /// `features`: a refusal nobody owns is a gap nobody closes. The owner is written in backticks.
    fn owners_without_a_spec(&self, features: &Path) -> Vec<String> {
        let owned: Vec<&Row> = self.inventory.rows().iter().filter(|row| matches!(row.verdict, Verdict::Refused | Verdict::Unraised) && row.gap != "-").collect();
        let mut offences = Vec::new();
        for line in self.gaps.rows() {
            if owned.iter().any(|row| row.id == line.book) && !features.join(&line.owner).join("spec.md").is_file() {
                offences.push(format!("{}: section 11 names the owner `{}`, which has no spec under {}", line.book, line.owner, features.display()));
            }
        }
        offences
    }

    /// Every `disputed` row is a line of `divergences`, the list the user reads: a sentence the spec
    /// may have wrong is shown to them, not decided by a task.
    fn disputed_rows_that_are_not_listed(&self, divergences: &str) -> Vec<String> {
        let disputed = self.inventory.rows().iter().filter(|row| row.verdict == Verdict::Disputed);
        disputed.filter(|row| !divergences.contains(&row.id)).map(|row| format!("{}: a `disputed` row is listed for the user; add it to divergences.md", row.id)).collect()
    }

    /// Fails listing `offences`, one per line, under the rule `rule`.
    fn expect_none(rule: &str, offences: Vec<String>) {
        assert!(offences.is_empty(), "{rule}:\n  {}", offences.join("\n  "));
    }

    /// No block row is `pending`: every block of the Book is settled.
    fn pending_rows(&self) -> Vec<String> {
        self.inventory.blocks().into_iter().filter(|row| row.verdict == Verdict::Pending).map(|row| format!("{}: the block is still pending", row.id)).collect()
    }

    /// No row, of a block or of a sentence, `diverges` or is `disputed`: at close the code gives what
    /// the Book states, or the construct is `refused` or `unraised` under an owner.
    fn divergent_rows(&self) -> Vec<String> {
        let divergent = self.inventory.rows().iter().filter(|row| matches!(row.verdict, Verdict::Diverges | Verdict::Disputed));
        divergent.map(|row| format!("{}: the row `{}`; the code or the Book moves, or the row is reclassified under an owner", row.id, row.verdict.word())).collect()
    }
}

/// The Book, the inventory and the tests as they stand in this repository.
struct Tree {
    book: Book,
    inventory: Inventory,
    coverage: Coverage,
    gaps: Gaps,
}

impl Tree {
    /// The repository's Book, inventory and tests.
    fn read() -> Tree {
        Tree { book: Book::read(), inventory: Inventory::read(), coverage: Coverage::of_repository(), gaps: Gaps::read() }
    }

    /// The block rules over this tree: its Book, its inventory, the tests the rows name and `GAPS.md`.
    fn guard(&self) -> Guard<'_> {
        Guard { book: &self.book, inventory: &self.inventory, coverage: &self.coverage, gaps: &self.gaps }
    }
}

#[test]
fn the_book_reads_every_block() {
    // RE-01 AC 1: the Book has 39 chapters and 762 code blocks (754 before the fast run and the watched run of chapter 11 added the chopper, its three commands with what they print, and what a fast run says at its end; 673 before Part 4 became five chapters, `exploring`, `slopes`, `sizing`, `tolerances` and `converter`, whose 115 blocks are the 74 of the chapter "Sizing a circuit" and 41 new ones; 598 before that chapter added its 74 and the cheat sheet one card; the run examples of PYH-15.2 stand in the chapters that teach each thing, bash, Python and Rust, and the host chapter, 23, keeps four scenarios: 61 blocks in all, where the first host chapter had 25; the foreign-models examples left the Book, three blocks; 280 before explicit-unknowns added the four nets of "Driving with strength", 287 before the swappable MOSFET of generics phase D added two; 314 since the device ABI became two chapters, `abi` rewritten and `device-authoring` new, ahead of `device-abi-simplification`; "Writing a device" prints only compiled regions or lines of golden files, one block per listing: 355 with the resistor by hand, 362 with the attributes, 371 with the flip-flop, 378 with the diode, 369 with the text of the approved chapter, 370 with the refusal message of a host write, 371 with the refusals of the nine rules of a shape, 375 with the alias section's three listings and the alias card of the cheat sheet, 376 with the low-pass of `convolve`, 394 with the sweep, the Monte Carlo run and the sizing of chapter 11, 403 with the current of a part, the Fourier table, the two-port of `sp` and the operating-point variables of chapter 15, 409 with the outcome of chapter 23, 427 with chapter 24, "Bipolar transistors", the first of Part 3, whose 18 blocks are 7 `msl` listings and 11 commands and equations, 443 with chapter 25, "MOSFETs: BSIM", whose 16 blocks are 11 `msl` listings and 5 commands, 444 with the unnamed instance of chapter 15, 447 with the three listings of a nature of your own, a law as a param and a limited junction; the count of today with Part 3 whole, the SPICE model library from its opening chapter to its reference, whose blocks are the listings, the commands and the printed tables of each family) (a mermaid diagram is not one), 217 of
    // them `msl`; every block has a distinct id that reads back, and every chapter has prose
    let book = Book::read();
    assert_eq!(book.chapters().len(), 39, "the chapters of the Book: {:?}", book.chapters());
    assert_eq!(book.blocks().len(), 762, "the code blocks of the Book");
    assert_eq!(book.blocks().iter().filter(|block| block.language() == "msl").count(), 217, "the `msl` blocks of the Book");
    let mut seen = Vec::new();
    for block in book.blocks() {
        let id = block.id().to_string();
        assert_eq!(BlockId::parse(&id).as_ref(), Some(block.id()), "{id} reads back");
        assert!(!seen.contains(&id), "{id} names two blocks");
        seen.push(id);
    }
    for chapter in book.chapters() {
        assert!(!book.sentences(&chapter).is_empty(), "the chapter `{chapter}` has no prose");
        let indices: Vec<usize> = book.blocks().iter().filter(|block| block.id().chapter == chapter).map(|block| block.id().index).collect();
        assert_eq!(indices, (1..=indices.len()).collect::<Vec<_>>(), "the blocks of `{chapter}` are numbered from 1 with no gap");
    }
    let welcome = book.sentences("welcome");
    assert_eq!(welcome[0].text(), "Chapter 1", "the first element of a chapter is its number");
    let goal = "By the end of this chapter you have created a project, run an RC filter from the command line, read its results, and made a model tell you what it is doing.";
    assert!(welcome.iter().any(|sentence| sentence.text() == goal), "the goal of the first chapter is one sentence");
    assert_eq!(Fingerprint::of("a").to_string(), "af63dc4c8601ec8c", "FNV-1a 64 of one byte");
    assert_eq!(welcome[0].fingerprint().to_string().len(), 16, "a fingerprint is sixteen hex digits");
    assert_eq!(book.blocks()[0].fingerprint(), Fingerprint::of(book.blocks()[0].text()), "a block's fingerprint is its text's");
}

#[test]
fn every_table_row_of_the_book_is_whole() {
    // a splice once left `<`, `t` and `r>` in the rows of a table: each line that holds a row is one `<tr>` to `</tr>`
    assert_eq!(Book::read().broken_table_rows(), Vec::<String>::new(), "the Book's table rows");
    let planted = Book::from_html("<table>\n<tr><td>a</td></tr><\n<tr><td>b</td></tr>t\n</table>\n".to_string());
    assert_eq!(planted.broken_table_rows().len(), 2, "a stray character after a row is found");
}

#[test]
fn no_listing_calls_expect() {
    // CHK-01 AC 6: `Option::expect` left the library, so no `msl` block calls it. The `.expect(` of the Rust blocks is the
    // method of Rust's own `Result` and `Option`, which stays.
    let calls: Vec<String> = Book::read().blocks().iter().filter(|block| block.language() == "msl" && block.text().contains(".expect(")).map(|block| block.id().to_string()).collect();
    assert_eq!(calls, Vec::<String>::new(), "`msl` blocks that call `Option::expect`");
}

#[test]
fn a_marked_file_joins_its_blocks() {
    // RE-02 AC 4: `clipper.msl` is the two blocks the Book marks with it, joined in order, each
    // followed by a newline
    let book = Book::read();
    let marked: Vec<_> = book.blocks().iter().filter(|block| block.file() == Some("clipper.msl")).collect();
    assert_eq!(marked.len(), 2, "the Book marks two blocks `clipper.msl`");
    let file = book.file("clipper.msl", marked[1].id());
    assert_eq!(file, format!("{}\n{}\n", marked[0].text(), marked[1].text()));
    assert!(file.starts_with("module Resistor("), "the file opens with the Book's first block");
    assert_eq!(book.file("clipper.msl", marked[0].id()), format!("{}\n", marked[0].text()), "at the first block the file is the first block");
}

#[test]
fn every_block_of_the_book_has_one_row() {
    // RE-01 AC 1 and 3: one row per block, with the block's fingerprint, none for a block the Book lost
    Guard::expect_none("every block has one row", Tree::read().guard().rows_against_blocks());
}

/// The listings that teach amendment A4 of spec-closure: what each shows, its block, and a line only that listing needs.
struct AmendmentListings;

impl AmendmentListings {
    /// Each topic of the amendment, the block that teaches it and a text the block holds.
    const TOPICS: [(&'static str, &'static str, &'static str); 12] = [
        ("a nature and its capabilities", "natures#7", "impl Potential<Voltage> for Electrical"),
        ("a nature of the author's own, its probes functions", "natures#14", "fn speed<N: Potential<AngularSpeed>>(a: N, b: Option<N>) -> f64 { potential(a, b) }"),
        ("a constant by its full name", "analog#17", "BOLTZMANN_CONSTANT * temperature().unwrap_or(AMBIENT_TEMPERATURE)"),
        ("an operator and its operands", "modules#15", "module lowpass(x: f64, tau: f64) -> f64"),
        ("a parallel device", "modules#19", "impl InstanceMultiplicity for Resistor"),
        ("a device that takes an expression", "templates#15", "{ shape: |a, b| 2.0 * (3.0 * v(a, b)).tanh() }"),
        ("a device that takes a waveform", "templates#15", "{ waveform: pulse { v1: 0.0,"),
        ("a charge is a signal", "analog#1", "ddt(q)"),
        ("a flux is a signal", "templates#18", "ddt(phi1)"),
        ("a limited junction", "analog#16", "limit(a, |new, old| pnjlim(new, old, nvt, vcrit), vcrit, b: k)"),
        ("an event watches a signal", "analog#5", "on cross(over)"),
        ("a crossing located on a signal", "spice-bsim#40", "potential(over) +> v(n1) - 0.9;"),
    ];
}

#[test]
fn every_listing_of_amendment_a4_has_its_row() {
    // TEXT-03, amendment A4: each thing the amendment changed is taught by a listing of the Book, and a test runs that listing
    let tree = Tree::read();
    for (topic, id, held) in AmendmentListings::TOPICS {
        let block = tree.book.blocks().iter().find(|block| block.id().to_string() == id).unwrap_or_else(|| panic!("{topic}: no block {id}"));
        assert!(block.text().contains(held), "{topic}: {id} does not hold `{held}`");
        let row = tree.inventory.rows().iter().find(|row| row.id == id).unwrap_or_else(|| panic!("{topic}: no row for {id}"));
        assert_eq!(row.verdict, Verdict::Run, "{topic}: {id}");
    }
}

/// The forms spec-closure removed from what the Book prints: a stream named under an instance and a path with a `$`.
struct RemovedForms;

impl RemovedForms {
    /// Whether `line` heads the records of a stream named under the path of an instance (`stream Blinky.ctr.edge`): a path starts at
    /// a top, a module's name in capitals, and a dotted stream name (`mylib.trace`) does not.
    fn names_a_stream_of_an_instance(line: &str) -> bool {
        let named = line.strip_prefix("stream ").and_then(|rest| rest.split_whitespace().next()).unwrap_or_default();
        named.contains('.') && named.starts_with(|first: char| first.is_ascii_uppercase())
    }

    /// Whether `line` holds the old path of an instance with no name (`Top.Resistor$0`), which is `Top.Resistor#[0]` now.
    fn holds_a_dollar_path(line: &str) -> bool {
        line.split('$').zip(line.split('$').skip(1)).any(|(before, after)| {
            before.ends_with(|last: char| last.is_alphanumeric() || last == '_') && after.starts_with(|first: char| first.is_ascii_digit())
        })
    }
}

#[test]
fn text03_ac1_feature_merges_book_state_cd_121_cd() {
    // TEXT-03 AC 1 (C358): the Book states CD-121 to CD-148, each by a sentence `decisions.tsv` names; it holds no `.expect(` of
    // the language, no per-instance stream and no `$` path; every listing keeps its row. The `.expect(` of the Rust blocks is the
    // standard library's of Rust, as `no_listing_calls_expect` says
    let tree = Tree::read();
    assert_eq!(Decisions::read().numbers().into_iter().collect::<Vec<_>>(), (121..=148).collect::<Vec<_>>(), "a sentence for each decision");
    assert_eq!(Decisions::read().rows_that_are_no_sentence(&tree.book), Vec::<String>::new(), "the Book states each decision");
    let holding = |form: fn(&str) -> bool| -> Vec<String> { tree.book.blocks().iter().filter(|block| block.text().lines().any(form)).map(|block| block.id().to_string()).collect() };
    let expects: Vec<String> = tree.book.blocks().iter().filter(|block| block.language() == "msl" && block.text().contains(".expect(")).map(|block| block.id().to_string()).collect();
    assert_eq!(expects, Vec::<String>::new(), "`msl` blocks that call `Option::expect`");
    assert_eq!(holding(RemovedForms::names_a_stream_of_an_instance), Vec::<String>::new(), "a stream is one for the design");
    assert_eq!(holding(RemovedForms::holds_a_dollar_path), Vec::<String>::new(), "an instance with no name is `#[k]`");
    Guard::expect_none("every block has one row", tree.guard().rows_against_blocks());
    // the two readings of a line, on lines of each kind
    assert!(RemovedForms::names_a_stream_of_an_instance("stream Blinky.ctr.edge") && RemovedForms::holds_a_dollar_path("Top.Resistor$0.r = 1"));
    assert!(!RemovedForms::names_a_stream_of_an_instance("stream edge, written by Blinky.ctr") && !RemovedForms::names_a_stream_of_an_instance("stream mylib.trace"));
    assert!(!RemovedForms::holds_a_dollar_path("// $readmemh format") && !RemovedForms::holds_a_dollar_path("Top.Resistor#[0]"));
}

#[test]
fn every_row_names_an_existing_test() {
    // RE-02 AC 1: a row's `covered_by` is a function of a target that exists, or a block that runs
    Guard::expect_none("every row names an existing test", Tree::read().guard().tests_that_do_not_exist());
}

#[test]
fn a_verdict_fits_its_block() {
    // RE-01 AC 2: a verdict says what a block of that language and kind can be
    Guard::expect_none("every verdict fits its block", Tree::read().guard().verdicts_that_do_not_fit());
}

#[test]
fn run_rows_name_tests_that_run_their_model() {
    // RE-02 AC 1: the test of a `run` row names the row and runs the model
    Guard::expect_none("a `run` row's test runs its model", Tree::read().guard().run_tests_that_do_not_run());
}

#[test]
fn refused_rows_name_tests_that_expect_their_refusal() {
    // RE-02 AC 3: the test of a `refused` row names the row and asserts the refusal
    Guard::expect_none("a `refused` row's test expects the refusal", Tree::read().guard().refusals_that_are_not_expected());
}

#[test]
fn a_model_across_blocks_names_one_test() {
    // spec edge 1: the blocks one `cli-file` path joins are one model, one test
    Guard::expect_none("a model across blocks is one test", Tree::read().guard().models_split_across_tests());
}

#[test]
fn refused_rows_and_gaps_section_11_agree() {
    // RE-02 AC 2: every block or claim the binary refuses, does not meet, never raises or the spec
    // disputes is listed in `GAPS.md` section 11 under its gap, and the section lists nothing else
    Guard::expect_none("section 11 of GAPS.md and the inventory agree", Tree::read().guard().section_eleven_disagreements());
}

#[test]
fn no_block_row_is_pending() {
    // RE-01 AC 4: at close every block row has a verdict; a planted `pending` row fails the rule
    Guard::expect_none("no block row is pending", Tree::read().guard().pending_rows());
    let book = Planted::book();
    let tests = Planted::tests();
    let coverage = Coverage::at(tests.path());
    let gaps = Planted::gaps();
    let mut rows = Planted::rows(&book);
    rows[0].verdict = Verdict::Pending;
    let inventory = Planted::inventory(&rows);
    let found = Guard { book: &book, inventory: &inventory, coverage: &coverage, gaps: &gaps }.pending_rows();
    assert_eq!(found, vec!["demo#1: the block is still pending"]);
}

#[test]
fn no_row_diverges() {
    // RE-02 AC 1 and RE-03 AC 1: no row of the inventory `diverges` or is `disputed`; a planted one of each fails
    Guard::expect_none("no row diverges or is disputed", Tree::read().guard().divergent_rows());
    let book = Planted::book();
    let tests = Planted::tests();
    let coverage = Coverage::at(tests.path());
    let gaps = Planted::gaps();
    let mut rows = Planted::rows(&book);
    rows[0].verdict = Verdict::Diverges;
    rows[3].verdict = Verdict::Disputed;
    let inventory = Planted::inventory(&rows);
    let found = Guard { book: &book, inventory: &inventory, coverage: &coverage, gaps: &gaps }.divergent_rows();
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with("demo#1: the row `diverges`") && found[1].starts_with("demo#4: the row `disputed`"), "{found:?}");
}

#[test]
fn every_gaps_row_names_its_owner() {
    // RE-02 AC 2 (T34): a `refused` or `unraised` row of section 11 names an owner feature with a spec
    let features = Path::new(env!("CARGO_MANIFEST_DIR")).join(".specs/features");
    Guard::expect_none("every refusal has an owner feature with a spec", Tree::read().guard().owners_without_a_spec(&features));
}

#[test]
fn disputed_rows_are_listed_for_the_user() {
    // RE-03 AC 1 (T34): a `disputed` row is in divergences.md
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".specs/features/root-e2e/divergences.md");
    let divergences = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: unreadable: {error}", path.display()));
    Guard::expect_none("every disputed row is listed for the user", Tree::read().guard().disputed_rows_that_are_not_listed(&divergences));
}

/// A planted Book, the tests it names and the inventory of it: the rules are held on these.
struct Planted;

impl Planted {
    /// A chapter `demo` of seven blocks: a model, a listing, a model to refuse, two blocks of one
    /// file, a diagnostic and a command.
    fn book() -> Book {
        Book::from_html(
            "<section id=\"demo\" class=\"chapter\"><p>Prose.</p>\n\
             <pre data-lang=\"msl\">module A() {}</pre>\n\
             <pre data-lang=\"text\" data-cli-output=\"piperine run a.msl\">out</pre>\n\
             <pre data-lang=\"msl\">module B() {}</pre>\n\
             <!-- cli-file: m.msl -->\n<pre data-lang=\"msl\">module C() {}</pre>\n\
             <!-- cli-file: m.msl -->\n<pre data-lang=\"msl\">module D() {}</pre>\n\
             <pre data-lang=\"diag\">E0001</pre>\n\
             <pre data-lang=\"sh\">piperine new x</pre></section>"
                .to_string(),
        )
    }

    /// The tests the planted rows name, as a tree on disk: a root target declared in the manifest, and
    /// the CLI target that holds listings.
    fn tests() -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("a temporary tree");
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
            std::fs::write(path, text).expect("a planted file");
        };
        write("Cargo.toml", "[package]\nname = \"demo\"\n\n[[test]]\nname = \"book_demo\"\npath = \"tests/book/demo.rs\"\n");
        write(
            "tests/book/demo.rs",
            "#[test]\nfn runs_demo() {\n    // demo#1 demo#4 demo#5\n    model.run(overrides);\n}\n\n#[test]\nfn refuses_demo() {\n    // demo#3\n    Refusal::expect(result, \"demo#3\", code, message);\n}\n\n#[test]\nfn says_nothing() {\n    let x = 1;\n}\n",
        );
        write("crates/piperine-cli/tests/book.rs", "#[test]\nfn every_cli_listing_of_the_book_is_what_the_binary_prints() {\n}\n");
        root
    }

    /// The rows of `book` as a settled chapter would write them: the first of each, then the
    /// verdicts the planted tests hold.
    fn rows(book: &Book) -> Vec<Row> {
        let mut rows: Vec<Row> = book.blocks().iter().map(Row::first_of).collect();
        let settle = |row: &mut Row, verdict: Verdict, covered_by: &str| {
            row.verdict = verdict;
            row.covered_by = covered_by.to_string();
        };
        settle(&mut rows[0], Verdict::Run, "piperine/book_demo::runs_demo");
        settle(&mut rows[2], Verdict::Refused, "piperine/book_demo::refuses_demo");
        rows[2].gap = "L7".to_string();
        settle(&mut rows[3], Verdict::Run, "piperine/book_demo::runs_demo");
        settle(&mut rows[4], Verdict::Run, "piperine/book_demo::runs_demo");
        settle(&mut rows[5], Verdict::Holds, "piperine/book_demo::runs_demo");
        rows
    }

    /// A `GAPS.md` whose section 11 lists the planted refusal `demo#3` under the gap `L7` and holds `L7` as an entry.
    fn gaps() -> Gaps {
        Gaps::from_text("| L7 | a generic module | §8 | `generic module` | L |\n\n## 11. The Book against the binary\n\n| Book | Gap | Owner | Today |\n| ---- | --- | ----- | ----- |\n| demo#3 | L7 | `generics` | `P0001`: a generic module |\n")
    }

    /// The inventory that holds `rows`.
    fn inventory(rows: &[Row]) -> Inventory {
        Inventory::parse(&rows.iter().map(Row::line).collect::<Vec<_>>().join("\n"))
    }
}

#[test]
fn a_command_that_did_not_print_the_output_is_refused() {
    let book = Book::from_html("<section id=\"demo\" class=\"chapter\"><pre data-lang=\"sh\">piperine run op  # the point</pre><pre data-lang=\"text\" data-cli-output=\"piperine run step\">x</pre><pre data-lang=\"sh\">piperine run step\npiperine run other</pre></section>".to_string());
    let rows: Vec<Row> = book.blocks().iter().map(Row::first_of).collect();
    let fragment = |at: usize| Row { verdict: Verdict::Fragment, covered_by: "demo#2".to_string(), ..rows[at].clone() };
    let inventory = Planted::inventory(&[fragment(0), rows[1].clone(), fragment(2)]);
    let (tests, gaps) = (Planted::tests(), Planted::gaps());
    let coverage = Coverage::at(tests.path());
    let guard = Guard { book: &book, inventory: &inventory, coverage: &coverage, gaps: &gaps };
    assert_eq!(guard.command_offences(&inventory.rows()[0]), vec!["demo#1: an `sh` fragment names `demo#2`, which is not a `held` listing of one of its commands"]);
    assert_eq!(guard.command_offences(&inventory.rows()[2]), vec!["demo#3: `piperine run other` is the command of no listing of the chapter"]);
}

#[test]
fn the_guard_names_a_block_without_a_row_and_a_row_naming_no_test() {
    // RE-01 AC 3 and RE-02 AC 1, 3: each rule on a planted tree names the block it breaks
    let book = Planted::book();
    let tests = Planted::tests();
    let coverage = Coverage::at(tests.path());
    let clean = Planted::rows(&book);
    let inventory = Planted::inventory(&clean);
    let gaps = Planted::gaps();
    let guard = Guard { book: &book, inventory: &inventory, coverage: &coverage, gaps: &gaps };
    for offences in [guard.rows_against_blocks(), guard.tests_that_do_not_exist(), guard.verdicts_that_do_not_fit(), guard.run_tests_that_do_not_run(), guard.refusals_that_are_not_expected(), guard.models_split_across_tests(), guard.pending_rows(), guard.divergent_rows(), guard.section_eleven_disagreements()] {
        assert!(offences.is_empty(), "a clean planted tree breaks no rule: {offences:?}");
    }

    let broken = |change: &dyn Fn(&mut Vec<Row>)| -> Vec<Row> {
        let mut rows = clean.clone();
        change(&mut rows);
        rows
    };
    let judged = |rows: &[Row], rule: &dyn Fn(&Guard) -> Vec<String>| {
        let inventory = Planted::inventory(rows);
        rule(&Guard { book: &book, inventory: &inventory, coverage: &coverage, gaps: &gaps })
    };

    let without = broken(&|rows| {
        rows.remove(0);
    });
    let found = judged(&without, &|guard| guard.rows_against_blocks());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("demo#1: the block has no row; add\nblock\tdemo#1\t"), "the offence names the block and prints its row: {}", found[0]);

    let moved = broken(&|rows| rows[1].fingerprint = "0000000000000000".to_string());
    let found = judged(&moved, &|guard| guard.rows_against_blocks());
    assert!(found.len() == 1 && found[0].starts_with("demo#2: the block changed or moved"), "{found:?}");

    let lost = broken(&|rows| rows.push(Row { id: "demo#9".to_string(), ..rows[0].clone() }));
    let found = judged(&lost, &|guard| guard.rows_against_blocks());
    assert_eq!(found, vec!["demo#9: a row names a block the Book does not have; remove it"]);

    let nameless = broken(&|rows| {
        rows[0].covered_by = "piperine/book_demo::no_such_test".to_string();
        rows[1].covered_by = "piperine-cli/no_such_target::x".to_string();
    });
    let found = judged(&nameless, &|guard| guard.tests_that_do_not_exist());
    assert!(found.len() == 2 && found[0].starts_with("demo#1:") && found[0].contains("no top-level `fn no_such_test(`") && found[1].starts_with("demo#2:"), "{found:?}");

    let fragment = broken(&|rows| {
        rows[3].verdict = Verdict::Fragment;
        rows[3].covered_by = "demo#7".to_string();
    });
    let found = judged(&fragment, &|guard| guard.tests_that_do_not_exist());
    assert_eq!(found, vec!["demo#4: a fragment names `demo#7`, which is not a `run` or `refused` block row"]);

    let misfit = broken(&|rows| {
        rows[6].verdict = Verdict::Run;
        rows[5].verdict = Verdict::Shown;
    });
    let found = judged(&misfit, &|guard| guard.verdicts_that_do_not_fit());
    assert_eq!(found, vec!["demo#6: the verdict `shown` does not fit a `diag` block", "demo#7: the verdict `run` does not fit a `sh` block"]);

    let idle = broken(&|rows| {
        rows[0].covered_by = "piperine/book_demo::says_nothing".to_string();
        rows[2].covered_by = "piperine/book_demo::says_nothing".to_string();
    });
    let found = judged(&idle, &|guard| guard.run_tests_that_do_not_run());
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with("demo#1: its test") && found[1].starts_with("demo#1:") && found[1].contains("`.run(`"));
    let found = judged(&idle, &|guard| guard.refusals_that_are_not_expected());
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[1].starts_with("demo#3:") && found[1].contains("`Refusal::expect(`"));

    let split = broken(&|rows| rows[4].covered_by = "piperine/book_demo::refuses_demo".to_string());
    let found = judged(&split, &|guard| guard.models_split_across_tests());
    assert_eq!(found, vec!["m.msl: the blocks demo#4, demo#5 join one model but name different tests"]);
}

#[test]
fn the_gaps_guard_names_a_missing_and_an_extra_row() {
    // RE-02 AC 2: section 11 of GAPS.md against the inventory, on planted text: a row with no line, a
    // line with no row, a wrong gap, a gap that is no entry, a missing owner, a row with no gap
    let book = Planted::book();
    let tests = Planted::tests();
    let coverage = Coverage::at(tests.path());
    let clean = Planted::rows(&book);
    let inventory = Planted::inventory(&clean);
    let judged = |inventory: &Inventory, gaps: &Gaps| Guard { book: &book, inventory, coverage: &coverage, gaps }.section_eleven_disagreements();
    let section = |lines: &str| Gaps::from_text(&format!("| L7 | a generic module | §8 | x | L |\n\n## 11. The Book against the binary\n\n| Book | Gap | Owner | Today |\n| ---- | --- | ----- | ----- |\n{lines}"));

    assert!(judged(&inventory, &Planted::gaps()).is_empty(), "the planted section agrees with the planted inventory");

    let found = judged(&inventory, &section(""));
    assert_eq!(found, vec!["demo#3: section 11 has no row; add\n| demo#3 | L7 | <owner> | <what the binary does today> |"]);

    let found = judged(&inventory, &section("| demo#3 | L7 | `generics` | refused |\n| demo#9 | L7 | `generics` | refused |\n"));
    assert_eq!(found, vec!["demo#9: section 11 lists a row the inventory does not hold as refused, diverging, unraised or disputed; remove it"]);

    let found = judged(&inventory, &section("| demo#3 | L8 | `generics` | refused |\n"));
    assert_eq!(found, vec!["demo#3: the row says gap L7, section 11 says L8"]);

    let mut other = clean.clone();
    other[2].gap = "L99".to_string();
    let found = judged(&Planted::inventory(&other), &section("| demo#3 | L99 | `generics` | refused |\n"));
    assert_eq!(found, vec!["demo#3: the gap L99 is no entry of GAPS.md"]);

    let found = judged(&inventory, &section("| demo#3 | L7 | | refused |\n"));
    assert_eq!(found, vec!["demo#3: section 11 gives no owner or no `Today`"]);

    let mut nameless = clean.clone();
    nameless[5].verdict = Verdict::Diverges;
    let found = judged(&Planted::inventory(&nameless), &section("| demo#3 | L7 | `generics` | refused |\n"));
    assert_eq!(found, vec!["demo#6: a `diverges` row names its gap; the row has none"]);

    let mut taught = clean.clone();
    taught[2].gap = "-".to_string();
    let found = judged(&Planted::inventory(&taught), &section(""));
    assert!(found.is_empty(), "a refusal the Book teaches has no gap and no line: {found:?}");

    let found = judged(&inventory, &section("| demo#3 | L7 | `generics` | refused |\n| broken |\n"));
    assert_eq!(found, vec!["section 11 has a line that is not a four-cell row: | broken |"]);
}

#[test]
fn the_owner_and_disputed_rules_name_what_they_break() {
    // RE-02 AC 2 and RE-03 AC 1 (T34) on planted input: an owner with no spec, a disputed row unlisted
    let book = Planted::book();
    let tests = Planted::tests();
    let coverage = Coverage::at(tests.path());
    let features = tempfile::tempdir().expect("a features tree");
    std::fs::create_dir_all(features.path().join("generics")).expect("a feature");
    std::fs::write(features.path().join("generics/spec.md"), "# spec\n").expect("a spec");
    let rows = Planted::rows(&book);
    let inventory = Planted::inventory(&rows);

    let owned = Gaps::from_text("| L7 | a generic module | §8 | x | L |\n\n## 11. The Book against the binary\n\n| Book | Gap | Owner | Today |\n| ---- | --- | ----- | ----- |\n| demo#3 | L7 | `generics` | refused |\n");
    let guard = Guard { book: &book, inventory: &inventory, coverage: &coverage, gaps: &owned };
    assert!(guard.owners_without_a_spec(features.path()).is_empty(), "an owner with a spec is accepted");
    let nobody = Gaps::from_text("| L7 | a generic module | §8 | x | L |\n\n## 11. The Book against the binary\n\n| Book | Gap | Owner | Today |\n| ---- | --- | ----- | ----- |\n| demo#3 | L7 | `nobody` | refused |\n");
    let guard = Guard { book: &book, inventory: &inventory, coverage: &coverage, gaps: &nobody };
    let found = guard.owners_without_a_spec(features.path());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("demo#3: section 11 names the owner `nobody`, which has no spec"), "{found:?}");

    let mut disputed = rows.clone();
    disputed[0].verdict = Verdict::Disputed;
    let inventory = Planted::inventory(&disputed);
    let guard = Guard { book: &book, inventory: &inventory, coverage: &coverage, gaps: &owned };
    let found = guard.disputed_rows_that_are_not_listed("nothing is listed here");
    assert_eq!(found, vec![format!("{}: a `disputed` row is listed for the user; add it to divergences.md", disputed[0].id)]);
    assert!(guard.disputed_rows_that_are_not_listed(&format!("| {} | listed |", disputed[0].id)).is_empty());
}

/// The names the explicit model removed. A listing or a sentence of the Book uses none of them.
const REMOVED_NAMES: [&str; 7] = ["Unknown", "known_or", "known()", "is_known", "level(", ".high()", "maybe"];

#[test]
fn the_book_uses_no_removed_name() {
    // EU-18 AC 3: no block and no sentence of the Book uses `Unknown`, `known_or`, `known()`, `is_known`,
    // `level(`, `high()` or `maybe`. The two listings that were the earlier front end's refusal of a plain
    // `analog` read (`E0150`, welcome#19 and the buck's) print what the binary prints now, so there is no exception.
    let book = Book::read();
    let mut found = Vec::new();
    for block in book.blocks() {
        for name in REMOVED_NAMES {
            if block.text().contains(name) {
                found.push(format!("{}: the block uses `{name}`", block.id()));
            }
        }
    }
    for chapter in book.chapters() {
        for sentence in book.sentences(&chapter) {
            for name in REMOVED_NAMES {
                if sentence.text().contains(name) {
                    found.push(format!("{chapter}: the sentence uses `{name}`: {}", sentence.text()));
                }
            }
        }
    }
    assert!(found.is_empty(), "the Book still uses removed names:\n  {}", found.join("\n  "));
    // the control: a text that uses one is found
    assert!(REMOVED_NAMES.iter().any(|name| "x.known_or(0)".contains(name)), "the list names `known_or`");
}

#[test]
fn every_listing_that_does_not_run_names_its_gap() {
    // EU-18 AC 5: a listing that cannot run yet (a `refused` block, an `unraised` row) names a gap that
    // GAPS.md holds; the refusal itself is asserted by its test (`refused_rows_name_tests_that_expect_their_refusal`),
    // so the row fails loud when the listing starts to run or stops matching
    let tree = Tree::read();
    let mut offences = Vec::new();
    // faulty models the Book teaches are refused by design and have no gap (GAPS.md section 11 says so)
    const REFUSED_BY_DESIGN: [&str; 5] = ["packages#43", "errors#3", "errors#19", "simulation#9", "spice-bsim#34"];
    for row in tree.inventory.rows().iter().filter(|row| matches!(row.verdict, Verdict::Refused | Verdict::Unraised) && !REFUSED_BY_DESIGN.contains(&row.id.as_str())) {
        if row.gap == "-" {
            offences.push(format!("{}: a `{}` row names no gap", row.id, row.verdict.word()));
        } else if !tree.gaps.has_entry(&row.gap) {
            offences.push(format!("{}: the gap {} is no entry of GAPS.md", row.id, row.gap));
        }
    }
    assert!(offences.is_empty(), "{}", offences.join("\n  "));

}

/// Plants a crate's test target as a directory, `tests/<target>/main.rs` and `<module>.rs`.
struct DirectoryTarget;

impl DirectoryTarget {
    /// A tree holding `crates/piperine-cli/tests/commands/run.rs` with one test function.
    fn planted() -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("a temporary tree");
        let directory = root.path().join("crates/piperine-cli/tests/commands");
        std::fs::create_dir_all(&directory).expect("a target directory");
        std::fs::write(directory.join("main.rs"), "mod run;\n").expect("a planted main");
        std::fs::write(directory.join("run.rs"), "#[test]\nfn prints_the_table() {\n    let x = 1;\n}\n").expect("a planted module");
        root
    }
}

#[test]
fn a_test_of_a_directory_target_resolves_through_its_module() {
    let tree = DirectoryTarget::planted();
    let found = Coverage::at(tree.path()).resolve("piperine-cli/commands::run::prints_the_table").expect("the module's test resolves");
    assert!(found.body().contains("let x = 1;"), "{}", found.body());
}

#[test]
fn a_missing_module_or_function_of_a_directory_target_fails() {
    let tree = DirectoryTarget::planted();
    let coverage = Coverage::at(tree.path());
    let module = coverage.resolve("piperine-cli/commands::absent::prints_the_table").err().expect("a missing module fails");
    assert!(module.contains("unreadable"), "{module}");
    let function = coverage.resolve("piperine-cli/commands::run::absent").err().expect("a missing function fails");
    assert!(function.contains("no top-level"), "{function}");
}

/// A root target whose `main.rs` declares modules, as `tests/book/main.rs` does.
struct RootDirectoryTarget;

impl RootDirectoryTarget {
    /// A tree holding `tests/book/main.rs` and `tests/book/chapter.rs` with one test function, the target declared in the manifest.
    fn planted() -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("a temporary tree");
        let directory = root.path().join("tests/book");
        std::fs::create_dir_all(&directory).expect("a target directory");
        std::fs::write(root.path().join("Cargo.toml"), "[package]\nname = \"demo\"\n\n[[test]]\nname = \"book\"\npath = \"tests/book/main.rs\"\n").expect("a planted manifest");
        std::fs::write(directory.join("main.rs"), "mod chapter;\n").expect("a planted main");
        std::fs::write(directory.join("chapter.rs"), "#[test]\nfn prints_the_table() {\n    let x = 1;\n}\n").expect("a planted module");
        root
    }
}

#[test]
fn a_test_of_a_root_main_target_resolves_through_its_module() {
    let tree = RootDirectoryTarget::planted();
    let found = Coverage::at(tree.path()).resolve("piperine/book::chapter::prints_the_table").expect("the module's test resolves");
    assert!(found.body().contains("let x = 1;"), "{}", found.body());
}

#[test]
fn a_missing_module_or_function_of_a_root_main_target_fails() {
    let tree = RootDirectoryTarget::planted();
    let coverage = Coverage::at(tree.path());
    let module = coverage.resolve("piperine/book::absent::prints_the_table").err().expect("a missing module fails");
    assert!(module.contains("unreadable"), "{module}");
    let function = coverage.resolve("piperine/book::chapter::absent").err().expect("a missing function fails");
    assert!(function.contains("no top-level"), "{function}");
}

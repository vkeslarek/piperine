//! Scope: the mechanical half of the rubric of book-excellence (spec.md, "The rubric for excellent"): the Goal box
//! says what the reader can do, will have done and what the chapter prepares; a chapter closes with a hand-over;
//! the voice rules; no `Status` callout; no paragraph over 130 words; no output drawn by hand; only file trees are
//! `shown`; the converter chapters hold one `PowerStage`; no chapter of Part 1 comes before one it needs.
//! `tests/book/rubric_allowances.tsv` lists the chapters not held to it yet, one id a line. It only shrinks: a
//! chapter that meets every rule and is still listed fails.

use std::path::Path;

use crate::support;

use piperine_language_fixtures::book_assembly::BookAssembly;
use support::book::Book;
use support::inventory::{Inventory, Verdict};

/// The chapters of Part 6 and the appendix, which take only the voice and output rules.
const REFERENCE: [&str; 11] = ["cheatsheet", "core-std", "cli", "host", "solver", "pom", "compiler", "structure", "abi", "spice-reference", "coming-from"];

/// The chapters that carry the converter.
const CONVERTER: [&str; 3] = ["mixed", "converter", "mcu-measure"];

/// The stage of the `supply` package the converter chapters place: its module and the two aliases of it.
const STAGES: [&str; 3] = ["PowerStage", "FastStage", "SlowStage"];

/// The chapters of Part 1, each with those its contract names as "before".
const BEFORE: [(&str, &[&str]); 13] = [
    ("welcome", &[]),
    ("language", &["welcome"]),
    ("values", &["welcome", "language"]),
    ("natures", &["welcome", "values"]),
    ("modules", &["natures"]),
    ("types", &["values", "modules"]),
    ("analog", &["natures", "modules", "types"]),
    ("digital", &["values", "types"]),
    ("mixed", &["analog", "digital"]),
    ("simulation", &["mixed"]),
    ("analyses", &["simulation"]),
    ("errors", &["welcome", "simulation"]),
    ("packages", &["welcome", "simulation"]),
];

/// The last chapter of each part before the reference: it may say what it closes instead of what it prepares.
const LAST_OF_PART: [&str; 5] = ["packages", "converter", "spice-lines", "mcu-targets", "device-authoring"];

/// A title that keeps a "just" the word rule refuses elsewhere: the user approved "Just enough types" as a title style.
const APPROVED_TITLE: (&str, &str) = ("types", "just enough types");

/// One chapter as the rules read it.
struct Chapter<'a> {
    id: &'a str,
    html: &'a str,
}

impl<'a> Chapter<'a> {
    /// The most words a paragraph holds.
    const WORDS: usize = 130;
    /// The phrases of R8 and the sentences about the project's state, in lower case.
    const PHRASES: [&'static str; 8] = ["you do not need to know", "do not worry", "simply", "obviously", "of course", "easy", "exists and is growing", "not run yet"];
    /// What follows "just" when it is a place or a time and no softener.
    const AFTER_JUST: [&'static str; 8] = ["before", "after", "above", "below", "under", "over", "as", "past"];
    /// What precedes "just" when it says when: "has just crossed", "was just accepted".
    const BEFORE_JUST: [&'static str; 2] = ["has", "was"];
    /// What precedes "today" when it says when something happens and not how far the project has come.
    const BEFORE_TODAY: [&'static str; 2] = ["names", "simulate"];

    /// `html` without its code blocks.
    fn prose(&self) -> String {
        let mut rest = self.html;
        let mut prose = String::new();
        while let Some(open) = rest.find("<pre") {
            prose.push_str(&rest[..open]);
            rest = rest[open..].split_once("</pre>").map_or("", |(_, after)| after);
        }
        prose.push_str(rest);
        prose
    }

    /// The text a reader sees of `html`: tags removed, whitespace collapsed.
    fn plain(html: &str) -> String {
        let mut text = String::new();
        let mut inside = false;
        for character in html.chars() {
            match character {
                '<' => inside = true,
                '>' => inside = false,
                _ if !inside => text.push(character),
                _ => {}
            }
        }
        text.replace("&nbsp;", " ").split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// R1: the Goal box and its three clauses.
    fn contract(&self) -> Option<String> {
        let Some((_, after)) = self.html.split_once("class=\"callout goal\"") else { return Some(format!("{}: no Goal box", self.id)) };
        let goal = Self::plain(&format!("<div{}", after.split_once("</div>").map_or(after, |(goal, _)| goal)));
        let missing: Vec<&str> = [
            ("what the reader can already do (\"You can already\" or \"You need\")", goal.contains("You can already") || goal.contains("You need")),
            ("\"By the end of this chapter\"", goal.contains("By the end of this chapter")),
            ("what it prepares (\"prepares\")", goal.contains("prepares") || (LAST_OF_PART.contains(&self.id) && goal.contains("It closes"))),
        ]
        .into_iter()
        .filter(|(_, held)| !held)
        .map(|(clause, _)| clause)
        .collect();
        (!missing.is_empty()).then(|| format!("{}: the Goal box lacks {}", self.id, missing.join(" and ")))
    }

    /// R2: the last section hands over.
    fn hand_over(&self) -> Option<String> {
        let last = self.html.rsplit_once("<h3>").and_then(|(_, after)| after.split_once("</h3>")).map(|(title, _)| Self::plain(title).to_lowercase());
        let closes = last.is_some_and(|title| title.contains("where this goes") || title.contains("what comes next"));
        (!closes).then(|| format!("{}: the last section is not \"Where this goes\" or \"What comes next\"", self.id))
    }

    /// R8: the phrases, the `Status` callout and the long paragraphs.
    fn voice(&self) -> Vec<String> {
        let prose = self.prose();
        let mut offences = Vec::new();
        let mut text = Self::plain(&prose).to_lowercase();
        if self.id == APPROVED_TITLE.0 {
            text = text.replace(APPROVED_TITLE.1, " ");
        }
        let words: Vec<&str> = text.split(|character: char| !(character.is_alphanumeric() || character == '\'')).filter(|word| !word.is_empty()).collect();
        let spoken = format!(" {} ", words.join(" "));
        for phrase in Self::PHRASES {
            if spoken.contains(&format!(" {phrase} ")) {
                offences.push(format!("{}: says \"{phrase}\"", self.id));
            }
        }
        let follows = |at: usize, earlier: &[&str]| at.checked_sub(1).is_some_and(|previous| earlier.contains(&words[previous]));
        let softens = |at: usize| words.get(at + 1).is_none_or(|next| !Self::AFTER_JUST.contains(next)) && !follows(at, &Self::BEFORE_JUST);
        if (0..words.len()).any(|at| words[at] == "just" && softens(at)) {
            offences.push(format!("{}: says \"just\"", self.id));
        }
        if (0..words.len()).any(|at| words[at] == "today" && !follows(at, &Self::BEFORE_TODAY)) {
            offences.push(format!("{}: says \"today\"", self.id));
        }
        if self.html.contains("class=\"callout status\"") {
            offences.push(format!("{}: has a `Status` callout", self.id));
        }
        offences.extend(self.long_paragraphs(&prose));
        offences
    }

    /// Is the paragraph a list of names: `code` spans and the punctuation between them, and no sentence?
    fn lists_names(paragraph: &str) -> bool {
        let mut pieces = paragraph.split("<code>");
        let lead = pieces.next().unwrap_or_default();
        let between = pieces.map(|piece| piece.split_once("</code>").map_or(piece, |(_, after)| after));
        std::iter::once(lead).chain(between).all(|piece| !Self::plain(piece).chars().any(char::is_alphanumeric))
    }

    /// The paragraphs over `WORDS` words; a list of names is no paragraph of prose.
    fn long_paragraphs(&self, prose: &str) -> Vec<String> {
        prose
            .split("<p")
            .skip(1)
            .filter(|piece| piece.starts_with(['>', ' ']))
            .filter_map(|piece| piece.split_once("</p>").map(|(paragraph, _)| format!("<p{paragraph}")))
            .filter(|paragraph| !Self::lists_names(paragraph))
            .map(|paragraph| Self::plain(&paragraph))
            .filter(|text| text.split_whitespace().count() > Self::WORDS)
            .map(|text| format!("{}: a paragraph of {} words begins \"{}\"", self.id, text.split_whitespace().count(), text.chars().take(60).collect::<String>()))
            .collect()
    }

    /// R6: a stream drawn by hand.
    fn drawn(&self) -> Vec<String> {
        self.html
            .split("<pre data-lang=\"")
            .skip(1)
            .filter_map(|block| block.split_once('>').map(|(_, body)| body))
            .filter(|body| body.trim_start().lines().next().is_some_and(|first| first.starts_with("stream ") && first.contains(", written by")))
            .map(|_| format!("{}: a block draws a stream by hand (\"stream <name>, written by\")", self.id))
            .collect()
    }

    /// The text of the module `PowerStage` as the chapter declares it, to its closing brace at the start of a line.
    fn power_stage(&self) -> Option<&'a str> {
        let at = self.html.find("module PowerStage")?;
        let module = &self.html[at..];
        Some(module.split_once("\n}").map_or(module, |(body, _)| body))
    }

    /// Does the chapter import a stage of the `supply` package (`use supply::..;`)?
    fn imports_stage(&self) -> bool {
        self.html
            .split("use supply::")
            .skip(1)
            .filter_map(|after| after.split_once(';'))
            .any(|(items, _)| items.split(|character: char| !(character.is_alphanumeric() || character == '_')).any(|item| STAGES.contains(&item)))
    }
}

/// The rules over one Book, its inventory and its allowances.
struct Rubric<'a> {
    book: &'a Book,
    inventory: &'a Inventory,
    allowances: Vec<&'a str>,
}

impl<'a> Rubric<'a> {
    /// The ids an allowance file lists.
    fn allowances(text: &str) -> Vec<&str> {
        text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect()
    }

    /// The chapters the Book has a text for.
    fn chapters(&self) -> Vec<Chapter<'_>> {
        BookAssembly::sections(self.book.html()).into_iter().map(|(id, html)| Chapter { id, html }).collect()
    }

    /// The offences of `rule` in the chapters that are held to it.
    fn held(&self, rule: impl Fn(&Chapter) -> Vec<String>) -> Vec<String> {
        self.chapters().iter().filter(|chapter| !self.allowances.contains(&chapter.id)).flat_map(rule).collect()
    }

    fn contract(chapter: &Chapter) -> Vec<String> {
        if REFERENCE.contains(&chapter.id) {
            return Vec::new();
        }
        chapter.contract().into_iter().chain(chapter.hand_over()).collect()
    }

    fn voice(chapter: &Chapter) -> Vec<String> {
        chapter.voice().into_iter().chain(chapter.drawn()).collect()
    }

    /// The blocks of a chapter, file trees apart, that nothing classifies: those with no row and those whose row
    /// says `shown` or `pending`. A row is found by the block's text, its own id first, so a block that moved
    /// keeps its verdict.
    fn shown(&self, chapter: &Chapter) -> Vec<String> {
        let rows = self.inventory.blocks();
        self.book
            .blocks()
            .iter()
            .filter(|block| block.id().chapter == chapter.id && !(block.text().contains('\u{251c}') || block.text().contains('\u{2514}')))
            .filter_map(|block| {
                let id = block.id().to_string();
                let fingerprint = block.fingerprint().to_string();
                let same_text = || rows.iter().filter(|row| row.fingerprint == fingerprint);
                match same_text().find(|row| row.id == id).or_else(|| same_text().next()) {
                    None => Some(format!("{id}: the block has no row and is no file tree")),
                    Some(row) if matches!(row.verdict, Verdict::Shown | Verdict::Pending) => Some(format!("{id}: the block is only `shown` and is no file tree")),
                    Some(_) => None,
                }
            })
            .collect()
    }

    /// The converter chapters held to the rubric declare the same `PowerStage`, or import a stage of `supply`.
    fn one_family(&self) -> Vec<String> {
        let chapters = self.chapters();
        let held: Vec<&Chapter> = chapters.iter().filter(|chapter| CONVERTER.contains(&chapter.id) && !self.allowances.contains(&chapter.id)).collect();
        let first = chapters.iter().filter(|chapter| CONVERTER.contains(&chapter.id)).filter_map(Chapter::power_stage).next();
        held.into_iter()
            .filter_map(|chapter| match chapter.power_stage() {
                None if chapter.imports_stage() => None,
                None => Some(format!("{}: declares no `PowerStage` and imports no stage of `supply`", chapter.id)),
                Some(text) if Some(text) != first => Some(format!("{}: its `PowerStage` is another text", chapter.id)),
                Some(_) => None,
            })
            .collect()
    }

    /// The chapters of Part 1 the order places after a chapter that needs them.
    fn out_of_order(order: &[String]) -> Vec<String> {
        let place = |id: &str| order.iter().position(|listed| listed == id);
        BEFORE
            .iter()
            .flat_map(|(chapter, before)| before.iter().map(move |needed| (*chapter, *needed)))
            .filter(|(chapter, needed)| !matches!((place(needed), place(chapter)), (Some(needed), Some(chapter)) if needed < chapter))
            .map(|(chapter, needed)| format!("{chapter}: needs `{needed}`, which does not come before it"))
            .collect()
    }

    /// The entries of the allowance list that no longer allow anything: no chapter, or one that meets every rule.
    fn stale_allowances(&self, order: &[String]) -> Vec<String> {
        let chapters = self.chapters();
        self.allowances
            .iter()
            .filter_map(|id| {
                if !order.iter().any(|listed| listed == id) {
                    return Some(format!("{id}: the allowance names no chapter of order.txt"));
                }
                let chapter = chapters.iter().find(|chapter| chapter.id == *id)?;
                let mut offences = Self::contract(chapter);
                offences.extend(Self::voice(chapter));
                offences.extend(self.shown(chapter));
                offences.is_empty().then(|| format!("{id}: the chapter meets the rubric; remove it from rubric_allowances.tsv"))
            })
            .collect()
    }

    fn expect_none(rule: &str, offences: Vec<String>) {
        assert!(offences.is_empty(), "{rule}:\n  {}", offences.join("\n  "));
    }
}

/// The repository's Book, inventory, order and allowances.
struct Tree {
    book: Book,
    inventory: Inventory,
    order: Vec<String>,
    allowances: String,
}

impl Tree {
    fn read() -> Tree {
        let read = |path: &str| std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap_or_else(|error| panic!("{path}: {error}"));
        Tree { book: Book::read(), inventory: Inventory::read(), order: BookAssembly::order(&read("docs/book/order.txt")), allowances: read("tests/book/rubric_allowances.tsv") }
    }

    fn rubric(&self) -> Rubric<'_> {
        Rubric { book: &self.book, inventory: &self.inventory, allowances: Rubric::allowances(&self.allowances) }
    }
}

#[test]
fn every_chapter_opens_with_its_contract_and_closes_with_a_hand_over() {
    let tree = Tree::read();
    Rubric::expect_none("the contract of a chapter", tree.rubric().held(Rubric::contract));
}

#[test]
fn the_voice_rules_hold_in_every_chapter() {
    let tree = Tree::read();
    Rubric::expect_none("the voice of the Book", tree.rubric().held(Rubric::voice));
}

#[test]
fn only_file_trees_are_shown_in_a_chapter_held_to_the_rubric() {
    let tree = Tree::read();
    let rubric = tree.rubric();
    Rubric::expect_none("no block is only shown", rubric.held(|chapter| rubric.shown(chapter)));
}

#[test]
fn the_converter_is_one_family() {
    let tree = Tree::read();
    Rubric::expect_none("one PowerStage", tree.rubric().one_family());
}

#[test]
fn no_chapter_comes_before_one_it_needs() {
    Rubric::expect_none("the order of Part 1", Rubric::out_of_order(&Tree::read().order));
}

#[test]
fn the_allowance_list_only_shrinks() {
    let tree = Tree::read();
    Rubric::expect_none("the allowance list", tree.rubric().stale_allowances(&tree.order));
}

/// A chapter that meets every rule.
const MET: &str = "<section id=\"demo\" class=\"chapter\"><div class=\"callout goal\"><p><strong>You can already</strong> run a file. <strong>By the end of this chapter</strong> you have a filter. <strong>It prepares</strong> the next.</p></div><h3>Where this goes</h3><p>Next, just before the end, a second filter.</p></section>";

/// What the rules find in the planted chapter `html`, with the rows `rows` and the allowances `allowances`.
struct Planted;

impl Planted {
    fn judged(html: &str, rows: &str, allowances: &str, rule: impl Fn(&Rubric) -> Vec<String>) -> Vec<String> {
        let book = Book::from_html(html.to_string());
        let inventory = Inventory::parse(rows);
        rule(&Rubric { book: &book, inventory: &inventory, allowances: Rubric::allowances(allowances) })
    }

    fn every(rubric: &Rubric) -> Vec<String> {
        rubric.held(|chapter| Rubric::contract(chapter).into_iter().chain(Rubric::voice(chapter)).chain(rubric.shown(chapter)).collect())
    }
}

#[test]
fn a_planted_break_of_each_rule_is_found() {
    assert_eq!(Planted::judged(MET, "", "", Planted::every), Vec::<String>::new());
    let broken = |from: &str, to: &str| Planted::judged(&MET.replace(from, to), "", "", Planted::every);
    assert_eq!(broken("It prepares", "It leads to"), ["demo: the Goal box lacks what it prepares (\"prepares\")"]);
    assert_eq!(broken("callout goal", "callout note"), ["demo: no Goal box"]);
    assert_eq!(broken("Where this goes", "The end"), ["demo: the last section is not \"Where this goes\" or \"What comes next\""]);
    assert_eq!(broken("Next, just before", "It is simply, just"), ["demo: says \"simply\"", "demo: says \"just\""]);
    assert_eq!(broken("Next, just before", "It has just run, as main names today, just before"), Vec::<String>::new());
    assert_eq!(broken("a second filter.", "a second filter today."), ["demo: says \"today\""]);
    assert_eq!(broken("a second filter.", &format!("</p><p>{}", "<code>name</code>, ".repeat(131))), Vec::<String>::new(), "a list of names is no prose");
    assert_eq!(broken("It prepares", "It closes"), ["demo: the Goal box lacks what it prepares (\"prepares\")"], "`demo` is the last of no part");
    assert_eq!(broken("<h3>", "<div class=\"callout status\"></div><h3>"), ["demo: has a `Status` callout"]);
    assert_eq!(broken("a second filter.", &"word ".repeat(131)).len(), 1);
    let drawn = "stream line, written by top\n0 1";
    let held = format!("block\tdemo#1\t{}\tholds\t-\t-\t-", support::book::Fingerprint::of(drawn));
    assert_eq!(Planted::judged(&MET.replace("<h3>", &format!("<pre data-lang=\"text\">{drawn}</pre><h3>")), &held, "", Planted::every), ["demo: a block draws a stream by hand (\"stream <name>, written by\")"]);

    let listed = MET.replace("<h3>", "<pre data-lang=\"sh\">ls</pre><pre data-lang=\"text\">a/\n\u{2514}\u{2500}\u{2500} b</pre><h3>");
    let row = |id: &str, text: &str, verdict: &str| format!("block\t{id}\t{}\t{verdict}\t-\t-\t-", support::book::Fingerprint::of(text));
    let rows = &[row("demo#1", "ls", "shown"), row("demo#2", "a/\n\u{2514}\u{2500}\u{2500} b", "shown")].join("\n");
    assert_eq!(Planted::judged(&listed, "", "", Planted::every), ["demo#1: the block has no row and is no file tree"]);
    let moved = row("gone#7", "ls", "holds");
    assert_eq!(Planted::judged(&listed, &moved, "", Planted::every), Vec::<String>::new(), "a moved block keeps its verdict");
    assert_eq!(Planted::judged(&listed, rows, "", Planted::every), ["demo#1: the block is only `shown` and is no file tree"]);
    assert_eq!(Planted::judged(&listed, rows, "demo", Planted::every), Vec::<String>::new(), "a listed chapter is not held");

    let order = ["demo".to_string()];
    assert_eq!(Planted::judged(MET, "", "demo\ngone", |rubric| rubric.stale_allowances(&order)), ["demo: the chapter meets the rubric; remove it from rubric_allowances.tsv", "gone: the allowance names no chapter of order.txt"]);
}

#[test]
fn a_planted_second_power_stage_and_a_planted_disorder_are_found() {
    let chapter = |id: &str, gain: u8| format!("<section id=\"{id}\" class=\"chapter\"><pre data-lang=\"msl\">module PowerStage(p: Electrical) {{\n    k: f64 = {gain}.0;\n}}</pre></section>");
    let same = chapter("mixed", 1) + &chapter("converter", 1);
    assert_eq!(Planted::judged(&same, "", "", |rubric| rubric.one_family()), Vec::<String>::new());
    let other = chapter("mixed", 1) + &chapter("converter", 2) + "<section id=\"mcu-measure\" class=\"chapter\"></section>";
    assert_eq!(Planted::judged(&other, "", "", |rubric| rubric.one_family()), ["converter: its `PowerStage` is another text", "mcu-measure: declares no `PowerStage` and imports no stage of `supply`"]);
    let importing = chapter("mixed", 1) + "<section id=\"mcu-measure\" class=\"chapter\"><pre data-lang=\"msl\">use supply::{FastStage, Vdc};</pre></section>";
    assert_eq!(Planted::judged(&importing, "", "", |rubric| rubric.one_family()), Vec::<String>::new());
    let unrelated = importing.replace("FastStage, Vdc", "Resistor, Vdc");
    assert_eq!(Planted::judged(&unrelated, "", "", |rubric| rubric.one_family()), ["mcu-measure: declares no `PowerStage` and imports no stage of `supply`"]);

    let order: Vec<String> = BEFORE.iter().map(|(id, _)| id.to_string()).rev().collect();
    assert!(Rubric::out_of_order(&order).contains(&"language: needs `welcome`, which does not come before it".to_string()));
}

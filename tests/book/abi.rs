//! Scope: chapter 18 of the Book, "The device ABI": the resistor and
//! the D flip-flop the chapter shows in MSL, compiled and run through `piperine::`, with the values the
//! chapter states about them (a divider of 1 kOhm and 2 kOhm across 3 V holds 2 V, the flip-flop's output
//! starts low and takes its input at the rising edge), the devices it follows through every phase, and the guards of
//! its outline, its vocabulary and its order. Its `rust` listings are regions of `piperine-abi` (`abi_structures`),
//! its tables are held in `abi_reference` and the table "What your MSL becomes" in `abi_msl_rows`. Each test opens
//! with the inventory ids it holds, from `tests/book/inventory.tsv`.

use crate::support;

use std::collections::BTreeMap;

use piperine::TableCell;
use piperine_abi::caller::DeviceHandle;
use piperine_abi::layout::{BIT, BYTE, F64};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::specification::{LeastDelay, 
    CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification,
    FunctionSpecification, LimitSpecification, Linkage, OperatingPointVariableSpecification, Read, ReactionSpecification, ShapeTables,
    SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, TraceSpecification, Write,
};
use piperine_abi::shape::view::ShapeView;
use support::book::Book;
use support::chapter::Chapter;
use support::faulty::Faulty;
use support::followed::FollowedThrough;
use support::spies::CallLog;
use support::inventory::{Row, Verdict};
use support::rust_listing::HeldText;
use support::shape_text::ShapeText;

use crate::listing_guard::{ListingGuard, Planted, Tree};

#[test]
fn two_resistors_of_one_shape_divide_a_source_by_their_values() {
    // abi#1 (run): `Resistor`, `i(p, n) +> v(p, n) / r`; abi~f4c47309 (holds): "Run the operating point
    // and the middle node sits at 2 V": 1 kΩ and 2 kΩ in series across a 3 V source
    let chapter = Chapter::read();
    let after = "module Vdc(p: Electrical) { dc: f64 = 1.0; }\nanalog for Vdc { v(p) +> dc; }\nmodule Top() { signal vin: Electrical; signal mid: Electrical; let s = Vdc(vin) { dc: 3.0 }; let a = Resistor(vin, mid) { r: 1k }; let b = Resistor(mid, gnd) { r: 2k }; }\n";
    let ran = chapter.wrapped("resistor.msl", "", "abi#1", after).run(Faulty::operating_point_of("Top")).unwrap_or_else(|failure| panic!("{failure}"));
    assert!((ran.signal("Top.mid") - 2.0).abs() < 1e-9, "3 V * 2k / (1k + 2k): {}", ran.signal("Top.mid"));
    assert!((ran.signal("Top.vin") - 3.0).abs() < 1e-9, "the source holds its node: {}", ran.signal("Top.vin"));
}

#[test]
fn the_flip_flop_starts_low_and_takes_its_input_at_the_rising_edge() {
    // abi#3 (run): `Dff`, `on clk.rise() { q <- d; }` with `out q: Bit = false`; abi~a5680dbb (holds): "q
    // starts low, and after the edge it is high": the clock rises at 1 us with d high
    let chapter = Chapter::read();
    let after = "module Top() { signal clk: Bit = false; signal d: Bit = true; signal q: Bit; let f = Dff(clk, d, q); }\ndigital for Top { on at(1u) { clk <- true; } }\n";
    let overrides = piperine::RequestOverrides { print_step: Some(1e-6), ..Faulty::transient_of_top(3e-6, None) };
    let ran = chapter.wrapped("dff.msl", "", "abi#3", after).run(overrides).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(ran.cell(0, "Top.q"), &TableCell::Bool(false), "q starts low");
    let last = ran.table.rows.len() - 1;
    assert_eq!(ran.cell(last, "Top.q"), &TableCell::Bool(true), "q took d at the edge");
}

#[test]
fn the_abi_chapter_describes_the_unreleased_contract() {
    // EU-18 AC 6: the chapter says the contract is still major 1 and unreleased (it changes in place until the
    // first release), and describes the layouts without a flag byte: `BIT` one `BOOL`, `Option` a presence
    // field and a payload, `Logic<N>` two planes, a drive pin with a plain `driving` byte, one `commit`
    let book = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/book/content.html")).expect("the Book");
    let start = book.find("<section id=\"abi\"").expect("chapter abi");
    let chapter = &book[start..start + book[start..].find("</section>").expect("a chapter closes")];
    for fact in ["<strong>major 1</strong> and is <strong>unreleased</strong>", "it changes in place", "<code>v: BOOL</code> at offset 0: size 1, alignment 1", "A <code>BOOL</code> presence field, then the layout of <code>T</code>", "Two fields of the leaf of <code>UInt&lt;N&gt;</code>", "<code>driving: BOOL</code>", "There is one <code>commit</code>, and a field is <code>{ name, leaf, offset, count }</code>"] {
        assert!(chapter.contains(fact), "the ABI chapter lacks {fact}");
    }
    for gone in ["known byte", "commit_with", "HAS_KNOWN", "known: 1"] {
        assert!(!chapter.contains(gone), "the ABI chapter still says {gone}");
    }
}

#[test]
fn no_listing_of_the_abi_chapters_is_only_shown() {
    // ABI-18 AC 4: every block of the two chapters runs or is held; none is shown, pending or refused
    ListingGuard::expect_none("no listing of the ABI chapters is only shown", Tree::read().guard().listings_only_shown());

    // a planted chapter: its command is `shown`, and a region whose row falls back to `shown` or `pending` is found
    let planted = Planted::clean();
    assert_eq!(planted.judged(&planted.rows, &|guard| guard.listings_only_shown()), vec!["demo#4: the `sh` block is `shown`; a listing of this chapter runs or is held"]);
    let mut waiting = planted.rows.clone();
    waiting[1].verdict = Verdict::Pending;
    waiting.pop();
    let found = planted.judged(&waiting, &|guard| guard.listings_only_shown());
    assert_eq!(found, vec!["demo#2: the `rust` block is `pending`; a listing of this chapter runs or is held", "demo#4: the block has no row"]);
    // the verdicts fit: a region runs and is never only shown, a pinned block is held, a plain `rust` block is shown
    let (region, pinned) = (&planted.book.blocks()[0], &planted.book.blocks()[2]);
    assert!(Verdict::Run.fits(region) && !Verdict::Shown.fits(region) && !Verdict::Held.fits(region), "a region runs");
    assert!(Verdict::Held.fits(pinned) && !Verdict::Shown.fits(pinned) && !Verdict::Run.fits(pinned), "a pinned block is held");
    assert_eq!(Row::first_of(region).verdict, Verdict::Pending, "a region waits for its test");
    let plain = Book::from_html("<section id=\"demo\" class=\"chapter\"><pre data-lang=\"rust\">let x = 1;</pre></section>".to_string());
    assert!(Verdict::Shown.fits(&plain.blocks()[0]) && !Verdict::Run.fits(&plain.blocks()[0]) && !Verdict::Held.fits(&plain.blocks()[0]), "a plain block is shown");
}

#[test]
fn the_chapters_use_no_condescending_phrase() {
    // ABI-20: none of the nine phrases, in a sentence or in a block, whatever its case
    ListingGuard::expect_none("the chapters use no condescending phrase", Tree::read().guard().condescending_phrases());

    let planted = Planted::clean();
    assert!(planted.judged(&planted.rows, &|guard| guard.condescending_phrases()).is_empty(), "the planted chapter talks down to nobody");
    let chapter = Planted::CHAPTER.replace("Its level is a method.", "Its level is, of course, a method. Obviously.").replace("/// The level.", "/// The level, as in Rust.");
    let rude = Planted::with_chapter(&chapter);
    let found = rude.judged(&rude.rows, &|guard| guard.condescending_phrases());
    assert_eq!(found, vec!["demo: the sentence \"Its level is, of course, a method.\" says \"of course\"", "demo: the sentence \"Obviously.\" says \"obviously\"", "demo#2: the block says \"as in rust\""]);
    assert_eq!(ListingGuard::PHRASES.len(), 9, "the nine phrases of ABI-20");
}

/// A chapter of the Book that teaches the device ABI, with the heading at which each of its four parts begins.
struct ManualOrder {
    /// The id of the chapter.
    chapter: &'static str,
    /// The headings of the concepts, the examples, the structures and the reference, in the order a chapter gives them.
    parts: [&'static str; 4],
}

impl ManualOrder {
    /// The chapters that teach the device ABI.
    const CHAPTERS: [ManualOrder; 2] = [
        ManualOrder { chapter: "abi", parts: ["What a device is", "Two devices to keep in mind", "The data types", "Reference"] },
        ManualOrder { chapter: "device-authoring", parts: ["Three ideas before any code", "A resistor by hand", "The builder", "The seventeen attributes"] },
    ];

    /// The positions of the four headings in the text of the chapter, or the heading that is not there.
    fn positions(&self, chapter_text: &str) -> Result<Vec<usize>, String> {
        self.parts.iter().map(|heading| chapter_text.find(&format!(">{heading}</h")).ok_or_else(|| format!("{}: the heading `{heading}` is missing", self.chapter))).collect()
    }
}

#[test]
fn the_chapters_follow_the_manual_order() {
    // ABI-17 AC 1: the chapters `abi` and `device-authoring` follow each other in the Book, and each gives concepts,
    // then examples, then structures, then the reference
    let book = Book::read();
    let chapters = book.chapters();
    let first = chapters.iter().position(|id| id == "abi").expect("the chapter abi");
    assert_eq!(chapters[first + 1], "device-authoring", "the chapter after `abi`");
    let html = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/book/content.html")).expect("the Book's text");
    for order in ManualOrder::CHAPTERS {
        let start = html.find(&format!("<section id=\"{}\"", order.chapter)).unwrap_or_else(|| panic!("the section of {}", order.chapter));
        let end = start + html[start + 1..].find("<section id=\"").map_or(html.len() - start - 1, |next| next + 1);
        let positions = order.positions(&html[start..end]).unwrap_or_else(|message| panic!("{message}"));
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{}: concepts, examples, structures, reference in this order: {positions:?}", order.chapter);
    }
    // a chapter that gives the reference before the examples is refused
    let misordered = ManualOrder { chapter: "demo", parts: ["One", "Three", "Two", "Four"] };
    let positions = misordered.positions("<h3>One</h3><h3>Two</h3><h3>Three</h3><h3>Four</h3>").expect("every heading is there");
    assert!(!positions.windows(2).all(|pair| pair[0] < pair[1]), "the misordered chapter is found");
    assert_eq!(misordered.positions("<h3>One</h3>"), Err("demo: the heading `Three` is missing".to_string()));
}

/// The chapter `abi` as the Book prints it, the text its guards read.
pub(crate) struct AbiChapter;

impl AbiChapter {
    /// The HTML of the section of the chapter, from its opening tag to the next chapter's.
    pub(crate) fn html() -> String {
        let book = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/book/content.html")).expect("the Book");
        let start = book.find("<section id=\"abi\"").expect("the chapter abi");
        book[start..start + book[start..].find("</section>").expect("a chapter closes")].to_string()
    }
}

/// One entry the chapter must define: a kind of the interface, or an entry of one of its four closed catalogues.
#[derive(Debug, PartialEq, Eq)]
struct OutlineEntry {
    /// The group: `kind`, or the catalogue the entry is in.
    group: String,
    /// The entry's name as the chapter writes it.
    name: String,
    /// The entry's number: its place among the kinds, or its constant.
    value: String,
    /// How the chapter defines it: `heading`, `section`, `strong` or `row`.
    how: String,
}

/// The entries of `tests/book/abi_outline.tsv`: what the chapter `abi` defines, which a guard holds the chapter to.
#[derive(Debug, PartialEq, Eq)]
struct AbiOutline {
    /// The entries, in file order.
    entries: Vec<OutlineEntry>,
}

impl AbiOutline {
    /// The ways a definition can be made.
    const HOWS: [&'static str; 4] = ["heading", "section", "strong", "row"];

    /// The outline of this repository.
    fn read() -> AbiOutline {
        let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/book/abi_outline.tsv")).expect("the outline");
        AbiOutline::parse(&text).unwrap_or_else(|message| panic!("tests/book/abi_outline.tsv: {message}"))
    }

    /// The outline `text` holds; an error names the line that has not four columns or a way nobody knows.
    fn parse(text: &str) -> Result<AbiOutline, String> {
        let mut entries = Vec::new();
        for (number, line) in text.lines().enumerate().filter(|(_, line)| !line.is_empty() && !line.starts_with('#')) {
            let columns: Vec<&str> = line.split('\t').collect();
            let [group, name, value, how] = columns.as_slice() else {
                return Err(format!("line {}: {} columns, expected 4", number + 1, columns.len()));
            };
            if !Self::HOWS.contains(how) {
                return Err(format!("line {}: `{how}` is no way to define an entry", number + 1));
            }
            entries.push(OutlineEntry { group: group.to_string(), name: name.to_string(), value: value.to_string(), how: how.to_string() });
        }
        Ok(AbiOutline { entries })
    }

    /// How many entries each group has.
    fn counts(&self) -> BTreeMap<&str, usize> {
        let mut counts = BTreeMap::new();
        for entry in &self.entries {
            *counts.entry(entry.group.as_str()).or_insert(0) += 1;
        }
        counts
    }

    /// The entries `chapter` does not define, one line each.
    fn undefined(&self, chapter: &str) -> Vec<String> {
        let mut offences = Vec::new();
        for entry in &self.entries {
            let defined = match entry.how.as_str() {
                "heading" => Self::has_heading(chapter, entry),
                "section" => chapter.contains(&format!("<h4>{}</h4>", entry.name)),
                "strong" => Self::has_strong(chapter, &entry.name),
                _ => Self::has_row(chapter, entry),
            };
            if !defined {
                offences.push(format!("{} `{}` ({}): the chapter does not define it by a {}", entry.group, entry.name, entry.value, entry.how));
            }
        }
        offences
    }

    /// Whether the chapter has the heading `<value>. <name>` and a paragraph under it that opens with a question.
    fn has_heading(chapter: &str, entry: &OutlineEntry) -> bool {
        let heading = format!("<h4>{}. {}</h4>\n\n<p><em>", entry.value, entry.name);
        chapter.contains(&heading)
    }

    /// Whether some `<strong>` of the chapter holds `name`, whatever its case.
    fn has_strong(chapter: &str, name: &str) -> bool {
        let wanted = name.to_lowercase();
        chapter.split("<strong>").skip(1).filter_map(|rest| rest.split_once("</strong>")).any(|(bold, _)| bold.to_lowercase().contains(&wanted))
    }

    /// Whether some row of a table of the chapter opens with the code `name` and then the value.
    fn has_row(chapter: &str, entry: &OutlineEntry) -> bool {
        chapter.contains(&format!("<tr><td><code>{}</code></td><td>{}</td>", entry.name, entry.value))
    }
}

#[test]
fn every_kind_and_catalogue_entry_is_defined() {
    // ABI-17 AC 2: the chapter defines the nine kinds and the entries of the four catalogues, each where the outline
    // says; the outline holds the nine kinds, the sections of the phases, the three pins, the fourteen linkages and the six analog tables; the twenty-nine aspects of the reference.
    // abi~ff1e7b28: nine kinds, and anything else is an entry of one of the four catalogues
    let outline = AbiOutline::read();
    let offences = outline.undefined(&AbiChapter::html());
    assert!(offences.is_empty(), "the chapter leaves entries undefined:\n  {}", offences.join("\n  "));
    assert_eq!(outline.counts(), BTreeMap::from([("aspect", 29), ("kind", 9), ("linkage", 14), ("phase", 6), ("pin", 3), ("table", 6)]), "the entries of the outline by group");

    // an entry the chapter lacks is found, and so is a line that is no entry
    let planted = AbiOutline::parse("kind\tShape\t3\theading\nkind\tPin\t5\theading\ncatalogue\tPORT\t2\trow\ncatalogue\tterm\t-\tstrong\nphase\tLoad\t-\tsection\nphase\tBind\t-\tsection\n").expect("a planted outline");
    let chapter = "<h4>3. Shape</h4>\n\n<p><em>What?</em></p><h4>5. Pin</h4>\n\n<p>No question.</p><table><tr><td><code>PORT</code></td><td>3</td></tr></table><strong>A Term</strong><h4>Load</h4>";
    assert_eq!(
        planted.undefined(chapter),
        vec!["kind `Pin` (5): the chapter does not define it by a heading", "catalogue `PORT` (2): the chapter does not define it by a row", "phase `Bind` (-): the chapter does not define it by a section"]
    );
    assert_eq!(AbiOutline::parse("kind\tShape\t3\n"), Err("line 1: 3 columns, expected 4".to_string()));
    assert_eq!(AbiOutline::parse("kind\tShape\t3\tglance\n"), Err("line 1: `glance` is no way to define an entry".to_string()));
}

#[test]
fn the_chapter_uses_the_vocabulary_of_the_device_abi() {
    // ABI-17 AC 4: no sentence of the chapter keeps a word of the contract before this one (cell, input, watch,
    // module, prototype); "module" stays where it is the MSL word, `your module`
    let book = Book::read();
    let offences = AbiVocabulary::retired_words_in(&book.sentences("abi").iter().map(|sentence| sentence.text().to_string()).collect::<Vec<_>>());
    assert!(offences.is_empty(), "the chapter uses the vocabulary of the previous contract:\n  {}", offences.join("\n  "));

    let found = AbiVocabulary::retired_words_in(&["The cell holds a watch.".to_string(), "Your module is MSL.".to_string(), "A prototype of the module.".to_string(), "Inputs and outputs.".to_string()]);
    assert_eq!(
        found,
        vec!["\"The cell holds a watch.\" says \"cell\"", "\"The cell holds a watch.\" says \"watch\"", "\"A prototype of the module.\" says \"module\"", "\"A prototype of the module.\" says \"prototype\"", "\"Inputs and outputs.\" says \"input\""]
    );
}

/// The words of the contract before the present one, which no sentence of the chapter may use.
struct AbiVocabulary;

impl AbiVocabulary {
    /// The retired words, lower case, each matched as a word and with an `s` after it.
    const RETIRED: [&'static str; 5] = ["cell", "input", "watch", "module", "prototype"];

    /// The words of `sentence`, lower case.
    fn words(sentence: &str) -> Vec<String> {
        sentence.split(|character: char| !character.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
    }

    /// One line for each retired word each of `sentences` uses; `your module` is the MSL word and is let through.
    fn retired_words_in(sentences: &[String]) -> Vec<String> {
        let mut offences = Vec::new();
        for sentence in sentences {
            let words = Self::words(sentence);
            for retired in Self::RETIRED {
                let uses = words.iter().enumerate().any(|(at, word)| {
                    (word == retired || *word == format!("{retired}s")) && !(retired == "module" && at > 0 && words[at - 1] == "your")
                });
                if uses {
                    offences.push(format!("\"{sentence}\" says \"{retired}\""));
                }
            }
        }
        offences
    }
}

/// The devices the chapter follows, as their shapes read.
struct FollowedDevices;

impl FollowedDevices {
    /// The default shape of a device type, read.
    fn tables_of(device_type: &'static piperine_abi::raw::RawDeviceType) -> ShapeTables<'static> {
        ShapeView::of(device_type.default_shape()).unwrap_or_else(|error| panic!("{error}")).tables().clone()
    }

    /// The words of the block `id` of the chapter, as the Book prints them.
    fn printed_words(chapter: &Chapter, id: &str) -> Vec<String> {
        chapter.text(id).split_whitespace().map(str::to_string).collect()
    }
}

#[test]
fn the_shapes_the_chapter_prints_are_the_shapes_of_two_devices() {
    // abi#2 (held) abi#4 (held): the text listings are the shapes of the hand-written resistor and flip-flop, read
    // back from the device types and put in words; the file the blocks are pinned to holds the same lines. The sentences:
    // abi~2c5bd48c (the resistor touches two nodes, takes one parameter with a default of 1 kOhm, produces one
    // current and has one function with three derivatives), abi~1083117c (the resistance has the layout F64, one
    // 64-bit real), abi~dbaa5fd7 (the flip-flop's rise is a PRIVATE event pin)
    let chapter = Chapter::read();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let resistor = FollowedDevices::tables_of(crate::listings::resistor_by_hand::Resistor::device_type());
    let flip_flop = FollowedDevices::tables_of(crate::listings::flip_flop_by_hand::FlipFlop::device_type());
    for (id, tables) in [("abi#2", &resistor), ("abi#4", &flip_flop)] {
        let printed = chapter.text(id);
        HeldText::read_line_in(root, "tests/book/listings/device_shapes.txt", &printed).unwrap_or_else(|message| panic!("{id}: {message}"));
        assert_eq!(FollowedDevices::printed_words(&chapter, id), ShapeText::of(tables).words(), "{id}: the words of the block are the words of the shape");
    }

    assert_eq!((resistor.continuous_pins.len(), resistor.discrete_pins.len(), resistor.event_pins.len(), resistor.terms.len(), resistor.functions.len(), resistor.reactions.len()), (2, 1, 0, 1, 1, 0));
    let parameter = &resistor.discrete_pins[0];
    assert_eq!((parameter.linkage, parameter.initial_value), (Linkage::parameter(), Some(&1.0e3_f64.to_le_bytes()[..])), "one parameter with a default of 1 kOhm");
    assert_eq!(resistor.functions[0].partials.len(), 3, "one function with its three derivatives");
    assert!(parameter.layout.equals(&F64) && parameter.layout.size == 8 && parameter.layout.fields.len() == 1, "F64 is one 64-bit real");
    assert_eq!((flip_flop.event_pins[0].name, flip_flop.event_pins[0].linkage), ("rise", Linkage::private()), "the flip-flop's rise is private");
    assert_eq!((flip_flop.functions.len(), flip_flop.reactions.len(), flip_flop.reactions[0].commit_sites.len()), (1, 1, 1), "a function, a reaction and its one commit site");
}

#[test]
fn a_device_keeps_nothing_between_two_calls() {
    // abi~ef605a63: the solver may call a function twice with the same values and the answers are the same, on one
    // instance or on two (listings::resistor_by_hand::)
    let first = DeviceHandle::create(crate::listings::resistor_by_hand::Resistor::device_type(), &[]).unwrap_or_else(|error| panic!("{error}"));
    let second = DeviceHandle::create(crate::listings::resistor_by_hand::Resistor::device_type(), &[]).unwrap_or_else(|error| panic!("{error}"));
    let reads = [3.0_f64.to_le_bytes(), 1.0_f64.to_le_bytes(), 2.0e3_f64.to_le_bytes()];
    let answer = |handle: &DeviceHandle| {
        let mut current = [0u8; 8];
        let mut partials = [0.0_f64; 3];
        handle.evaluate(0, &[&reads[0], &reads[1], &reads[2]], &mut [&mut current], &[1, 1, 1], &mut partials).unwrap_or_else(|error| panic!("{error}"));
        (current, partials)
    };
    let (once, twice) = (answer(&first), answer(&first));
    assert_eq!(once, twice, "the same call twice");
    assert_eq!(once, answer(&second), "the same call on another instance");
    assert_eq!(f64::from_le_bytes(once.0), 1.0e-3, "(3 - 1) / 2 kOhm");
}

/// A device that has an entry of every one of the six analog tables and a place for each thing the chapter's table
/// "Where does X go?" lists.
struct EverythingHasAPlace;

impl EverythingHasAPlace {
    /// The shape, frozen: the builder refuses it if one of the places is not a place.
    fn shape() -> SharedShape {
        let mut shape = ShapeBuilder::new();
        let a = shape.continuous_pin(ContinuousPinSpecification::new("a", Linkage::port(0)));
        let b = shape.continuous_pin(ContinuousPinSpecification::new("b", Linkage::port(1)));
        shape.continuous_pin(ContinuousPinSpecification::new("branch", Linkage::private()).hold_potential(0.0));
        let r = shape.discrete_pin(DiscretePinSpecification::new("r", &F64, Linkage::parameter()).initial_value(&1.0e3_f64.to_le_bytes()).flag(DiscretePinFlag::Structural));
        let r_is_positive = shape.discrete_pin(DiscretePinSpecification::new("r_is_positive", &BIT, Linkage::private()).flag(DiscretePinFlag::WhereCondition));
        let temperature = shape.discrete_pin(DiscretePinSpecification::new("temperature", &F64, Linkage::temperature()));
        shape.discrete_pin(DiscretePinSpecification::new("analysis_is_dc", &BIT, Linkage::analysis_dc()));
        shape.discrete_pin(DiscretePinSpecification::new("tnom", &F64, Linkage::session_parameter()));
        let register = shape.discrete_pin(DiscretePinSpecification::new("register", &BYTE, Linkage::private()));
        shape.discrete_pin(DiscretePinSpecification::new("memory", &BYTE, Linkage::private()).element_count(16));
        let record = shape.discrete_pin(DiscretePinSpecification::new("record", &BYTE, Linkage::private()).flag(DiscretePinFlag::RecordStream));
        let nanosecond = 1.0e-9_f64.to_le_bytes();
        let delay = shape.discrete_pin(DiscretePinSpecification::new("timer_delay", &F64, Linkage::private()).initial_value(&nanosecond));
        let wake = shape.event_pin(EventPinSpecification::new("wake", Linkage::private()));
        let crossed = shape.event_pin(EventPinSpecification::new("crossed", Linkage::private()));
        let current = shape.term(TermSpecification::new("current", TermOperator::Direct, TermEnd::Pin(a), TermEnd::Pin(b)));
        let charge = shape.term(TermSpecification::new("charge", TermOperator::TimeDerivative, TermEnd::Pin(a), TermEnd::Ground));
        let delayed = shape.term(TermSpecification::new("delayed", TermOperator::Delay, TermEnd::Pin(b), TermEnd::Ground));
        let limit = shape.limit(LimitSpecification::new("junction"));
        let noise = shape.small_signal_source(SmallSignalSourceSpecification::new("thermal", SmallSignalSourceKind::Noise));
        let stimulus = shape.small_signal_source(SmallSignalSourceSpecification::new("probe", SmallSignalSourceKind::Stimulus));
        let crossing = shape.crossing(CrossingSpecification::new("threshold", crossed));
        let variable = shape.operating_point_variable(OperatingPointVariableSpecification::new("conductance", &F64));
        let trace = shape.trace(TraceSpecification::new("message", &F64));

        let mut check = FunctionSpecification::new("check");
        check.read::<f64>(Read::discrete_pin_value(r));
        check.write::<u8>(Write::discrete_pin_value(r_is_positive));
        shape.function(check);
        let mut analog = FunctionSpecification::new("analog");
        analog.read::<f64>(Read::continuous_pin_value(a));
        analog.read::<f64>(Read::continuous_pin_value(b));
        analog.read::<f64>(Read::discrete_pin_value(temperature));
        analog.read::<f64>(Read::time());
        analog.read::<f64>(Read::frequency());
        analog.write::<f64>(Write::term_value(current));
        analog.write::<f64>(Write::step_bound());
        analog.write::<f64>(Write::operating_point_variable_value(variable));
        analog.write::<f64>(Write::trace_record(trace));
        analog.write::<f64>(Write::crossing_value(crossing));
        shape.function(analog);
        let mut dynamic = FunctionSpecification::new("dynamic");
        dynamic.read::<f64>(Read::continuous_pin_value(a));
        dynamic.write::<f64>(Write::term_value(charge));
        dynamic.write::<f64>(Write::term_value(delayed));
        dynamic.write::<f64>(Write::term_delay(delayed));
        shape.function(dynamic);
        let mut limiting = FunctionSpecification::new("limiting");
        limiting.read::<f64>(Read::continuous_pin_value(a));
        limiting.read::<f64>(Read::limit_value(limit));
        limiting.write::<f64>(Write::limit_proposed(limit));
        shape.function(limiting);
        let mut sources = FunctionSpecification::new("sources");
        sources.write::<f64>(Write::small_signal_source_strength(noise));
        sources.write_bytes(Write::small_signal_source_strength(stimulus), 16);
        shape.function(sources);

        let mut react = ReactionSpecification::new("remember");
        react.triggered_by(wake);
        react.read::<u8>(Read::discrete_pin_value(register));
        react.read::<i64>(Read::horizon());
        react.commit_site(CommitSiteSpecification::discrete_pin(register, 0, 1));
        react.commit_site(CommitSiteSpecification::discrete_pin(record, 0, 1));
        react.commit_site(CommitSiteSpecification::event_pin(wake).minimum_delay(delay));
        shape.reaction(react);
        shape.freeze().unwrap_or_else(|refusal| panic!("the shape of the device that has a place for everything is refused: {refusal:?}"))
    }
}

#[test]
fn the_table_of_places_has_a_place_for_everything() {
    // the table "Where does X go?": a port, an internal node, the initial condition of a node, a parameter
    // and its default, a structural parameter, a where condition, session nets, the time, memory, an array, a record
    // stream, a timer, the three operators, a limit, a small-signal source, a crossing, a step bound, an
    // operating-point variable and a trace, each in the place the table names, in one shape the builder accepts.
    // abi~93a9af82 abi~5924b229: the six analog tables are those places, each with an entry
    let shape = EverythingHasAPlace::shape();
    let view = ShapeView::of(shape.raw()).unwrap_or_else(|error| panic!("{error}"));
    let tables = view.tables();
    assert_eq!((tables.terms.len(), tables.limits.len(), tables.small_signal_sources.len(), tables.crossings.len(), tables.operating_point_variables.len(), tables.traces.len()), (3, 1, 2, 1, 1, 1), "the six analog tables");
    let operators: Vec<TermOperator> = tables.terms.iter().map(|term| term.operator).collect();
    assert_eq!(operators, [TermOperator::Direct, TermOperator::TimeDerivative, TermOperator::Delay], "a current, a charge and a delayed value");
    assert_eq!(tables.continuous_pins[2].hold_potential, Some(0.0), "the initial condition of a node is the hold potential of its pin");
    assert!(tables.discrete_pins[0].has_flag(DiscretePinFlag::Structural) && tables.discrete_pins[1].has_flag(DiscretePinFlag::WhereCondition));
    assert_eq!(tables.discrete_pins[6].element_count, Some(16), "an array is a discrete pin with an element count");
    let LeastDelay::Pin(delay) = tables.reactions[0].commit_sites[2].minimum_delay else { panic!("a timer is a commit with a delay to a private event pin") };
    assert_eq!(tables.discrete_pins[delay.position() as usize].name, "timer_delay", "whose delay a pin holds");
}

#[test]
fn one_device_is_followed_through_every_phase() {
    // ABI-17 AC 3 (the resistor and the flip-flop through load, create and bind, a DC solve, a transient step, a
    // small-signal analysis and a host write). abi~a1bb998a: the divider of a 3 V source, 1 kOhm and 2 kOhm; abi~a6ae0d72:
    // the function computes (p - n) / r and its derivatives into the buffers of the frame; abi~f4c47309: the middle
    // node sits at 2 V and each resistor carries 1 mA (support::followed::); abi~c00c545d abi~bb1f7e6c: the digital side stops before a landing, and a replayed edge gives the same answer; abi~3b0d0540: the small-signal sweep starts from the operating point; abi~4e767069 abi~b9cccc3c abi~d89a0261: a false where condition and a write of a structural parameter during a run are refused
    let _session = CallLog::session();
    FollowedThrough::assert_load();
    FollowedThrough::assert_create();
    let mut circuit = FollowedThrough::divider();
    FollowedThrough::assert_bind(&circuit);
    FollowedThrough::assert_dc_solve(&mut circuit);
    FollowedThrough::assert_flip_flop_operating_point();
    FollowedThrough::assert_transient_step();
    FollowedThrough::assert_landing_of_a_reaction_that_reads_a_potential();
    FollowedThrough::assert_small_signal();
    FollowedThrough::assert_host_write();
}

#[test]
fn a_refused_host_write_is_shown_with_its_message() {
    // abi#5 (held): the refusal of a write of -5 to the resistance of a resistor declared `where r > 0.0`, as the
    // solver words it for an instance `x`; the file the block is pinned to holds the same line
    let chapter = Chapter::read();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let printed = chapter.text("abi#5");
    HeldText::read_line_in(root, "tests/book/listings/host_write_refusal.txt", &printed).unwrap_or_else(|message| panic!("{message}"));
    assert_eq!(printed, FollowedThrough::refusal_of_a_negative_resistance(), "the block is what the solver says");
}

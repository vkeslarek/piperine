//! Scope: chapter 18 of the Book, "The device ABI": the resistor and
//! the D flip-flop the chapter shows in MSL, compiled and run through `piperine::`, with the values the
//! chapter states about them (a divider of 1 kOhm and 2 kOhm across 3 V holds 2 V, the flip-flop's output
//! starts low and takes its input at the rising edge). The chapter and chapter 19, "Writing a device",
//! teach the device ABI that the feature `device-abi-simplification` implements: their `rust` and `text`
//! listings are `shown` rows and their other sentences `prose` rows under the gap X10 of `GAPS.md`, which
//! that feature closes by compiling and running each one. Each test opens with the inventory ids it
//! holds, from `tests/book/inventory.tsv`.

use crate::support;

use piperine::TableCell;
use support::book::Book;
use support::chapter::Chapter;
use support::faulty::Faulty;
use support::inventory::{Row, Verdict};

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

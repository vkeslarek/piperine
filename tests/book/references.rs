//! Scope: the Book names another chapter by the id of its section, `<a class="ch" href="#simulation">chapter
//! 10</a>`, never by a bare number: `build.py` writes the number from `docs/book/order.txt`, so a reference stays
//! right when the order changes. The rule is held over the assembled Book and on planted text.

use std::path::Path;

use crate::support;

use piperine_language_fixtures::book_assembly::BookAssembly;
use support::book::Book;

/// The rule over one chapter's HTML, against the ids the order lists.
struct References<'a> {
    order: &'a [String],
}

impl References<'_> {
    /// What a reference opens with.
    const OPEN: &'static str = "<a class=\"ch\" href=\"#";
    /// What stands where a reference was, once it is checked.
    const MARK: char = '\u{a7}';

    /// Everything of `section` that breaks the rule, one line per offence.
    fn offences(&self, chapter: &str, section: &str) -> Vec<String> {
        let mut offences = Vec::new();
        let mut prose = String::new();
        let mut rest = section;
        while let Some((at, close)) = Self::next_skipped(rest) {
            prose.push_str(&rest[..at]);
            let skipped = &rest[at..];
            let end = skipped.find(close).map_or(skipped.len(), |end| end + close.len());
            if let Some(target) = skipped.strip_prefix(Self::OPEN).and_then(|after| after.split_once('"')).map(|(target, _)| target) {
                if !self.order.iter().any(|id| id == target) {
                    offences.push(format!("{chapter}: a reference names `{target}`, which order.txt does not list"));
                }
                prose.push(Self::MARK);
            }
            rest = &skipped[end..];
        }
        prose.push_str(rest);
        offences.extend(Self::bare_numbers(&Self::untagged(&prose)).into_iter().map(|bare| format!("{chapter}: \"{bare}\" is a bare number; write the reference by id")));
        offences
    }

    /// The tags that end a cell, a paragraph or a heading: the word before one and the number after it are no
    /// phrase.
    const BARRIERS: [&'static str; 8] = ["</p>", "</li>", "</td>", "</th>", "</tr>", "</h2>", "</h3>", "</h4>"];

    /// `html` with each tag replaced by a blank, and each barrier by a mark no reference list continues over.
    fn untagged(html: &str) -> String {
        let html = Self::BARRIERS.iter().fold(html.to_string(), |text, barrier| text.replace(barrier, " | "));
        let mut inside = false;
        html.chars()
            .map(|character| {
                inside |= character == '<';
                let shown = if inside { ' ' } else { character };
                inside &= character != '>';
                shown
            })
            .collect()
    }

    /// Where the next piece that is no prose starts, and the text that closes it: a reference, a code block, the
    /// chapter's own number or a comment.
    fn next_skipped(text: &str) -> Option<(usize, &'static str)> {
        [(Self::OPEN, "</a>"), ("<pre", "</pre>"), ("<p class=\"ch-num\">", "</p>"), ("<!--", "-->")]
            .into_iter()
            .filter_map(|(open, close)| text.find(open).map(|at| (at, close)))
            .min_by_key(|(at, _)| *at)
    }

    /// The places where the word "chapter" or "chapters" is followed by a number that is no reference, and the
    /// numbers of a list ("chapters 2 to 4") that are none.
    fn bare_numbers(prose: &str) -> Vec<String> {
        let words: Vec<&str> = prose.split("&nbsp;").flat_map(str::split_whitespace).collect();
        let mut found = Vec::new();
        for (at, word) in words.iter().enumerate() {
            let name = word.trim_start_matches(|character: char| !character.is_alphabetic());
            if !matches!(name, "chapter" | "chapters" | "Chapter" | "Chapters") {
                continue;
            }
            let mut listed = words[at + 1..].iter();
            while let Some(next) = listed.next() {
                if next.starts_with(|character: char| character.is_ascii_digit()) {
                    found.push(format!("{name} {next}"));
                    break;
                }
                let after_reference = next.starts_with(Self::MARK) || matches!(*next, "and" | "to" | "or");
                if !after_reference {
                    break;
                }
            }
        }
        found
    }
}

#[test]
fn every_chapter_reference_names_a_section_that_exists() {
    let order = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/book/order.txt")).expect("docs/book/order.txt");
    let order = BookAssembly::order(&order);
    let rule = References { order: &order };
    let book = Book::source();
    let offences: Vec<String> = BookAssembly::sections(&book).into_iter().flat_map(|(id, section)| rule.offences(id, section)).collect();
    assert!(offences.is_empty(), "chapter references:\n  {}", offences.join("\n  "));
}

#[test]
fn a_planted_bad_reference_is_found() {
    let order = BookAssembly::order("# a comment\npart p | Part | lead\nfirst\n+joined\nappendix params params.html\n");
    assert_eq!(order, ["first", "joined", "params"]);
    let rule = References { order: &order };
    let good = "<p class=\"ch-num\">Chapter 1</p><p>See <a class=\"ch\" href=\"#first\">chapter 1</a>, chapters <a class=\"ch\" href=\"#first\">1</a> and <a class=\"ch\" href=\"#params\">2</a>.</p><pre data-lang=\"sh\"># chapter 9</pre>";
    assert_eq!(rule.offences("demo", good), Vec::<String>::new());
    assert_eq!(rule.offences("demo", "<table><tr><th>Chapter</th></tr><tr><td>1</td></tr></table>"), Vec::<String>::new());
    assert_eq!(rule.offences("demo", "<p>See <a class=\"ch\" href=\"#gone\">chapter 4</a>.</p>"), ["demo: a reference names `gone`, which order.txt does not list"]);
    assert_eq!(rule.offences("demo", "<p>See chapter&nbsp;4.</p>"), ["demo: \"chapter 4.\" is a bare number; write the reference by id"]);
    assert_eq!(rule.offences("demo", "<p>(Chapters <a class=\"ch\" href=\"#first\">1</a> to 4)</p>"), ["demo: \"Chapters 4)\" is a bare number; write the reference by id"]);
}

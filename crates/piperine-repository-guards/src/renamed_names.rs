//! The names `renames.tsv` retired, and the comments and literals that still spell them (CC-10 AC 4).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::rename_map::RenameMap;
use crate::source_tree::SourceTree;

/// What one segment of a source file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentKind {
    /// Tokens outside any comment or literal.
    Code,
    /// A line or block comment, markers kept.
    Comment,
    /// A string literal, quotes kept.
    Literal,
}

/// One run of text of one kind and the line it starts on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSegment {
    /// What the text is.
    pub kind: SegmentKind,
    /// The line, from 1.
    pub line: usize,
    /// The text.
    pub text: String,
}

/// A file cut into code, comments and literals.
pub struct SourceSegments {
    segments: Vec<SourceSegment>,
}

impl SourceSegments {
    /// Cuts `text`; a character literal and a lifetime are code.
    pub fn of(text: &str) -> SourceSegments {
        let source_text: Vec<char> = text.chars().collect();
        let mut lexer = SegmentLexer { text: &source_text, at: 0, line: 1, segments: Vec::new() };
        lexer.run();
        SourceSegments { segments: lexer.segments }
    }

    /// The segments, in order.
    pub fn segments(&self) -> &[SourceSegment] {
        &self.segments
    }
}

/// The walk over the characters of one file.
struct SegmentLexer<'a> {
    text: &'a [char],
    at: usize,
    line: usize,
    segments: Vec<SourceSegment>,
}

impl SegmentLexer<'_> {
    /// Cuts the whole file.
    fn run(&mut self) {
        let mut code_start = 0;
        let mut code_line = 1;
        while self.at < self.text.len() {
            let start = self.at;
            let start_line = self.line;
            let Some(kind) = self.literal_or_comment_here() else {
                self.advance();
                continue;
            };
            self.push_code(code_start, start, code_line);
            self.push(kind, start, self.at, start_line);
            code_start = self.at;
            code_line = self.line;
        }
        self.push_code(code_start, self.text.len(), code_line);
    }

    /// Moves over a comment or literal that starts here and says which; none moves nothing.
    fn literal_or_comment_here(&mut self) -> Option<SegmentKind> {
        let here = self.text[self.at];
        let next = self.text.get(self.at + 1).copied();
        if here == '/' && next == Some('/') {
            while self.at < self.text.len() && self.text[self.at] != '\n' {
                self.at += 1;
            }
            return Some(SegmentKind::Comment);
        }
        if here == '/' && next == Some('*') {
            self.skip_block_comment();
            return Some(SegmentKind::Comment);
        }
        if let Some(hashes) = self.raw_string_opening() {
            self.skip_raw_string(hashes);
            return Some(SegmentKind::Literal);
        }
        if here == '"' || (here == 'b' && next == Some('"') && !self.is_inside_word()) {
            self.skip_string();
            return Some(SegmentKind::Literal);
        }
        None
    }

    /// Whether the character at the position continues a word.
    fn is_inside_word(&self) -> bool {
        self.at > 0 && (self.text[self.at - 1].is_alphanumeric() || self.text[self.at - 1] == '_')
    }

    /// The number of hashes of a raw string that starts here, when one does.
    fn raw_string_opening(&self) -> Option<usize> {
        if self.is_inside_word() {
            return None;
        }
        let mut at = self.at;
        if self.text[at] == 'b' {
            at += 1;
        }
        if self.text.get(at) != Some(&'r') {
            return None;
        }
        at += 1;
        let hashes = self.text[at..].iter().take_while(|character| **character == '#').count();
        (self.text.get(at + hashes) == Some(&'"')).then_some(hashes)
    }

    /// Moves past a block comment, nested ones included.
    fn skip_block_comment(&mut self) {
        let mut depth = 0;
        while self.at < self.text.len() {
            if self.starts_with("/*") {
                depth += 1;
                self.at += 2;
            } else if self.starts_with("*/") {
                depth -= 1;
                self.at += 2;
                if depth == 0 {
                    return;
                }
            } else {
                self.step_over_character();
            }
        }
    }

    /// Moves past a raw string of the given number of hashes.
    fn skip_raw_string(&mut self, hashes: usize) {
        let closing: String = std::iter::once('"').chain(std::iter::repeat_n('#', hashes)).collect();
        while self.text[self.at] != '"' {
            self.at += 1;
        }
        self.at += 1;
        while self.at < self.text.len() && !self.starts_with(&closing) {
            self.step_over_character();
        }
        self.at = (self.at + closing.len()).min(self.text.len());
    }

    /// Moves past a string literal, escapes honoured.
    fn skip_string(&mut self) {
        while self.text[self.at] != '"' {
            self.at += 1;
        }
        self.at += 1;
        while self.at < self.text.len() && self.text[self.at] != '"' {
            if self.text[self.at] == '\\' {
                self.at += 1;
            }
            if self.at < self.text.len() {
                self.step_over_character();
            }
        }
        self.at = (self.at + 1).min(self.text.len());
    }

    /// Whether the text here starts with the prefix.
    fn starts_with(&self, prefix: &str) -> bool {
        prefix.chars().enumerate().all(|(offset, character)| self.text.get(self.at + offset) == Some(&character))
    }

    /// Moves one character, counting the line it ends.
    fn step_over_character(&mut self) {
        if self.text[self.at] == '\n' {
            self.line += 1;
        }
        self.at += 1;
    }

    /// Moves one character of code; a character literal is skipped whole so a quote in it opens no string.
    fn advance(&mut self) {
        if self.text[self.at] == '\'' {
            let closing = if self.text.get(self.at + 1) == Some(&'\\') { self.at + 2 } else { self.at + 1 };
            if self.text.get(closing + 1) == Some(&'\'') && self.text.get(closing) != Some(&'\n') {
                self.at = closing + 2;
                return;
            }
        }
        self.step_over_character();
    }

    /// Records the code from..to when there is some.
    fn push_code(&mut self, from: usize, to: usize, line: usize) {
        if from < to {
            self.push(SegmentKind::Code, from, to, line);
        }
    }

    /// Records the characters from..to as a segment of one kind.
    fn push(&mut self, kind: SegmentKind, from: usize, to: usize, line: usize) {
        self.segments.push(SourceSegment { kind, line, text: self.text[from..to].iter().collect() });
    }
}

/// The retired names of the map and where text still spells them.
pub struct RenamedNames {
    retired: BTreeMap<String, BTreeSet<String>>,
    spelled_by_test_literals: BTreeSet<String>,
}

impl RenamedNames {
    /// Old names a text may still spell, each with the reason: they are the grammar's own, not the Rust item that took a new name.
    const KEPT_NAMES: [(&'static str, &'static str); 6] = [
        ("diag", "the language tag of a Book block (`<pre data-lang=\"diag\">`), not a Rust module"),
        ("sigtype", "a production of the MSL grammar (Appendix B), spelled as the grammar spells it"),
        ("signal_decl", "a production of the MSL grammar (Appendix B)"),
        ("nature_decl", "a production of the MSL grammar (Appendix B)"),
        ("module_decl", "a production of the MSL grammar (Appendix B)"),
        ("fn_decl", "a production of the MSL grammar (Appendix B)"),
    ];

    /// The old names of `map` that no code, literal or `.msl` text of `tree` and `msl_texts` spells any more, with their new names.
    /// A name some twin or a language item still uses is not retired: `diode_rev` is a test name the frozen twins keep.
    /// The raw strings of any file hold the sources of other languages, so a name they spell is that language's. The plain
    /// literals of test code (ngspice cards, export keys) keep a name live for the comments of test files only: product
    /// comments and messages stay judged, so a stale test message cannot shield them.
    pub fn of(map: &RenameMap, tree: &SourceTree, msl_texts: &[String]) -> RenamedNames {
        let mut live: BTreeSet<String> = BTreeSet::new();
        let mut spelled_by_test_literals: BTreeSet<String> = BTreeSet::new();
        for file in tree.files() {
            for segment in SourceSegments::of(file.text()).segments() {
                match segment.kind {
                    SegmentKind::Code => live.extend(Self::identifiers(&segment.text)),
                    SegmentKind::Literal if Self::is_raw_string(&segment.text) => live.extend(Self::identifiers(&segment.text)),
                    SegmentKind::Literal if file.is_test() => spelled_by_test_literals.extend(Self::identifiers(&segment.text)),
                    _ => {}
                }
            }
        }
        for text in msl_texts {
            live.extend(Self::identifiers(text));
        }
        let mut retired: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for row in map.rows().iter().filter(|row| !live.contains(&row.old) && !Self::KEPT_NAMES.iter().any(|(kept, _)| *kept == row.old)) {
            retired.entry(row.old.clone()).or_default().insert(row.new.clone());
        }
        RenamedNames { retired, spelled_by_test_literals }
    }

    /// One finding per backticked or bracketed name of a comment or literal that is retired: `file:line: `old` is now `new``.
    pub fn mentions(&self, tree: &SourceTree) -> Vec<String> {
        let mut found = Vec::new();
        for file in tree.files() {
            found.extend(self.mentions_in(file.path(), file.text(), file.is_test()));
        }
        found
    }

    /// The findings of one file.
    fn mentions_in(&self, path: &Path, text: &str, is_test: bool) -> Vec<String> {
        let mut found = Vec::new();
        for segment in SourceSegments::of(text).segments().iter().filter(|segment| segment.kind != SegmentKind::Code) {
            for (offset, line) in segment.text.split('\n').enumerate() {
                for span in Self::spans(line) {
                    for name in Self::identifiers(&span).into_iter().filter(|name| self.retired.contains_key(name) && !(is_test && self.spelled_by_test_literals.contains(name))) {
                        let news: Vec<&str> = self.retired[&name].iter().map(String::as_str).collect();
                        found.push(format!("{}:{}: `{name}` is now {}", path.display(), segment.line + offset, news.join(" or ")));
                    }
                }
            }
        }
        found
    }

    /// The backticked spans of one line; a link is written with backticks, and a bare bracket is prose, such as a list of printed cells.
    fn spans(line: &str) -> Vec<String> {
        line.split('`').skip(1).step_by(2).map(str::to_string).collect()
    }

    /// Whether a literal is a raw string, the form the fixtures write their MSL sources in.
    fn is_raw_string(literal: &str) -> bool {
        literal.starts_with("r\"") || literal.starts_with("r#") || literal.starts_with("br\"") || literal.starts_with("br#")
    }

    /// The identifiers of `text`, in order; a word that starts with a digit is no identifier.
    fn identifiers(text: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut current = String::new();
        for character in text.chars().chain(std::iter::once(' ')) {
            if character.is_alphanumeric() || character == '_' {
                current.push(character);
            } else if !current.is_empty() {
                if !current.starts_with(|first: char| first.is_ascii_digit()) {
                    names.push(std::mem::take(&mut current));
                }
                current.clear();
            }
        }
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_literals_are_cut_out_of_the_code_and_a_quote_in_a_char_is_no_string() {
        let text = "let a = '\"'; // `x` here\nlet s = \"a // not a comment\"; /* block /* nested */ */ let r = r#\"raw \" quote\"#;\n";
        let segments = SourceSegments::of(text);
        let of = |kind: SegmentKind| segments.segments().iter().filter(|segment| segment.kind == kind).map(|segment| segment.text.as_str()).collect::<Vec<_>>();
        assert_eq!(of(SegmentKind::Comment), vec!["// `x` here", "/* block /* nested */ */"]);
        assert_eq!(of(SegmentKind::Literal), vec!["\"a // not a comment\"", "r#\"raw \" quote\"#"]);
        assert_eq!(segments.segments().iter().map(|segment| segment.text.as_str()).collect::<String>(), text);
    }

    #[test]
    fn a_retired_name_in_a_comment_span_is_found_and_a_live_one_is_not() {
        let map = RenameMap::parse("map", "Old\tNew\ttype\tdemo\ta.rs\t\tT1\nKept\tFresh\ttype\tdemo\ta.rs\t\tT1\n");
        let tree = SourceTree::of_sources(&[("crates/demo/src/a.rs", "struct Kept;\n/// Uses `Old` and [`Kept`], not Old in prose.\nfn f() {}\n")]);
        let names = RenamedNames::of(&map, &tree, &[]);
        assert_eq!(names.mentions(&tree), vec!["crates/demo/src/a.rs:2: `Old` is now New".to_string()]);
    }

    #[test]
    fn a_retired_name_in_a_plain_literal_is_found_and_one_in_a_raw_msl_literal_keeps_it_live() {
        let map = RenameMap::parse("map", "Old\tNew\ttype\tdemo\ta.rs\t\tT1\n");
        let plain = SourceTree::of_sources(&[("crates/demo/src/a.rs", "fn f() { panic!(\"the `Old` of a net\"); }\n")]);
        assert_eq!(RenamedNames::of(&map, &plain, &[]).mentions(&plain), vec!["crates/demo/src/a.rs:1: `Old` is now New".to_string()]);
        let raw = SourceTree::of_sources(&[("crates/demo/src/a.rs", "const SOURCE: &str = r#\"struct Old;\"#;\n// `Old`\n")]);
        assert!(RenamedNames::of(&map, &raw, &[]).mentions(&raw).is_empty());
    }

    #[test]
    fn a_name_a_test_literal_spells_is_live_for_test_files_only_and_a_product_comment_is_judged() {
        let map = RenameMap::parse("map", "Legacy\tModern\tvariant\tdemo\ta.rs\t\tT1\n");
        let product = SourceTree::of_sources(&[("crates/demo/src/a.rs", "fn f() { panic!(\"the `Legacy` card\"); }\n"), ("crates/demo/src/b.rs", "// the card `Legacy`\n")]);
        assert_eq!(RenamedNames::of(&map, &product, &[]).mentions(&product).len(), 2);
        let tested = SourceTree::of_sources(&[("crates/demo/tests/a.rs", "const CARD: &str = \"Legacy vin 0 DC 0\";\n// the card `Legacy`\n"), ("crates/demo/src/b.rs", "// the card `Legacy`\n")]);
        assert_eq!(RenamedNames::of(&map, &tested, &[]).mentions(&tested), vec!["crates/demo/src/b.rs:1: `Legacy` is now Modern".to_string()]);
    }

    #[test]
    fn a_name_an_msl_file_still_spells_is_not_retired() {
        let map = RenameMap::parse("map", "Int\tInteger\ttype\tdemo\ta.rs\t\tT1\n");
        let tree = SourceTree::of_sources(&[("crates/demo/src/a.rs", "// `Int<N>`\n")]);
        assert!(RenamedNames::of(&map, &tree, &["struct Int<N>;".to_string()]).mentions(&tree).is_empty());
    }
}

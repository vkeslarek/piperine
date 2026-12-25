//! Scope: the structural guards over the specification pages (`docs/spec/*.md`, `mkdocs.yml`): every
//! error code is defined exactly once, the construct count of Appendix B holds, every method a fence
//! calls is catalogued, the library appendix is in the file map and the navigation, and the removed
//! forms' table carries a code and a replacement per row. The tests that pinned a sentence of a
//! page left with code-clarity: the specification is the authority, and the implementation is held
//! to it by the other targets.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;



use piperine_language::msl::lexer::{Keyword, Lexer, Punctuation, Token};
use piperine_language_fixtures::spec_corpus::{BlockClass, SpecCorpus};
use piperine_language_fixtures::spec_tables::SpecTables;

/// The pages of the specification and what the guards below read from them.
struct Specification;

impl Specification {
    /// The repository root, two levels above this crate.
    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The text of `docs/spec/<file>`.
    fn page(file: &str) -> String {
        let path = Self::root().join("docs/spec").join(file);
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// Every `docs/spec/*.md` as (file name, text), in name order.
    fn every_page() -> Vec<(String, String)> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(Self::root().join("docs/spec"))
            .expect("docs/spec exists")
            .map(|entry| entry.expect("directory entry").path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
            .collect();
        files.sort();
        files
            .into_iter()
            .map(|path| {
                let name = path.file_name().expect("a file name").to_string_lossy().into_owned();
                let text = std::fs::read_to_string(&path).expect("spec file is UTF-8");
                (name, text)
            })
            .collect()
    }

    /// `text` with every run of whitespace (line wraps included) as one space.
    fn flat(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Appendix B's section B.3.6, the table of removed forms.
    fn removed_forms_section() -> String {
        SpecTables::section(&Self::page("appendix_b_grammar.md"), "### B.3.6")
    }

    /// The value library page, Appendix H.
    fn library_page() -> String {
        Self::page("appendix_h_library.md")
    }

    /// `E` and four digits, as a code the specification mentions.
    fn codes_in(text: &str) -> Vec<String> {
        let b = text.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i + 5 <= b.len() {
            let word_start = i == 0 || !b[i - 1].is_ascii_alphanumeric();
            if word_start
                && b[i] == b'E'
                && b[i + 1..i + 5].iter().all(u8::is_ascii_digit)
                && (i + 5 == b.len() || !b[i + 5].is_ascii_alphanumeric())
            {
                out.push(text[i..i + 5].to_string());
                i += 5;
            } else {
                i += 1;
            }
        }
        out
    }

    /// The codes defined by a row whose first cell is exactly one code.
    fn defining_rows() -> BTreeMap<String, Vec<String>> {
        let mut defs: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (name, text) in Specification::every_page() {
            for row in SpecTables::table_rows(&text) {
                let first = row[0].trim_matches('`');
                if Specification::codes_in(first) == [first.to_string()] && first.len() == 5 {
                    defs.entry(first.to_string()).or_default().push(name.clone());
                }
            }
        }
        defs
    }

    /// Names called as methods (`. name (`) and names declared (`fn name`) in
    /// every `rust` or `rust,fragment` fence, found by the crate's lexer.
    fn fence_names() -> (BTreeMap<String, String>, BTreeSet<String>) {
        let (mut called, mut declared) = (BTreeMap::new(), BTreeSet::new());
        // A `compile_fail` fence shows what is rejected; it catalogues nothing.
        for block in SpecCorpus::corpus().into_iter().filter(|b| b.class != BlockClass::CompileFail) {
            let (tokens, _) = Lexer::tokenize(&block.text);
            for w in tokens.windows(3) {
                if let (Token::Punctuation(Punctuation::Dot), Token::Identifier(n), Token::Punctuation(Punctuation::LeftParenthesis)) = (&w[0].0, &w[1].0, &w[2].0) {
                    called.entry(n.clone()).or_insert_with(|| format!("{}:{}", block.file, block.line));
                }
                if let (Token::Keyword(Keyword::Fn), Token::Identifier(n)) = (&w[0].0, &w[1].0) {
                    declared.insert(n.clone());
                }
            }
        }
        (called, declared)
    }

    /// The names in the first cell of every table row of `section`, without
    /// backticks and without a trailing parameter list.
    fn first_cell_names(section: &str) -> BTreeSet<String> {
        SpecTables::table_rows(section)
            .into_iter()
            .map(|r| r[0].trim_matches('`').split(['<', '(']).next().unwrap().to_string())
            .collect()
    }
}

#[test]
fn every_error_code_is_defined_exactly_once() {
    // POL-08 AC 7.
    let defs = Specification::defining_rows();
    let twice: Vec<_> = defs.iter().filter(|(_, v)| v.len() > 1).collect();
    assert!(twice.is_empty(), "codes defined by more than one row: {twice:?}");
    let mut mentioned = BTreeSet::new();
    for (_, text) in Specification::every_page() {
        mentioned.extend(Specification::codes_in(&text));
    }
    let undefined: Vec<_> = mentioned.iter().filter(|c| !defs.contains_key(*c) && !RETIRED_CODES.contains(&c.as_str())).collect();
    assert!(undefined.is_empty(), "codes mentioned and never defined: {undefined:?}");
    // A retired code (§0.2: numbers are not reused) is named only where its retirement is stated.
    let flat_specs = Specification::every_page().iter().map(|(_, text)| Specification::flat(text)).collect::<Vec<_>>().join(" ");
    for code in RETIRED_CODES {
        assert!(!defs.contains_key(code), "{code} is retired and still has a defining row");
        assert!(flat_specs.contains(&format!("`{code}` is retired")), "the retirement of {code} is stated");
    }
}

/// The codes value semantics retired (Appendix G.71) and `E0701`, retired by `generics` (`cast`'s `where` is its check): each is named by the Resolution that
/// retires it and by G.71, and by no defining row; `E0456`, retired by analog-operators (user decision
/// 2026-11-23, `simparam(name)` is an `Option<f64>`), is named by §14.4.6; `E0351`, retired by spec-closure phase 2 (§11 rule 12 is one
/// rule with one code, `E0416`), is named by the Resolution under §8.3's errors; `E0205`, retired by spec-closure amendment A4 (a
/// nature has no `access` name), is named by the Resolution of §4; `E0206`, retired by it too (a probe on a nature without the capability is an unsatisfied bound, `E0187`); `E0132` and `E0134`, retired by spec-closure (an `impl` holds any item its trait or its type allows), are named by the Resolution of §3.1; `E0122`, retired by spec-closure (a call later than its position has the code of that position), is
/// named by §3 rule 0; `E0610`, retired by spec-closure (`include_str` stands wherever an expression is), is named by §20 rule 1;
/// `E0440`, retired by spec-closure (`!` on an `Event` is an operator with no impl, `E0180`), is named by §13 rule 1; `E0443`, retired by spec-closure (a `cross` or an `at` is legal in `analog`), is named by §13 rule 10;
/// `E0361`, retired by spec-closure (a template value takes a param block, §8.4.4), is named by the Resolution of §8.4.4;
/// `E0131`, retired by spec-closure, is named by Appendix G ("Closed in this specification").
const RETIRED_CODES: [&str; 21] = ["E0457", "E0611", "E0102", "E0331", "E0150", "E0151", "E0906", "E0908", "E0701", "E0456", "E0351", "E0205", "E0206", "E0132", "E0134", "E0122", "E0610", "E0440", "E0443", "E0361", "E0131"];

#[test]
fn construct_counts_64_constructs() {
    // POL-08 AC 8, amended by explicit-unknowns (replaces `b1_still_counts_65_constructs`): the
    // literal `Unknown`, the contextual keyword `resolve` and the method `level` leave, so the
    // count and the rows agree at 62 (60 since generics phase D: `m` and `dtemp` left, 58 since code-clarity T123:
    // `emit!` and `include_str!` left, 59 since spice-models T2: the contextual keyword `alias`, 60 since T84: the core module `convolve`,
    // 64 since amendment A4: the nature field `value` left, its row 14 retired and not reused, and the five capability traits came as
    // rows 61 to 65), and the B.1.1 kinds add up to it.
    let sec = SpecTables::section(&Specification::page("appendix_b_grammar.md"), "## B.1 ");
    assert!(sec.contains("**64**"), "B.1 states 64");
    let rows = SpecTables::table_rows(&SpecTables::section(&sec, "### B.1.2"));
    assert_eq!(rows.len(), 64, "B.1.2 holds 64 rows");
    let numbers: Vec<usize> = rows.iter().map(|r| r[0].parse().expect("row numbers are integers")).collect();
    assert_eq!(numbers, (1..=65).filter(|n| *n != 14).collect::<Vec<_>>(), "rows 1 to 65, row 14 retired");
    let kinds: usize = SpecTables::table_rows(&SpecTables::section(&sec, "### B.1.1")).iter().filter_map(|r| r[2].parse::<usize>().ok()).sum();
    assert_eq!(kinds, 64, "the kinds of B.1.1 sum to the count");
    assert!(rows.iter().any(|r| r[1] == "`convolve`" && r[2] == "core function over a carrier"), "B.1.2 lists `convolve` as a core function over a carrier");
    assert!(rows.iter().any(|r| r[1] == "`alias`" && r[2] == "contextual keyword"), "B.1.2 lists `alias` as a contextual keyword");
    for capability in ["`Discrete`", "`Potential`", "`Flow`", "`Continuous`", "`Conservative`"] {
        assert!(rows.iter().any(|r| r[1] == capability && r[2] == "trait"), "B.1.2 lists {capability} as a trait");
    }
    for gone in ["Unknown", "`resolve`", "`level`", "`emit!`", "`include_str!`", "`value`"] {
        assert!(!rows.iter().any(|r| r[1] == gone), "B.1.2 still lists {gone}");
    }
}

#[test]
fn every_method_called_in_a_spec_fence_is_catalogued() {
    // POL-02 AC 2: a called name is in Appendix H, a B.1 method, or declared
    // by a fence. The scan tokenizes with the crate's lexer.
    let (called, declared) = Specification::fence_names();
    let h = Specification::library_page();
    let mut known = BTreeSet::new();
    for group in ["## H.1", "## H.2", "## H.3", "## H.4", "## H.5", "## H.6", "## H.7"] {
        known.extend(Specification::first_cell_names(&SpecTables::section(&h, group)));
    }
    let b1 = SpecTables::section(&Specification::page("appendix_b_grammar.md"), "### B.1.2");
    for row in SpecTables::table_rows(&b1) {
        if row[2].contains("method") {
            known.insert(row[1].trim_matches('`').to_string());
        }
    }
    let missing: Vec<_> = called.iter().filter(|(n, _)| !known.contains(*n) && !declared.contains(*n)).collect();
    assert!(missing.is_empty(), "methods called in a fence and listed nowhere: {missing:?}");
    assert!(called.len() >= 20, "the scan found the fences' methods: {called:?}");
}

#[test]
fn appendix_methods_is_in_the_file_map_and_navigation() {
    // POL-02 AC 4.
    let map = SpecTables::section(&Specification::page("index.md"), "### 0.8");
    assert!(map.contains("appendix_h_library.md"), "§0.8 lists the file");
    let nav = std::fs::read_to_string(Specification::root().join("mkdocs.yml")).expect("mkdocs.yml");
    let line = nav.lines().find(|l| l.contains("spec/appendix_h_library.md")).expect("nav entry");
    assert!(line.contains("H."), "{line}");
}

#[test]
fn error_code_rows_carry_a_code_and_a_replacement() {
    // POL-01 AC 3: the code sits in the second cell, the replacement in the
    // third, and no first cell is a code (the parse-phase fixture guard of
    // `msl_errors` scrapes first cells).
    let rows = SpecTables::table_rows(&Specification::removed_forms_section());
    assert_eq!(rows.len(), 22);
    for row in rows {
        assert_eq!(row.len(), 3, "Removed | Reported as | Write instead: {row:?}");
        assert!(!row[0].trim_matches('`').starts_with('E'), "first cell is a code: {row:?}");
        let codes = Specification::codes_in(&row[1]);
        // The one row with two codes: a form of a generic parameter or a struct-literal field is `E0900` at parse, and an
        // attribute other than `#[stage]` on a parameter is `E0904` at the attribute check (A.1, B.3.6).
        let two_codes = row[0].starts_with("attributes and doc comments on a generic parameter");
        assert_eq!(codes.len(), if two_codes { 2 } else { 1 }, "one code in the second cell: {row:?}");
        assert!(codes.iter().all(|code| ["E0101", "E0900", "E0903", "E0904", "E0905"].contains(&code.as_str())), "{row:?}");
        assert_eq!(codes.contains(&"E0904".to_string()), two_codes, "{row:?}");
        assert!(!row[2].is_empty(), "a replacement: {row:?}");
    }
}

/// The special cases of the code-clarity inventory a revision removed, which §0.11 must name: S1 to S8, S10 to S17. S18 to S20
/// are kept (the reasons of S19 and S20 are written in `std/lib.msl`); S9 belongs to the spec-closure feature; S10, S13 and S17
/// went with the table of built-in names.
const REMOVED_SPECIAL_CASES: [&str; 17] = ["S1", "S2", "S3", "S4", "S5", "S6", "S7", "S8", "S10", "S11", "S12", "S13", "S14", "S15", "S16", "S17", "S11 (modules)"];

impl Specification {
    /// The anchor a heading line has on the rendered page: lower case, only letters, digits, `_` and `-`, a space a hyphen.
    fn anchor_of(heading: &str) -> String {
        let text = heading.trim_start_matches('#').trim().to_lowercase();
        let kept: String = text.chars().filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' ')).collect();
        kept.split_whitespace().collect::<Vec<_>>().join("-")
    }

    /// The anchors of every heading of `docs/spec/<file>`.
    fn anchors(file: &str) -> BTreeSet<String> {
        Self::page(file).lines().filter(|line| line.starts_with('#')).map(Self::anchor_of).collect()
    }

    /// The targets of the inline links of `cell`, each as (file, anchor), the anchor empty for a link to a page.
    fn links_in(cell: &str) -> Vec<(String, String)> {
        let mut links = Vec::new();
        let mut rest = cell;
        while let Some(start) = rest.find("](") {
            let after = &rest[start + 2..];
            let Some(end) = after.find(')') else { break };
            let target = &after[..end];
            let (file, anchor) = target.split_once('#').unwrap_or((target, ""));
            links.push((file.to_string(), anchor.to_string()));
            rest = &after[end..];
        }
        links
    }
}

#[test]
fn the_revision_note_names_every_special_case_removed() {
    // CC-11 AC 3 (T114): §0.11 holds a row for each special case a revision removed, each with the sections that now state
    // the rule, and every link of the row names a page of the specification and a heading on it.
    let note = SpecTables::section(&Specification::page("index.md"), "### 0.11");
    let rows = SpecTables::table_rows(&note);
    let mut broken = Vec::new();
    for case in REMOVED_SPECIAL_CASES {
        let row = rows.iter().find(|row| row[0] == case).unwrap_or_else(|| panic!("§0.11 has no row for {case}"));
        assert_eq!(row.len(), 4, "{case}: Special case | What it was | What it is now | Sections: {row:?}");
        assert!(!row[1].is_empty() && !row[2].is_empty(), "{case} says what it was and what it is now");
        let links = Specification::links_in(&row[3]);
        assert!(!links.is_empty(), "{case} links the sections that state the rule");
        for (file, anchor) in links {
            if !Specification::root().join("docs/spec").join(&file).is_file() {
                broken.push(format!("{case}: `{file}` is no page of the specification"));
            } else if !anchor.is_empty() && !Specification::anchors(&file).contains(&anchor) {
                broken.push(format!("{case}: `{file}` has no heading `#{anchor}`"));
            }
        }
    }
    assert!(broken.is_empty(), "links of §0.11 that lead nowhere: {broken:#?}");
    let mut seen = BTreeSet::new();
    for row in &rows {
        assert!(seen.insert(row[0].clone()), "§0.11 has two rows for {}", row[0]);
    }
}

#[test]
fn every_internal_link_of_the_specification_names_a_heading_that_exists() {
    // A link inside `docs/spec/*.md` to a page or a heading of the specification resolves: a renamed heading breaks no link.
    let pages: Vec<String> = std::fs::read_dir(Specification::root().join("docs/spec"))
        .expect("docs/spec is readable")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".md"))
        .collect();
    let mut broken = Vec::new();
    for page in &pages {
        for (file, anchor) in Specification::links_in(&Specification::page(page)) {
            let target = if file.is_empty() { page.clone() } else { file.clone() };
            if file.starts_with("http") || file.contains("..") || !target.ends_with(".md") {
                continue;
            }
            if !pages.contains(&target) {
                broken.push(format!("{page}: `{file}` is no page of the specification"));
            } else if !anchor.is_empty() && !Specification::anchors(&target).contains(&anchor) {
                broken.push(format!("{page}: `{target}` has no heading `#{anchor}`"));
            }
        }
    }
    assert!(broken.is_empty(), "internal links of the specification that name no heading:\n{}", broken.join("\n"));
}

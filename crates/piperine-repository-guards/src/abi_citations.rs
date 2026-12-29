//! The citations of the device ABI specification: `ABI §n.m` and `ABI Annex X` in sources and documents
//! must name a section that `docs/abi/` has, and nothing outside `.specs/` cites the retired document of
//! the previous contract. The section map says where each section and rule of the retired document went.

use std::collections::BTreeSet;
use std::path::Path;

use crate::allowance::Findings;
use crate::source_tree::SourceTree;

/// The crate whose files are not scanned: its own tests hold citations that are wrong on purpose.
const UNSCANNED_CRATE: &str = "piperine-repository-guards";

/// One scanned file: the crate it belongs to and its text.
#[derive(Clone, Debug)]
pub struct CitingFile {
    crate_name: String,
    text: String,
}

impl CitingFile {
    /// A file of the given crate and text.
    pub fn new(crate_name: &str, text: &str) -> CitingFile {
        CitingFile { crate_name: crate_name.to_string(), text: text.to_string() }
    }

    /// Every file that may cite the specification: the sources and tests of the crates and of the root package, the
    /// specification itself and the Book. The files of the guards crate are left out.
    pub fn of_workspace() -> Vec<CitingFile> {
        let root = SourceTree::workspace_root();
        let mut files = Vec::new();
        for directory in ["crates", "src", "tests", "docs/abi", "docs/book"] {
            let path = root.join(directory);
            if path.is_dir() {
                files.extend(SourceTree::files_under(&path).into_iter().filter_map(|file| Self::read(&root, &file)));
            }
        }
        files.into_iter().filter(|file| file.crate_name != UNSCANNED_CRATE).collect()
    }

    /// The file at `path`, when it is a text file of a kind that cites and not under `target` or a hidden directory.
    fn read(root: &Path, path: &Path) -> Option<CitingFile> {
        let relative = path.strip_prefix(root).ok()?;
        let hidden = relative.components().any(|part| part.as_os_str().to_string_lossy().starts_with('.') || part.as_os_str() == "target");
        let kind = path.extension().and_then(|extension| extension.to_str()).unwrap_or("");
        if hidden || !["rs", "md", "msl", "html", "tsv"].contains(&kind) {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        let crate_name = match relative.components().take(2).map(|part| part.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().as_slice() {
            [first, second] if first == "crates" => second.clone(),
            _ => "piperine".to_string(),
        };
        Some(CitingFile { crate_name, text })
    }
}

/// The sections that the specification of `docs/abi/` has: the numbers of its chapters, sections and numbered
/// paragraphs, and the letters of its appendix_letters.
#[derive(Clone, Debug, Default)]
pub struct AbiSections {
    numbers: BTreeSet<String>,
    appendix_letters: BTreeSet<char>,
}

impl AbiSections {
    /// The sections of the files of `docs/abi/` in the workspace.
    pub fn of_workspace() -> AbiSections {
        let directory = SourceTree::workspace_root().join("docs/abi");
        let files: Vec<(String, String)> = SourceTree::files_under(&directory)
            .into_iter()
            .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
            .filter_map(|path| Some((path.file_name()?.to_string_lossy().to_string(), std::fs::read_to_string(&path).ok()?)))
            .collect();
        Self::of_files(&files)
    }

    /// The sections of files given as (file name, text) pairs.
    pub fn of_files(files: &[(String, String)]) -> AbiSections {
        let mut sections = AbiSections::default();
        for (name, text) in files {
            if let Some(letter) = Self::appendix_letter(name) {
                sections.appendix_letters.insert(letter);
            }
            sections.add_numbers_of(text);
        }
        sections
    }

    /// The letter of an annex file name: `annex_e_rust_authoring.md` is `E`.
    fn appendix_letter(name: &str) -> Option<char> {
        let rest = name.strip_prefix("annex_")?;
        let letter = rest.chars().next()?;
        (rest.chars().nth(1) == Some('_')).then(|| letter.to_ascii_uppercase())
    }

    /// Adds the number each heading and each paragraph that begins with its bold number gives, outside fenced code.
    fn add_numbers_of(&mut self, text: &str) {
        let mut inside_fence = false;
        for line in text.lines() {
            if line.starts_with("```") {
                inside_fence = !inside_fence;
            } else if !inside_fence {
                if let Some(number) = Self::number_of(line) {
                    self.numbers.insert(number);
                }
            }
        }
    }

    /// The number that a line gives its section: `## 8. Entry points`, `### 8.1 Rules`, `**8.1.3** text`.
    fn number_of(line: &str) -> Option<String> {
        let rest = line.strip_prefix("### ").or_else(|| line.strip_prefix("## ")).or_else(|| line.strip_prefix("**"))?;
        let number: String = rest.chars().take_while(|character| character.is_ascii_digit() || *character == '.').collect();
        let number = number.trim_end_matches('.').to_string();
        (!number.is_empty() && number.chars().next().is_some_and(|first| first.is_ascii_digit())).then_some(number)
    }

    /// Whether a citation, as `ABI §8.1` or `ABI Annex E`, names a section that exists.
    pub fn holds(&self, citation: &str) -> bool {
        if let Some(number) = citation.strip_prefix("ABI §") {
            return self.numbers.contains(number);
        }
        citation.strip_prefix("ABI Annex ").and_then(|letter| letter.chars().next()).is_some_and(|letter| self.appendix_letters.contains(&letter))
    }
}

/// The two rules over citations.
pub struct AbiCiteRules;

impl AbiCiteRules {
    /// The marker of a citation of a section number.
    const SECTION_MARKER: &'static str = "ABI §";
    /// The marker of a citation of an annex.
    const ANNEX_MARKER: &'static str = "ABI Annex ";

    /// The file name of the retired document, written in pieces so that this crate does not cite it by writing it.
    pub fn retired_document_name() -> String {
        format!("{}.{}", "abi", "md")
    }

    /// Every citation of the retired document: its file name, not part of a longer name. One finding per
    /// occurrence, keyed by the crate alone, so that an allowance is one row per crate that still cites.
    pub fn retired_document_cites(files: &[CitingFile]) -> Findings {
        let name = Self::retired_document_name();
        let mut findings = Findings::new();
        for file in files {
            for (at, _) in file.text.match_indices(&name) {
                let before = file.text[..at].chars().next_back();
                if before.is_none_or(|character| !(character.is_alphanumeric() || character == '_' || character == '-')) {
                    findings.add(&file.crate_name, "cites the retired document".to_string());
                }
            }
        }
        findings
    }

    /// Every citation of a section or an annex that the specification does not have, keyed by the crate alone.
    pub fn unresolved_cites(files: &[CitingFile], sections: &AbiSections) -> Findings {
        let mut findings = Findings::new();
        for file in files {
            for citation in Self::cites_of(&file.text) {
                if !sections.holds(&citation) {
                    findings.add(&file.crate_name, "cites a section the specification does not have".to_string());
                }
            }
        }
        findings
    }

    /// The section number `rest` begins with, its closing dot dropped, and the text after its digits and dots.
    fn section_number(rest: &str) -> Option<(&str, &str)> {
        let length = rest.find(|character: char| !(character.is_ascii_digit() || character == '.')).unwrap_or(rest.len());
        let number = rest[..length].trim_end_matches('.');
        number.chars().next().is_some_and(|first| first.is_ascii_digit()).then(|| (number, &rest[number.len()..]))
    }

    /// The citations written in a text: `ABI §n.m.k` (a number of digits and dots, a closing dot dropped) and
    /// `ABI Annex X`; `ABI §m, §n` and `ABI §m and §n` cite both sections. A marker with no number or no letter after it is a placeholder, not a citation.
    pub fn cites_of(text: &str) -> Vec<String> {
        let mut citations = Vec::new();
        for (at, _) in text.match_indices(Self::SECTION_MARKER) {
            let mut rest = &text[at + Self::SECTION_MARKER.len()..];
            while let Some((number, after)) = Self::section_number(rest) {
                citations.push(format!("{}{number}", Self::SECTION_MARKER));
                match after.strip_prefix(", §").or_else(|| after.strip_prefix(" and §")) {
                    Some(next) => rest = next,
                    None => break,
                }
            }
        }
        for (at, _) in text.match_indices(Self::ANNEX_MARKER) {
            let rest = &text[at + Self::ANNEX_MARKER.len()..];
            if let Some(letter) = rest.chars().next().filter(|letter| letter.is_ascii_uppercase()) {
                citations.push(format!("{}{letter}", Self::ANNEX_MARKER));
            }
        }
        citations
    }
}

/// One row of the section map: a section or a rule of the retired document, and where it went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionRow {
    kind: String,
    old: String,
    new: String,
    reason: String,
}

/// The section map: where each section and each rule of the retired document went.
#[derive(Clone, Debug)]
pub struct SectionMap {
    rows: Vec<SectionRow>,
}

impl SectionMap {
    /// The map of the device ABI feature folder.
    pub fn of_workspace() -> SectionMap {
        let path = SourceTree::workspace_root().join(".specs/features/device-abi-simplification/abi_section_map.tsv");
        Self::parse(&std::fs::read_to_string(path).expect("the section map of the retired document"))
    }

    /// The rows of a map text: tab-separated `kind old title new reason`, `#` lines and blank lines skipped.
    pub fn parse(text: &str) -> SectionMap {
        let rows = text
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
            .map(|line| {
                let cells: Vec<&str> = line.split('\t').collect();
                let cell = |at: usize| cells.get(at).map(|text| text.trim().to_string()).unwrap_or_default();
                SectionRow { kind: cell(0), old: cell(1), new: cell(3), reason: cell(4) }
            })
            .collect();
        SectionMap { rows }
    }

    /// The faults of the map: a row of an unknown kind, a `gone` with no reason, a target that is not a citation of
    /// a section that exists, or a row with no target.
    pub fn faults(&self, sections: &AbiSections) -> Vec<String> {
        let mut faults = Vec::new();
        for row in &self.rows {
            if row.kind != "section" && row.kind != "rule" {
                faults.push(format!("{}: the kind `{}` is neither section nor rule", row.old, row.kind));
            }
            if row.new == "gone" {
                if row.reason.is_empty() {
                    faults.push(format!("{}: gone says no reason", row.old));
                }
                continue;
            }
            let targets: Vec<&str> = row.new.split(',').map(str::trim).filter(|target| !target.is_empty()).collect();
            if targets.is_empty() {
                faults.push(format!("{}: no target", row.old));
            }
            faults.extend(targets.into_iter().filter(|target| !sections.holds(target)).map(|target| format!("{}: `{target}` is no section of the specification", row.old)));
        }
        faults
    }

    /// The headings of the retired document that have no section row, as `§n.m`.
    pub fn headings_without_a_row(&self, retired_document: &str) -> Vec<String> {
        let mut missing = Vec::new();
        let mut inside_fence = false;
        for line in retired_document.lines() {
            if line.starts_with("```") {
                inside_fence = !inside_fence;
            } else if !inside_fence {
                if let Some(number) = AbiSections::number_of(line).filter(|_| line.starts_with('#')) {
                    let key = format!("§{number}");
                    if !self.rows.iter().any(|row| row.kind == "section" && row.old == key) {
                        missing.push(key);
                    }
                }
            }
        }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A specification of two chapters, a numbered paragraph and one annex.
    struct Sample;

    impl Sample {
        fn sections() -> AbiSections {
            let files = vec![
                ("part.md".to_string(), "## 8. Entry points\n\n### 8.1 Rules\n\n**8.1.3** No alignment.\n\n```\n## 9. Not a heading\n```\n".to_string()),
                ("annex_e_rust.md".to_string(), "# Annex E\n".to_string()),
            ];
            AbiSections::of_files(&files)
        }
    }

    #[test]
    fn a_heading_a_numbered_paragraph_and_an_annex_are_sections_and_fenced_code_is_not() {
        let sections = Sample::sections();
        assert!(sections.holds("ABI §8") && sections.holds("ABI §8.1") && sections.holds("ABI §8.1.3") && sections.holds("ABI Annex E"));
        assert!(!sections.holds("ABI §9") && !sections.holds("ABI §8.2") && !sections.holds("ABI Annex D"));
    }

    #[test]
    fn a_citation_is_a_number_of_digits_and_dots_or_an_appendix_letter() {
        assert_eq!(AbiCiteRules::cites_of("see ABI §8.1. And ABI §n.m is a placeholder; ABI Annex E, ABI Annex x"), vec!["ABI §8.1", "ABI Annex E"]);
        assert_eq!(AbiCiteRules::cites_of("ABI §8.1, §9 and §12.4."), vec!["ABI §8.1", "ABI §9", "ABI §12.4"]);
    }

    #[test]
    fn only_a_citation_of_a_section_that_is_missing_is_found() {
        let files = [CitingFile::new("demo", "// ABI §8.1 and ABI §99 and ABI Annex Z")];
        assert_eq!(AbiCiteRules::unresolved_cites(&files, &Sample::sections()).count(), 2);
    }

    #[test]
    fn the_retired_document_is_found_by_its_name_alone() {
        let name = AbiCiteRules::retired_document_name();
        let text = format!("// ({name} §3) and device-{name} and my_{name} and {name}");
        let files = [CitingFile::new("demo", &text)];
        assert_eq!(AbiCiteRules::retired_document_cites(&files).count(), 2);
    }

    #[test]
    fn a_map_is_refused_for_a_gone_with_no_reason_a_missing_target_and_a_heading_with_no_row() {
        let map = SectionMap::parse("# comment\nsection\t§8\tEntry\tABI §8\t\nsection\t§9\tX\tgone\t\nrule\tP1\tOne\tABI §77\t\nrule\tP2\tTwo\t\t\n");
        let faults = map.faults(&Sample::sections());
        assert_eq!(faults.len(), 3, "{faults:?}");
        assert_eq!(map.headings_without_a_row("## 8. A\n### 8.1 B\n## 9. C\n"), vec!["§8.1"]);
    }
}

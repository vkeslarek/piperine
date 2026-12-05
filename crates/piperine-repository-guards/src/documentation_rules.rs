//! The documentation rules: every type, trait, function and method of product code carries a
//! doc comment, and every crate denies missing docs for its public items.

use crate::allowance::Findings;
use crate::item_scan::{ScannedKind, ItemScan, CodeOrigin};
use crate::source_tree::SourceTree;

/// The rules over doc comments.
pub struct DocumentationRules;

/// Prefixes of identifiers that are standards or names, not feature requirement ids.
const NOT_FEATURE_PREFIXES: [&str; 8] = ["MD", "UTF", "SHA", "ISO", "IEEE", "RFC", "AES", "CRC"];

impl DocumentationRules {
    /// The item kinds that must carry a doc comment.
    const DOCUMENTED: [ScannedKind; 5] = [ScannedKind::Type, ScannedKind::Trait, ScannedKind::Method, ScannedKind::FreeFunction, ScannedKind::NestedFunction];

    /// Every type, trait, function and method of product code is documented; a method of a trait
    /// `impl` is documented by the trait.
    pub fn undocumented_items(scan: &ItemScan) -> Findings {
        let mut findings = Findings::new();
        let undocumented = scan.items().iter().filter(|item| item.origin == CodeOrigin::Product && Self::DOCUMENTED.contains(&item.kind) && !item.documented && !item.is_documentation_exempt());
        for item in undocumented {
            findings.add(&item.crate_name, format!("{}::{}::{}", item.file.display(), item.scope, item.name));
        }
        findings
    }

    /// A doc comment cites the spec rule (`§n`), never a feature requirement id or a task
    /// id; `MD-n` decisions stay. A key is `file::ID`; an id with no spec rule is listed in
    /// `allowances/<crate>/requirement_tags.tsv`.
    pub fn feature_or_task_ids_in_doc_comments(tree: &SourceTree) -> Findings {
        let mut findings = Findings::new();
        for file in tree.files() {
            for line in file.text().lines().map(str::trim_start).filter(|line| line.starts_with("///") || line.starts_with("//!")) {
                for id in Self::ids_of(line) {
                    findings.add(file.crate_name(), format!("{}::{id}", file.path().display()));
                }
            }
        }
        findings
    }

    /// The feature requirement ids and task ids written in one line.
    fn ids_of(line: &str) -> Vec<String> {
        let bytes = line.as_bytes();
        let mut ids = Vec::new();
        let mut start = 0;
        while start < bytes.len() {
            if !bytes[start].is_ascii_uppercase() || (start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_' || bytes[start - 1] == b'-')) {
                start += 1;
                continue;
            }
            let letters = bytes[start..].iter().take_while(|byte| byte.is_ascii_uppercase()).count();
            let after = start + letters;
            let prefix_digits = bytes[after..].iter().take_while(|byte| byte.is_ascii_digit()).count();
            let hyphenated = bytes.get(after + prefix_digits) == Some(&b'-');
            let digits_from = if hyphenated { after + prefix_digits + 1 } else { after };
            let digits = bytes[digits_from.min(bytes.len())..].iter().take_while(|byte| byte.is_ascii_digit()).count();
            let end = digits_from + digits;
            let bounded = bytes.get(end).is_none_or(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_');
            let word = &line[start..after];
            let feature_id = (2..=5).contains(&letters) && hyphenated && digits > 0 && !NOT_FEATURE_PREFIXES.contains(&word);
            let task_id = word == "T" && !hyphenated && (1..=3).contains(&digits) && line[after..end].parse::<usize>().is_ok_and(|number| number >= 4);
            if bounded && (feature_id || task_id) {
                ids.push(line[start..end].to_string());
            }
            start = end.max(start + 1);
        }
        ids
    }

    /// Every crate root carries `#![deny(missing_docs)]`.
    pub fn crates_without_the_deny(tree: &SourceTree, scan: &ItemScan) -> Findings {
        let mut findings = Findings::new();
        for file in tree.files().iter().filter(|file| file.path().file_name().is_some_and(|name| name == "lib.rs") && file.path().parent().is_some_and(|directory| directory.ends_with("src"))) {
            let denied = scan.of_kind(ScannedKind::LintAttribute).any(|item| item.file == file.path() && item.detail == "inner" && item.name == "deny(missing_docs)");
            if !denied {
                findings.add(file.crate_name(), file.path().display().to_string());
            }
        }
        findings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feature_id_and_a_task_id_are_found_and_a_decision_a_terminal_and_a_standard_are_not() {
        assert_eq!(DocumentationRules::ids_of("/// Reads the plan (DIG-09 AC 1) as T47 says; MD-13 and UTF-8 stay, T0 is a terminal."), vec!["DIG-09", "T47"]);
        assert_eq!(DocumentationRules::ids_of("//! see CV-24, CV-25"), vec!["CV-24", "CV-25"]);
    }

    #[test]
    fn an_id_whose_prefix_ends_in_a_digit_is_found() {
        assert_eq!(DocumentationRules::ids_of("/// as of LRMW2-53, and (LRMW2-54)"), vec!["LRMW2-53", "LRMW2-54"]);
        assert!(DocumentationRules::ids_of("/// SHA2-256 and UTF8-1 are standards").is_empty());
    }

    #[test]
    fn only_doc_comment_lines_are_read() {
        let tree = SourceTree::of_sources(&[("crates/demo/src/lib.rs", "// DIG-09 in a line comment\n/// DIG-10 in a doc\nfn f() {}\n")]);
        let findings = DocumentationRules::feature_or_task_ids_in_doc_comments(&tree);
        assert_eq!(findings.count(), 1);
    }
}

//! The structure rules: every crate says what it is for and lists its modules,
//! and no module is named for no concern.

use syn::Item;

use crate::allowance::Findings;
use crate::item_scan::{ScannedKind, ItemScan, CodeOrigin};
use crate::module_declaration::ModuleDeclaration;
use crate::source_tree::SourceTree;

/// Module names that say nothing about their concern.
const EMPTY_MODULE_NAMES: [&str; 5] = ["utils", "util", "helpers", "helper", "misc"];

/// A module named `common` is as empty as those, outside test support.
const SHARED_NAME: &str = "common";

/// The rules over a crate's shape.
pub struct StructureRules;

impl StructureRules {
    /// A crate's root file opens with a `//!` doc that names every module the root declares.
    pub fn crate_docs(tree: &SourceTree) -> Findings {
        let mut findings = Findings::new();
        for file in tree.files() {
            let Some(crate_name) = Self::root_crate(file.path(), file.crate_name()) else { continue };
            let Ok(syntax) = file.syntax() else { continue };
            let doc = Self::doc_text(syntax);
            if doc.trim().is_empty() {
                findings.add(&crate_name, format!("{}::purpose", file.path().display()));
                continue;
            }
            for item in &syntax.items {
                let Item::Mod(module) = item else { continue };
                if ModuleDeclaration::is_cfg_test(&module.attrs) {
                    continue;
                }
                let name = module.ident.to_string();
                if !doc.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|word| word == name) {
                    findings.add(&crate_name, format!("{}::module {name}", file.path().display()));
                }
            }
        }
        findings
    }

    /// A crate's root doc has a paragraph that starts `Data path:` and writes the path its data takes
    /// as backticked types joined by `→`; each type the path names is declared in the workspace.
    pub fn data_paths(tree: &SourceTree, scan: &ItemScan) -> Findings {
        let declared: std::collections::BTreeSet<&str> = scan.of_kind(ScannedKind::Type).chain(scan.of_kind(ScannedKind::Trait)).map(|item| item.name.as_str()).collect();
        let mut findings = Findings::new();
        for file in tree.files() {
            let Some(crate_name) = Self::root_crate(file.path(), file.crate_name()) else { continue };
            let Ok(syntax) = file.syntax() else { continue };
            let path = Self::data_path_paragraph(&Self::doc_text(syntax));
            let types = path.as_deref().map(Self::type_names).unwrap_or_default();
            if !path.as_deref().is_some_and(|text| text.contains('→')) || types.is_empty() {
                findings.add(&crate_name, format!("{}::data path", file.path().display()));
                continue;
            }
            for name in types.iter().filter(|name| !declared.contains(name.as_str())) {
                findings.add(&crate_name, format!("{}::type {name}", file.path().display()));
            }
        }
        findings
    }

    /// The paragraph of `doc` that starts `Data path:`, its lines joined by a space.
    fn data_path_paragraph(doc: &str) -> Option<String> {
        let mut lines = doc.lines().map(str::trim).skip_while(|line| !line.starts_with("Data path:"));
        let first = lines.next()?;
        let rest: Vec<&str> = lines.take_while(|line| !line.is_empty()).collect();
        Some(std::iter::once(first).chain(rest).collect::<Vec<_>>().join(" "))
    }

    /// The backticked names of `text` that start with an upper-case letter, up to their first `<`, `::` or `(`.
    fn type_names(text: &str) -> Vec<String> {
        text.split('`').skip(1).step_by(2).filter(|span| span.starts_with(|c: char| c.is_ascii_uppercase())).map(|span| span.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or_default().to_string()).collect()
    }

    /// The crate the file is the root of (`src/lib.rs`, or `src/main.rs` of a crate with no `lib.rs`).
    fn root_crate(path: &std::path::Path, crate_name: &str) -> Option<String> {
        let name = path.file_name()?.to_str()?;
        let directory = path.parent()?;
        let in_src = directory.ends_with("src") && directory.parent().is_some_and(|crate_directory| crate_directory.file_name().is_some_and(|n| n == crate_name) || crate_directory.as_os_str().is_empty());
        if !in_src {
            return None;
        }
        match name {
            "lib.rs" => Some(crate_name.to_string()),
            "main.rs" if !SourceTree::workspace_root().join(directory).join("lib.rs").exists() => Some(crate_name.to_string()),
            _ => None,
        }
    }

    /// The text of the file's `//!` doc comment.
    fn doc_text(file: &syn::File) -> String {
        let mut text = String::new();
        for attribute in file.attrs.iter().filter(|a| a.path().is_ident("doc")) {
            if let syn::Meta::NameValue(pair) = &attribute.meta {
                if let syn::Expr::Lit(literal) = &pair.value {
                    if let syn::Lit::Str(line) = &literal.lit {
                        text.push_str(&line.value());
                        text.push('\n');
                    }
                }
            }
        }
        text
    }

    /// The Rust files of the workspace named `mod.rs`: a module with children is `x.rs` beside `x/`
    /// (Q6), so the tab of an editor says what the file is.
    pub fn mod_rs_files(tree: &SourceTree) -> Vec<String> {
        tree.files().iter().filter(|file| file.path().file_name().is_some_and(|name| name == "mod.rs")).map(|file| file.path().display().to_string()).collect()
    }

    /// No module is named `utils`, `helpers`, `misc` or `common` outside test support.
    pub fn empty_module_names(scan: &ItemScan) -> Findings {
        let mut findings = Findings::new();
        for item in scan.of_kind(ScannedKind::Module).filter(|item| item.origin == CodeOrigin::Product) {
            if EMPTY_MODULE_NAMES.contains(&item.name.as_str()) || item.name == SHARED_NAME {
                findings.add(&item.crate_name, format!("{}::{}", item.file.display(), item.name));
            }
        }
        findings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_data_path_names_declared_types_joined_by_arrows_and_a_crate_without_one_is_found() {
        let declared = "//! Data path: `Input` → `Output`.\n";
        let missing_type = "//! Data path: `Input` → `Gone`.\n";
        let absent = "//! Purpose only.\n";
        let sources = |lib: &str| vec![("crates/demo/src/lib.rs", lib.to_string()), ("crates/demo/src/types.rs", "pub struct Input; pub struct Output;".to_string())];
        let findings = |lib: &str| {
            let owned = sources(lib);
            let borrowed: Vec<(&str, &str)> = owned.iter().map(|(path, text)| (*path, text.as_str())).collect();
            let tree = SourceTree::of_sources(&borrowed);
            let scan = ItemScan::of(&tree);
            StructureRules::data_paths(&tree, &scan).count()
        };
        assert_eq!(findings(&format!("{declared}pub mod types;\n")), 0);
        assert_eq!(findings(&format!("{missing_type}pub mod types;\n")), 1);
        assert_eq!(findings(&format!("{absent}pub mod types;\n")), 1);
    }

    #[test]
    fn a_file_named_mod_rs_is_found_and_a_module_file_beside_its_directory_is_not() {
        let tree = SourceTree::of_sources(&[
            ("crates/demo/src/lib.rs", "pub mod math;\n"),
            ("crates/demo/src/math.rs", "pub mod linear;\n"),
            ("crates/demo/src/math/linear.rs", ""),
            ("crates/demo/src/old/mod.rs", ""),
        ]);
        assert_eq!(StructureRules::mod_rs_files(&tree), vec!["crates/demo/src/old/mod.rs".to_string()]);
    }
}

//! The macro exception of rule 7 (MD-90): no source defines a `macro_rules!` macro, only the crate
//! `piperine-abi-macros` is a proc-macro crate, and only its own tests and the Book's listings use
//! its attributes. The crate does not exist yet, so both guards hold trivially until it does.

use piperine_repository_guards::SourceTree;
use syn::visit::Visit;

/// The only crate that may be a proc-macro crate.
const AUTHORING_CRATE_DIRECTORY: &str = "crates/piperine-abi-macros";

/// The paths, relative to the repository, whose sources may name the attributes' crate.
const ATTRIBUTE_USERS: [&str; 2] = ["crates/piperine-abi-macros/tests/", "tests/book/"];

/// Collects the `macro_rules!` definitions of one file by line.
struct MacroDefinitions {
    lines: Vec<usize>,
}

impl<'ast> Visit<'ast> for MacroDefinitions {
    fn visit_item_macro(&mut self, item: &'ast syn::ItemMacro) {
        if item.mac.path.is_ident("macro_rules") {
            self.lines.push(syn::spanned::Spanned::span(item).start().line);
        }
        syn::visit::visit_item_macro(self, item);
    }
}

/// What the macro exception forbids, over sources and manifests given as data so a violating input can be tested.
struct MacroExceptionRules;

impl MacroExceptionRules {
    /// The name of the attributes' crate as it is written in a `use` or a path, spelled in pieces so this file does not name it.
    fn attribute_crate_path() -> String {
        ["piperine", "abi", "macros"].join("_")
    }

    /// The `path:line` of every `macro_rules!` definition in the tree.
    fn macro_definitions(tree: &SourceTree) -> Vec<String> {
        let mut found = Vec::new();
        for source in tree.files() {
            let Ok(syntax) = source.syntax() else { continue };
            let mut definitions = MacroDefinitions { lines: Vec::new() };
            definitions.visit_file(syntax);
            found.extend(definitions.lines.iter().map(|line| format!("{}:{line}", source.path().display())));
        }
        found
    }

    /// The manifests, as (path relative to the repository, text), that declare `proc-macro = true` outside the authoring crate.
    fn proc_macro_manifests(manifests: &[(String, String)]) -> Vec<String> {
        manifests
            .iter()
            .filter(|(path, _)| !path.starts_with(AUTHORING_CRATE_DIRECTORY))
            .filter(|(_, text)| SourceTree::manifest_section(text, "lib").lines().any(|line| line.replace(' ', "") == "proc-macro=true"))
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// The sources that name the attributes' crate and are neither its own tests nor a Book listing.
    fn attribute_users(tree: &SourceTree) -> Vec<String> {
        let name = Self::attribute_crate_path();
        tree.files()
            .iter()
            .filter(|source| source.text().contains(&name))
            .map(|source| source.path().display().to_string())
            .filter(|path| !ATTRIBUTE_USERS.iter().any(|allowed| path.starts_with(allowed)))
            .collect()
    }

    /// Every manifest of the repository as (path relative to the repository, text).
    fn workspace_manifests() -> Vec<(String, String)> {
        let root = SourceTree::workspace_root();
        SourceTree::manifest_paths()
            .into_iter()
            .map(|path| (path.strip_prefix(&root).unwrap_or(&path).display().to_string(), std::fs::read_to_string(&path).unwrap_or_default()))
            .collect()
    }
}

#[test]
fn only_the_abi_authoring_crate_defines_a_macro() {
    assert_eq!(MacroExceptionRules::macro_definitions(&SourceTree::of_workspace()), Vec::<String>::new(), "no source defines a macro_rules! macro");
    assert_eq!(
        MacroExceptionRules::proc_macro_manifests(&MacroExceptionRules::workspace_manifests()),
        Vec::<String>::new(),
        "only crates/piperine-abi-macros declares proc-macro = true"
    );
}

#[test]
fn the_attributes_are_used_only_where_allowed() {
    assert_eq!(
        MacroExceptionRules::attribute_users(&SourceTree::of_workspace()),
        Vec::<String>::new(),
        "only the authoring crate's tests and the Book's listings name its attributes"
    );
}

#[test]
fn a_definition_a_proc_macro_manifest_and_a_use_outside_the_exception_are_found() {
    let violating = SourceTree::of_sources(&[
        ("crates/piperine-plan/src/lib.rs", "macro_rules! twice { ($x:expr) => { $x + $x }; }\n"),
        ("crates/piperine-solver/src/lib.rs", &format!("use {}::device;\n", MacroExceptionRules::attribute_crate_path())),
        ("tests/book/abi.rs", &format!("use {}::device;\n", MacroExceptionRules::attribute_crate_path())),
        ("crates/piperine-abi-macros/tests/twins/main.rs", &format!("use {}::device;\n", MacroExceptionRules::attribute_crate_path())),
    ]);
    assert_eq!(MacroExceptionRules::macro_definitions(&violating), ["crates/piperine-plan/src/lib.rs:1"]);
    assert_eq!(MacroExceptionRules::attribute_users(&violating), ["crates/piperine-solver/src/lib.rs"]);
    let manifests = [
        ("crates/piperine-plan/Cargo.toml".to_string(), "[lib]\nproc-macro = true\n".to_string()),
        ("crates/piperine-abi-macros/Cargo.toml".to_string(), "[lib]\nproc-macro = true\n".to_string()),
    ];
    assert_eq!(MacroExceptionRules::proc_macro_manifests(&manifests), ["crates/piperine-plan/Cargo.toml"]);
}

#[test]
fn a_tree_without_the_exception_is_clean() {
    let clean = SourceTree::of_sources(&[("crates/piperine-plan/src/lib.rs", "/// Adds.\nfn add() {}\n")]);
    assert!(MacroExceptionRules::macro_definitions(&clean).is_empty() && MacroExceptionRules::attribute_users(&clean).is_empty());
    assert!(MacroExceptionRules::proc_macro_manifests(&[("crates/piperine-plan/Cargo.toml".to_string(), "[lib]\nname = \"x\"\n".to_string())]).is_empty());
}

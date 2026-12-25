//! The structure guards: every crate says what it is for and lists its modules in the
//! doc of its root, no module is named for no concern, and no file is named `mod.rs` (a module with
//! children is `x.rs` beside `x/`). Ratchets over `allowances/<crate>/<guard>.tsv`.

use piperine_repository_guards::{ItemScan, SourceTree, StructureRules};

#[test]
fn every_crate_states_its_purpose_and_module_map() {
    let tree = SourceTree::of_workspace();
    StructureRules::crate_docs(&tree).judge("crate_docs").assert_clean("crate_docs");
}

#[test]
fn every_crate_states_its_data_path_with_existing_types() {
    let tree = SourceTree::of_workspace();
    let scan = ItemScan::of(&tree);
    StructureRules::data_paths(&tree, &scan).judge("data_paths").assert_clean("data_paths");
}

#[test]
fn no_module_is_named_for_no_concern() {
    let scan = ItemScan::of(&SourceTree::of_workspace());
    StructureRules::empty_module_names(&scan).judge("empty_module_names").assert_clean("empty_module_names");
}

#[test]
fn no_file_is_named_mod_rs() {
    let tree = SourceTree::of_workspace();
    let found = StructureRules::mod_rs_files(&tree);
    assert!(found.is_empty(), "a module with children is `x.rs` beside `x/`, never `x/mod.rs` (Q6):\n{}", found.join("\n"));
}

/// The steps of the path a design takes, with the type that owns each and the crate that declares it.
const ARCHITECTURE_STEPS: [(&str, &str, &str); 11] = [
    (".msl", "File", "piperine-language"),
    ("POM", "Design", "piperine-language"),
    ("types", "Types", "piperine-language"),
    ("elaboration", "Elaborator", "piperine-language"),
    ("IR", "Ir", "piperine-ir"),
    ("plan", "BodyPlan", "piperine-plan"),
    ("transpile", "Transpiler", "piperine-transpile"),
    ("ABI", "DeviceImplementation", "piperine-abi"),
    ("solver", "Protocol", "piperine-solver"),
    ("api", "Session", "piperine-api"),
    ("cli", "Cli", "piperine-cli"),
];

/// The table rows of `ARCHITECTURE.md`.
struct ArchitectureRows;

impl ArchitectureRows {
    /// The cells of one table row of the document, backticks removed, or `None` for a line that is not a row.
    fn cells(line: &str) -> Option<Vec<String>> {
        let cells: Vec<&str> = line.trim().strip_prefix('|')?.split('|').map(str::trim).collect();
        Some(cells.iter().map(|cell| cell.trim_matches('`').to_string()).collect())
    }
}

#[test]
fn the_architecture_document_names_every_step_and_owner() {
    let root = SourceTree::workspace_root();
    let document = std::fs::read_to_string(root.join("ARCHITECTURE.md")).expect("ARCHITECTURE.md exists at the root");
    let scan = ItemScan::of(&SourceTree::of_workspace());
    let rows: Vec<Vec<String>> = document.lines().filter_map(ArchitectureRows::cells).collect();
    let mut problems = Vec::new();
    let mut last_line = 0;
    for (step, owner, crate_name) in ARCHITECTURE_STEPS {
        let line = document.lines().position(|line| ArchitectureRows::cells(line).is_some_and(|cells| cells.len() >= 3 && cells[0] == step && cells[1] == owner && cells[2] == crate_name));
        match line {
            None => problems.push(format!("no row `| {step} | `{owner}` | `{crate_name}` | ..`")),
            Some(line) if line < last_line => problems.push(format!("the row of `{step}` is out of order")),
            Some(line) => last_line = line,
        }
        let declared = scan.items().iter().any(|item| matches!(item.kind, piperine_repository_guards::ScannedKind::Type | piperine_repository_guards::ScannedKind::Trait) && item.name == owner && item.crate_name == crate_name);
        if !declared {
            problems.push(format!("`{owner}` is not declared in `{crate_name}`"));
        }
    }
    for crate_name in SourceTree::crate_names() {
        if !rows.iter().any(|cells| cells.len() >= 2 && cells[0] == crate_name) {
            problems.push(format!("the crate table has no row for `{crate_name}`"));
        }
    }
    assert!(problems.is_empty(), "ARCHITECTURE.md:\n{}", problems.join("\n"));
    // The chapter's own file when it has one, else its section of `content.html`: the order of `build.py`.
    let book = std::fs::read_to_string(root.join("docs/book/chapters/structure.html")).or_else(|_| std::fs::read_to_string(root.join("docs/book/content.html"))).expect("the Book exists");
    let chapter = book.split("<h2>How Piperine is organized</h2>").nth(1).and_then(|rest| rest.split("</section>").next()).expect("the Book has the organization chapter");
    let claude = std::fs::read_to_string(root.join("CLAUDE.md")).expect("CLAUDE.md exists");
    for (step, owner, _) in ARCHITECTURE_STEPS {
        assert!(chapter.contains(owner), "the Book's organization chapter does not name `{owner}`, the owner of {step}");
        assert!(claude.contains(owner), "CLAUDE.md does not name `{owner}`, the owner of {step}");
    }
}

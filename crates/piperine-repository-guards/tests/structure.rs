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

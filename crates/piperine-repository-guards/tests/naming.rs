//! The naming guards (CC-05, CC-10 AC 4): every declared name is made of words of the dictionary or
//! terms of the domain glossary, and no bare type name is declared twice in product code. No
//! allowance holds a finding of either: a name that fails is renamed. A comment spells no name the rename map
//! retired, and every backticked `Type::member` path of a comment names a member the workspace's `Type` has.

use piperine_repository_guards::{DeclaredMembers, Dictionary, Glossary, ItemScan, NamingRules, RenameMap, RenamedNames, SourceTree};

#[test]
fn every_declared_name_is_words_or_glossary() {
    let scan = ItemScan::of(&SourceTree::of_workspace());
    let glossary = Glossary::read();
    let left_behind = NamingRules::undeclared_other_meanings(&scan, &glossary);
    assert!(left_behind.is_empty(), "data/glossary.tsv names, in a third column, names no item declares (delete them):\n{}", left_behind.join("\n"));
    let findings = NamingRules::undeclared_words(&scan, &glossary, &Dictionary::read());
    findings.assert_none("undeclared_words");
}

#[test]
fn no_bare_type_name_is_declared_twice() {
    let scan = ItemScan::of(&SourceTree::of_workspace());
    NamingRules::repeated_type_names(&scan).assert_none("repeated_type_names");
}

#[test]
fn the_rename_map_is_complete_and_collision_free() {
    let map = RenameMap::read();
    let unwords = map.rows_without_words(&Glossary::read(), &Dictionary::read());
    assert!(unwords.is_empty(), "renames.tsv rows whose new name is not made of words or glossary terms, or is the old name:\n{}", unwords.iter().map(|row| format!("{} -> {}", row.old, row.new)).collect::<Vec<_>>().join("\n"));
    assert!(map.collisions().is_empty(), "renames.tsv gives one new name to one place twice:\n{}", map.collisions().join("\n"));
    let declared = map.collisions_with_declared(&ItemScan::of(&SourceTree::of_workspace()));
    assert!(declared.is_empty(), "renames.tsv gives a type or trait the name another file declares today:\n{}", declared.join("\n"));
}

#[test]
fn no_renamed_name_survives_in_a_comment() {
    let tree = SourceTree::of_workspace();
    let msl_texts = SourceTree::msl_texts_of_workspace();
    let found = RenamedNames::of(&RenameMap::read(), &tree, &msl_texts).mentions(&tree);
    assert!(found.is_empty(), "a comment or message spells a name the rename map retired (spell the new one):\n{}", found.join("\n"));
}

#[test]
fn every_member_path_of_a_comment_names_a_member_of_its_type() {
    let tree = SourceTree::of_workspace();
    let msl_texts = SourceTree::msl_texts_of_workspace();
    let found = DeclaredMembers::of(&tree, &msl_texts).unresolved_paths(&tree);
    assert!(found.is_empty(), "a comment names `Type::member` where the workspace's `Type` has no such field, variant, method, const or associated type (name the owner):\n{}", found.join("\n"));
}

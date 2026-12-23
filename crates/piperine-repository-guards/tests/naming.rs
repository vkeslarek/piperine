//! The naming guards: every declared name is made of words of the dictionary or
//! terms of the domain glossary, and no bare type name is declared twice in product code. No
//! allowance holds a finding of either: a name that fails is renamed. A comment spells no name the rename map
//! retired, and every backticked `Type::member` path of a comment names a member the workspace's `Type` has. No public type
//! of the host library carries the name of its crate as a prefix.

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

/// The public types of the host library whose name starts with `Api`.
struct ApiPrefixed;

impl ApiPrefixed {
    /// The crate directory of the host library.
    const HOST_CRATE: &str = "piperine-api";

    /// One line per public `struct`, `enum`, `trait` or `type` of the host library's `src/` whose name starts with `Api`: `file: name`.
    fn of(tree: &SourceTree) -> Vec<String> {
        let mut found = Vec::new();
        for file in tree.files().iter().filter(|file| file.crate_name() == Self::HOST_CRATE && !file.is_test()) {
            let syntax = file.syntax().unwrap_or_else(|error| panic!("{}: {error}", file.path().display()));
            Self::collect(&syntax.items, &mut |name| found.push(format!("{}: {name}", file.path().display())));
        }
        found
    }

    /// Hands `report` each such name of `items`, inline modules included.
    fn collect(items: &[syn::Item], report: &mut dyn FnMut(String)) {
        for item in items {
            let (visibility, name) = match item {
                syn::Item::Struct(item) => (&item.vis, &item.ident),
                syn::Item::Enum(item) => (&item.vis, &item.ident),
                syn::Item::Trait(item) => (&item.vis, &item.ident),
                syn::Item::Type(item) => (&item.vis, &item.ident),
                syn::Item::Mod(module) => {
                    if let Some((_, inner)) = &module.content {
                        Self::collect(inner, report);
                    }
                    continue;
                }
                _ => continue,
            };
            if matches!(visibility, syn::Visibility::Public(_)) && name.to_string().starts_with("Api") {
                report(name.to_string());
            }
        }
    }
}

#[test]
fn smo20_ac1_no_public_item_of_the_host_keeps_the_api_prefix() {
    let planted = SourceTree::of_sources(&[("crates/piperine-api/src/lib.rs", "pub struct ApiKept;\nstruct ApiPrivate;\npub mod inner { pub trait ApiInner {} }\npub struct Project;\n")]);
    assert_eq!(ApiPrefixed::of(&planted), ["crates/piperine-api/src/lib.rs: ApiKept", "crates/piperine-api/src/lib.rs: ApiInner"], "the scan finds a public name and nothing else");
    let found = ApiPrefixed::of(&SourceTree::of_workspace());
    assert!(found.is_empty(), "a public type of the host library starts with `Api` (drop the prefix):\n{}", found.join("\n"));
}

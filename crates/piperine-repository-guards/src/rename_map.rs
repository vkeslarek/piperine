//! The map of names to rename (CC-05): `.specs/features/code-clarity/renames.tsv`, which the rename
//! tasks execute and the naming guard reads.

use std::collections::{BTreeMap, BTreeSet};

use crate::item_scan::{ItemScan, ScannedKind};
use crate::naming_rules::{Dictionary, Glossary, NamingRules};
use crate::ownership_rules::OwnershipRules;
use crate::source_tree::SourceTree;

/// One declared name and the name it takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameRow {
    /// The name today.
    pub old: String,
    /// The name it takes.
    pub new: String,
    /// What is named: `type`, `trait`, `field`, `variant`, `method`, `function` or `module`.
    pub kind: String,
    /// The crate directory the declaration is in.
    pub crate_name: String,
    /// The file that declares it, relative to the repository root.
    pub file: String,
    /// For a field, a variant and a method: the type it belongs to; empty otherwise.
    pub scope: String,
    /// The task that renames it.
    pub task: String,
}

impl RenameRow {
    /// The allowance key the row answers for: `file::old`.
    pub fn allowance_key(&self) -> String {
        format!("{}::{}", self.file, self.old)
    }

    /// Whether the declaration is in a test target or an inline `tests` module, where a type name may repeat across files.
    fn is_test_code(&self) -> bool {
        self.file.contains("/tests/") || self.file.starts_with("tests/") || self.scope == "tests"
    }

    /// The place the new name must be unique in: a type or a trait is unique in the whole
    /// workspace; a field, a variant or a method among those of its kind in its type and file;
    /// the rest among their kind in their file.
    fn uniqueness_place(&self) -> String {
        match self.kind.as_str() {
            "type" | "trait" if self.is_test_code() => format!("type {}", self.file),
            "type" | "trait" => "workspace".to_string(),
            "field" | "variant" | "method" => format!("{} {}::{}", self.kind, self.file, self.scope),
            _ => format!("{} {}", self.kind, self.file),
        }
    }
}

/// Every row of `renames.tsv`.
pub struct RenameMap {
    rows: Vec<RenameRow>,
}

impl RenameMap {
    /// Reads `.specs/features/code-clarity/renames.tsv`. Panics when the file cannot be read.
    pub fn read() -> RenameMap {
        let path = SourceTree::workspace_root().join(".specs/features/code-clarity/renames.tsv");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        RenameMap::parse("renames.tsv", &text)
    }

    /// Parses map text read from `origin`; `#` lines and blank lines are comments. Panics, naming
    /// `origin` and the line, on a row that does not have the seven cells.
    pub fn parse(origin: &str, text: &str) -> RenameMap {
        let mut rows = Vec::new();
        for (index, line) in text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty() && !line.starts_with('#')) {
            let cells: Vec<&str> = line.split('\t').collect();
            let [old, new, kind, crate_name, file, scope, task] = cells[..] else {
                panic!("{origin}:{}: `{line}` is not `old<TAB>new<TAB>kind<TAB>crate<TAB>file<TAB>scope<TAB>task`", index + 1)
            };
            rows.push(RenameRow { old: old.into(), new: new.into(), kind: kind.into(), crate_name: crate_name.into(), file: file.into(), scope: scope.into(), task: task.into() });
        }
        RenameMap { rows }
    }

    /// The rows, in file order.
    pub fn rows(&self) -> &[RenameRow] {
        &self.rows
    }

    /// The `file::old` keys of every row.
    pub fn allowance_keys(&self) -> BTreeSet<String> {
        self.rows.iter().map(RenameRow::allowance_key).collect()
    }

    /// The rows whose new name is not made of dictionary words and glossary terms, or is the old name.
    pub fn rows_without_words(&self, glossary: &Glossary, dictionary: &Dictionary) -> Vec<&RenameRow> {
        self.rows.iter().filter(|row| row.new == row.old || !NamingRules::is_made_of_words(&row.new, glossary, dictionary)).collect()
    }

    /// The new names two rows give to the same place: `place: new`, one entry per clash.
    pub fn collisions(&self) -> Vec<String> {
        let mut seen: BTreeMap<(String, &str), usize> = BTreeMap::new();
        for row in &self.rows {
            *seen.entry((row.uniqueness_place(), row.new.as_str())).or_default() += 1;
        }
        seen.into_iter().filter(|(_, count)| *count > 1).map(|((place, new), _)| format!("{place}: {new}")).collect()
    }

    /// The type and trait rows whose new name is a type or trait some other file declares today,
    /// product and test alike: `old -> new (file), also declared in file`. A rename that takes the
    /// name its own file already holds (a row executed already) is not a clash.
    pub fn collisions_with_declared(&self, scan: &ItemScan) -> Vec<String> {
        let mut declared: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        for item in scan.items().iter().filter(|item| matches!(item.kind, ScannedKind::Type | ScannedKind::Trait) && !OwnershipRules::is_golden(&item.file)) {
            declared.entry(item.name.as_str()).or_default().insert(item.file.display().to_string());
        }
        let mut clashes = Vec::new();
        for row in self.rows.iter().filter(|row| matches!(row.kind.as_str(), "type" | "trait")) {
            for file in declared.get(row.new.as_str()).into_iter().flatten().filter(|file| **file != row.file) {
                clashes.push(format!("{} -> {} ({}), also declared in {file}", row.old, row.new, row.file));
            }
        }
        clashes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_ROWS: &str = "# map\nexpr\texpression\tfield\tdemo\tcrates/demo/src/a.rs\tNode\tT126\nExpr\tExpression\ttype\tdemo\tcrates/demo/src/a.rs\t\tT126\n";

    #[test]
    fn a_row_has_seven_cells_and_answers_for_its_allowance_key() {
        let map = RenameMap::parse("map", TWO_ROWS);
        assert_eq!(map.rows().len(), 2);
        assert_eq!(map.rows()[1].allowance_key(), "crates/demo/src/a.rs::Expr");
    }

    #[test]
    #[should_panic(expected = "map:1:")]
    fn a_row_of_six_cells_is_refused_with_its_line() {
        RenameMap::parse("map", "expr\texpression\tfield\tdemo\tcrates/demo/src/a.rs\tNode\n");
    }

    #[test]
    fn a_new_name_of_an_abbreviation_or_equal_to_the_old_one_is_found() {
        let glossary = Glossary::parse("glossary", "");
        let dictionary = Dictionary::parse("expression\nnode\n");
        let map = RenameMap::parse("map", "expr\texpr_kind\tfield\tdemo\ta.rs\tNode\tT1\nnode\tnode\tfield\tdemo\ta.rs\tNode\tT1\nexpression\tnode\tfield\tdemo\ta.rs\tNode\tT1\n");
        let found: Vec<&str> = map.rows_without_words(&glossary, &dictionary).iter().map(|row| row.old.as_str()).collect();
        assert_eq!(found, vec!["expr", "node"]);
    }

    #[test]
    fn two_fields_of_one_type_taking_one_name_clash_and_two_types_in_two_crates_clash_too() {
        let map = RenameMap::parse(
            "map",
            "a\tvalue\tfield\tdemo\ta.rs\tNode\tT1\nb\tvalue\tfield\tdemo\ta.rs\tNode\tT1\nc\tvalue\tfield\tdemo\ta.rs\tLeaf\tT1\nStep\tWalkStep\ttype\tone\tone.rs\t\tT1\nSeq\tWalkStep\ttype\ttwo\ttwo.rs\t\tT1\n",
        );
        assert_eq!(map.collisions(), vec!["field a.rs::Node: value".to_string(), "workspace: WalkStep".to_string()]);
    }

    #[test]
    fn a_new_type_name_another_file_declares_today_is_a_clash_and_its_own_file_is_not() {
        let scan = ItemScan::of(&SourceTree::of_sources(&[
            ("crates/demo/src/lib.rs", "pub mod a;\npub mod b;\n"),
            ("crates/demo/src/a.rs", "pub struct Recv;\n"),
            ("crates/demo/src/b.rs", "pub struct Receiver;\n"),
        ]));
        let map = RenameMap::parse("map", "Recv\tReceiver\ttype\tdemo\tcrates/demo/src/a.rs\t\tT1\nReceiver\tReceiver\ttype\tdemo\tcrates/demo/src/b.rs\t\tT1\n");
        assert_eq!(map.collisions_with_declared(&scan), vec!["Recv -> Receiver (crates/demo/src/a.rs), also declared in crates/demo/src/b.rs".to_string()]);
    }
}

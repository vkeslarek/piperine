//! The items of the specification, read from its text by their forms alone: numbered rules, Resolution notes, error codes and, apart from them, the
//! walkthrough rows of the galleries. No list of ids is written here, so a rule the text gains is an item the ledger has no row for.
//!
//! An item's text runs to the next item or heading (a code's is its row), and its fingerprint is taken over that text with the runs of white space made
//! one: a reflowed paragraph keeps its fingerprint, a changed word does not.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use piperine_language_fixtures::spec_tables::SpecTables;

/// The name of an item: `8.2.3`, `1/8`, `15/T2`, `B.3.7/10`, `B.3.7/10#2`, `note 8.2/1`, `E0318`, `D.1/w1`; `#n` from the second item of one name on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemId(String);

impl ItemId {
    /// The id written `text`.
    pub fn new(text: impl Into<String>) -> ItemId {
        ItemId(text.into())
    }

    /// The id as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether the id names an error code: one capital letter and four digits.
    pub fn is_code(&self) -> bool {
        CodeRow::is_code(&self.0)
    }

    /// Whether the id names a Resolution note.
    pub fn is_note(&self) -> bool {
        self.0.starts_with("note ")
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// One item: its id, where it stands and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecItem {
    /// The item's name.
    pub id: ItemId,
    /// The file that holds it, by its name alone.
    pub file: String,
    /// The line it starts on, from 1.
    pub line: usize,
    /// Its text, as written.
    pub text: String,
}

impl SpecItem {
    /// Sixteen hex digits over the text with its runs of white space made one (FNV-1a of 64 bits, written here because the standard library's hasher may
    /// change with the toolchain). The `>` that opens a line of a note is layout, not text.
    pub fn fingerprint(&self) -> String {
        const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
        const PRIME: u64 = 0x0000_0100_0000_01b3;
        let words: Vec<&str> = self.text.lines().flat_map(|line| line.trim_start().trim_start_matches('>').split_whitespace()).collect();
        let hash = words.join(" ").bytes().fold(OFFSET, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(PRIME));
        format!("{hash:016x}")
    }
}

/// The items of a set of texts, in the order of the files and of their lines.
#[derive(Clone, Debug, Default)]
pub struct SpecInventory {
    items: Vec<SpecItem>,
}

impl SpecInventory {
    /// The root of the workspace this crate belongs to.
    pub fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The markdown files of `directory` under the workspace, `(name, text)` in the order of their names.
    pub fn texts_under(directory: &str) -> Vec<(String, String)> {
        let directory = SpecInventory::workspace_root().join(directory);
        let entries = std::fs::read_dir(&directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
        let mut paths: Vec<PathBuf> = entries.map(|entry| entry.unwrap_or_else(|error| panic!("{}: {error}", directory.display())).path()).filter(|path| path.extension().is_some_and(|extension| extension == "md")).collect();
        paths.sort();
        let named = |path: &PathBuf| {
            let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            (name, std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display())))
        };
        paths.iter().map(named).collect()
    }

    /// The rules, notes and codes of `docs/spec/`.
    pub fn of_workspace() -> SpecInventory {
        let texts = SpecInventory::texts_under("docs/spec");
        SpecInventory::of_texts(&SpecInventory::borrowed(&texts))
    }

    /// The rules, notes and codes of `files`, each `(name, text)`.
    pub fn of_texts(files: &[(&str, &str)]) -> SpecInventory {
        SpecInventory::read(files, ItemForms::rules)
    }

    /// The walkthrough rows of the galleries of `docs/spec/` (Appendices D, E and F).
    pub fn walkthroughs_of_workspace() -> SpecInventory {
        let texts = SpecInventory::texts_under("docs/spec");
        SpecInventory::walkthroughs_of_texts(&SpecInventory::borrowed(&texts))
    }

    /// The walkthrough rows of `files`: the body rows of every table from a paragraph headed `Semantics walkthrough` to the next heading, counted per section.
    pub fn walkthroughs_of_texts(files: &[(&str, &str)]) -> SpecInventory {
        SpecInventory::read(files, ItemForms::walkthroughs)
    }

    /// An inventory of `items` read by another reader's forms; an id that comes back gets its `#n`.
    pub fn of_items(items: Vec<SpecItem>) -> SpecInventory {
        let mut seen: BTreeMap<ItemId, usize> = BTreeMap::new();
        let mut items = items;
        for item in &mut items {
            let count = seen.entry(item.id.clone()).or_insert(0);
            *count += 1;
            if *count > 1 {
                item.id = ItemId::new(format!("{}#{count}", item.id));
            }
        }
        SpecInventory { items }
    }

    /// Every item, in order.
    pub fn items(&self) -> &[SpecItem] {
        &self.items
    }

    /// The item named `id`.
    pub fn item(&self, id: &str) -> Option<&SpecItem> {
        self.items.iter().find(|item| item.id.as_str() == id)
    }

    /// The files as the readers take them.
    fn borrowed(texts: &[(String, String)]) -> Vec<(&str, &str)> {
        texts.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect()
    }

    /// The items `forms` finds in each file.
    fn read(files: &[(&str, &str)], forms: fn() -> ItemForms) -> SpecInventory {
        let items = files.iter().flat_map(|(name, text)| ItemReader::new(name, forms()).read(text)).collect();
        SpecInventory::of_items(items)
    }
}

/// The table rows of the sections of `docs/spec/`, as the generated cases and the `generated:` proofs read them.
#[derive(Clone, Debug)]
pub struct SpecTableRows {
    texts: Vec<(String, String)>,
}

impl SpecTableRows {
    /// The sections of the workspace's specification.
    pub fn of_workspace() -> SpecTableRows {
        SpecTableRows { texts: SpecInventory::texts_under("docs/spec") }
    }

    /// The body rows of every table under the heading numbered `section` (`B.3.6`, `H.1`), its subsections included, each a list of cells as written; `None`
    /// when no heading has the number.
    pub fn of_section(&self, section: &str) -> Option<Vec<Vec<String>>> {
        let numbered = |line: &&str| Heading::of(line).is_some_and(|heading| heading.number.as_deref() == Some(section));
        let (heading, text) = self.texts.iter().find_map(|(_, text)| text.lines().find(numbered).map(|line| (line, text)))?;
        Some(SpecTables::table_rows(&SpecTables::section(text, heading)))
    }

    /// Whether `section` has a table row named `row`: the text of its first cell without backticks, or its number from 1.
    pub fn holds(&self, section: &str, row: &str) -> bool {
        let named = |(index, cells): (usize, &Vec<String>)| cells.first().is_some_and(|cell| cell.replace('`', "") == row) || (index + 1).to_string() == row;
        self.of_section(section).is_some_and(|rows| rows.iter().enumerate().any(named))
    }
}

/// What a line opens: an item whose text goes on, or a row that is an item by itself.
enum Opened {
    /// An item that runs to the next item or heading.
    Running(String),
    /// An item that is its line alone.
    Row(String),
    /// No item.
    Nothing,
}

/// Which forms a reader looks for, and what it counts.
enum ItemForms {
    /// Rules, notes and codes; `notes` counts the notes of each section.
    Rules {
        /// The notes seen, by section.
        notes: BTreeMap<String, usize>,
    },
    /// Walkthrough rows.
    Walkthroughs {
        /// The rows seen, by section.
        rows: BTreeMap<String, usize>,
        /// How far into a walkthrough's table the line is.
        table: WalkthroughTable,
    },
}

/// How far into a walkthrough's tables a line is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WalkthroughTable {
    /// Outside one.
    Outside,
    /// After the paragraph that announces it, or between two of its tables.
    Announced,
    /// After its header row, which is no item.
    Headed,
    /// Among its rows.
    Rows,
}

impl ItemForms {
    /// The forms of rules, notes and codes.
    fn rules() -> ItemForms {
        ItemForms::Rules { notes: BTreeMap::new() }
    }

    /// The form of a walkthrough row.
    fn walkthroughs() -> ItemForms {
        ItemForms::Walkthroughs { rows: BTreeMap::new(), table: WalkthroughTable::Outside }
    }

    /// What `line` opens under the numbered heading `section`.
    fn opened(&mut self, line: &str, section: &str) -> Opened {
        match self {
            ItemForms::Rules { notes } => ItemForms::rule(line, section, notes),
            ItemForms::Walkthroughs { rows, table } => {
                *table = table.after(line);
                if *table != WalkthroughTable::Rows {
                    return Opened::Nothing;
                }
                Opened::Row(format!("{section}/w{}", ItemForms::next(rows, section)))
            }
        }
    }

    /// The rule, the note or the code `line` opens.
    fn rule(line: &str, section: &str, notes: &mut BTreeMap<String, usize>) -> Opened {
        if let Some(code) = CodeRow::code_of(line) {
            return Opened::Row(code.to_string());
        }
        if line.trim_start().starts_with("> **Resolution") {
            return Opened::Running(format!("note {section}/{}", ItemForms::next(notes, section)));
        }
        RuleMark::id_of(line, section).map_or(Opened::Nothing, Opened::Running)
    }

    /// The next number of `section`.
    fn next(counts: &mut BTreeMap<String, usize>, section: &str) -> usize {
        let count = counts.entry(section.to_string()).or_insert(0);
        *count += 1;
        *count
    }
}

impl WalkthroughTable {
    /// The state after `line`.
    fn after(self, line: &str) -> WalkthroughTable {
        let row = line.starts_with('|');
        match self {
            _ if line.starts_with("**Semantics walkthrough") => WalkthroughTable::Announced,
            _ if line.starts_with('#') => WalkthroughTable::Outside,
            WalkthroughTable::Announced if row => WalkthroughTable::Headed,
            WalkthroughTable::Headed if line.starts_with("| ---") => WalkthroughTable::Headed,
            WalkthroughTable::Headed | WalkthroughTable::Rows if row => WalkthroughTable::Rows,
            WalkthroughTable::Headed | WalkthroughTable::Rows => WalkthroughTable::Announced,
            other => other,
        }
    }
}

/// The row of a table of error codes.
struct CodeRow;

impl CodeRow {
    /// The code a row of the form `` | `E0318` | `` opens with.
    fn code_of(line: &str) -> Option<&str> {
        let (code, _) = line.strip_prefix("| `")?.split_once('`')?;
        CodeRow::is_code(code).then_some(code)
    }

    /// Whether `text` is one capital letter and four digits.
    fn is_code(text: &str) -> bool {
        let bytes = text.as_bytes();
        bytes.len() == 5 && bytes[0].is_ascii_uppercase() && bytes[1..].iter().all(u8::is_ascii_digit)
    }
}

/// The mark a rule opens with.
struct RuleMark;

impl RuleMark {
    /// The id of the rule `line` opens under `section`, by the four forms: `- **§8.2.3`, `- **§1 rule 8`, `- **T2.` and `8. `.
    fn id_of(line: &str, section: &str) -> Option<String> {
        if let Some(marked) = line.strip_prefix("- **§") {
            return RuleMark::section_sign(marked);
        }
        if let Some(marked) = line.strip_prefix("- **") {
            let label = marked.split_once('.')?.0;
            return RuleMark::is_label(label).then(|| format!("{section}/{label}"));
        }
        let (number, _) = line.split_once(". ")?;
        RuleMark::is_number(number).then(|| format!("{section}/{number}"))
    }

    /// The id after the section sign: a number of two parts or more, or `1 rule 8`.
    fn section_sign(marked: &str) -> Option<String> {
        let end = marked.find(|c: char| !c.is_ascii_alphanumeric() && c != '.').unwrap_or(marked.len());
        let number = marked[..end].trim_end_matches('.');
        if let Some(rule) = marked[end..].strip_prefix(" rule ") {
            let end = rule.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rule.len());
            return rule.starts_with(|c: char| c.is_ascii_digit()).then(|| format!("{number}/{}", &rule[..end]));
        }
        (number.contains('.') && number.starts_with(|c: char| c.is_ascii_digit())).then(|| number.to_string())
    }

    /// Whether `text` is a label: a capital letter and digits (`T2`), or one digit and a letter (`4a`).
    fn is_label(text: &str) -> bool {
        let bytes = text.as_bytes();
        match bytes {
            [first, rest @ ..] if first.is_ascii_uppercase() => !rest.is_empty() && rest.iter().all(u8::is_ascii_digit),
            [first, second] => first.is_ascii_digit() && second.is_ascii_lowercase(),
            _ => false,
        }
    }

    /// Whether `text` is a number.
    fn is_number(text: &str) -> bool {
        !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
    }
}

/// A heading of the text: its level and, when it has one, its number.
struct Heading {
    level: usize,
    number: Option<String>,
}

impl Heading {
    /// The heading `line` is; `None` for any other line.
    fn of(line: &str) -> Option<Heading> {
        let level = line.bytes().take_while(|byte| *byte == b'#').count();
        let title = line[level..].strip_prefix(' ').filter(|_| level > 0)?;
        let title = title.strip_prefix("Appendix ").unwrap_or(title);
        let number = title.split(' ').next().unwrap_or("").trim_end_matches('.');
        Some(Heading { level, number: Heading::is_number(number).then(|| number.to_string()) })
    }

    /// Whether `text` is a section number: `8`, `8.2`, `A`, `B.3.7`.
    fn is_number(text: &str) -> bool {
        text.split('.').enumerate().all(|(index, part)| RuleMark::is_number(part) || index == 0 && matches!(part.as_bytes(), [b'A'..=b'I']))
    }
}

/// Reads one file's items.
struct ItemReader<'a> {
    file: &'a str,
    forms: ItemForms,
    /// The numbered headings the line stands under, outermost first.
    headings: Vec<(usize, String)>,
    items: Vec<SpecItem>,
    /// Whether the last item's text goes on.
    running: bool,
}

impl<'a> ItemReader<'a> {
    /// A reader of the file named `file`.
    fn new(file: &'a str, forms: ItemForms) -> ItemReader<'a> {
        ItemReader { file, forms, headings: Vec::new(), items: Vec::new(), running: false }
    }

    /// The items of `text`. A line of fenced code opens none; it belongs to the item it stands in.
    fn read(mut self, text: &str) -> Vec<SpecItem> {
        let mut fenced = false;
        for (index, line) in text.lines().enumerate() {
            let fence = line.trim_start().starts_with("```");
            if fence || fenced {
                fenced ^= fence;
                self.carry(line);
            } else if let Some(heading) = Heading::of(line) {
                self.enter(heading);
                // a heading ends a walkthrough's table too
                let _ = self.opened(line);
            } else {
                self.line(index + 1, line);
            }
        }
        self.items
    }

    /// Goes under `heading`: the last item ends, and the headings of its level or deeper are left.
    fn enter(&mut self, heading: Heading) {
        self.running = false;
        self.headings.retain(|(level, _)| *level < heading.level);
        if let Some(number) = heading.number {
            self.headings.push((heading.level, number));
        }
    }

    /// What `line` opens where the reader stands.
    fn opened(&mut self, line: &str) -> Opened {
        // a rule under no numbered heading is named by its file, never dropped
        let section = self.headings.last().map_or(self.file, |(_, number)| number.as_str());
        self.forms.opened(line, section)
    }

    /// Reads a line that is no heading and no code.
    fn line(&mut self, number: usize, line: &str) {
        let (id, running) = match self.opened(line) {
            Opened::Running(id) => (id, true),
            Opened::Row(id) => (id, false),
            Opened::Nothing => return self.carry(line),
        };
        self.running = running;
        self.items.push(SpecItem { id: ItemId::new(id), file: self.file.to_string(), line: number, text: line.to_string() });
    }

    /// Gives `line` to the item whose text goes on.
    fn carry(&mut self, line: &str) {
        if let Some(item) = self.items.last_mut().filter(|_| self.running) {
            item.text.push('\n');
            item.text.push_str(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the tests read of an inventory.
    struct Read;

    impl Read {
        /// The ids of one text, in order.
        fn ids(text: &str) -> Vec<String> {
            SpecInventory::of_texts(&[("part.md", text)]).items().iter().map(|item| item.id.to_string()).collect()
        }

        /// The fingerprint of the first item of one text.
        fn fingerprint(text: &str) -> String {
            SpecInventory::of_texts(&[("part.md", text)]).items()[0].fingerprint()
        }
    }

    #[test]
    fn every_form_is_read() {
        let text = "# Part I\n## 1. Values\n- **§1 rule 8.** a\n- **§1.4a** b\n- **§1.4.2 Literals.** c\n   1. a step, part of the rule\n> **Resolution.** d\n\n## 15 Time\n- **T2.** e\n- **4a.** f\n1. g\n\n## Appendix B. Grammar\n### B.3.7 The value grammar\n10. h\n| Code | When |\n| --- | --- |\n| `E0318` | i |\n| `P0001` | j |\n";
        assert_eq!(Read::ids(text), ["1/8", "1.4a", "1.4.2", "note 1/1", "15/T2", "15/4a", "15/1", "B.3.7/10", "E0318", "P0001"]);
    }

    #[test]
    fn what_only_looks_like_a_rule_is_none() {
        assert_eq!(Read::ids("## 1\n- **Bold.** a\n- a list\n1.5 is a number\n| `E03` | x |\n  | `E0318` | indented |\nsee §8.2.3.\n"), Vec::<String>::new());
    }

    #[test]
    fn a_second_item_of_one_name_is_told_apart() {
        assert_eq!(Read::ids("## B.3.7\n10. a\n\nAgain:\n\n10. b\n10. c\n"), ["B.3.7/10", "B.3.7/10#2", "B.3.7/10#3"]);
    }

    #[test]
    fn a_changed_word_changes_the_fingerprint_and_a_reflow_does_not() {
        let written = Read::fingerprint("## 1\n- **§1.1** the value\n  is held\n");
        assert_eq!(written, Read::fingerprint("## 1\n- **§1.1** the\n  value is\n  held\n\n"));
        assert_ne!(written, Read::fingerprint("## 1\n- **§1.1** the value\n  is kept\n"));
        assert_eq!(Read::fingerprint("## 1\n> **Resolution.** a b\n> c\n"), Read::fingerprint("## 1\n> **Resolution.** a\n> b c\n"));
        assert_eq!(written.len(), 16);
    }

    #[test]
    fn fenced_code_is_never_a_rule_and_belongs_to_the_rule_it_stands_in() {
        let text = "## 1\n- **§1.1** a\n```\n1. not a rule\n## 9 not a heading\n```\n2. b\n";
        assert_eq!(Read::ids(text), ["1.1", "1/2"]);
        assert_ne!(Read::fingerprint(text), Read::fingerprint(&text.replace("not a rule", "changed")));
    }

    #[test]
    fn an_item_ends_at_the_next_one_at_a_heading_and_a_code_at_its_row() {
        let inventory = SpecInventory::of_texts(&[("part.md", "## 1\n1. a\n\ntail\n2. b\n### Notes\nprose\n| `E0100` | c |\nprose\n")]);
        let texts: Vec<&str> = inventory.items().iter().map(|item| item.text.as_str()).collect();
        assert_eq!(texts, ["1. a\n\ntail", "2. b", "| `E0100` | c |"]);
        assert_eq!(inventory.items()[1].line, 5);
        assert_eq!(inventory.items()[2].file, "part.md");
    }

    #[test]
    fn a_walkthrough_row_is_an_item_of_its_section() {
        let text = "## D.1 The filter\n| a | b |\n| --- | --- |\n| no | row |\n\n**Semantics walkthrough.**\n\n| Aspect | Trace |\n| --- | --- |\n| Drives | x |\n| Dc | y |\n\n| Row | Equation |\n| --- | --- |\n| node | w |\n\n**Semantics walkthrough: one more.**\n\n| Aspect | Trace |\n| --- | --- |\n| Ac | z |\n## D.2\n| a | b |\n| --- | --- |\n| no | row |\n";
        let inventory = SpecInventory::walkthroughs_of_texts(&[("d.md", text)]);
        let ids: Vec<(&str, usize)> = inventory.items().iter().map(|item| (item.id.as_str(), item.line)).collect();
        assert_eq!(ids, [("D.1/w1", 10), ("D.1/w2", 11), ("D.1/w3", 15), ("D.1/w4", 21)]);
    }

    /// The counts of the specification, by file: rules, notes and codes. A number moves only with the text; `ledger/` gains or loses the row with it.
    const COUNTS: &[(&str, usize, usize, usize)] = &[
        ("appendix_a_lexical.md", 56, 11, 9),
        ("appendix_b_grammar.md", 44, 12, 0),
        ("appendix_c_implementation.md", 14, 1, 0),
        ("appendix_d_gallery_analog.md", 0, 3, 0),
        ("appendix_e_gallery_digital.md", 0, 1, 0),
        ("appendix_f_gallery_mixed.md", 0, 5, 0),
        ("appendix_h_library.md", 72, 3, 0),
        ("index.md", 20, 1, 0),
        ("part_i_values.md", 262, 28, 43),
        ("part_ii_carriers.md", 88, 12, 25),
        ("part_iii_structure.md", 130, 31, 49),
        ("part_iv_behavior.md", 166, 24, 27),
        ("part_v_execution.md", 105, 25, 12),
        ("part_vi_io.md", 34, 6, 11),
        ("part_vii_stdlib.md", 301, 18, 5),
        ("part_viii_host.md", 44, 10, 15),
    ];

    #[test]
    fn the_specification_holds_the_counted_items() {
        let inventory = SpecInventory::of_workspace();
        for (file, rules, notes, codes) in COUNTS {
            let of_file: Vec<&SpecItem> = inventory.items().iter().filter(|item| item.file == *file).collect();
            let found_codes = of_file.iter().filter(|item| item.id.is_code()).count();
            let found_notes = of_file.iter().filter(|item| item.id.is_note()).count();
            assert_eq!((of_file.len() - found_codes - found_notes, found_notes, found_codes), (*rules, *notes, *codes), "{file}");
        }
        assert_eq!(inventory.items().len(), COUNTS.iter().map(|(_, rules, notes, codes)| rules + notes + codes).sum::<usize>());
    }
}

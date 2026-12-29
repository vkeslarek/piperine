//! The listings and the constant tables of `docs/abi/`, read as data: every struct with its fields, offsets and size,
//! and every group of named constants with its values. The tests that pin the Rust types to the specification compare
//! against this, so the text is the one source of both.

use std::collections::BTreeMap;

use piperine_abi::raw::SpecifiedConstants;

/// One struct as a listing or a table of the specification gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedStruct {
    /// The struct's name.
    pub name: String,
    /// Each field's name and the offset the listing gives it, in order; none when the listing gives no offsets.
    pub fields: Vec<(String, Option<usize>)>,
    /// The size the listing gives; none when it gives none.
    pub size: Option<usize>,
}

/// One row of the table of ABI §7.3 as the specification gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedAccess {
    /// The names of the aspect_names of the row.
    pub aspect_names: Vec<String>,
    /// The text of the cells of the analog function, the digital function and the reaction.
    pub cells: [String; 3],
}

impl ListedAccess {
    /// Whether the cell of column `column` says the actor may `word` (`read`, `write` or `commit target`).
    pub fn says(&self, column: usize, word: &str) -> bool {
        self.cells[column].contains(word)
    }
}

/// The structs and the constants of Parts I to III.
#[derive(Debug)]
pub struct SpecificationTables {
    /// Every struct, in the order the text gives them.
    pub structs: Vec<ListedStruct>,
    /// Every group of constants by name, each constant by name.
    pub groups: BTreeMap<String, BTreeMap<String, u64>>,
    /// The named values that stand where an index or an element is expected.
    pub named_values: BTreeMap<String, u64>,
    /// The rows of the table of ABI §7.3.
    pub access_rows: Vec<ListedAccess>,
    /// The text of Part I, for the statement about the symbol.
    pub part_one: String,
    /// The text of Part IV, for the statement about the version.
    pub part_four: String,
}

impl SpecificationTables {
    /// The directory of the specification.
    fn directory() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/abi")
    }

    /// The text of one part.
    fn part(file: &str) -> String {
        let path = Self::directory().join(file);
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
    }

    /// The text of Annex C, the runtime areas.
    pub fn annex_c() -> String {
        Self::part("annex_c_runtime_areas.md")
    }

    /// Reads Parts I, II and III.
    pub fn read() -> Self {
        let parts = [Self::part("part_i_packaging.md"), Self::part("part_ii_tables.md"), Self::part("part_iii_code.md")];
        let mut tables = SpecificationTables { structs: Vec::new(), groups: BTreeMap::new(), named_values: BTreeMap::new(), access_rows: AccessReader::rows(&parts[2]), part_one: parts[0].clone(), part_four: Self::part("part_iv_conformance.md") };
        for text in &parts {
            tables.structs.extend(ListingReader::structs(text));
            tables.structs.extend(ListingReader::view_rows(text));
            ConstantReader::table_rows(text, &mut tables.groups);
            ConstantReader::inline_groups(text, &mut tables.groups);
        }
        ConstantReader::sentence_group(&parts[0], "`leaf` is one of ", "leaf", &mut tables.groups);
        ConstantReader::sentence_group(&parts[2], "The statuses are ", "status", &mut tables.groups);
        tables.named_values = ConstantReader::named_values(&parts);
        tables
    }

    /// The struct called `name`.
    pub fn listed(&self, name: &str) -> Option<&ListedStruct> {
        self.structs.iter().find(|listed| listed.name == name)
    }
}

/// Reads the struct listings and the table of primitive views.
struct ListingReader;

impl ListingReader {
    /// Every `pub struct` of the rust listings of `text`.
    fn structs(text: &str) -> Vec<ListedStruct> {
        let mut found = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find("pub struct ") {
            let after = &rest[at + "pub struct ".len()..];
            let name: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let Some(open) = after.find('{') else { break };
            let Some(close) = Self::matching_brace(&after[open..]) else { break };
            let body = &after[open + 1..open + close];
            let trailer = after[open + close + 1..].lines().next().unwrap_or("");
            found.push(Self::listed(&name, body, trailer));
            rest = &after[open + close + 1..];
        }
        found
    }

    /// The offset of the brace that closes the one `text` starts with.
    fn matching_brace(text: &str) -> Option<usize> {
        let mut depth = 0;
        for (at, c) in text.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(at);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// The struct `name` whose listing has `body` between its braces and `trailer` after them.
    fn listed(name: &str, body: &str, trailer: &str) -> ListedStruct {
        let chunks: Vec<&str> = body.split("pub ").skip(1).collect();
        let fields = chunks.iter().map(|chunk| Self::field(chunk)).collect();
        let size = Self::number_after(trailer, "size ").or_else(|| chunks.last().and_then(|last| Self::number_after(last, "size ")));
        ListedStruct { name: name.to_string(), fields, size }
    }

    /// A field from the text between its `pub ` and the next: its name and the offset after `@`.
    fn field(chunk: &str) -> (String, Option<usize>) {
        let name: String = chunk.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        (name, Self::number_after(chunk, "@"))
    }

    /// The decimal number that follows the first `marker` in `text`.
    fn number_after(text: &str, marker: &str) -> Option<usize> {
        let at = text.find(marker)? + marker.len();
        let digits: String = text[at..].chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    }

    /// The rows of the table of primitive views: `| \`Name\` | \`field: type\` @offset, ... | size |`.
    fn view_rows(text: &str) -> Vec<ListedStruct> {
        text.lines().filter_map(Self::view_row).collect()
    }

    /// One row of that table, if `line` is one.
    fn view_row(line: &str) -> Option<ListedStruct> {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if cells.len() != 5 || !cells[1].starts_with('`') || !cells[2].contains("` @") {
            return None;
        }
        let name: String = cells[1].trim_matches('`').chars().take_while(|c| c.is_alphanumeric()).collect();
        let size = cells[3].parse().ok()?;
        let mut fields = Vec::new();
        let pieces: Vec<&str> = cells[2].split('`').collect();
        for at in (1..pieces.len()).step_by(2) {
            if let Some((field, _)) = pieces[at].split_once(':') {
                fields.push((field.trim().to_string(), pieces.get(at + 1).and_then(|after| Self::number_after(after, "@"))));
            }
        }
        Some(ListedStruct { name, fields, size: Some(size) })
    }
}

/// Reads the constants of the tables and of the prose.
struct ConstantReader;

impl ConstantReader {
    /// The rows `| \`NAME\` | value |` of the tables whose header names a group `group::`.
    fn table_rows(text: &str, groups: &mut BTreeMap<String, BTreeMap<String, u64>>) {
        let mut group: Option<String> = None;
        for line in text.lines() {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            if cells.len() < 3 || !cells[1].starts_with('`') {
                if !line.starts_with('|') {
                    group = None;
                }
                continue;
            }
            let first = cells[1].trim_matches('`');
            if let Some(name) = first.strip_suffix("::") {
                group = Some(name.to_string());
            } else if let (Some(group), Ok(value)) = (&group, cells[2].parse::<u64>()) {
                groups.entry(group.clone()).or_default().insert(first.to_string(), value);
            }
        }
    }

    /// The constants written inline as `group::NAME value | NAME value`.
    fn inline_groups(text: &str, groups: &mut BTreeMap<String, BTreeMap<String, u64>>) {
        let mut rest = text;
        while let Some(at) = rest.find("::") {
            let before: String = rest[..at].chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>().chars().rev().collect();
            let after = &rest[at + 2..];
            rest = after;
            if before.is_empty() || !before.chars().all(|c| c.is_lowercase() || c == '_') || after.starts_with('*') || after.starts_with('`') {
                continue;
            }
            let entries = Self::pairs(after.lines().next().unwrap_or(""));
            if !entries.is_empty() {
                groups.entry(before).or_default().extend(entries);
            }
        }
    }

    /// `NAME value | NAME value` at the start of `text`, as far as it goes.
    fn pairs(text: &str) -> Vec<(String, u64)> {
        let mut found = Vec::new();
        for piece in text.split('|') {
            let mut words = piece.split_whitespace();
            let (Some(name), Some(number)) = (words.next(), words.next()) else { break };
            let valid = name.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit());
            match number.trim_end_matches(|c: char| !c.is_ascii_digit()).parse::<u64>() {
                Ok(value) if valid => found.push((name.to_string(), value)),
                _ => break,
            }
        }
        found
    }

    /// A prose sentence that starts with `lead` and lists `` `NAME` value `` pairs, as the group `group`.
    /// The value of a name is the number written directly after it; a name that anything else follows has none there.
    fn sentence_group(text: &str, lead: &str, group: &str, groups: &mut BTreeMap<String, BTreeMap<String, u64>>) {
        let at = text.find(lead).unwrap_or_else(|| panic!("no sentence starts with {lead}"));
        let sentence = text[at + lead.len()..].split(". ").next().unwrap_or("");
        let entry = groups.entry(group.to_string()).or_default();
        let parts: Vec<&str> = sentence.split('`').collect();
        for i in (1..parts.len()).step_by(2) {
            // the value stands right after the name; a number further on is a citation
            let value: String = parts.get(i + 1).map(|after| after.trim_start().chars().take_while(char::is_ascii_digit).collect()).unwrap_or_default();
            if let Ok(value) = value.parse::<u64>() {
                entry.insert(parts[i].to_string(), value);
            }
        }
    }

    /// `GROUND`, `SESSION_DEFAULT`, `NO_LEAST_DELAY` and `WHOLE_ARRAY` as the text defines them.
    fn named_values(parts: &[String]) -> BTreeMap<String, u64> {
        let mut found = BTreeMap::new();
        found.insert("GROUND".to_string(), Self::defined(&parts[1], "`GROUND` is `"));
        found.insert("SESSION_DEFAULT".to_string(), Self::defined(&parts[1], "`SESSION_DEFAULT` is `"));
        found.insert("NO_LEAST_DELAY".to_string(), Self::defined(&parts[2], "`NO_LEAST_DELAY`, which is `"));
        found.insert("WHOLE_ARRAY".to_string(), Self::defined(&parts[2], "`WHOLE_ARRAY` (`"));
        found
    }

    /// The value of the expression `u32::MAX`, `u32::MAX − 1` or `u64::MAX` that follows `lead` in `text`.
    fn defined(text: &str, lead: &str) -> u64 {
        let at = text.find(lead).unwrap_or_else(|| panic!("the text does not define {lead}")) + lead.len();
        let expression: String = text[at..].chars().take_while(|c| *c != '`').collect();
        let (type_name, minus) = match expression.split_once('−') {
            Some((type_name, minus)) => (type_name.trim().to_string(), minus.trim().parse::<u64>().expect("a number")),
            None => (expression.trim().to_string(), 0),
        };
        let maximum = match type_name.as_str() {
            "u32::MAX" => u32::MAX as u64,
            "u64::MAX" => u64::MAX,
            other => panic!("an expression of {other} is not one the reader knows"),
        };
        maximum - minus
    }
}

/// Reads the table of ABI §7.3.
struct AccessReader;

impl AccessReader {
    /// The rows of the table that follows the header `| Aspect | Analog function |`.
    fn rows(text: &str) -> Vec<ListedAccess> {
        let mut lines = text.lines().skip_while(|line| !line.starts_with("| Aspect | Analog function |"));
        lines.next();
        lines.next();
        lines.take_while(|line| line.starts_with('|')).filter_map(Self::row).collect()
    }

    /// One row: the backticked names of the first cell, and the three cells after it.
    fn row(line: &str) -> Option<ListedAccess> {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if cells.len() != 6 {
            return None;
        }
        let aspect_names = cells[1].split('`').skip(1).step_by(2).map(|name| name.to_string()).collect();
        Some(ListedAccess { aspect_names, cells: [cells[2].to_string(), cells[3].to_string(), cells[4].to_string()] })
    }
}

#[test]
fn every_term_kind_is_in_annex_c() {
    // Annex C keeps a history for each operator that has one: `DIRECT` keeps none, and each other operator is named in the
    // row "Term histories" as "<operator> terms"
    let annex = SpecificationTables::annex_c();
    let row = annex.lines().find(|line| line.starts_with("| Term histories |")).expect("Annex C has the row of the term histories");
    let groups = SpecifiedConstants::groups();
    let operators = groups.iter().find(|group| group.name == "term_operator").expect("the group of the term operators");
    assert_eq!(operators.constants.len(), 5, "{:?}", operators.constants);
    for (name, _) in operators.constants.iter().filter(|(name, _)| *name != "DIRECT") {
        let words = format!("{} terms", name.to_lowercase().replace('_', "-"));
        assert!(row.contains(&words), "Annex C names no `{words}` in the row of the term histories");
    }
}

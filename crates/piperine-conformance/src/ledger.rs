//! The ledger: one row per item of the specification, and the proof of each side of it. `RuleLedger` reads the tables of `ledger/`, joins them to an
//! inventory and names every fault at once: an item with no row, a row whose rule was reworded, a proof that does not exist, a side with no proof.
//!
//! A table is tab-separated. Its first line is `# filled` or `# skeleton`, its second the header; then one row per item, in the order of the text:
//!
//! ```text
//! item	class	fingerprint	accepts	refuses	note
//! ```
//!
//! What each class must hold on each side is `ClassRule::ALL`. A proof is one of `LedgerProof`'s forms; several are separated by `;`. The note of a
//! `definition` starts with `see <item>, <item>` and may go on after a `;`: the rules cited carry the meaning. The inventory is a parameter, so the
//! ABI and the galleries are held by the same guard.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use crate::inventory::{SpecInventory, SpecItem};

/// What a table's rows are items of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedgerKind {
    /// The rules, notes and codes of the specification.
    Specification,
    /// The paragraphs of the device ABI.
    Abi,
    /// The walkthrough rows of the galleries.
    Gallery,
}

impl LedgerKind {
    /// The kind of the table named `name`: `abi`, `gallery_*`, or a part of the specification.
    fn of(name: &str) -> LedgerKind {
        match name {
            "abi" => LedgerKind::Abi,
            _ if name.starts_with("gallery_") => LedgerKind::Gallery,
            _ => LedgerKind::Specification,
        }
    }
}

/// What a class asks of one cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellRule {
    /// At least one proof.
    Proof,
    /// This word and nothing else: the side does not exist for the class.
    Word(&'static str),
    /// Any text, none included.
    Free,
    /// A text that says something.
    Written,
    /// `see <item>, <item>`, each an item of a class that carries a meaning.
    Citation,
}

/// What the cells of a row of one class must hold.
#[derive(Clone, Copy, Debug)]
pub struct ClassRule {
    kind: LedgerKind,
    class: &'static str,
    accepts: CellRule,
    refuses: CellRule,
    note: CellRule,
}

impl ClassRule {
    /// Every class of every kind of table.
    pub const ALL: &[ClassRule] = &[
        ClassRule { kind: LedgerKind::Specification, class: "refusable", accepts: CellRule::Proof, refuses: CellRule::Proof, note: CellRule::Free },
        ClassRule { kind: LedgerKind::Specification, class: "value", accepts: CellRule::Proof, refuses: CellRule::Word("value"), note: CellRule::Free },
        ClassRule { kind: LedgerKind::Specification, class: "code", accepts: CellRule::Word("-"), refuses: CellRule::Proof, note: CellRule::Free },
        ClassRule { kind: LedgerKind::Specification, class: "definition", accepts: CellRule::Word("-"), refuses: CellRule::Word("-"), note: CellRule::Citation },
        ClassRule { kind: LedgerKind::Abi, class: "producer", accepts: CellRule::Proof, refuses: CellRule::Proof, note: CellRule::Free },
        ClassRule { kind: LedgerKind::Abi, class: "caller", accepts: CellRule::Proof, refuses: CellRule::Word("-"), note: CellRule::Free },
        ClassRule { kind: LedgerKind::Abi, class: "definition", accepts: CellRule::Word("-"), refuses: CellRule::Word("-"), note: CellRule::Citation },
        ClassRule { kind: LedgerKind::Gallery, class: "value", accepts: CellRule::Proof, refuses: CellRule::Word("value"), note: CellRule::Free },
        ClassRule { kind: LedgerKind::Gallery, class: "refusable", accepts: CellRule::Proof, refuses: CellRule::Proof, note: CellRule::Free },
        ClassRule { kind: LedgerKind::Gallery, class: "structure", accepts: CellRule::Word("-"), refuses: CellRule::Word("-"), note: CellRule::Written },
        ClassRule { kind: LedgerKind::Gallery, class: "explanation", accepts: CellRule::Word("-"), refuses: CellRule::Word("-"), note: CellRule::Written },
    ];

    /// The rule of `class` in a table of `kind`.
    fn of(kind: LedgerKind, class: &str) -> Option<&'static ClassRule> {
        ClassRule::ALL.iter().find(|rule| rule.kind == kind && rule.class == class)
    }

    /// Whether a `definition` may cite a row of this class: one that has a proof of its own.
    fn carries_a_meaning(&self) -> bool {
        self.accepts == CellRule::Proof
    }
}

/// One proof of a cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LedgerProof {
    /// `test:<package>/<target>::<path>`: a test that exists; the target of a unit test is `lib`.
    Test {
        /// The package that holds it.
        package: String,
        /// Its integration target, or `lib`.
        target: String,
        /// The path of the test in the target.
        path: String,
    },
    /// `case:<path under cases/>`: a case whose header names the item.
    Case(String),
    /// `generated:<section>/<row>`: a row of a table of the specification a program is made from.
    Generated {
        /// The section that holds the table: `B.2.1`, `B.3.6`, `H.1`.
        section: String,
        /// The row: the text of its first cell without backticks, or its number from 1.
        row: String,
    },
    /// `gap:<id>`: a row of `GAPS.md` that names an owner.
    Gap(String),
}

impl LedgerProof {
    /// The proof written `text`; the form's fault otherwise.
    pub fn parse(text: &str) -> Result<LedgerProof, String> {
        let fault = || format!("`{text}` is no proof: write `test:<package>/<target>::<path>`, `case:<file>`, `generated:<section>/<row>` or `gap:<id>`");
        let (form, rest) = text.split_once(':').ok_or_else(fault)?;
        match form {
            "test" => {
                let (package, rest) = rest.split_once('/').ok_or_else(fault)?;
                let (target, path) = rest.split_once("::").ok_or_else(fault)?;
                Ok(LedgerProof::Test { package: package.to_string(), target: target.to_string(), path: path.to_string() })
            }
            "generated" => rest.split_once('/').map(|(section, row)| LedgerProof::Generated { section: section.to_string(), row: row.to_string() }).ok_or_else(fault),
            "case" => Ok(LedgerProof::Case(rest.to_string())),
            "gap" => Ok(LedgerProof::Gap(rest.to_string())),
            _ => Err(fault()),
        }
    }
}

/// What a case cited by a row says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CitedCase {
    /// The items its header names.
    pub items: Vec<String>,
    /// The codes it expects; empty for a case that is accepted.
    pub codes: Vec<String>,
}

/// Where the proofs of a row are looked up.
pub trait ProofSources {
    /// Whether the workspace holds the test.
    fn holds_test(&self, package: &str, target: &str, path: &str) -> bool;
    /// The case at `path` under `cases/`, `None` when there is none.
    fn case(&self, path: &str) -> Option<CitedCase>;
    /// Whether the specification's `section` holds a table row named `row`.
    fn holds_row(&self, section: &str, row: &str) -> bool;
    /// The owners the entry `id` of `GAPS.md` names, `None` when there is no such entry.
    fn gap_owners(&self, id: &str) -> Option<Vec<String>>;
}

/// The entries of `GAPS.md` and the features that own them.
#[derive(Clone, Debug)]
pub struct GapEntries {
    text: String,
}

impl GapEntries {
    /// The entries of `text`, in the format of `GAPS.md`.
    pub fn of_text(text: &str) -> GapEntries {
        GapEntries { text: text.to_string() }
    }

    /// The entries of the workspace's `GAPS.md`.
    pub fn of_workspace() -> GapEntries {
        let path = SpecInventory::workspace_root().join("GAPS.md");
        GapEntries { text: std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())) }
    }

    /// The owners the entry `id` names: each backticked name after the word `owner`. `None` when no table row, heading or bold item opens with `id`.
    pub fn owners(&self, id: &str) -> Option<Vec<String>> {
        let entry = self.entry(id)?;
        let named = |after: &str| {
            let (name, _) = after.trim_start_matches([':', '*', ' ']).strip_prefix('`')?.split_once('`')?;
            Some(name.to_string())
        };
        Some(entry.split("wner").skip(1).filter_map(named).collect())
    }

    /// The text of the entry: its table row, or the lines under its heading or its bold item.
    fn entry(&self, id: &str) -> Option<String> {
        let row = format!("| {id} |");
        if let Some(line) = self.text.lines().find(|line| line.starts_with(&row)) {
            return Some(line.to_string());
        }
        let opens = |line: &&str| {
            let rest = line.strip_prefix("### ").or_else(|| line.strip_prefix("- **"));
            rest.and_then(|rest| rest.strip_prefix(id)).is_some_and(|rest| rest.starts_with([' ', '.', '*']))
        };
        let mut lines = self.text.lines().skip_while(|line| !opens(line));
        let first = lines.next()?;
        let rest = lines.take_while(|line| !line.starts_with('#') && !line.starts_with("---") && !line.starts_with("- **"));
        Some(std::iter::once(first).chain(rest).collect::<Vec<_>>().join("\n"))
    }
}

/// One row of a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerRow {
    /// Its line in the table, from 1.
    pub line: usize,
    /// The id of its item.
    pub item: String,
    /// Its class; empty in a skeleton.
    pub class: String,
    /// The fingerprint of the text its class and proofs were judged against.
    pub fingerprint: String,
    /// What proves that a program that keeps the rule is accepted, with the value the rule gives.
    pub accepts: String,
    /// What proves that a program that breaks it is refused.
    pub refuses: String,
    /// Free text, or the rules a definition cites.
    pub note: String,
}

impl LedgerRow {
    /// The proofs of a cell, each as written.
    fn written_proofs(cell: &str) -> impl Iterator<Item = &str> {
        cell.split(';').map(str::trim).filter(|proof| !proof.is_empty())
    }

    /// Every proof of the row that parses.
    pub fn proofs(&self) -> Vec<LedgerProof> {
        [&self.accepts, &self.refuses].into_iter().flat_map(|cell| LedgerRow::written_proofs(cell)).filter_map(|proof| LedgerProof::parse(proof).ok()).collect()
    }

    /// The items a citation names: `see 8.2.3, 8.2.4; why`.
    fn cited(&self) -> Vec<&str> {
        let head = self.note.split(';').next().unwrap_or("");
        head.trim().strip_prefix("see ").map(|items| items.split(',').map(str::trim).filter(|item| !item.is_empty()).collect()).unwrap_or_default()
    }
}

/// One file of `ledger/`.
#[derive(Clone, Debug)]
pub struct LedgerTable {
    /// The file's name without its extension: the part it covers.
    pub name: String,
    /// What its rows are items of.
    pub kind: LedgerKind,
    /// Whether its lane has judged every row (`# filled`); a skeleton is held to its coverage and its fingerprints alone.
    pub filled: bool,
    /// Its rows, in order.
    pub rows: Vec<LedgerRow>,
    /// The lines that are no row.
    malformed: Vec<String>,
}

impl LedgerTable {
    /// The table named `name` with the text `text`.
    pub fn of_text(name: &str, text: &str) -> LedgerTable {
        let mut table = LedgerTable { name: name.to_string(), kind: LedgerKind::of(name), filled: text.starts_with("# filled"), rows: Vec::new(), malformed: Vec::new() };
        if !table.filled && !text.starts_with("# skeleton") {
            table.malformed.push(format!("{name}.tsv:1: the first line is `# filled` or `# skeleton`"));
        }
        for (index, line) in text.lines().enumerate().filter(|(_, line)| !line.is_empty() && !line.starts_with('#')) {
            let cells: Vec<&str> = line.split('\t').collect();
            let [item, class, fingerprint, accepts, refuses, note] = cells[..] else {
                table.malformed.push(format!("{name}.tsv:{}: {} cells where a row has 6", index + 1, cells.len()));
                continue;
            };
            let cell = |text: &str| text.trim().to_string();
            table.rows.push(LedgerRow { line: index + 1, item: cell(item), class: cell(class), fingerprint: cell(fingerprint), accepts: cell(accepts), refuses: cell(refuses), note: cell(note) });
        }
        table
    }

    /// Where `row` stands.
    fn place(&self, row: &LedgerRow) -> String {
        format!("{}.tsv:{}: item `{}`", self.name, row.line, row.item)
    }

    /// The numbers of the table (one line per class, and how many rows cite a gap).
    pub fn share(&self) -> LedgerShare {
        let mut share = LedgerShare { part: self.name.clone(), classes: BTreeMap::new(), gaps: 0 };
        for row in &self.rows {
            let class = if row.class.is_empty() { "none" } else { &row.class };
            *share.classes.entry(class.to_string()).or_insert(0) += 1;
            share.gaps += usize::from(row.proofs().iter().any(|proof| matches!(proof, LedgerProof::Gap(_))));
        }
        share
    }
}

/// The numbers of one part: its items by class, and how many are behind a gap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerShare {
    /// The table's name.
    pub part: String,
    /// How many rows each class has; `none` for the rows of a skeleton.
    pub classes: BTreeMap<String, usize>,
    /// How many rows cite an entry of `GAPS.md`.
    pub gaps: usize,
}

impl LedgerShare {
    /// The row of the table in `GAPS.md` §9: the part, its items, its items by class and those behind a gap.
    pub fn table_row(&self) -> String {
        format!("| `{}` | {} | {} | {} |", self.part, self.items(), self.by_class(), self.gaps)
    }

    /// How many items the part has.
    fn items(&self) -> usize {
        self.classes.values().sum()
    }

    /// The items of each class, as text.
    fn by_class(&self) -> String {
        self.classes.iter().map(|(class, count)| format!("{count} {class}")).collect::<Vec<_>>().join(", ")
    }
}

impl fmt::Display for LedgerShare {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {} items ({}), {} behind a gap", self.part, self.items(), self.by_class(), self.gaps)
    }
}

/// The tables of a ledger, joined.
#[derive(Clone, Debug)]
pub struct RuleLedger {
    tables: Vec<LedgerTable>,
}

impl RuleLedger {
    /// The directory of the tables of this crate.
    pub fn directory() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("ledger")
    }

    /// Every table of `ledger/`, of one kind.
    pub fn of_workspace(kind: LedgerKind) -> RuleLedger {
        let directory = RuleLedger::directory();
        let entries = std::fs::read_dir(&directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
        let mut paths: Vec<PathBuf> = entries.map(|entry| entry.unwrap_or_else(|error| panic!("{}: {error}", directory.display())).path()).filter(|path| path.extension().is_some_and(|extension| extension == "tsv")).collect();
        paths.sort();
        let read = |path: &PathBuf| {
            let name = path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            LedgerTable::of_text(&name, &std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display())))
        };
        RuleLedger { tables: paths.iter().map(read).filter(|table| table.kind == kind).collect() }
    }

    /// The ledger of `tables`, each `(name, text)`.
    pub fn of_texts(tables: &[(&str, &str)]) -> RuleLedger {
        RuleLedger { tables: tables.iter().map(|(name, text)| LedgerTable::of_text(name, text)).collect() }
    }

    /// The tables, in the order of their names.
    pub fn tables(&self) -> &[LedgerTable] {
        &self.tables
    }

    /// Whether some row cites the case at `path` under `cases/`.
    pub fn cites_case(&self, path: &str) -> bool {
        self.rows().any(|(_, row)| row.proofs().iter().any(|proof| matches!(proof, LedgerProof::Case(case) if case == path)))
    }

    /// The faults of the join itself, of every table: a line that is no row, an item with no row or with two, a row whose item the text does not have.
    pub fn coverage_faults(&self, inventory: &SpecInventory) -> Vec<String> {
        let mut faults: Vec<String> = self.tables.iter().flat_map(|table| table.malformed.clone()).collect();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for (table, row) in self.rows() {
            if inventory.item(&row.item).is_none() {
                faults.push(format!("{} is not in the text", table.place(row)));
            }
            if !seen.insert(&row.item) {
                faults.push(format!("{} has a row already", table.place(row)));
            }
        }
        let missing = inventory.items().iter().filter(|item| !seen.contains(item.id.as_str()));
        faults.extend(missing.map(|item| format!("{}:{}: item `{}` has no ledger row", item.file, item.line, item.id)));
        faults
    }

    /// The faults of the rows. Of a filled table: a rule reworded since the row was judged, a class that does not exist, a side with no proof, a proof that
    /// names nothing. Of a skeleton: a rule reworded since its fingerprint was written.
    pub fn row_faults(&self, inventory: &SpecInventory, sources: &dyn ProofSources) -> Vec<String> {
        let items: BTreeMap<&str, &SpecItem> = inventory.items().iter().map(|item| (item.id.as_str(), item)).collect();
        self.rows().flat_map(|(table, row)| RowJudge { ledger: self, table, row, sources }.faults(items.get(row.item.as_str()).copied())).collect()
    }

    /// Every row with its table.
    fn rows(&self) -> impl Iterator<Item = (&LedgerTable, &LedgerRow)> {
        self.tables.iter().flat_map(|table| table.rows.iter().map(move |row| (table, row)))
    }

    /// Whether the row of `item` has a class a definition may cite.
    fn carries_a_meaning(&self, item: &str) -> bool {
        self.rows().filter(|(_, row)| row.item == item).any(|(table, row)| ClassRule::of(table.kind, &row.class).is_some_and(ClassRule::carries_a_meaning))
    }
}

/// Which side of a rule a proof stands on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RuleSide {
    Accepts,
    Refuses,
}

/// Judges one row.
struct RowJudge<'a> {
    ledger: &'a RuleLedger,
    table: &'a LedgerTable,
    row: &'a LedgerRow,
    sources: &'a dyn ProofSources,
}

impl RowJudge<'_> {
    /// Every fault of the row, whose item is `item` when the text has it.
    fn faults(&self, item: Option<&SpecItem>) -> Vec<String> {
        let mut found: Vec<String> = item.and_then(|item| self.reworded(item)).into_iter().collect();
        if self.table.filled {
            found.extend(self.judged());
        }
        found.into_iter().map(|fault| format!("{}: {fault}", self.table.place(self.row))).collect()
    }

    /// The faults of the row's class and cells.
    fn judged(&self) -> Vec<String> {
        let mut found = Vec::new();
        match ClassRule::of(self.table.kind, &self.row.class) {
            Some(rule) => {
                found.extend(self.cell("accepts", &self.row.accepts, rule.accepts, RuleSide::Accepts));
                found.extend(self.cell("refuses", &self.row.refuses, rule.refuses, RuleSide::Refuses));
                found.extend(self.cell("note", &self.row.note, rule.note, RuleSide::Accepts));
            }
            None => found.push(format!("`{}` is no class of this table", self.row.class)),
        }
        if self.row.note.starts_with("proposed:") {
            found.push("the skeleton's proposal still stands in the note: judge it and take it out".to_string());
        }
        found
    }

    /// The fault of a row judged against another text than the one of today.
    fn reworded(&self, item: &SpecItem) -> Option<String> {
        let today = item.fingerprint();
        (today != self.row.fingerprint).then(|| format!("{}:{} was reworded; read the rule again, then write this fingerprint: {today}", item.file, item.line))
    }

    /// The faults of one cell under `rule`.
    fn cell(&self, name: &str, cell: &str, rule: CellRule, side: RuleSide) -> Vec<String> {
        match rule {
            CellRule::Free => Vec::new(),
            CellRule::Written if cell.is_empty() => vec![format!("`{name}` is empty; a row of class `{}` says why it needs no test", self.row.class)],
            CellRule::Written => Vec::new(),
            CellRule::Word(word) if cell == word => Vec::new(),
            CellRule::Word(word) => vec![format!("`{name}` is `{cell}`; a row of class `{}` has `{word}` there", self.row.class)],
            CellRule::Citation => self.citation(),
            CellRule::Proof => self.side(name, cell, side),
        }
    }

    /// The faults of a side that must be proven.
    fn side(&self, name: &str, cell: &str, side: RuleSide) -> Vec<String> {
        let proofs: Vec<&str> = LedgerRow::written_proofs(cell).collect();
        if proofs.is_empty() {
            return vec![format!("`{name}` has no proof: cite a test or a case, or the gap whose owner will give it")];
        }
        proofs.into_iter().filter_map(|written| LedgerProof::parse(written).and_then(|proof| self.proof(written, &proof, side)).err()).collect()
    }

    /// Whether `proof` names something that proves `side`; the fault otherwise.
    fn proof(&self, written: &str, proof: &LedgerProof, side: RuleSide) -> Result<(), String> {
        let hold = |held: bool, fault: String| if held { Ok(()) } else { Err(fault) };
        match proof {
            LedgerProof::Test { package, target, path } => hold(self.sources.holds_test(package, target, path), format!("`{written}` names no test")),
            LedgerProof::Generated { section, row } => hold(self.sources.holds_row(section, row), format!("`{written}` names no row of a table of {section}")),
            LedgerProof::Case(path) => self.sources.case(path).ok_or_else(|| format!("`{written}` names no case")).and_then(|case| self.case(written, &case, side)),
            LedgerProof::Gap(id) => match self.sources.gap_owners(id) {
                None => Err(format!("`{written}` names no entry of GAPS.md")),
                Some(owners) => hold(!owners.is_empty(), format!("`{written}`: the entry of GAPS.md names no owner")),
            },
        }
    }

    /// Whether the case names the item and stands on the side it is cited for; the fault otherwise.
    fn case(&self, written: &str, case: &CitedCase, side: RuleSide) -> Result<(), String> {
        if !case.items.contains(&self.row.item) {
            return Err(format!("`{written}` does not name the item in its header"));
        }
        if (side == RuleSide::Refuses) == case.codes.is_empty() {
            let expects = if case.codes.is_empty() { "is accepted" } else { "is refused" };
            return Err(format!("`{written}` {expects}, which proves the other side"));
        }
        if self.row.class == "code" && !case.codes.contains(&self.row.item) {
            return Err(format!("`{written}` expects {}, not this code", case.codes.join(", ")));
        }
        Ok(())
    }

    /// The faults of the citation a definition stands on.
    fn citation(&self) -> Vec<String> {
        let cited = self.row.cited();
        if cited.is_empty() {
            return vec!["the note of a `definition` starts with `see <item>`, the rule that carries the meaning".to_string()];
        }
        let hollow = cited.into_iter().filter(|item| !self.ledger.carries_a_meaning(item));
        hollow.map(|item| format!("it cites `{item}`, which has no proof of its own (a row of another definition, or none)")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The proofs the planted tables may cite: one test, two cases, one table row and the entries of a small `GAPS.md`.
    struct Planted(GapEntries);

    impl Planted {
        /// A specification of three rules and a code.
        const SPECIFICATION: &str = "## 8\n- **§8.1** one\n- **§8.2** two\n- **§8.3** three\n| `E0318` | four |\n";

        /// The sources.
        fn sources() -> Planted {
            Planted(GapEntries::of_text("| L12 | functions, owner `foreign-models` | x |\n| L13 | nobody's | x |\n### B3. A server\nText. Owner: `lang-server`.\n"))
        }

        /// The inventory of the planted specification.
        fn inventory() -> SpecInventory {
            SpecInventory::of_texts(&[("part.md", Planted::SPECIFICATION)])
        }

        /// A filled row of `item`, its fingerprint fresh.
        fn row(item: &str, class: &str, accepts: &str, refuses: &str, note: &str) -> String {
            let fingerprint = Planted::inventory().item(item).map(SpecItem::fingerprint).unwrap_or_default();
            format!("{item}\t{class}\t{fingerprint}\t{accepts}\t{refuses}\t{note}\n")
        }

        /// The four rows of the planted specification without a fault, `changed` in the place of the row of its item.
        fn table(changed: &str) -> String {
            let sound = [
                Planted::row("8.1", "refusable", "case:s/accepted.msl", "case:s/refused.msl", ""),
                Planted::row("8.2", "value", "test:crate/lib::a::holds", "value", ""),
                Planted::row("8.3", "definition", "-", "-", "see 8.1; the same words"),
                Planted::row("E0318", "code", "-", "case:s/refused.msl;generated:B.3.6/2", ""),
            ];
            let item = |row: &str| row.split('\t').next().unwrap_or("").to_string();
            let rows = sound.iter().map(|row| if item(row) == item(changed) { changed.to_string() } else { row.clone() });
            format!("# filled\n# item\tclass\tfingerprint\taccepts\trefuses\tnote\n{}", rows.collect::<String>())
        }

        /// The one fault of the planted table with `changed` in it.
        fn fault(changed: &str) -> String {
            let ledger = RuleLedger::of_texts(&[("part", &Planted::table(changed))]);
            let mut faults = ledger.row_faults(&Planted::inventory(), &Planted::sources());
            assert_eq!(faults.len(), 1, "{faults:?}");
            faults.remove(0)
        }
    }

    impl ProofSources for Planted {
        fn holds_test(&self, package: &str, target: &str, path: &str) -> bool {
            (package, target, path) == ("crate", "lib", "a::holds")
        }

        fn case(&self, path: &str) -> Option<CitedCase> {
            let items = vec!["8.1".to_string(), "E0318".to_string()];
            match path {
                "s/accepted.msl" => Some(CitedCase { items, codes: Vec::new() }),
                "s/refused.msl" => Some(CitedCase { items, codes: vec!["E0318".to_string()] }),
                _ => None,
            }
        }

        fn holds_row(&self, section: &str, row: &str) -> bool {
            (section, row) == ("B.3.6", "2")
        }

        fn gap_owners(&self, id: &str) -> Option<Vec<String>> {
            self.0.owners(id)
        }
    }

    #[test]
    fn a_sound_ledger_has_no_fault() {
        let ledger = RuleLedger::of_texts(&[("part", &Planted::table(""))]);
        assert_eq!(ledger.coverage_faults(&Planted::inventory()), Vec::<String>::new());
        assert_eq!(ledger.row_faults(&Planted::inventory(), &Planted::sources()), Vec::<String>::new());
        assert!(ledger.cites_case("s/refused.msl") && !ledger.cites_case("s/other.msl"));
    }

    #[test]
    fn an_item_without_a_row_is_reported_where_it_stands() {
        let table = Planted::table("").lines().filter(|line| !line.starts_with("8.2")).map(|line| format!("{line}\n")).collect::<String>();
        assert_eq!(RuleLedger::of_texts(&[("part", &table)]).coverage_faults(&Planted::inventory()), ["part.md:3: item `8.2` has no ledger row"]);
    }

    #[test]
    fn a_row_too_many_and_a_line_that_is_no_row_are_reported() {
        let table = format!("{}8.1\t\t\t\t\t\n9.9\t\t\t\t\t\nbroken\tline\n", Planted::table(""));
        let faults = RuleLedger::of_texts(&[("part", &table)]).coverage_faults(&Planted::inventory());
        assert_eq!(faults, ["part.tsv:9: 2 cells where a row has 6", "part.tsv:7: item `8.1` has a row already", "part.tsv:8: item `9.9` is not in the text"]);
        assert_eq!(RuleLedger::of_texts(&[("empty", "")]).coverage_faults(&SpecInventory::default()), ["empty.tsv:1: the first line is `# filled` or `# skeleton`"]);
    }

    #[test]
    fn a_reworded_rule_is_reported_with_its_new_fingerprint() {
        let reworded = SpecInventory::of_texts(&[("part.md", &Planted::SPECIFICATION.replace("two", "2"))]);
        let faults = RuleLedger::of_texts(&[("part", &Planted::table(""))]).row_faults(&reworded, &Planted::sources());
        let today = reworded.item("8.2").map(SpecItem::fingerprint).unwrap_or_default();
        assert_eq!(faults, [format!("part.tsv:4: item `8.2`: part.md:3 was reworded; read the rule again, then write this fingerprint: {today}")]);
    }

    #[test]
    fn a_dangling_proof_is_reported() {
        assert_eq!(Planted::fault(&Planted::row("8.2", "value", "test:crate/lib::a::gone", "value", "")), "part.tsv:4: item `8.2`: `test:crate/lib::a::gone` names no test");
        assert_eq!(Planted::fault(&Planted::row("8.1", "refusable", "case:s/gone.msl", "case:s/refused.msl", "")), "part.tsv:3: item `8.1`: `case:s/gone.msl` names no case");
        assert_eq!(Planted::fault(&Planted::row("E0318", "code", "-", "generated:B.3.6/9", "")), "part.tsv:6: item `E0318`: `generated:B.3.6/9` names no row of a table of B.3.6");
        assert_eq!(Planted::fault(&Planted::row("8.2", "value", "gap:L99", "value", "")), "part.tsv:4: item `8.2`: `gap:L99` names no entry of GAPS.md");
        assert!(Planted::fault(&Planted::row("8.2", "value", "by reading", "value", "")).contains("`by reading` is no proof"));
    }

    #[test]
    fn a_case_that_names_another_item_or_proves_the_other_side_is_reported() {
        assert_eq!(Planted::fault(&Planted::row("8.2", "value", "case:s/accepted.msl", "value", "")), "part.tsv:4: item `8.2`: `case:s/accepted.msl` does not name the item in its header");
        assert_eq!(Planted::fault(&Planted::row("8.1", "refusable", "case:s/refused.msl", "case:s/refused.msl", "")), "part.tsv:3: item `8.1`: `case:s/refused.msl` is refused, which proves the other side");
        assert_eq!(Planted::fault(&Planted::row("8.1", "refusable", "case:s/accepted.msl", "case:s/accepted.msl", "")), "part.tsv:3: item `8.1`: `case:s/accepted.msl` is accepted, which proves the other side");
    }

    #[test]
    fn a_side_without_proof_needs_a_gap_with_an_owner() {
        assert_eq!(Planted::fault(&Planted::row("8.1", "refusable", "case:s/accepted.msl", "", "")), "part.tsv:3: item `8.1`: `refuses` has no proof: cite a test or a case, or the gap whose owner will give it");
        assert_eq!(Planted::fault(&Planted::row("8.1", "refusable", "case:s/accepted.msl", "gap:L13", "")), "part.tsv:3: item `8.1`: `gap:L13`: the entry of GAPS.md names no owner");
        for owned in ["gap:L12", "gap:B3"] {
            let ledger = RuleLedger::of_texts(&[("part", &Planted::table(&Planted::row("8.1", "refusable", "case:s/accepted.msl", owned, "")))]);
            assert_eq!(ledger.row_faults(&Planted::inventory(), &Planted::sources()), Vec::<String>::new());
            assert_eq!(ledger.tables()[0].share().to_string(), "part: 4 items (1 code, 1 definition, 1 refusable, 1 value), 1 behind a gap");
        }
    }

    #[test]
    fn a_definition_cites_a_rule_that_has_a_proof() {
        assert_eq!(Planted::fault(&Planted::row("8.2", "definition", "-", "-", "see 8.3")), "part.tsv:4: item `8.2`: it cites `8.3`, which has no proof of its own (a row of another definition, or none)");
        assert_eq!(Planted::fault(&Planted::row("8.3", "definition", "-", "-", "a term")), "part.tsv:5: item `8.3`: the note of a `definition` starts with `see <item>`, the rule that carries the meaning");
        assert_eq!(Planted::fault(&Planted::row("8.3", "definition", "case:s/accepted.msl", "-", "see 8.1")), "part.tsv:5: item `8.3`: `accepts` is `case:s/accepted.msl`; a row of class `definition` has `-` there");
    }

    #[test]
    fn a_class_that_does_not_exist_and_a_proposal_left_behind_are_reported() {
        assert_eq!(Planted::fault(&Planted::row("8.2", "", "", "", "")), "part.tsv:4: item `8.2`: `` is no class of this table");
        assert!(Planted::fault(&Planted::row("8.2", "value", "test:crate/lib::a::holds", "value", "proposed: test:crate/lib::a::holds")).contains("proposal still stands"));
    }

    #[test]
    fn a_skeleton_is_held_to_its_coverage_and_its_fingerprints() {
        let row = |item: &SpecItem| format!("{}\t\t{}\t\t\tproposed: test:crate/lib::a::gone\n", item.id, item.fingerprint());
        let skeleton = format!("# skeleton\n{}", Planted::inventory().items().iter().map(row).collect::<String>());
        let ledger = RuleLedger::of_texts(&[("part", &skeleton)]);
        assert_eq!(ledger.coverage_faults(&Planted::inventory()), Vec::<String>::new());
        assert_eq!(ledger.row_faults(&Planted::inventory(), &Planted::sources()), Vec::<String>::new());
        let reworded = SpecInventory::of_texts(&[("part.md", &Planted::SPECIFICATION.replace("two", "2"))]);
        assert_eq!(ledger.row_faults(&reworded, &Planted::sources()).len(), 1);
    }

    #[test]
    fn the_abi_and_the_galleries_have_classes_of_their_own() {
        let fault = |name: &str, class: &str, accepts: &str, refuses: &str, note: &str| {
            let row = format!("# filled\n8.1\t{class}\t{}\t{accepts}\t{refuses}\t{note}\n", Planted::inventory().item("8.1").map(SpecItem::fingerprint).unwrap_or_default());
            RuleLedger::of_texts(&[(name, &row)]).row_faults(&Planted::inventory(), &Planted::sources())
        };
        assert_eq!(fault("abi", "caller", "test:crate/lib::a::holds", "-", ""), Vec::<String>::new());
        assert_eq!(fault("abi", "producer", "test:crate/lib::a::holds", "", "").len(), 1);
        assert_eq!(fault("gallery_d", "structure", "-", "-", "the netlist"), Vec::<String>::new());
        assert_eq!(fault("gallery_d", "explanation", "-", "-", "").len(), 1);
        assert_eq!(fault("part", "caller", "test:crate/lib::a::holds", "-", "").len(), 1);
    }
}

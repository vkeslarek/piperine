//! `ManifestEdit`: a change of `[dependencies]` in `Piperine.toml` that keeps every byte it does not touch. Nothing
//! else names `toml_edit`.
//!
//! `toml_edit` is read for the spans of the keys and values; the change is a splice of the text. Printing its document
//! again would not keep the bytes: it writes a CRLF line as LF and ends a file that has no final newline with one.

use std::io::Write;
use std::ops::Range;
use std::path::{Path, PathBuf};

use piperine_language::msl::{Diagnostic, Span};
use toml_edit::{Document, InlineTable, Item, Key, Table, Value};

use crate::error::PackageError;
use crate::manifest::{GitRef, MANIFEST, ManifestSource, ProjectManifest};

/// Why an edit of `[dependencies]` was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestEditError {
    /// The manifest cannot be read or written, or is no manifest (`E0170`, `E0171`).
    Package(Vec<PackageError>),
    /// `add` of a name `[dependencies]` holds.
    Present {
        /// The name asked for.
        name: String,
    },
    /// `remove` of a name `[dependencies]` lacks.
    Absent {
        /// The name asked for.
        name: String,
        /// The names `[dependencies]` holds, in order.
        dependencies: Vec<String>,
    },
}

/// The manifest of a package as a document that keeps every byte an edit does not touch.
pub struct ManifestEdit {
    /// The manifest's path.
    file: PathBuf,
    /// The text as `open` read it, which `restore` writes back.
    original: String,
    /// The text with the edits made so far.
    text: String,
}

impl ManifestEdit {
    /// The manifest of the package at `directory`; `E0170` when there is none or it is not TOML.
    pub fn open(directory: &Path) -> Result<ManifestEdit, ManifestEditError> {
        let file = directory.join(MANIFEST);
        ProjectManifest::load(directory).map_err(ManifestEditError::Package)?;
        let text = std::fs::read_to_string(&file)
            .map_err(|e| ManifestEdit::fault(&file, "", "E0170", format!("cannot read the manifest `{}`: {e}", file.display()), "unreadable"))?;
        Ok(ManifestEdit { file, original: text.clone(), text })
    }

    /// The names of `[dependencies]`, in the order written.
    pub fn dependencies(&self) -> Vec<String> {
        // `open` and `add` hold the text to the reader's rules, so it reads.
        let manifest = ProjectManifest::parse(&self.text);
        manifest.map(|m| m.dependencies.into_iter().map(|d| d.name).collect()).unwrap_or_default()
    }

    /// Adds `name = { path = ".." }` or `name = { git = "..", branch|tag|rev = ".." }` as the last entry of
    /// `[dependencies]`, making the table after the last table of the file when there is none. `package` is the
    /// located package's own name; the entry says it, with `package = ".."`, when it is not `name`.
    pub fn add(&mut self, name: &str, source: &ManifestSource, package: Option<&str>) -> Result<(), ManifestEditError> {
        if self.dependencies().iter().any(|present| present == name) {
            return Err(ManifestEditError::Present { name: name.to_string() });
        }
        let renamed = package.filter(|package| *package != name);
        let entry = format!("{} = {}", Key::new(name), ManifestEdit::inline_table(source, renamed));
        let text = DependencySection::of(&self.text, &self.document()?).with(&entry).ok_or_else(|| self.unplaced())?;
        // A name or a source the reader refuses leaves the text as it was.
        self.keep(text)
    }

    /// Removes the entry `name` with the comment lines directly above it; the table's header stays (A16).
    pub fn remove(&mut self, name: &str) -> Result<(), ManifestEditError> {
        let dependencies = self.dependencies();
        if !dependencies.iter().any(|present| present == name) {
            return Err(ManifestEditError::Absent { name: name.to_string(), dependencies });
        }
        let text = DependencySection::of(&self.text, &self.document()?).without(name).ok_or_else(|| self.unplaced())?;
        self.keep(text)
    }

    /// The document as text.
    pub fn text(&self) -> String {
        self.text.clone()
    }

    /// Writes the document over the manifest.
    pub fn write(&self) -> Result<(), ManifestEditError> {
        self.put(&self.text)
    }

    /// Writes back the bytes `open` read.
    pub fn restore(&self) -> Result<(), ManifestEditError> {
        self.put(&self.original)
    }

    /// Takes `text` as the edited manifest when the reader accepts it.
    fn keep(&mut self, text: String) -> Result<(), ManifestEditError> {
        ProjectManifest::parse(&text).map_err(|errors| {
            ManifestEditError::Package(errors.into_iter().map(|error| PackageError { file: self.file.clone(), ..error }).collect())
        })?;
        self.text = text;
        Ok(())
    }

    /// Writes `text` over the manifest.
    fn put(&self, text: &str) -> Result<(), ManifestEditError> {
        self.replace_file(text).map_err(|e| {
            let message = format!("cannot write the manifest `{}`: {e}", self.file.display());
            ManifestEdit::fault(&self.file, text, "E0170", message, "unwritable")
        })
    }

    /// Writes `text` beside the manifest and renames it over, so that a failure half way leaves the old file whole.
    fn replace_file(&self, text: &str) -> std::io::Result<()> {
        // A manifest that is a link stays one: the file it names is the one replaced.
        let target = self.file.canonicalize()?;
        // A rename needs no right on the file: one the user made read-only is refused as a direct write would be.
        std::fs::OpenOptions::new().write(true).open(&target)?;
        let permissions = std::fs::metadata(&target)?.permissions();
        let partial = target.with_extension(format!("toml.{}.partial", std::process::id()));
        let written = ManifestEdit::write_synced(&partial, text, permissions).and_then(|()| std::fs::rename(&partial, &target));
        if written.is_err() {
            // The first failure is the one reported; there may be no partial file to remove.
            let _ = std::fs::remove_file(&partial);
        }
        written
    }

    /// Writes `text` to the file at `path` with `permissions`, on the disk before it returns.
    fn write_synced(path: &Path, text: &str, permissions: std::fs::Permissions) -> std::io::Result<()> {
        let mut file = std::fs::File::create(path)?;
        file.write_all(text.as_bytes())?;
        file.set_permissions(permissions)?;
        file.sync_all()
    }

    /// The text as `toml_edit` reads it, with the span of every key and value.
    fn document(&self) -> Result<Document<String>, ManifestEditError> {
        Document::parse(self.text.clone()).map_err(|e| {
            let message = format!("the manifest is not valid TOML: {}", e.message());
            ManifestEdit::fault(&self.file, &self.text, "E0170", message, "not valid TOML")
        })
    }

    /// The fault of a manifest whose dependencies `toml_edit` gives no place for.
    fn unplaced(&self) -> ManifestEditError {
        let message = "no place for the edit was found in `[dependencies]`".to_string();
        ManifestEdit::fault(&self.file, &self.text, "E0171", message, "not editable")
    }

    /// One fault of the manifest at `file`.
    fn fault(file: &Path, text: &str, code: &'static str, message: String, label: &str) -> ManifestEditError {
        let diagnostic = Diagnostic::new(code, message, Span::new(0, 0), label);
        ManifestEditError::Package(vec![PackageError { file: file.to_path_buf(), text: text.to_string(), diagnostic }])
    }

    /// `source` as the inline table of an entry: `path`, or `git` then the reference key; then `package`, when given.
    fn inline_table(source: &ManifestSource, package: Option<&str>) -> String {
        let mut pairs: Vec<(&str, &str)> = match source {
            ManifestSource::Path(path) => vec![("path", path.as_str())],
            ManifestSource::Git { url, reference } => {
                let reference = match reference {
                    GitRef::DefaultBranch => None,
                    GitRef::Branch(name) => Some(("branch", name.as_str())),
                    GitRef::Tag(name) => Some(("tag", name.as_str())),
                    GitRef::Rev(commit) => Some(("rev", commit.as_str())),
                };
                std::iter::once(("git", url.as_str())).chain(reference).collect()
            }
        };
        pairs.extend(package.map(|package| ("package", package)));
        let pairs: Vec<String> = pairs.into_iter().map(|(key, value)| format!("{key} = {}", Value::from(value))).collect();
        format!("{{ {} }}", pairs.join(", "))
    }
}

/// How a manifest writes its dependencies, which decides where an entry goes.
enum DependencyForm<'d> {
    /// No `dependencies` at all, or only `[dependencies.<name>]` tables: a `[dependencies]` table can be added.
    NoTable(Option<&'d Table>),
    /// A `[dependencies]` header.
    Header(&'d Table),
    /// Dotted keys, `dependencies.<name> = ..`, before the first header.
    Dotted(&'d Table),
    /// `dependencies = { .. }`.
    Inline(&'d InlineTable),
}

/// The dependencies of a manifest's text, located by the spans of its keys and values. Each method that gives a new
/// text answers `None` when a span it needs is missing.
struct DependencySection<'d> {
    /// The text the spans index.
    lines: ManifestLines<'d>,
    /// The way the dependencies are written.
    form: DependencyForm<'d>,
}

impl<'d> DependencySection<'d> {
    /// The dependencies of `text`, read as `document`.
    fn of(text: &'d str, document: &'d Document<String>) -> DependencySection<'d> {
        let form = match document.as_table().get("dependencies") {
            Some(Item::Table(table)) if table.is_dotted() => DependencyForm::Dotted(table),
            Some(Item::Table(table)) if table.is_implicit() => DependencyForm::NoTable(Some(table)),
            Some(Item::Table(table)) => DependencyForm::Header(table),
            Some(Item::Value(Value::InlineTable(table))) => DependencyForm::Inline(table),
            _ => DependencyForm::NoTable(None),
        };
        DependencySection { lines: ManifestLines(text), form }
    }

    /// The text with `entry` as the last dependency.
    fn with(&self, entry: &str) -> Option<String> {
        match &self.form {
            DependencyForm::NoTable(_) => Some(self.lines.with_table(entry)),
            DependencyForm::Header(table) => Some(self.lines.with_line_after(DependencySection::last_end(table, table.span()?.end)?, entry)),
            DependencyForm::Dotted(table) => {
                Some(self.lines.with_line_after(DependencySection::last_end(table, 0)?, &format!("dependencies.{entry}")))
            }
            DependencyForm::Inline(table) => {
                let braces = table.span()?;
                Some(match self.inline_entries(table, braces.start + 1)?.last() {
                    Some((_, last)) => self.lines.replaced(last.end..last.end, &format!(", {entry}")),
                    None => self.lines.replaced(braces, &format!("{{ {entry} }}")),
                })
            }
        }
    }

    /// The text without the dependency `name`.
    fn without(&self, name: &str) -> Option<String> {
        match &self.form {
            DependencyForm::NoTable(table) => self.without_lines((*table)?, name),
            DependencyForm::Header(table) | DependencyForm::Dotted(table) => self.without_lines(table, name),
            DependencyForm::Inline(table) => self.without_inline(table, name),
        }
    }

    /// The text without the entries of the inline table whose first key is `name`.
    fn without_inline(&self, table: &InlineTable, name: &str) -> Option<String> {
        let braces = table.span()?;
        // The dotted keys of one dependency that follow each other leave as one entry.
        let mut runs: Vec<(&str, Range<usize>)> = Vec::new();
        for (key, range) in self.inline_entries(table, braces.start + 1)? {
            match runs.last_mut() {
                Some((previous, run)) if *previous == key => run.end = range.end,
                _ => runs.push((key, range)),
            }
        }
        let mut text = self.lines.0.to_string();
        // From the last to the first, so that the offsets of the earlier ones still hold.
        for at in (0..runs.len()).rev().filter(|at| runs[*at].0 == name) {
            let entry = runs[at].1.clone();
            let lines = ManifestLines(&text);
            // An entry on lines of its own leaves as a line of a `[dependencies]` table does.
            text = if lines.owns_its_lines(&entry) {
                lines.without(entry)
            } else {
                // On a shared line the separator goes with it: the one before the last, the one after any other.
                let gone = match (at.checked_sub(1).map(|before| &runs[before].1), runs.get(at + 1)) {
                    (None, None) => braces.start + 1..braces.end - 1,
                    // A comment before the next entry belongs to that one and stays.
                    (_, Some((_, next))) if lines.0[entry.end..next.start].contains('#') => entry.start..lines.past_comma(entry.end),
                    (_, Some((_, next))) => entry.start..next.start,
                    (Some(before), None) => before.end..entry.end,
                };
                lines.replaced(gone, "")
            };
        }
        Some(text)
    }

    /// The text without the lines of the entry `name` of `table`.
    fn without_lines(&self, table: &Table, name: &str) -> Option<String> {
        let (key, item) = table.get_key_value(name)?;
        let mut statements = Vec::new();
        DependencySection::statements(key, item, &mut statements)?;
        // From the last to the first, so that the offsets of the earlier ones still hold.
        statements.sort_by_key(|statement| std::cmp::Reverse(statement.start));
        Some(statements.into_iter().fold(self.lines.0.to_string(), |text, statement| ManifestLines(&text).without(statement)))
    }

    /// Where each statement of `key = item` starts and ends: a `key = value` line, or a table with its header.
    fn statements(key: &Key, item: &Item, found: &mut Vec<Range<usize>>) -> Option<()> {
        match item {
            Item::Value(value) => found.push(key.span()?.start..value.span()?.end),
            Item::Table(table) if table.is_dotted() => {
                for (name, _) in table.iter() {
                    let (key, item) = table.get_key_value(name)?;
                    DependencySection::statements(key, item, found)?;
                }
            }
            Item::Table(table) => {
                let header = table.span()?;
                let mut body = Vec::new();
                for (name, _) in table.iter() {
                    let (key, item) = table.get_key_value(name)?;
                    DependencySection::statements(key, item, &mut body)?;
                }
                found.push(header.start..body.iter().map(|statement| statement.end).fold(header.end, usize::max));
            }
            _ => return None,
        }
        Some(())
    }

    /// Where the last statement written in the body of `table` ends, and at least `floor`. A `[dependencies.<name>]`
    /// table is not part of the body.
    fn last_end(table: &Table, floor: usize) -> Option<usize> {
        let mut found = Vec::new();
        for (name, _) in table.iter() {
            let (key, item) = table.get_key_value(name)?;
            if item.as_table().is_none_or(Table::is_dotted) {
                DependencySection::statements(key, item, &mut found)?;
            }
        }
        Some(found.iter().map(|statement| statement.end).fold(floor, usize::max))
    }

    /// The `key = value` entries of an inline table that opens at `inside`, each with its first key, in the order
    /// written: `a.path = ..` and `a.rev = ..` are two entries of `a`.
    fn inline_entries<'t>(&self, table: &'t InlineTable, inside: usize) -> Option<Vec<(&'t str, Range<usize>)>> {
        let mut ends = Vec::new();
        for (name, value) in table.iter() {
            match value.as_inline_table().filter(|dotted| dotted.is_dotted()) {
                Some(dotted) => {
                    for (_, value) in dotted.iter() {
                        ends.push((name, value.span()?.end));
                    }
                }
                None => ends.push((name, value.span()?.end)),
            }
        }
        ends.sort_by_key(|(_, end)| *end);
        // An entry starts at the first key after the one before it: a dotted key has a span for its last part only.
        let mut after = inside;
        let entries = ends.into_iter().map(|(name, end)| {
            let start = self.lines.next_key(after);
            after = end;
            (name, start..end)
        });
        Some(entries.collect())
    }
}

/// A manifest's text read and spliced by whole lines.
struct ManifestLines<'t>(&'t str);

impl ManifestLines<'_> {
    /// Where the line holding the offset `at` starts.
    fn start(&self, at: usize) -> usize {
        self.0[..at].rfind('\n').map_or(0, |newline| newline + 1)
    }

    /// Where the line holding the offset `at` ends, its newline included.
    fn end(&self, at: usize) -> usize {
        self.0[at..].find('\n').map_or(self.0.len(), |newline| at + newline + 1)
    }

    /// The newline that ends at `at`, when one does.
    fn newline_at(&self, at: usize) -> Option<&'static str> {
        let before = &self.0[..at];
        if before.ends_with("\r\n") {
            Some("\r\n")
        } else {
            before.ends_with('\n').then_some("\n")
        }
    }

    /// The newline of the file: that of its first line.
    fn newline(&self) -> &'static str {
        self.newline_at(self.end(0)).unwrap_or("\n")
    }

    /// The text with `range` replaced by `text`.
    fn replaced(&self, range: Range<usize>, text: &str) -> String {
        format!("{}{text}{}", &self.0[..range.start], &self.0[range.end..])
    }

    /// The text with `line` as a new line after the line holding `at`, ended as that line is.
    fn with_line_after(&self, at: usize, line: &str) -> String {
        let after = self.end(at);
        match self.newline_at(after) {
            Some(newline) => self.replaced(after..after, &format!("{line}{newline}")),
            None => self.replaced(after..after, &format!("{}{line}", self.newline())),
        }
    }

    /// The text with a `[dependencies]` table holding `entry` after everything else, a blank line before it.
    fn with_table(&self, entry: &str) -> String {
        let newline = self.newline();
        let mut text = self.0.to_string();
        if !text.ends_with('\n') {
            text.push_str(newline);
        }
        if !text.ends_with("\n\n") && !text.ends_with("\n\r\n") {
            text.push_str(newline);
        }
        format!("{text}[dependencies]{newline}{entry}{newline}")
    }

    /// Whether `entry` has its lines to itself: blanks alone before it, and a comma and a comment at most after it.
    fn owns_its_lines(&self, entry: &Range<usize>) -> bool {
        let before = &self.0[self.start(entry.start)..entry.start];
        let after = self.0[entry.end..self.end(entry.end)].trim_start();
        let after = after.strip_prefix(',').unwrap_or(after).trim_start();
        before.trim().is_empty() && (after.is_empty() || after.starts_with('#'))
    }

    /// Where the key that follows `at` starts: past blanks, newlines, commas and comments.
    fn next_key(&self, at: usize) -> usize {
        let mut rest = &self.0[at..];
        loop {
            rest = rest.trim_start_matches([' ', '\t', '\r', '\n', ',']);
            if !rest.starts_with('#') {
                return self.0.len() - rest.len();
            }
            rest = rest.find('\n').map_or("", |newline| &rest[newline..]);
        }
    }

    /// Where the comma that follows `at` and the blanks behind it end.
    fn past_comma(&self, at: usize) -> usize {
        let rest = self.0[at..].trim_start_matches([' ', '\t']);
        let rest = rest.strip_prefix(',').unwrap_or(rest).trim_start_matches([' ', '\t']);
        self.0.len() - rest.len()
    }

    /// The text without the lines of `statement` and the comment lines directly above them.
    fn without(&self, statement: Range<usize>) -> String {
        let mut from = self.start(statement.start);
        while from > 0 {
            let above = self.start(from - 1);
            if !self.0[above..from].trim_start().starts_with('#') {
                break;
            }
            from = above;
        }
        let to = self.end(statement.end);
        // The last line of a file with no final newline takes the newline before it.
        if self.newline_at(to).is_none() {
            from -= self.newline_at(from).map_or(0, str::len);
        }
        self.replaced(from..to, "")
    }
}

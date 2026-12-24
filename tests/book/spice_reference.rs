//! Scope: chapter 33 of the Book, "Reference: every param of the library" (`spice-reference`, Part 3, the SPICE model
//! library). The chapter has no listing: it is the param tables of `std::spice`, made by a script from the library's
//! `.msl` files. Each table `<table data-generated="std::spice::<namespace>::<Module>">` (and `data-params="Bsim3"`, the
//! tag the BSIM chapter's test reads) is held row for row to the declarations and `///` texts of its module, and each
//! table `data-differences` of an earlier release to rows of that release, so the Book cannot drift from the source.

use std::path::{Path, PathBuf};

/// The Book's HTML and the tables of the reference chapter in it.
struct ReferenceChapter;

impl ReferenceChapter {
    /// The fewest generated tables the chapter holds: one per module family member it prints.
    const FEWEST_TABLES: usize = 60;

    /// The Book's HTML.
    fn book() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/book/content.html");
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// The tables of `html` opened by `<table {attribute}="…">`: the value of the attribute and the body rows
    /// (the lines that start with `<tr><td>`), in order.
    fn tables(html: &str, attribute: &str) -> Vec<(String, Vec<String>)> {
        let opening = format!("<table {attribute}=\"");
        let mut found = Vec::new();
        for piece in html.split(&opening).skip(1) {
            let (value, after) = piece.split_once("\">").unwrap_or_else(|| panic!("a `{opening}` tag that does not close"));
            let (table, _) = after.split_once("</table>").unwrap_or_else(|| panic!("the table `{value}` does not close"));
            let rows = table.lines().filter(|line| line.starts_with("<tr><td>")).map(str::to_string).collect();
            found.push((value.to_string(), rows));
        }
        found
    }
}

/// A module of `std::spice`, named as a table names it, and the rows its source makes.
struct LibraryModule;

impl LibraryModule {
    /// The directory of the library's sources.
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/piperine-language/std")
    }

    /// The text of the file under `std/spice/<namespace>/` that declares `pub module <name>`, and the line the
    /// declaration opens on. `path` is `std::spice::<namespace>::<name>`. Panics naming the path when no file declares it.
    fn source(path: &str) -> (String, usize) {
        let parts: Vec<&str> = path.split("::").collect();
        assert!(parts.len() == 4 && parts[0] == "std" && parts[1] == "spice", "`{path}` is a module of a namespace of std::spice");
        let directory = Self::root().join("spice").join(parts[2]);
        let (with_ports, with_generics) = (format!("pub module {}(", parts[3]), format!("pub module {}<", parts[3]));
        let mut files: Vec<PathBuf> = std::fs::read_dir(&directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display())).filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
        files.sort();
        for file in files.iter().filter(|file| file.extension().is_some_and(|extension| extension == "msl")) {
            let text = std::fs::read_to_string(file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
            let line = text.lines().position(|line| line.starts_with(&with_ports) || line.starts_with(&with_generics));
            if let Some(line) = line {
                return (text, line);
            }
        }
        panic!("no file of {} declares `{path}`", directory.display())
    }

    /// The rows the module `path` makes, one per param, in order: the lines after its header (which ends on the first
    /// line that ends in `{`) to its closing `}`; a `///` line is text of the next declaration, and a declaration
    /// runs to the line that ends in `;`.
    fn rows(path: &str) -> Vec<String> {
        let (text, opening) = Self::source(path);
        let mut rows = Vec::new();
        let mut documentation: Vec<String> = Vec::new();
        let mut declaration: Vec<String> = Vec::new();
        let body = text.lines().skip(opening).skip_while(|line| !line.ends_with('{')).skip(1).take_while(|line| *line != "}");
        for line in body {
            if let Some(words) = line.strip_prefix("    ///") {
                documentation.push(words.trim().to_string());
                continue;
            }
            declaration.push(line.trim().to_string());
            if !line.ends_with(';') {
                continue;
            }
            if let Some(row) = Self::row(&declaration.join(" "), &documentation.join(" ")) {
                rows.push(row);
            }
            documentation.clear();
            declaration.clear();
        }
        rows
    }

    /// The row of the param that `declaration` declares with the text `documentation`, or `None` when it declares none.
    fn row(declaration: &str, documentation: &str) -> Option<String> {
        let (name, rest) = declaration.strip_suffix(';')?.split_once(": ")?;
        let named = name.starts_with(|character: char| character.is_ascii_lowercase() || character == '_') && name.chars().all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_');
        if !named {
            return None;
        }
        let declared = rest.split(" where ").next().unwrap_or(rest);
        let (kind, default) = match declared.split_once(" = ") {
            Some((kind, default)) => (kind, format!("<code>{}</code>", Self::escape(default))),
            None => (declared, "—".to_string()),
        };
        Some(format!("<tr><td><code>{name}</code></td><td><code>{}</code></td><td>{default}</td><td>{}</td></tr>", Self::escape(kind), Self::code_spans(&Self::escape(documentation))))
    }

    /// `text` with `&`, `<` and `>` written as the Book's entities.
    fn escape(text: &str) -> String {
        text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }

    /// `text` with each pair of backticks made a `<code>` element.
    fn code_spans(text: &str) -> String {
        let mut spans = String::new();
        for (index, part) in text.split('`').enumerate() {
            if index > 0 {
                spans.push_str(if index % 2 == 1 { "<code>" } else { "</code>" });
            }
            spans.push_str(part);
        }
        spans
    }
}

#[test]
fn every_generated_table_equals_the_texts_of_the_library() {
    // spice-reference~dab43938 "A script reads the library's source files and makes one row from each param's declaration and..."
    // every table `data-generated` of the Book, and the table `data-params="Bsim3"`: row for row the params of its module
    let html = ReferenceChapter::book();
    let mut tables = ReferenceChapter::tables(&html, "data-generated");
    for (module, rows) in ReferenceChapter::tables(&html, "data-params") {
        tables.push((format!("std::spice::bsim::{module}"), rows));
    }
    assert!(tables.len() >= ReferenceChapter::FEWEST_TABLES, "the chapter prints its tables: {}", tables.len());
    for (path, printed) in &tables {
        let made = LibraryModule::rows(path);
        assert!(!made.is_empty(), "`{path}` declares params");
        for (index, (book, library)) in printed.iter().zip(&made).enumerate() {
            assert_eq!(book, library, "row {} of the table of `{path}`", index + 1);
        }
        assert_eq!(printed.len(), made.len(), "one row per param of `{path}`");
    }
}

#[test]
fn every_table_of_differences_holds_rows_of_its_release() {
    // (no flagged sentence of the chapter is held here)
    // a table `data-differences` of an earlier release prints some of the release's own rows, each as the library makes it
    let html = ReferenceChapter::book();
    let tables = ReferenceChapter::tables(&html, "data-differences");
    assert_eq!(tables.len(), 6, "the three earlier releases of BSIM3 and of BSIM4");
    for (path, printed) in &tables {
        let made = LibraryModule::rows(path);
        assert!(!printed.is_empty(), "`{path}` differs from the current release");
        for row in printed {
            assert!(made.contains(row), "a row of the differences of `{path}` is no row of the module: {row}");
        }
    }
}

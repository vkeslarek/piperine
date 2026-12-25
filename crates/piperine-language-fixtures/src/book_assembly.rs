//! The Book's source as one text: the sections of `docs/book/order.txt`, in its order, each read from
//! `docs/book/chapters/<id>.html` when that file exists and else from `docs/book/content.html` (`build.py`
//! assembles the pages the same way). Plain string functions and no dependency of their own: every Rust target
//! that reads the Book reads it here, so there is one rule for what the Book is.

use std::path::Path;

/// The assembly of the Book of one repository.
pub struct BookAssembly;

impl BookAssembly {
    /// The ids `order.txt` lists, in its order: chapters, joined sections (`+id`) and appendices; parts are no ids.
    pub fn order(order: &str) -> Vec<String> {
        order
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("part "))
            .filter_map(|line| line.strip_prefix("appendix ").unwrap_or(line).split_whitespace().next())
            .map(|id| id.trim_start_matches('+').to_string())
            .collect()
    }

    /// The `<section id="..">` elements of `html` that are chapters, each with its id, in order.
    pub fn sections(html: &str) -> Vec<(&str, &str)> {
        const OPEN: &str = "<section id=\"";
        const CLOSE: &str = "</section>";
        let mut found = Vec::new();
        let mut rest = html;
        while let Some(at) = rest.find(OPEN) {
            let section = &rest[at..];
            let Some((id, tail)) = section[OPEN.len()..].split_once('"') else { break };
            let end = section.find(CLOSE).map_or(section.len(), |end| end + CLOSE.len());
            if tail.starts_with(" class=\"chapter\"") {
                found.push((id, &section[..end]));
            }
            rest = &section[end..];
        }
        found
    }

    /// The Book of the repository at `repository`. Panics naming what cannot be read, a chapter file that does
    /// not hold its section, and a section the order does not list.
    pub fn read(repository: &Path) -> String {
        let book = repository.join("docs/book");
        let load = |path: std::path::PathBuf| std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: the Book is unreadable: {error}", path.display()));
        let order = Self::order(&load(book.join("order.txt")));
        let content = load(book.join("content.html"));
        let base = Self::sections(&content);
        if let Some((id, _)) = base.iter().find(|(id, _)| !order.iter().any(|listed| listed == id)) {
            panic!("docs/book/order.txt does not list the chapter `{id}`");
        }
        let mut assembled = String::new();
        for id in &order {
            let path = book.join("chapters").join(format!("{id}.html"));
            if path.is_file() {
                let file = load(path);
                let section = Self::sections(&file).into_iter().find(|(found, _)| found == id).unwrap_or_else(|| panic!("docs/book/chapters/{id}.html has no section `{id}`")).1.to_string();
                assembled.push_str(&section);
                assembled.push_str("\n\n");
            } else if let Some((_, section)) = base.iter().find(|(found, _)| found == id) {
                assembled.push_str(section);
                assembled.push_str("\n\n");
            }
        }
        assembled
    }
}

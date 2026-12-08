//! `RustListing` and `HeldText`: what a `rust` block of the Book is compared with. A block marked
//! `data-listing="<file>#<id>"` prints a region of a file under `tests/book/listings/`, the lines between
//! `// listing <id>` and `// end listing`; the file is a module of the `book` target, so the code the Book prints is
//! code that compiled. A block whose file starts with `crates/` prints a region of a crate's own source instead, relative
//! to the repository root: the code of the device ABI, compiled by definition. A block marked `data-held="<path>"` prints lines of a file another test pins (a golden
//! expansion), and `HeldText` finds them there.

use std::path::Path;

/// A region of a source file under `tests/book/listings/`, or of a crate's source: the text a `rust` block of the
/// Book prints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RustListing {
    /// The file, relative to `tests/book/listings/`, or, when it starts with `crates/`, to the repository root.
    file: String,
    /// The name of the region in the file.
    id: String,
    /// The lines of the region, their common indentation removed.
    text: String,
}

impl RustListing {
    /// What opens a region, before its name.
    const OPEN: &'static str = "// listing ";
    /// What closes a region.
    const CLOSE: &'static str = "// end listing";
    /// The directory of the listing files, relative to the repository root.
    pub const DIRECTORY: &'static str = "tests/book/listings";
    /// What a file name starts with when the file is a crate's own source.
    pub const CRATES: &'static str = "crates/";

    /// The file and the region a block's `data-listing` names, written `<file>#<id>`.
    pub fn parse_name(name: &str) -> Option<(&str, &str)> {
        name.split_once('#').filter(|(file, id)| file.ends_with(".rs") && !id.is_empty() && !id.contains(char::is_whitespace))
    }

    /// The region `id` of `source`: the lines after the line `// listing <id>` up to the next `// end listing`,
    /// without their common indentation. An error names what is missing.
    pub fn region(source: &str, id: &str) -> Result<String, String> {
        let opening = format!("{}{id}", Self::OPEN);
        let mut lines = source.lines().skip_while(|line| line.trim() != opening);
        if lines.next().is_none() {
            return Err(format!("no line `{opening}`"));
        }
        let mut region = Vec::new();
        for line in lines {
            if line.trim() == Self::CLOSE {
                return Ok(HeldText::without_shared_margin(&region).join("\n"));
            }
            if line.trim().starts_with(Self::OPEN) {
                return Err(format!("the region `{id}` holds another `{}`: a region closes before the next opens", line.trim()));
            }
            region.push(line);
        }
        Err(format!("the region `{id}` has no `{}`", Self::CLOSE))
    }

    /// The listing `name` (`<file>#<id>`) of the repository at `root`.
    pub fn read(root: &Path, name: &str) -> Result<RustListing, String> {
        let (file, id) = Self::parse_name(name).ok_or_else(|| format!("`{name}` is not `<file>.rs#<region>`"))?;
        let path = if file.starts_with(Self::CRATES) { root.join(file) } else { root.join(Self::DIRECTORY).join(file) };
        let source = std::fs::read_to_string(&path).map_err(|error| format!("{} is unreadable: {error}", path.display()))?;
        let text = Self::region(&source, id).map_err(|message| format!("{}: {message}", path.display()))?;
        Ok(RustListing { file: file.to_string(), id: id.to_string(), text })
    }

    /// The text of the region.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the file is a crate's own source, not a module of the `book` target.
    pub fn is_crate_source(&self) -> bool {
        self.file.starts_with(Self::CRATES)
    }

    /// What a test that holds a crate's region names: the crate and the directory of the file as a path
    /// (`crates/piperine-abi/src/raw/pins.rs` is `piperine_abi::raw::`), or the file's own module when it sits in `src`.
    pub fn crate_path(&self) -> String {
        let inside = self.file.trim_start_matches(Self::CRATES);
        let (crate_name, rest) = inside.split_once("/src/").unwrap_or((inside, ""));
        let module = rest.trim_end_matches(".rs");
        let directory = module.rsplit_once('/').map_or(module, |(directory, _)| directory);
        format!("{}::{}::", crate_name.replace('-', "_"), directory.replace('/', "::"))
    }

    /// The module the file is in the `book` target: its path under the listings directory, `/` read as `::`.
    pub fn module(&self) -> String {
        self.file.trim_end_matches(".rs").replace('/', "::")
    }

    /// The name of the listing, `<file>#<id>`.
    pub fn name(&self) -> String {
        format!("{}#{}", self.file, self.id)
    }
}

/// A text the Book prints from a file that another test pins.
pub struct HeldText;

impl HeldText {
    /// `lines` without the indentation every line that is not blank shares.
    pub fn without_shared_margin(lines: &[&str]) -> Vec<String> {
        let indentation = lines.iter().filter(|line| !line.trim().is_empty()).map(|line| line.len() - line.trim_start().len()).min().unwrap_or(0);
        lines.iter().map(|line| if line.trim().is_empty() { String::new() } else { line[indentation..].trim_end().to_string() }).collect()
    }

    /// The 1-based line of `file` at which `printed` starts: its lines are consecutive lines of `file`, the common
    /// indentation of each side aside. `None` when `file` holds no such run.
    pub fn line_in(file: &str, printed: &str) -> Option<usize> {
        let wanted = Self::without_shared_margin(&printed.lines().collect::<Vec<_>>());
        let lines: Vec<&str> = file.lines().collect();
        if wanted.is_empty() || wanted.len() > lines.len() {
            return None;
        }
        (0..=lines.len() - wanted.len()).find(|start| Self::without_shared_margin(&lines[*start..*start + wanted.len()]) == wanted).map(|start| start + 1)
    }

    /// The 1-based line at which the block's text starts in the file at `path` of the repository at `root`.
    pub fn read_line_in(root: &Path, path: &str, printed: &str) -> Result<usize, String> {
        let file = std::fs::read_to_string(root.join(path)).map_err(|error| format!("{path} is unreadable: {error}"))?;
        Self::line_in(&file, printed).ok_or_else(|| format!("{path} holds no run of lines equal to the printed text"))
    }
}

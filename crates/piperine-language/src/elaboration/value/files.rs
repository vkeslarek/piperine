//! `IncludedFiles`: the files `include_str!` reads, each read once at elaboration (§20 rules 2 to
//! 4). A path is resolved against the directory of the source file that holds the
//! `include_str!` (an absolute path as it is), the file is read the first time its resolved path
//! is named and its text, or the reason it has none, is remembered: a later reading of the same
//! path never touches the disk, so a file that changes afterwards changes nothing until the host
//! elaborates again (§20 rule 3).

use super::ValueLowering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::evaluation::Evaluator;
use crate::pom::{ConstData, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};

/// Why a file has no text: `E0612` or `E0613` at elaboration (§20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileFault {
    /// The file cannot be read (`E0612`); `path` is the resolved path.
    Unreadable {
        /// The resolved path.
        path: PathBuf,
        /// The operating system's reason, as its error spells it.
        reason: String,
    },
    /// A relative path in a source that has no directory to resolve it against (`E0612`, D14).
    NoDirectory {
        /// The path as the source wrote it.
        path: PathBuf,
    },
    /// The file is not valid UTF-8 (`E0613`); `offset` is the byte offset of the first invalid
    /// sequence.
    NotUtf8 {
        /// The resolved path.
        path: PathBuf,
        /// The byte offset of the first invalid sequence.
        offset: usize,
    },
}

impl FileFault {
    /// The code of the diagnostic this fault is (§20 errors table).
    pub fn code(&self) -> &'static str {
        match self {
            FileFault::Unreadable { .. } | FileFault::NoDirectory { .. } => "E0612",
            FileFault::NotUtf8 { .. } => "E0613",
        }
    }

    /// The message of the diagnostic: it names the resolved path (and the offset for `E0613`).
    pub fn message(&self) -> String {
        match self {
            FileFault::Unreadable { path, reason } => format!("the file `{}` cannot be read: {reason}", path.display()),
            FileFault::NoDirectory { path } => format!("the file `{}` cannot be found: the source that names it has no directory to resolve it against", path.display()),
            FileFault::NotUtf8 { path, offset } => format!("the file `{}` is not valid UTF-8: the first invalid sequence is at byte {offset}", path.display()),
        }
    }
}

/// The text of every file read so far, by resolved path.
#[derive(Debug, Default)]
pub struct IncludedFiles {
    /// Each resolved path with its text, or the fault that kept it from having one.
    texts: BTreeMap<PathBuf, Result<Arc<str>, FileFault>>,
    /// How many files were opened.
    reads: usize,
}

impl IncludedFiles {
    /// No file read yet.
    pub fn new() -> Self {
        IncludedFiles::default()
    }

    /// How many files were opened: one per distinct resolved path, however often it was named.
    pub fn reads(&self) -> usize {
        self.reads
    }

    /// The text of the file `literal` names from the source at `source` (`None` for a source with
    /// no path): read the first time, remembered after.
    pub fn text(&mut self, source: Option<&Path>, literal: &str) -> Result<Arc<str>, FileFault> {
        let resolved = Self::resolve(source, literal)?;
        if let Some(known) = self.texts.get(&resolved) {
            return known.clone();
        }
        self.reads += 1;
        let read = Self::read(&resolved);
        self.texts.insert(resolved, read.clone());
        read
    }

    /// `literal` against the directory of `source`; an absolute path is taken as it is (§20
    /// Resolution). A source whose path has no directory, an in-memory one, resolves nothing
    /// (D14): the process's working directory is never consulted.
    fn resolve(source: Option<&Path>, literal: &str) -> Result<PathBuf, FileFault> {
        IncludedFiles::resolved(source, literal).ok_or_else(|| FileFault::NoDirectory { path: PathBuf::from(literal) })
    }

    /// `literal` against the directory of `source`, an absolute path as it is; `None` for a relative path in a source with no
    /// directory. The one rule of a path a source names: `include_str!`'s file (§20) and `#[link]`'s library (§8.5.9).
    pub(in crate::elaboration) fn resolved(source: Option<&Path>, literal: &str) -> Option<PathBuf> {
        let path = Path::new(literal);
        if path.is_absolute() {
            return Some(path.to_path_buf());
        }
        source.and_then(Path::parent).filter(|directory| !directory.as_os_str().is_empty()).map(|directory| directory.join(path))
    }

    /// The text of the file at `path`, or why it has none.
    fn read(path: &Path) -> Result<Arc<str>, FileFault> {
        let bytes = std::fs::read(path).map_err(|error| FileFault::Unreadable { path: path.to_path_buf(), reason: error.to_string() })?;
        match String::from_utf8(bytes) {
            Ok(text) => Ok(Arc::from(text)),
            Err(error) => Err(FileFault::NotUtf8 { path: path.to_path_buf(), offset: error.utf8_error().valid_up_to() }),
        }
    }
}

impl ValueLowering<'_, '_, '_> {
    /// Read the file of every reached `const` whose initializer is `include_str!` (§20 rule 3: the
    /// text is part of the elaborated design, read now and never again). A file with no text is
    /// `E0612` or `E0613` at the `include_str!` (`const_fault`).
    pub(in crate::elaboration) fn read_included_files(&mut self) {
        let consts: Vec<DeclarationId> = self.state.types.reached().iter().copied().filter(|decl| self.is_text_const(*decl)).collect();
        for decl in consts {
            if let Err(fault) = Evaluator::over(&mut self.elaboration.state.constants).constant_text(decl) {
                self.const_fault(&fault, "an `include_str!`");
            }
        }
    }

    /// Whether `expr` reads a `const` whose `include_str!` file has no text: its fault is already
    /// reported (`read_included_files`), so the reader adds none.
    pub(in crate::elaboration) fn names_unreadable_file(&mut self, expr: BodyExpressionId) -> bool {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return false };
        match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
            Some(PomResolution::Declaration(decl)) if self.is_text_const(decl) => Evaluator::over(&mut self.elaboration.state.constants).constant_text(decl).is_err(),
            _ => false,
        }
    }

    /// Whether `decl` is a `const` item whose initializer is an `include_str!`.
    fn is_text_const(&self, decl: DeclarationId) -> bool {
        match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Const(ConstData { value: Some(value), .. }) => self.state.design.included_path(*value).is_some(),
            _ => false,
        }
    }
}

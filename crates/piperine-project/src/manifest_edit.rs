//! `ManifestEdit`: a change of `[dependencies]` in `Piperine.toml` that keeps every byte it does not touch. Nothing
//! else names `toml_edit`.

use std::path::{Path, PathBuf};

use piperine_language::msl::{Diagnostic, Span};
use toml_edit::DocumentMut;

use crate::error::PackageError;
use crate::manifest::{MANIFEST, ManifestSource};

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
    /// The document an edit changes.
    document: DocumentMut,
}

impl ManifestEdit {
    /// The manifest of the package at `directory`; `E0170` when there is none or it is not TOML.
    pub fn open(directory: &Path) -> Result<ManifestEdit, ManifestEditError> {
        Err(ManifestEdit::unbuilt(&directory.join(MANIFEST), "", "opening a manifest to edit it is not built yet (cli-packages T9)"))
    }

    /// The names of `[dependencies]`, in the order written.
    pub fn dependencies(&self) -> Vec<String> {
        // not built yet (cli-packages T9): no value of this type exists until `open` makes one
        Vec::new()
    }

    /// Adds `name = { path = ".." }` or `name = { git = "..", branch|tag|rev = ".." }` as the last entry of
    /// `[dependencies]`, making the table after the last table of the file when there is none.
    pub fn add(&mut self, _name: &str, _source: &ManifestSource) -> Result<(), ManifestEditError> {
        Err(ManifestEdit::unbuilt(&self.file, &self.original, "adding a dependency to a manifest is not built yet (cli-packages T9)"))
    }

    /// Removes the entry `name` with the comment lines directly above it; the table's header stays (A16).
    pub fn remove(&mut self, _name: &str) -> Result<(), ManifestEditError> {
        Err(ManifestEdit::unbuilt(&self.file, &self.original, "removing a dependency from a manifest is not built yet (cli-packages T10)"))
    }

    /// The document as text.
    pub fn text(&self) -> String {
        self.document.to_string()
    }

    /// Writes the document over the manifest.
    pub fn write(&self) -> Result<(), ManifestEditError> {
        Err(ManifestEdit::unbuilt(&self.file, &self.original, "writing an edited manifest is not built yet (cli-packages T9)"))
    }

    /// Writes back the bytes `open` read.
    pub fn restore(&self) -> Result<(), ManifestEditError> {
        Err(ManifestEdit::unbuilt(&self.file, &self.original, "restoring a manifest is not built yet (cli-packages T9)"))
    }

    /// The refusal of an operation that is not built.
    fn unbuilt(file: &Path, text: &str, message: &str) -> ManifestEditError {
        let diagnostic = Diagnostic::new("P0001", message.to_string(), Span::new(0, 0), "not built yet");
        ManifestEditError::Package(vec![PackageError { file: file.to_path_buf(), text: text.to_string(), diagnostic }])
    }
}

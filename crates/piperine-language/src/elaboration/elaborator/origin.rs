//! Spans to `file:line:col`: the origin of every IR item (the msl-ir origin rule).

use std::cell::OnceCell;
use std::sync::Arc;

use piperine_ir::IrOrigin;

use super::line_table::LineTable;
use crate::msl::Span;
use crate::pom::{DeclarationId, Design, FileId};

/// Turns the byte offsets of the design's spans into the text origins the IR holds.
pub(in crate::elaboration) struct Locator<'d> {
    design: &'d Design,
    /// The line table of each file of the design, by `FileId`, built the first time a span of the file is located.
    lines: Vec<OnceCell<LineTable>>,
    /// The name of each file of the design, by `FileId`, made once: every origin of a file shares it.
    names: Vec<OnceCell<Arc<str>>>,
}

impl<'d> Locator<'d> {
    /// A locator that resolves spans against the source files of `design`.
    pub(in crate::elaboration) fn new(design: &'d Design) -> Self {
        let files = design.files().len();
        Locator { design, lines: (0..files).map(|_| OnceCell::new()).collect(), names: (0..files).map(|_| OnceCell::new()).collect() }
    }

    /// The start of `span` in `file`: 1-based line and column, the column counted in characters.
    pub(in crate::elaboration) fn origin(&self, file: FileId, span: Span) -> IrOrigin {
        let data = self.design.file_data(file);
        let (line, column) = match self.lines.get(file.index()) {
            Some(cell) => cell.get_or_init(|| LineTable::new(&data.text)).position(&data.text, span.start),
            None => LineTable::new(&data.text).position(&data.text, span.start),
        };
        let name = match self.names.get(file.index()) {
            Some(cell) => Arc::clone(cell.get_or_init(|| Arc::from(data.name.as_str()))),
            None => Arc::from(data.name.as_str()),
        };
        IrOrigin { file: name, line, column }
    }

    /// The origin of a declaration: the start of its span.
    pub(in crate::elaboration) fn declaration(&self, decl: DeclarationId) -> IrOrigin {
        let data = self.design.declaration_data(decl);
        self.origin(data.file, data.span)
    }
}

//! Stage 0 during lowering: `mod b;` finds, reads and lowers its file as the
//! children of the namespace `b`, or reports `E0161` and leaves it empty. In
//! `std`, a `mod` item no file read names is not read and stays empty (§3.6.2).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::Lowerer;
use crate::msl::{Diagnostic, Span, parser};
use crate::pom::declaration::{DeclarationKind, NamespaceData, NamespaceOrigin};
use crate::pom::design::SourceFileData;
use crate::pom::ids::DeclarationId;
use crate::pom::source::ModLayout;

impl Lowerer<'_> {
    /// Resolve `mod name;` (the namespace `id`, whose item spans `span`).
    pub(crate) fn load_mod(&mut self, id: DeclarationId, span: Span, name: &str) {
        let candidates = ModLayout::new(&self.path, self.is_root, &self.inline).candidates(name);
        if self.reach.holds_back(&candidates, self.provider) {
            return;
        }
        let found: Vec<(PathBuf, Vec<u8>)> =
            candidates.iter().filter_map(|c| self.provider.read(c).map(|bytes| (c.clone(), bytes))).collect();
        let beside = self.path.parent().map(Path::to_path_buf).unwrap_or_default();
        let written = |path: &Path| path.strip_prefix(&beside).unwrap_or(path).display().to_string();
        let [first, second] = &candidates;
        let message = match found.as_slice() {
            [] => format!("cannot find module `{name}`: neither `{}` nor `{}` exists", written(first), written(second)),
            [_, _] => format!("module `{name}` is ambiguous: both `{}` and `{}` exist", written(first), written(second)),
            [(path, _)] if self.chain.contains(&self.provider.canonical(path)) => {
                format!("the modules form a cycle: `{}` is already being loaded", written(path))
            }
            [(path, bytes)] => {
                let (path, bytes) = (path.clone(), bytes.clone());
                self.load_file(id, path, &bytes);
                return;
            }
            _ => unreachable!("two candidates at most"),
        };
        let diagnostic = Diagnostic::new("E0161", message, span, "module file not loaded");
        self.design.push_diagnostic(self.file, diagnostic);
    }

    /// Parse `bytes` as the file of namespace `id` (or take it as `std` parsed it when it read it) and lower its items.
    fn load_file(&mut self, id: DeclarationId, path: PathBuf, bytes: &[u8]) {
        let provider = self.provider;
        let parsed = self.reach.take_parsed(&path, provider).unwrap_or_else(|| Arc::new(parser::SourceParser::parse_bytes(bytes)));
        let tree = &parsed.file;
        let text = String::from_utf8_lossy(bytes).into_owned();
        self.reach.note_project_file(tree, &text);
        let data = SourceFileData {
            name: path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned()),
            path: Some(path.clone()),
            crate_id: self.design.file_data(self.file).crate_id,
            text,
            root: id,
        };
        let file = self.design.push_file(data);
        for diagnostic in &parsed.diagnostics {
            self.design.push_syntax_diagnostic(file, diagnostic.clone());
        }
        let decl = self.design.declaration_mut(id);
        decl.kind = DeclarationKind::Namespace(NamespaceData { origin: NamespaceOrigin::External { file: Some(file) } });
        decl.meta.docs.extend(tree.inner_docs.iter().map(|d| Lowerer::doc(d, true, file)));

        let canonical = self.provider.canonical(&path);
        let saved_file = std::mem::replace(&mut self.file, file);
        let saved_path = std::mem::replace(&mut self.path, path);
        let saved_root = std::mem::replace(&mut self.is_root, false);
        let saved_inline = std::mem::take(&mut self.inline);
        self.chain.push(canonical);
        self.within(id, |lw| {
            for item in &tree.items {
                lw.item(item);
            }
        });
        self.chain.pop();
        self.inline = saved_inline;
        self.is_root = saved_root;
        self.path = saved_path;
        self.file = saved_file;
    }
}

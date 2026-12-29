//! `LinkFailure`: how a failure of the transpiler reaches the host. The library of an extern module that cannot be opened
//! (`E0372`) or does not match the module (`E0373`) is a coded diagnostic at the extern module's declaration, as the language's
//! own diagnostics are (Part III §8.5 errors); a body that a run with gradients cannot differentiate is `P0010` (§23.3); every
//! other failure of the transpiler is the backend's.

use piperine_ir::IrOrigin;
use piperine_language::msl::Diagnostic;
use piperine_language::pom::{Declaration, DeclarationKind, Design, DesignDiagnostic};
use piperine_transpile::TranspileError;

use crate::failure::Failure;
use crate::project::Project;
use crate::request::RunSpec;

/// The sources a transpile failure points into: the project and the run whose design was compiled.
pub(crate) struct LinkFailure<'a> {
    /// The project the design was loaded from.
    pub(crate) project: &'a Project,
    /// The run whose design was compiled.
    pub(crate) spec: &'a RunSpec,
}

/// What an extern module's library failure says, without its position.
struct ExternalOpenFault {
    /// `E0372` or `E0373`.
    code: &'static str,
    /// The message: the module, the library and the cause.
    message: String,
    /// The whole failure as the transpiler writes it, position included: the message when no source can be shown.
    written: String,
}

impl LinkFailure<'_> {
    /// The stage a library failure is reported under.
    const STAGE: &'static str = "link";

    /// The label under the extern module.
    const LABEL: &'static str = "the library of this module";

    /// `error` as the host reads it.
    pub(crate) fn of(&self, error: TranspileError) -> Failure {
        let written = error.to_string();
        match error {
            TranspileError::External { code, module, origin, path, cause } => {
                let message = format!("the extern module `{module}` links {}: {cause}", path.display());
                self.located(ExternalOpenFault { code, message, written }, &origin)
            }
            TranspileError::WithoutGradient { .. } => Failure::Host { code: "P0010", message: written },
            other => Failure::Backend(other.to_string()),
        }
    }

    /// `fault` as a diagnostic at the extern module that starts at `origin`, in the design loaded again: the compiled design
    /// keeps no source. When the module cannot be found there (the sources changed under the run), the failure keeps its
    /// code and the transpiler's text, which names the position.
    fn located(&self, fault: ExternalOpenFault, origin: &IrOrigin) -> Failure {
        let Ok(design) = self.project.design(self.spec) else { return Failure::Host { code: fault.code, message: fault.written } };
        let Some(found) = LinkFailure::module_at(&design, origin).map(|module| {
            let data = module.data();
            DesignDiagnostic { file: data.file, diagnostic: Diagnostic::new(fault.code, fault.message.clone(), data.span, LinkFailure::LABEL) }
        }) else {
            return Failure::Host { code: fault.code, message: fault.written };
        };
        Failure::Diagnostics { stage: LinkFailure::STAGE, design: Box::new(design), found: vec![found] }
    }

    /// The module of `design` whose declaration starts at `origin`: the file of that name, the line and the column (1-based,
    /// the column in characters).
    fn module_at<'d>(design: &'d Design, origin: &IrOrigin) -> Option<Declaration<'d>> {
        let file = design.files().into_iter().find(|file| *file.name() == *origin.file)?;
        let mut lines = file.text().split_inclusive('\n');
        let line_start: usize = lines.by_ref().take(origin.line.checked_sub(1)? as usize).map(str::len).sum();
        let line = lines.next()?;
        let column = line.char_indices().nth(origin.column.checked_sub(1)? as usize).map(|(at, _)| at)?;
        let start = line_start + column;
        design.declarations().into_iter().find(|declaration| {
            let data = declaration.data();
            data.file == file.id() && data.span.start == start && matches!(data.kind, DeclarationKind::Module(_))
        })
    }
}

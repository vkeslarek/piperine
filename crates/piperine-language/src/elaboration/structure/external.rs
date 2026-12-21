//! The body of an `extern "cosim"` module (Part III §8.5.7 to §8.5.11): lowered as any module body is, its ports (a bundle
//! port flattened into its leaves in field order, §7 rule 14) and its listed params with their defaults, and no behavior
//! (§8.5.7 lets it have none), then marked with the `ExternalBody` its `#[link]` names. The POM is read, never written.

use piperine_ir::{BodyId, ExternalAbi, ExternalBody};

use super::StructureLowering;
use crate::elaboration::value::link::LinkTarget;
use crate::msl::ast::Literal;
use crate::pom::{DeclarationId, DeclarationKind};

impl StructureLowering<'_, '_, '_> {
    /// Marks `body`, the body of `module`, as the foreign device of an `extern "cosim"` module: its interface, its resolved
    /// library and its model. A module that is no `"cosim"` module is left as it is; one whose link does not resolve is
    /// `E0372` already (`resolve_links`), so its body stays unmarked in a run that fails.
    pub(in crate::elaboration) fn mark_external(&mut self, module: DeclarationId, body: BodyId) {
        let design = self.state.design;
        let cosim = matches!(&design.declaration_data(module).kind, DeclarationKind::Module(m) if m.abi.as_ref().is_some_and(Literal::is_cosim_abi));
        if !cosim {
            return;
        }
        let Ok(target) = LinkTarget::of(design, module) else { return };
        let external = ExternalBody { abi: ExternalAbi::Cosim, library: target.library().to_path_buf(), model: target.model().map(str::to_string), origin: self.state.locator.declaration(module) };
        let built = self.elaboration.state.builder.external(body, external);
        self.built(built);
    }
}

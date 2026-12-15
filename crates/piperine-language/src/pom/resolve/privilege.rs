//! What only the crate `std` may write (§3 rule 10): `extern "intrinsic"` on a function, a module or a struct, and the
//! `#[stage(S)]` that goes with it. Written elsewhere it is `E0125`, once per item.

use super::super::Design;
use super::super::declaration::DeclarationKind;
use super::super::ids::{DeclarationId, FileId};
use crate::msl::Diagnostic;

/// The privilege of the crate `std`, read over one design.
pub(super) struct StdPrivilege<'design> {
    /// The design whose declarations are judged.
    design: &'design Design,
}

impl<'design> StdPrivilege<'design> {
    /// The privilege check over `design`.
    pub(super) fn new(design: &'design Design) -> Self {
        StdPrivilege { design }
    }

    /// Whether the declaration `declaration` is written in the crate `std`.
    pub(super) fn in_std(&self, declaration: DeclarationId) -> bool {
        self.design.is_declared_in_std(declaration)
    }

    /// Whether `declaration` is an `extern "intrinsic"` function without a body, module or struct written outside `std`.
    pub(super) fn is_written_outside_std(&self, declaration: DeclarationId) -> bool {
        let intrinsic = match &self.design.declaration_data(declaration).kind {
            // a function that also has a body is the body rule's `E0125`, reported once there
            DeclarationKind::Fn(function) => function.is_intrinsic() && function.body.is_none(),
            DeclarationKind::Module(module) => module.is_intrinsic(),
            DeclarationKind::Struct(structure) => structure.is_intrinsic(),
            _ => false,
        };
        intrinsic && !self.in_std(declaration)
    }

    /// The `E0125` of an `extern "intrinsic"` item written outside the crate `std`, naming the `#[stage]` of the item or
    /// of its parameters when it has one.
    pub(super) fn report(&self, declaration: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let data = self.design.declaration_data(declaration);
        let Some(name) = &data.name else { return };
        let message = "`extern \"intrinsic\"` is accepted only in the standard library".to_string();
        let mut help = match &data.kind {
            DeclarationKind::Fn(_) => "only the standard library declares intrinsic functions; write a body or use `extern \"C\"`".to_string(),
            _ => "only the standard library declares intrinsic items".to_string(),
        };
        if self.is_staged(declaration) {
            help.push_str("; `#[stage]` is the standard library's likewise");
        }
        out.push((data.file, Diagnostic::new("E0125", message, name.span, "here").with_help(help)));
    }

    /// Whether the item or one of its parameters is written with `#[stage(S)]`.
    fn is_staged(&self, declaration: DeclarationId) -> bool {
        let data = self.design.declaration_data(declaration);
        self.design.declared_stage(declaration).is_some() || data.children.iter().any(|child| self.design.declared_stage(*child).is_some())
    }
}

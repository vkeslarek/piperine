//! What only the crate `std` may write (§3 rule 10): `extern "intrinsic"` on any item, and the `#[stage(S)]` that goes
//! with it. Written elsewhere it is `E0125`, once per item.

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

    /// Whether `declaration` is written `extern "intrinsic"` outside `std`, whatever its kind, or is a trait written with
    /// `#[stage(S)]` outside `std` (§3 rule 10, A.1). A function that
    /// also has a body is left to the body rule's `E0125`, so the item is reported once.
    pub(super) fn is_written_outside_std(&self, declaration: DeclarationId) -> bool {
        let kind = &self.design.declaration_data(declaration).kind;
        let bodied_function = matches!(kind, DeclarationKind::Fn(function) if function.body.is_some());
        let staged_trait = matches!(kind, DeclarationKind::Trait(_)) && self.design.written_stage(declaration).is_some();
        (kind.is_intrinsic() || staged_trait) && !bodied_function && !self.in_std(declaration)
    }

    /// The `E0125` of an `extern "intrinsic"` item written outside the crate `std`, naming the `#[stage]` of the item or
    /// of its parameters when it has one.
    pub(super) fn report(&self, declaration: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let data = self.design.declaration_data(declaration);
        let Some(name) = &data.name else { return };
        let message = match data.kind.is_intrinsic() {
            true => "`extern \"intrinsic\"` is accepted only in the standard library".to_string(),
            false => "`#[stage]` on a trait is accepted only in the standard library".to_string(),
        };
        let mut help = match &data.kind {
            kind if !kind.is_intrinsic() => "the stage of a trait is the standard library's to declare".to_string(),
            DeclarationKind::Fn(_) => "only the standard library declares intrinsic functions; write a body or use `extern \"C\"`".to_string(),
            _ => "only the standard library declares intrinsic items".to_string(),
        };
        if data.kind.is_intrinsic() && self.is_staged(declaration) {
            help.push_str("; `#[stage]` is the standard library's likewise");
        }
        out.push((data.file, Diagnostic::new("E0125", message, name.span, "here").with_help(help)));
    }

    /// Whether the item or one of its parameters is written with `#[stage(S)]`.
    fn is_staged(&self, declaration: DeclarationId) -> bool {
        let data = self.design.declaration_data(declaration);
        self.design.written_stage(declaration).is_some() || data.children.iter().any(|child| self.design.written_stage(*child).is_some())
    }
}

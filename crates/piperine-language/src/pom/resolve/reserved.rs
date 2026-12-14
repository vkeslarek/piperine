//! The one name the language reserves in the name space of values: `gnd`, the reference node (§6 rule 1, `E0457`).
//! No item of any kind and no binding of a value takes it. A field and an enum variant are read after `.` or `::`,
//! never as a value name, so they keep it.

use std::collections::BTreeSet;

use super::super::declaration::DeclarationKind;
use super::super::ids::FileId;
use super::super::Design;
use crate::msl::Diagnostic;

/// The check of the reserved value name `gnd` over a lowered design.
pub(super) struct ReservedName;

impl ReservedName {
    /// The reserved spelling.
    const TEXT: &'static str = "gnd";

    /// `E0457` for each declaration that takes the reserved name as the name of a value or of an item, in the order of the
    /// declarations.
    pub fn diagnostics(design: &Design) -> Vec<(FileId, Diagnostic)> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for index in 0..design.declaration_count() {
            let data = design.declaration_data(super::super::ids::DeclarationId(index as u32));
            let Some(name) = data.name.as_ref().filter(|name| name.text == Self::TEXT) else { continue };
            if !Self::takes_value_name(&data.kind) || !seen.insert((data.file, name.span.start)) {
                continue;
            }
            let message = "`gnd` is a core primitive and cannot be redefined (§14 rule 1)";
            out.push((data.file, Diagnostic::new("E0457", message, name.span, "reserved name")));
        }
        out
    }

    /// Whether a declaration of this kind is an item or a binding of a value; a field, a variant, a generic parameter, an
    /// import, an implementation and a behavior are not.
    fn takes_value_name(kind: &DeclarationKind) -> bool {
        matches!(
            kind,
            DeclarationKind::Namespace(_)
                | DeclarationKind::Const(_)
                | DeclarationKind::Fn(_)
                | DeclarationKind::FnParam(_)
                | DeclarationKind::Struct(_)
                | DeclarationKind::Enum(_)
                | DeclarationKind::Trait(_)
                | DeclarationKind::Nature(_)
                | DeclarationKind::Module(_)
                | DeclarationKind::Port(_)
                | DeclarationKind::Param(_)
                | DeclarationKind::Signal(_)
                | DeclarationKind::Let(_)
                | DeclarationKind::Binding(_)
                | DeclarationKind::Definition(_)
                | DeclarationKind::Alias(_)
        )
    }
}

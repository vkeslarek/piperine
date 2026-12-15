//! The one name the language reserves in the name space of values: `gnd`, the reference node (§6 rule 1, `E0457`).
//! No declaration brings it into the name space of values: no item of any kind, no binding of a value, no import whose
//! local name it is and no const generic parameter. A bare `gnd` is therefore always the reference node, and the lookup
//! reads it before imports, globs and dependencies. A field and an enum variant are read after `.` or `::`, never as a
//! value name, so they keep it.

use std::collections::BTreeSet;

use super::super::declaration::{DeclarationData, DeclarationKind, GenericParamData, Import, Name};
use super::super::ids::FileId;
use super::super::Design;
use super::super::resolution::PomResolution;
use crate::msl::{Diagnostic, Span};

/// The check of the reserved value name `gnd` over a lowered design.
pub(super) struct ReservedName;

impl ReservedName {
    /// `E0457` for each declaration that takes the reserved name as the name of a value or of an item, in the order of the
    /// declarations.
    pub fn diagnostics(design: &Design) -> Vec<(FileId, Diagnostic)> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for index in 0..design.declaration_count() {
            let data = design.declaration_data(super::super::ids::DeclarationId(index as u32));
            for span in Self::bound_names(design, data) {
                if seen.insert((data.file, span.start)) {
                    let message = "`gnd` is the reference node and cannot be redefined (§14 rule 1)";
                    out.push((data.file, Diagnostic::new("E0457", message, span, "reference node")));
                }
            }
        }
        out
    }

    /// The spans of the names `gnd` that this declaration binds in the name space of values: its own name, or the local
    /// name of each import leaf of a `use`.
    fn bound_names(design: &Design, data: &DeclarationData) -> Vec<Span> {
        if let DeclarationKind::Use(used) = &data.kind {
            return used.imports.iter().filter(|import| !import.glob).filter_map(|import| Self::local_name(design, import)).filter(|name| name.text == PomResolution::GROUND_KEYWORD).map(|name| name.span).collect();
        }
        data.name.as_ref().filter(|name| name.text == PomResolution::GROUND_KEYWORD && Self::binds_value_name(&data.kind)).map(|name| name.span).into_iter().collect()
    }

    /// The name an import leaf introduces: its `as` name, else its last segment.
    fn local_name<'a>(design: &'a Design, import: &'a Import) -> Option<&'a Name> {
        import.alias.as_ref().or_else(|| design.path_node(import.path).segments.last().map(|segment| &segment.name))
    }

    /// Whether a declaration of this kind binds a value name: an item, a binding of a value or a const generic parameter. A
    /// field, a variant, a type generic parameter, an implementation and a behavior do not; an import is read by leaf.
    fn binds_value_name(kind: &DeclarationKind) -> bool {
        matches!(
            kind,
            DeclarationKind::GenericParam(GenericParamData::Const { .. })
                | DeclarationKind::Namespace(_)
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

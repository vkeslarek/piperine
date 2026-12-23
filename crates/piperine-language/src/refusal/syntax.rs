//! The name of a declaration kind, as a diagnostic says it. The `match` is exhaustive with no wildcard arm, so a new kind fails
//! to compile until it is named.

use super::RefusedForm;
use crate::pom::DeclarationKind;

impl RefusedForm {
    /// The name of a declaration kind where the subset has none to give: a reached item, or a
    /// name that resolves to one.
    pub fn declaration_name(kind: &DeclarationKind) -> &'static str {
        match kind {
            DeclarationKind::Namespace(_) => "`mod` item",
            DeclarationKind::Use(_) => "`use` item",
            DeclarationKind::Const(_) => "`const` item",
            DeclarationKind::Fn(_) => "`fn` item",
            DeclarationKind::FnParam(_) => "function parameter",
            DeclarationKind::Struct(_) => "`struct` item",
            DeclarationKind::Field(_) => "field",
            DeclarationKind::Enum(_) => "`enum` item",
            DeclarationKind::Variant(_) => "`enum` variant",
            DeclarationKind::Trait(_) => "`trait` item",
            DeclarationKind::Impl(_) => "`impl` item",
            DeclarationKind::GenericParam(_) => "generic parameter",
            DeclarationKind::Nature(_) => "`nature` item",
            DeclarationKind::Module(_) => "`module` item",
            DeclarationKind::Alias(_) => "`alias` item",
            DeclarationKind::Port(_) => "module port",
            DeclarationKind::Param(_) => "module param",
            DeclarationKind::Signal(_) => "`signal` item",
            DeclarationKind::Let(_) => "module-body `let`",
            DeclarationKind::Binding(_) => "binding",
            DeclarationKind::Definition(_) => "definition `=`",
            DeclarationKind::Generation(_) => "generation `for`/`if`",
            DeclarationKind::Behavior(_) => "behavior block",
            DeclarationKind::Reaction(_) => "`on` reaction",
            DeclarationKind::Error => "malformed item",
        }
    }
}

//! Who drives a declared thing (part III §8.2.10, the ownership table): the one place that answers whether a module may
//! define or commit a declaration (`E0222`), whether a carrier has both a definition and a commit in one module (`E0221`),
//! and whether a port may state who drives it by a direction (`E0310`). The targets themselves are read by `definition.rs`
//! and `element_target.rs`; what each drive starts at is `initial_values.rs`.

use crate::msl::Span;
use crate::msl::ast::Direction;
use crate::pom::{DeclarationId, DeclarationKind, FileId};

use super::CarrierTyping;
use super::element_target::DriveTarget;
use crate::types::analog::nature_rules::NatureRules;
use crate::types::CheckedType;

/// Who drives a declared thing, as seen from the module that names it: the second column of the ownership table (§8.2.10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum DriveOwner {
    /// The declaring module, by definitions or by commits: a signal or an `out` port of a one-driver nature, handed to an `out`
    /// port of an instance or not (the hand-over is judged by `module/module.rs`).
    DeclaringModule,
    /// Each module that can name it, one drive each: a carrier or a port of a resolved nature.
    EachModule,
    /// The placer: an `in` port.
    Placer,
    /// The contributions of the modules that can name it: a node.
    Contributions,
    /// No drive: the declaration is no carrier and no node, and this is what it is.
    Nothing(&'static str),
}

impl DriveOwner {
    /// Why the module that names the declaration may not drive it; `None` when it may.
    pub(in crate::types) fn refusal(self) -> Option<&'static str> {
        match self {
            DriveOwner::DeclaringModule | DriveOwner::EachModule => None,
            DriveOwner::Placer => Some("an `in` port: a module never writes its own input (§5.2.5)"),
            DriveOwner::Contributions => Some("a node, not a discrete carrier"),
            DriveOwner::Nothing(what) => Some(what),
        }
    }
}

/// What the definition and the commit of one carrier in one module share (`E0221`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DrivenBothWays {
    /// The whole carrier.
    Carrier,
    /// An element of an array of carriers.
    Element,
}

impl CarrierTyping<'_, '_> {
    /// Who drives `decl`, whose type as a port or a signal is `ty` (an array of carriers is driven as its element is).
    pub(in crate::types) fn drive_owner(&self, decl: DeclarationId, ty: Option<&CheckedType>) -> DriveOwner {
        let direction = match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(port) => port.direction,
            DeclarationKind::Signal(_) => None,
            DeclarationKind::Param(_) => return DriveOwner::Nothing("a param"),
            DeclarationKind::Binding(_) => return DriveOwner::Nothing("a `let` name"),
            _ => return DriveOwner::Nothing("not a discrete carrier"),
        };
        match ty.map(CheckedType::innermost) {
            Some(CheckedType::Carrier { .. }) if direction == Some(Direction::In) => DriveOwner::Placer,
            Some(CheckedType::Carrier { nature, value }) if NatureRules::of_carrier(&self.state.traits, *nature, value).resolved => DriveOwner::EachModule,
            Some(CheckedType::Carrier { .. }) => DriveOwner::DeclaringModule,
            _ => DriveOwner::Contributions,
        }
    }

    /// `E0222`: the target of a `what` ("definition", "commit") is `why`, which this module may not drive (§8.2.10); `None`
    /// after the report.
    pub(super) fn not_drivable(&mut self, file: FileId, span: Span, what: &str, why: &str) -> Option<DriveTarget> {
        self.coded(file, "E0222", span, format!("the target of a {what} is {why}, which this module may not drive (§8.2.10)"), "this module may not drive it");
        None
    }

    /// `E0221` at `span`: the module drives `carrier` by a definition and by a commit (§5.2.4, §8.2.20).
    pub(super) fn driven_both_ways(&mut self, file: FileId, span: Span, carrier: DeclarationId, shared: DrivenBothWays) {
        let name = self.state.design.declaration_data(carrier).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let message = match shared {
            DrivenBothWays::Carrier => format!("`{name}` has a definition and a commit in one module: a carrier is driven by one or the other (§5.2, §8.2.20)"),
            DrivenBothWays::Element => format!("`{name}` has a definition and a commit of one element in one module: an element is driven by one or the other (§5.2, §8.2.20)"),
        };
        self.coded(file, "E0221", span, message, "definition and commit");
    }

    /// The direction written, or left out, on a port whose type is `ty` (`span` the type): a direction is the statement of who
    /// drives a one-driver port, so that port has one and a port of any other kind takes none (`E0310`, §8.1.5). An array
    /// of carriers is directed as its element is.
    pub(in crate::types) fn port_direction(&mut self, ty: Option<&CheckedType>, direction: Option<Direction>, file: FileId, span: Span) {
        let Some(kind) = ty.map(CheckedType::innermost) else { return };
        let fault = match (kind, direction) {
            (CheckedType::Carrier { nature, value }, None) if NatureRules::of_carrier(&self.state.traits, *nature, value).one_driver => Some(("a port of a discrete nature takes `in` or `out` (§8.1.5)", "no direction")),
            (CheckedType::Carrier { nature, value }, Some(_)) if NatureRules::of_carrier(&self.state.traits, *nature, value).resolved => {
                Some(("a port of a resolved nature takes no direction: its drives are combined by `resolve` (§8.1.5)", "unexpected direction"))
            }
            (CheckedType::Carrier { .. }, _) | (_, None) => None,
            (CheckedType::Node(_), Some(_)) => Some(("a port of a continuous nature takes no direction (§8.1.5)", "unexpected direction")),
            (_, Some(_)) => Some(("a value input takes no direction (§8.1.5)", "unexpected direction")),
        };
        if let Some((message, label)) = fault {
            self.coded(file, "E0310", span, message.to_string(), label);
        }
    }
}

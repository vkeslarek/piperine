//! The questions the checker asks of a nature's kind (part II §4): how many drives a carrier of
//! it has, whether an `impl Resolve` combines them, and whether its branches carry a flow.

use crate::types::generics::generics::GenericSignature;
use crate::types::{CheckedType, ImplTable};
use crate::pom::{DeclarationId, DeclarationKind, Design, NatureKind};

/// What a nature's kind decides for the rules of `types/`: the one owner of "what kind of carrier
/// or node is this", so no rule matches on [`NatureKind`] itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) struct NatureRules {
    /// A carrier of the nature has one drive (§5.2.1): a discrete nature with no `impl Resolve`
    /// (`Bit<T>`, a project nature).
    pub one_driver: bool,
    /// The nature is signal-flow (§6 rule 2): a node of the analog solver with a potential and no
    /// flow, driven by exactly one potential contribution.
    pub signal_flow: bool,
    /// The nature has an `impl Resolve<X, V>`: its drives combine into one value (§4 rule 8).
    pub resolved: bool,
    /// The nature declares a `flow`: a conservative node, which a current may be contributed to.
    pub flow: bool,
    /// A carrier of the nature holds a discrete value (`Bit<T>`, a project nature, a resolved
    /// nature); the other kinds are nodes of the analog solver.
    pub carries_values: bool,
}

impl NatureRules {
    /// The rules of a carrier of `nature` that holds a `value`: whether it is resolved is decided per instantiation (§4 rule 8,
    /// §8.2.10), so `impl Resolve<u8> for Wire<u8>` gives `Wire<u8>` one drive per module and leaves `Wire<bool>` one driver. In
    /// the definition of a generic item a type parameter is every type it may become: only an `impl` written for every
    /// one of them resolves it.
    pub(in crate::types) fn of_carrier(impls: &ImplTable<'_>, nature: DeclarationId, value: &CheckedType) -> NatureRules {
        let design = impls.design();
        let rules = Self::of(design, nature);
        if !rules.resolved || !matches!(design.declaration_data(nature).kind, DeclarationKind::Nature(_)) {
            return rules;
        }
        let resolved = design.resolve_impls_of(nature).into_iter().any(|implementation| impls.carries(implementation, value));
        NatureRules { one_driver: !resolved, resolved, ..rules }
    }

    /// The rules of `nature`; a declaration that is no nature (or an invalid one) has none of the
    /// three, so no rule that asks is satisfied by it.
    pub(in crate::types) fn of(design: &Design, nature: DeclarationId) -> NatureRules {
        let kind = match &design.declaration_data(nature).kind {
            DeclarationKind::Nature(_) => design.nature_kind(nature),
            // a nature parameter bound by `Resolve` stands for a resolved discrete nature (§22.3)
            DeclarationKind::GenericParam(_) if GenericSignature::resolve_bound(design, nature).is_some() => {
                return NatureRules { one_driver: false, signal_flow: false, resolved: true, flow: false, carries_values: true };
            }
            // a nature parameter bound by `Discrete<V>` alone stands for a discrete nature of one drive (§4 rule 11)
            DeclarationKind::GenericParam(_) if GenericSignature::discrete_bound(design, nature).is_some() => {
                return NatureRules { one_driver: true, signal_flow: false, resolved: false, flow: false, carries_values: true };
            }
            _ => NatureKind::Invalid,
        };
        match kind {
            NatureKind::Discrete => {
                let resolved = design.is_resolved_nature(nature);
                NatureRules { one_driver: !resolved, signal_flow: false, resolved, flow: false, carries_values: true }
            }
            NatureKind::SignalFlow => NatureRules { one_driver: false, signal_flow: true, resolved: false, flow: false, carries_values: false },
            NatureKind::Conservative => NatureRules { one_driver: false, signal_flow: false, resolved: false, flow: true, carries_values: false },
            NatureKind::Invalid => NatureRules { one_driver: false, signal_flow: false, resolved: false, flow: false, carries_values: false },
        }
    }
}

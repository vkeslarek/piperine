//! The walk through an alias's chain (§8.6.5): from an alias through its targets to its module, and the bindings of the
//! chain in the order they apply. A derived reading of the authored items; nothing is stored.

use super::body::BodyFieldInitializer;
use super::declaration::DeclarationKind;
use super::ids::DeclarationId;
use super::resolution::PomResolution;
use super::Design;

impl Design {
    /// The declaration the target of `alias` names, when name resolution linked it; `None` for a declaration that is no alias.
    pub fn alias_target(&self, alias: DeclarationId) -> Option<DeclarationId> {
        let DeclarationKind::Alias(data) = &self.declaration_data(alias).kind else { return None };
        match self.path_node(data.target).segments.last()?.resolution {
            PomResolution::Declaration(target) => Some(target),
            _ => None,
        }
    }

    /// The aliases from `alias` to its module, `alias` first, each the target of the one before. It stops at the first
    /// target that is no alias and before an alias met a second time (a chain that depends on itself, `E0381`).
    pub fn alias_chain(&self, alias: DeclarationId) -> Vec<DeclarationId> {
        let mut chain = vec![alias];
        while let Some(next) = chain.last().and_then(|last| self.alias_target(*last)).filter(|next| matches!(self.declaration_data(*next).kind, DeclarationKind::Alias(_))) {
            if chain.contains(&next) {
                break;
            }
            chain.push(next);
        }
        chain
    }

    /// Whether the chain of `alias` comes back to an alias it already passed (§8.6.5, `E0381`).
    pub fn alias_depends_on_itself(&self, alias: DeclarationId) -> bool {
        let chain = self.alias_chain(alias);
        chain.last().and_then(|last| self.alias_target(*last)).is_some_and(|next| chain.contains(&next))
    }

    /// The module `alias` places: the target at the end of its chain when it is a module, `None` when a target did not
    /// resolve, is no module or alias, or the chain depends on itself.
    pub fn alias_module(&self, alias: DeclarationId) -> Option<DeclarationId> {
        if self.alias_depends_on_itself(alias) {
            return None;
        }
        let last = *self.alias_chain(alias).last()?;
        self.alias_target(last).filter(|module| matches!(self.declaration_data(*module).kind, DeclarationKind::Module(_)))
    }

    /// The bindings of `alias` in the order they apply (§8.6.5, §8.6.6): the innermost alias's block first, then each alias
    /// outwards, so a later binding of a param replaces an earlier one. Each is the node as written in its alias.
    pub fn alias_bindings(&self, alias: DeclarationId) -> Vec<&BodyFieldInitializer> {
        let mut out = Vec::new();
        for link in self.alias_chain(alias).iter().rev() {
            if let DeclarationKind::Alias(data) = &self.declaration_data(*link).kind {
                out.extend(data.bindings.iter().flatten());
            }
        }
        out
    }

    /// The alias whose block gave the binding `field` of `alias`'s chain, when it is one of the chain's.
    pub fn alias_binding_owner(&self, alias: DeclarationId, field: &BodyFieldInitializer) -> Option<DeclarationId> {
        self.alias_chain(alias).into_iter().find(|link| match &self.declaration_data(*link).kind {
            DeclarationKind::Alias(data) => data.bindings.iter().flatten().any(|own| std::ptr::eq(own, field)),
            _ => false,
        })
    }
}

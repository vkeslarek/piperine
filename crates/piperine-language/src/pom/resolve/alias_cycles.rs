//! An alias that depends on itself (§8.6.5, `E0381`): after the names are resolved, each alias whose chain of targets
//! comes back to an alias it passed is reported at its target path.

use crate::msl::Diagnostic;
use crate::pom::{DeclarationId, DeclarationKind, Design};

/// The check of the alias chains of one design, once its paths are resolved.
pub(super) struct AliasCycles<'design> {
    design: &'design mut Design,
}

impl<'design> AliasCycles<'design> {
    /// The check over `design`, whose paths name what they resolve to.
    pub(super) fn new(design: &'design mut Design) -> Self {
        AliasCycles { design }
    }

    /// `E0381` at the target of every alias whose chain depends on itself, naming the chain.
    pub(super) fn report(self) {
        let aliases: Vec<DeclarationId> = (0..self.design.declaration_count()).map(|i| DeclarationId(i as u32)).filter(|d| matches!(self.design.declaration_data(*d).kind, DeclarationKind::Alias(_))).collect();
        for alias in aliases {
            if let Some((file, diagnostic)) = self.cycle(alias) {
                self.design.push_diagnostic(file, diagnostic);
            }
        }
    }

    /// The diagnostic of `alias` when its chain comes back to an alias of it.
    fn cycle(&self, alias: DeclarationId) -> Option<(crate::pom::FileId, Diagnostic)> {
        if !self.design.alias_depends_on_itself(alias) {
            return None;
        }
        let DeclarationKind::Alias(data) = &self.design.declaration_data(alias).kind else { return None };
        let name = |d: &DeclarationId| self.design.declaration_data(*d).name.as_ref().map_or(String::new(), |n| format!("`{}`", n.text));
        let mut chain: Vec<String> = self.design.alias_chain(alias).iter().map(name).collect();
        chain.extend(self.design.alias_target(*self.design.alias_chain(alias).last()?).as_ref().map(name));
        let message = format!("the alias {} depends on itself: {} (§8.6.5)", name(&alias), chain.join(" -> "));
        Some((self.design.declaration_data(alias).file, Diagnostic::new("E0381", message, self.design.path_node(data.target).span, "an alias that depends on itself")))
    }
}

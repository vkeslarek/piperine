//! The walk through an alias's chain (§8.6.5): from an alias through its targets to its module, and the bindings of the
//! chain in the order they apply. A derived reading of the authored items: the one slot it fills is what each name of an
//! alias's block names, as classification found it.

use std::collections::HashSet;

use super::body::{BodyExpressionKind, BodyFieldInitializer};
use super::declaration::DeclarationKind;
use super::ids::{PathId, BodyExpressionId, DeclarationId};
use super::resolution::{PomResolution, StructClass};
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

    /// Store what each name of the alias's block names: a param of its module, as classification found it.
    pub(super) fn set_alias_bindings(&mut self, alias: DeclarationId, names: &[(usize, PomResolution)]) {
        if let DeclarationKind::Alias(data) = &mut self.declaration_mut(alias).kind {
            for (index, resolution) in names {
                if let Some(field) = data.bindings.as_mut().and_then(|fields| fields.get_mut(*index)) {
                    field.resolution = *resolution;
                }
            }
        }
    }
    /// The alias the path `path` names, `None` for a path that names none.
    pub fn alias_at(&self, path: PathId) -> Option<DeclarationId> {
        match self.path_node(path).segments.last()?.resolution {
            PomResolution::Declaration(d) if matches!(self.declaration_data(d).kind, DeclarationKind::Alias(_)) => Some(d),
            _ => None,
        }
    }

    /// The alias the expression's head names as written: a path (`Big`, `lib::Big`), a template written on one (`Big { r: 2k }`), or
    /// a call whose callee is one of these (`Big(a) { .. }`); `None` for a head that names no alias.
    pub fn alias_named_by(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let path = match &self.expression_node(expr).kind {
            BodyExpressionKind::Path(path) | BodyExpressionKind::Struct { path, .. } => *path,
            BodyExpressionKind::Call { callee, .. } => return self.alias_named_by(*callee),
            _ => return None,
        };
        self.alias_at(path)
    }

    /// The fields a placement or a template binds when its head is `alias` (§8.6.5, §8.6.6): the bindings of the alias's chain,
    /// innermost first, then `own`, a later binding of a name replacing an earlier one; `own` alone without an alias. The
    /// nodes are the ones written, in the aliases and in the block: nothing is rewritten.
    pub fn fields_through_alias(&self, alias: Option<DeclarationId>, own: &[BodyFieldInitializer]) -> Vec<BodyFieldInitializer> {
        let Some(alias) = alias else { return own.to_vec() };
        Self::later_bindings(self.alias_bindings(alias).into_iter().chain(own))
    }

    /// `base` then `over`, a later binding of a name replacing an earlier one (P5.5: binding a template again).
    pub fn rebound_fields(&self, base: &[BodyFieldInitializer], over: &[BodyFieldInitializer]) -> Vec<BodyFieldInitializer> {
        Self::later_bindings(base.iter().chain(over))
    }

    /// The bindings of `all` no later one of the same name replaces.
    fn later_bindings<'a>(all: impl Iterator<Item = &'a BodyFieldInitializer>) -> Vec<BodyFieldInitializer> {
        let all: Vec<&BodyFieldInitializer> = all.collect();
        let mut later = HashSet::new();
        let mut kept: Vec<BodyFieldInitializer> = all.iter().rev().filter(|field| later.insert(field.name.text.as_str())).map(|field| (*field).clone()).collect();
        kept.reverse();
        kept
    }

    /// The value the template expression `expr` applies again (`t { p: v }`, `t` holding a template; P5.5): the declaration its
    /// head names when that is neither a module nor an alias. `None` for any other expression.
    pub fn template_base(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Struct { path, class: StructClass::Template(_), .. } = &self.expression_node(expr).kind else { return None };
        match self.path_node(*path).segments.last()?.resolution {
            PomResolution::Declaration(head) if !matches!(self.declaration_data(head).kind, DeclarationKind::Module(_) | DeclarationKind::Alias(_)) => Some(head),
            _ => None,
        }
    }
}

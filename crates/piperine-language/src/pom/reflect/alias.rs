//! The handle over an `alias` item (§8.6): the item as written, and the walk from it through its target to the module.

use super::{Declaration, FieldBinding, ReflectedGenericParam, ReflectedModule, ReflectedPath, Reflect};
use crate::pom::declaration::{AliasData, DeclarationKind};

/// `alias Name<..> = Target { bindings };`: a module with some params bound, as written.
#[derive(Clone, Copy)]
pub struct ReflectedAlias<'d> {
    declaration: Declaration<'d>,
}

impl<'d> ReflectedAlias<'d> {
    /// The alias data behind this typed declaration handle.
    fn data(self) -> &'d AliasData {
        match self.declaration.kind() {
            DeclarationKind::Alias(a) => a,
            _ => unreachable!("Alias handle over a non-alias declaration"),
        }
    }

    /// The alias's generic parameters in declaration order.
    pub fn generics(self) -> Vec<ReflectedGenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The target path as written, with its generic arguments.
    pub fn target_path(self) -> ReflectedPath<'d> {
        ReflectedPath::new(self.declaration.design(), self.data().target)
    }

    /// The declaration the target names, when name resolution linked it: a module or another alias.
    pub fn target(self) -> Option<Declaration<'d>> {
        self.target_path().target()
    }

    /// The bindings of its own block as written, in order; an alias of an alias does not repeat its target's.
    pub fn bindings(self) -> Vec<FieldBinding<'d>> {
        let design = self.declaration.design();
        self.data().bindings.iter().flatten().map(|node| FieldBinding::new(design, node)).collect()
    }

    /// The chain from this alias to its module, this alias first: each alias whose target is the next. Stops at the first
    /// target that is not an alias, and at an alias met twice (a chain that depends on itself, `E0381`).
    pub fn chain(self) -> Vec<ReflectedAlias<'d>> {
        let mut chain = vec![self];
        while let Some(next) = chain.last().and_then(|a| a.target()).and_then(|t| t.as_alias()) {
            if chain.contains(&next) {
                break;
            }
            chain.push(next);
        }
        chain
    }

    /// The module the alias places: the end of its chain, when every target resolved and the chain does not depend on
    /// itself.
    pub fn module(self) -> Option<ReflectedModule<'d>> {
        self.chain().last()?.target()?.as_module()
    }
}

impl<'d> Reflect<'d> for ReflectedAlias<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl PartialEq for ReflectedAlias<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration.id() == other.declaration.id()
    }
}

impl std::fmt::Debug for ReflectedAlias<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Alias({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    /// Cast this declaration to an alias, or return none for another kind.
    pub fn as_alias(self) -> Option<ReflectedAlias<'d>> {
        matches!(self.kind(), DeclarationKind::Alias(_)).then_some(ReflectedAlias { declaration: self })
    }
}

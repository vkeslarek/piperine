//! Handles over natures: a nature has no body, and what it can do is the impls it has (Part II §4).

use super::{Declaration, Reflect, ReflectedType};
use crate::pom::declaration::DeclarationKind;
use crate::pom::resolution::NatureKind;



/// `nature Name<..>;`
#[derive(Clone, Copy)]
pub struct ReflectedNature<'d> {
    declaration: Declaration<'d>,
}


impl<'d> ReflectedNature<'d> {
    /// `Conservative`, `SignalFlow`, `Discrete` or `Invalid`, by the impls of `Discrete`, `Potential` and `Flow` it has.
    pub fn kind(self) -> NatureKind {
        self.declaration.design().nature_kind(self.declaration.id())
    }

    /// The nature's generic parameters in declaration order.
    pub fn generics(self) -> Vec<super::ReflectedGenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The `impl` blocks written for this nature, in source order.
    pub fn impls(self) -> Vec<super::Impl<'d>> {
        let design = self.declaration.design();
        design.impls_of(self.declaration.id()).into_iter().filter_map(|i| Declaration::new(design, i).as_impl()).collect()
    }

    /// The type its carriers hold, as written: the `V` of its `impl Discrete<V>`.
    pub fn value_type(self) -> Option<ReflectedType<'d>> {
        let design = self.declaration.design();
        design.discrete_value(self.declaration.id()).map(|value| design.value_type(value.written))
    }
}


impl<'d> Reflect<'d> for ReflectedNature<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for ReflectedNature<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for ReflectedNature<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Nature({:?})", self.declaration.id())
    }
}


impl<'d> Declaration<'d> {
    /// View this declaration as a nature, or return `None` for another kind.
    pub fn as_nature(self) -> Option<ReflectedNature<'d>> {
        matches!(self.kind(), DeclarationKind::Nature(_)).then_some(ReflectedNature { declaration: self })
    }
}

//! The lookups of the design's reflection face: its declarations and the handles by name.

use super::{Const, Declaration, Enum, ReflectedFunction, Impl, ReflectedModule, Namespace, ReflectedNature, Reflect, Struct, ReflectedTrait};
use crate::pom::Design;
use crate::pom::ids::DeclarationId;

impl Design {
    /// The root file's namespace.
    pub fn root(&self) -> Declaration<'_> {
        Declaration::new(self, self.root_id())
    }

    /// The declaration with this id, as a handle: the way from a
    /// `Resolution::Declaration(id)` to the declaration. Ids come from this design.
    pub fn declaration(&self, id: DeclarationId) -> Declaration<'_> {
        Declaration::new(self, id)
    }

    /// Every declaration of the design in arena (source) order: the project's files first, `std`
    /// last.
    pub fn declarations(&self) -> Vec<Declaration<'_>> {
        (0..self.declaration_count()).map(|i| DeclarationId(i as u32)).filter(|id| self.leaf_owner(*id).is_none()).map(|id| Declaration::new(self, id)).collect()
    }

    /// The declarations of the root crate.
    fn authored(&self) -> impl Iterator<Item = Declaration<'_>> {
        self.declarations().into_iter().filter(|d| d.owning_crate().is_root())
    }

    /// Every module of the root crate, in source order.
    pub fn modules(&self) -> Vec<ReflectedModule<'_>> {
        self.authored().filter_map(Declaration::as_module).collect()
    }

    /// The first declaration `accept` takes: one of the root crate, else the first in crate
    /// order. The one precedence of every by-name lookup.
    fn first_project_first(&self, accept: impl Fn(Declaration<'_>) -> bool) -> Option<Declaration<'_>> {
        self.authored().find(|d| accept(*d)).or_else(|| self.declarations().into_iter().find(|d| accept(*d)))
    }

    /// [`Design::first_project_first`] over the declarations named `name`,
    /// read from the sorted name table instead of a scan.
    fn first_named(&self, name: &str, accept: impl Fn(Declaration<'_>) -> bool) -> Option<Declaration<'_>> {
        let ids = self.tables().by_name.get(name)?;
        let mut candidates = ids.iter().map(|id| Declaration::new(self, *id)).filter(|d| accept(*d));
        let mut first = None;
        for d in candidates.by_ref() {
            if d.owning_crate().is_root() {
                return Some(d);
            }
            if first.is_none_or(|f: Declaration<'_>| d.owning_crate().id() < f.owning_crate().id()) {
                first = Some(d);
            }
        }
        first
    }

    /// Every alias of the root crate, in source order (§8.6).
    pub fn aliases(&self) -> Vec<super::ReflectedAlias<'_>> {
        self.authored().filter_map(Declaration::as_alias).collect()
    }

    /// The alias named `name`: the root crate's, else the first match in crate order.
    pub fn alias(&self, name: &str) -> Option<super::ReflectedAlias<'_>> {
        self.first_named(name, |d| d.as_alias().is_some()).and_then(Declaration::as_alias)
    }

    /// The module named `name`: the root crate's, else the first match in crate order.
    pub fn module(&self, name: &str) -> Option<ReflectedModule<'_>> {
        self.first_named(name, |d| d.as_module().is_some()).and_then(Declaration::as_module)
    }

    /// Every free function (a `fn` directly in a namespace) of the root
    /// crate, in source order.
    pub fn functions(&self) -> Vec<ReflectedFunction<'_>> {
        self.authored().filter(Design::is_free).filter_map(Declaration::as_function).collect()
    }

    /// Whether the declaration is directly contained in a namespace.
    fn is_free(d: &Declaration<'_>) -> bool {
        d.declared_in().is_some_and(|p| p.as_namespace().is_some())
    }

    /// The free function named `name`, the root crate first.
    pub fn function(&self, name: &str) -> Option<ReflectedFunction<'_>> {
        self.first_named(name, |d| Design::is_free(&d) && d.as_function().is_some()).and_then(Declaration::as_function)
    }

    /// Every struct of the root crate, in source order.
    pub fn structs(&self) -> Vec<Struct<'_>> {
        self.authored().filter_map(Declaration::as_struct).collect()
    }

    /// The struct named `name`, the root crate first.
    pub fn struct_named(&self, name: &str) -> Option<Struct<'_>> {
        self.first_named(name, |d| d.as_struct().is_some()).and_then(Declaration::as_struct)
    }

    /// Every enum of the root crate, in source order.
    pub fn enums(&self) -> Vec<Enum<'_>> {
        self.authored().filter_map(Declaration::as_enum).collect()
    }

    /// Every trait of the root crate, in source order.
    pub fn traits(&self) -> Vec<ReflectedTrait<'_>> {
        self.authored().filter_map(Declaration::as_trait).collect()
    }

    /// Every `const` item of the root crate, in source order.
    pub fn constants(&self) -> Vec<Const<'_>> {
        self.authored().filter_map(Declaration::as_const).collect()
    }

    /// Every `impl` block of the root crate, in source order.
    pub fn impls(&self) -> Vec<Impl<'_>> {
        self.authored().filter_map(Declaration::as_impl).collect()
    }

    /// Every named namespace (`mod a { .. }` or `mod a;`) of the root
    /// crate; a file's unnamed root is not listed.
    pub fn namespaces(&self) -> Vec<Namespace<'_>> {
        self.authored().filter_map(Declaration::as_namespace).filter(|n| n.name().is_some()).collect()
    }

    /// Every nature of the root crate, in source order.
    pub fn natures(&self) -> Vec<ReflectedNature<'_>> {
        self.authored().filter_map(Declaration::as_nature).collect()
    }

    /// The nature named `name`, the root crate first.
    pub fn nature(&self, name: &str) -> Option<ReflectedNature<'_>> {
        self.first_named(name, |d| d.as_nature().is_some()).and_then(Declaration::as_nature)
    }

    /// The declaration at a `::` path from the root, each segment a child
    /// name (`a::M` is `M` inside namespace `a`), or at a name
    /// [`Reflect::qualified_name`] prints (`a::E.A`, `impl S.X`).
    pub fn find(&self, path: &str) -> Option<Declaration<'_>> {
        let walked = path.split("::").try_fold(self.root(), |at, segment| at.children().into_iter().find(|c| c.name() == Some(segment)));
        // The other form is a name `qualified_name` printed: the first declaration with exactly it.
        walked.or_else(|| self.first_project_first(|d| d.qualified_name() == path))
    }
}

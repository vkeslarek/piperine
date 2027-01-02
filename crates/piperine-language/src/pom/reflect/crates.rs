//! The handle over a crate of the design: its name, root namespace and files.

use std::collections::{BTreeMap, BTreeSet};

use super::super::{DeclarationKind, Design};
use super::super::ids::{CrateId, FileId};
use super::{Declaration, Impl, ReflectedModule, Namespace, Reflect, SourceFile};

/// A crate of a [`Design`]: the root crate, a dependency, or `std`.
#[derive(Clone, Copy)]
pub struct Crate<'d> {
    design: &'d Design,
    id: CrateId,
}

impl<'d> Crate<'d> {
    /// Creates a crate handle tied to its containing design.
    pub(crate) fn new(design: &'d Design, id: CrateId) -> Self {
        Crate { design, id }
    }

    /// The crate's identifier within its design.
    pub fn id(self) -> CrateId {
        self.id
    }

    /// The crate's name: its name in the graph, the stem of the root file for a design built from
    /// one root file, `std` for the standard library.
    pub fn name(self) -> &'d str {
        &self.design.crate_data(self.id).name
    }

    /// The root namespace: the namespace of the root file.
    pub fn root(self) -> Namespace<'d> {
        let decl = super::Declaration::new(self.design, self.design.crate_data(self.id).root);
        decl.as_namespace().expect("a crate's root is a namespace")
    }

    /// Every file of the crate: its root file, then the files its `mod` items load.
    pub fn files(self) -> Vec<SourceFile<'d>> {
        (0..self.design.file_count())
            .map(|i| SourceFile::new(self.design, FileId(i as u32)))
            .filter(|f| f.owning_crate() == self)
            .collect()
    }

    /// The dependencies the crate declares, in declaration order, each as the name this crate
    /// gives it and the crate it names. `std` is implicit and not listed.
    pub fn dependencies(self) -> Vec<(&'d str, Crate<'d>)> {
        let design = self.design;
        design.crate_data(self.id).dependencies.iter().map(|d| (d.name.as_str(), Crate::new(design, d.crate_id))).collect()
    }

    /// The crate this one reaches under the dependency name `name`.
    pub fn dependency(self, name: &str) -> Option<Crate<'d>> {
        self.dependencies().into_iter().find(|(n, _)| *n == name).map(|(_, c)| c)
    }

    /// Every declaration of this crate, in source order.
    pub fn declarations(self) -> Vec<Declaration<'d>> {
        self.design.declarations().into_iter().filter(|d| d.owning_crate() == self).collect()
    }

    /// Every module of this crate, in source order.
    pub fn modules(self) -> Vec<ReflectedModule<'d>> {
        self.declarations().into_iter().filter_map(Declaration::as_module).collect()
    }

    /// The declaration at a `::` path from this crate's root, at a name [`Reflect::qualified_name`] prints for a
    /// declaration of this crate, or a method of an inherent `impl` at `namespace::Type::method`: the item `method` of an
    /// `impl` written in `namespace` for a type whose head is `Type` (`numbers::Float::sqrt` for the `sqrt` of
    /// `impl<const N: usize> Float<N>`).
    pub fn find(self, path: &str) -> Option<Declaration<'d>> {
        self.lookup([path]).find(path)
    }

    /// [`Crate::find`] for each of `paths`, the declarations of the crate read once for all of them.
    pub(crate) fn lookup<'p>(self, paths: impl IntoIterator<Item = &'p str>) -> PathLookup<'d, 'p> {
        PathLookup::new(self, paths)
    }

    /// The declaration the segments of `path` name, each a child of the one before it.
    fn walk(self, path: &str) -> Option<Declaration<'d>> {
        path.split("::").try_fold(self.root().declaration(), |at, segment| at.children().into_iter().find(|c| c.name() == Some(segment)))
    }

    /// Is this the crate the design was built from: the first of the graph?
    pub fn is_root(self) -> bool {
        self.id == self.design.root_crate
    }

    /// Is this the standard library?
    pub fn is_std(self) -> bool {
        self.id == self.design.std_crate
    }
}

impl PartialEq for Crate<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && self.id == other.id
    }
}

impl std::fmt::Debug for Crate<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Crate({:?}, {})", self.id, self.name())
    }
}

impl Design {
    /// Every crate in graph order, the root crate first and `std` last.
    pub fn crates(&self) -> Vec<Crate<'_>> {
        (0..self.crates.len()).map(|i| Crate::new(self, CrateId(i as u32))).collect()
    }

    /// The first crate of this name, in crate order.
    pub fn crate_named(&self, name: &str) -> Option<Crate<'_>> {
        self.crates().into_iter().find(|c| c.name() == name)
    }

    /// The crate the design was built from.
    pub fn root_crate(&self) -> Crate<'_> {
        Crate::new(self, self.root_crate)
    }

    /// The standard library.
    pub fn std_crate(&self) -> Crate<'_> {
        Crate::new(self, self.std_crate)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::{Design, LanguageItems};
    use super::super::handle::NamesPrinted;

    /// Finding the language items, several of which no walk of the namespaces reaches, prints fewer names than `std` has
    /// declarations: a lookup prints only those that can answer it.
    #[test]
    fn a_lookup_prints_only_the_names_that_can_answer_it() {
        let design = Design::builder().source("top.msl", "module Top() { }").build();
        let declarations = design.std_crate().declarations().len();
        let before = NamesPrinted::count();
        let items = LanguageItems::of(&design);
        let printed = NamesPrinted::count() - before;
        assert_eq!(&items, design.language_items());
        assert!(printed < declarations, "{printed} names printed for {declarations} declarations");
    }
}

/// The declarations of one crate at the paths it was asked for (see [`Crate::find`]).
pub(crate) struct PathLookup<'d, 'p> {
    /// The crate.
    of: Crate<'d>,
    /// The first declaration printed as each path, or namespace of a path, that no walk from the root reaches.
    printed: BTreeMap<&'p str, Declaration<'d>>,
}

impl<'d, 'p> PathLookup<'d, 'p> {
    /// The lookup of `paths`, each with the namespaces above it, which a method or an `impl` is looked for in.
    fn new(of: Crate<'d>, paths: impl IntoIterator<Item = &'p str>) -> PathLookup<'d, 'p> {
        let asked = paths.into_iter().flat_map(|path| std::iter::successors(Some(path), |at| at.rsplit_once("::").map(|(above, _)| above)));
        let mut unwalked: BTreeMap<&str, BTreeSet<&'p str>> = BTreeMap::new();
        for path in asked.collect::<BTreeSet<_>>().into_iter().filter(|path| of.walk(path).is_none()) {
            let last = path.rsplit([':', '.']).next().unwrap_or(path);
            unwalked.entry(last).or_default().insert(path);
        }
        let mut printed = BTreeMap::new();
        if !unwalked.is_empty() {
            for declaration in of.declarations() {
                let candidates = declaration.name().and_then(|name| unwalked.get(name));
                for path in candidates.into_iter().flatten().filter(|path| declaration.is_printed_as(path)) {
                    printed.entry(*path).or_insert(declaration);
                }
            }
        }
        PathLookup { of, printed }
    }

    /// The declaration at `path`, one of those the lookup was made for.
    pub(crate) fn find(&self, path: &str) -> Option<Declaration<'d>> {
        self.item(path).or_else(|| self.inherent_method(path))
    }

    /// The declaration at `path` that is no method of an inherent `impl`.
    fn item(&self, path: &str) -> Option<Declaration<'d>> {
        self.of.walk(path).or_else(|| self.printed.get(path).copied())
    }

    /// The method at `namespace::Type::method`, an item of an inherent `impl`.
    fn inherent_method(&self, path: &str) -> Option<Declaration<'d>> {
        let (owner, method) = path.rsplit_once("::")?;
        let (namespace, receiver) = owner.rsplit_once("::")?;
        let namespace = self.find(namespace)?;
        let inherent = namespace.children().into_iter().filter_map(Declaration::as_impl).filter(|implementation| implementation.trait_path().is_none());
        let written_for = inherent.filter(|implementation| implementation.self_value_type().text().split('<').next().map(str::trim) == Some(receiver));
        written_for.flat_map(Impl::items).find(|item| item.name() == Some(method))
    }

    /// The methods the trait `impl`s of `namespace::Type` write under the name of the inherent one at `namespace::Type::method`,
    /// their bodies given by the core as its body is (`extern "intrinsic"`): the `rev` of `impl<T> Reversible<T> for Range<T>`
    /// for `sequences::Range::rev`.
    pub(crate) fn intrinsic_trait_methods(&self, path: &str) -> Vec<Declaration<'d>> {
        let Some((owner, method)) = path.rsplit_once("::") else { return Vec::new() };
        let Some((namespace, receiver)) = owner.rsplit_once("::") else { return Vec::new() };
        let Some(namespace) = self.find(namespace) else { return Vec::new() };
        let of_a_trait = namespace.children().into_iter().filter_map(Declaration::as_impl).filter(|implementation| implementation.trait_path().is_some());
        let written_for = of_a_trait.filter(|implementation| implementation.self_value_type().text().split('<').next().map(str::trim) == Some(receiver));
        written_for.flat_map(Impl::items).filter(|item| item.name() == Some(method) && matches!(item.kind(), DeclarationKind::Fn(function) if function.is_intrinsic())).collect()
    }
}

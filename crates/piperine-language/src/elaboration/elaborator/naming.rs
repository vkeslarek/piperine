//! The names the elaborator gives what it lowers: the qualified name of an `impl` item, of a closure and of an instance.

use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, GenericArgumentNode, Reflect};
use crate::types::{GenericSignature, TypeSpelling};
use piperine_ir::FunctionName;
use super::Elaboration;

impl<'d, 't> Elaboration<'d, 't> {
    /// Whether `function` is declared in a trait.
    pub(in crate::elaboration) fn is_trait_function(&self, function: DeclarationId) -> bool {
        self.state.design.declaration_data(function).parent.is_some_and(|parent| matches!(self.state.design.declaration_data(parent).kind, DeclarationKind::Trait(_)))
    }

    /// Whether `function` is written in an `impl` that has generic parameters.
    pub(in crate::elaboration) fn is_generic_impl_item(&self, function: DeclarationId) -> bool {
        self.state.design.declaration_data(function).parent.is_some_and(|parent| matches!(self.state.design.declaration_data(parent).kind, DeclarationKind::Impl(_)) && self.state.design.declaration_data(parent).generics_span.is_some())
    }

    /// The name of `function` as written; a function of an `impl` is named by the type the `impl` is for and the trait it implements,
    /// `Sq.shapes::Area.area` (`FunctionName`), so two types, and two traits, giving one method name stay two IR functions.
    pub(in crate::elaboration) fn impl_qualified_name(&self, function: DeclarationId) -> String {
        let data = self.state.design.declaration_data(function);
        let own = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let Some(parent) = data.parent else { return own };
        // a default function of a trait is named by the trait, so two traits of one default `get` stay two functions
        if matches!(self.state.design.declaration_data(parent).kind, DeclarationKind::Trait(_)) {
            return FunctionName::of(&self.declaration_path(parent), None, &own, "");
        }
        // a free function is named by its path where its bare name is another's too, so `a::f` and `b::f` stay two functions; one
        // whose name is its own keeps it
        let DeclarationKind::Impl(owner) = &self.state.design.declaration_data(parent).kind else {
            return if self.shares_its_function_name(function, &own) { self.declaration_path(function) } else { own };
        };
        // an `impl` is named by its type as the path of each declaration in it spells it, and a trait `impl` also by its trait
        // arguments (`impl BitAnd for Logic<N>` and `impl BitAnd<UInt<N>, Logic<N>> for Logic<N>` give two `bitand`); a generic
        // `impl`'s instances add their arguments, so `W<T>.get::<u8>` and `U<T>.get::<u8>` stay two functions
        let suffix = self.trait_arguments_suffix(parent);
        let trait_path = self.implemented_trait_path(parent);
        // the type as written, under no substitution: the name of an instance is the same wherever it is asked
        match self.state.constants.written_as_declared(owner.self_value_type) {
            Some(ty) => FunctionName::of(&ty.path_name(self.state.design), trait_path.as_deref(), &own, &suffix),
            None => match self.nature_target_name(parent) {
                Some(nature) => FunctionName::of(&nature, trait_path.as_deref(), &own, &suffix),
                None => own,
            },
        }
    }

    /// The path of the trait the `impl` `owner` implements (`declaration_path`), so two traits that give one type an item of one
    /// name, and two traits of one name in two modules, are two functions; `None` for an inherent `impl` and for one the library
    /// derives.
    fn implemented_trait_path(&self, owner: DeclarationId) -> Option<String> {
        let entry = self.state.impls.impls().iter().find(|entry| entry.declaration == owner && !entry.derived)?;
        Some(self.declaration_path(entry.trait_declaration?))
    }

    /// Whether the free function `function`, named `name`, is printed by its path because another function has its name: one
    /// of the project or a dependency where two of them share it, and one of the standard library where any of those has it,
    /// so a project's `vt` and `std::analog::vt` stay two functions.
    fn shares_its_function_name(&self, function: DeclarationId, name: &str) -> bool {
        let written = self.state.free_function_names.get_or_init(|| {
            let design = self.state.design;
            let mut written = std::collections::BTreeMap::new();
            for index in 0..design.declaration_count() {
                let id = DeclarationId(index as u32);
                let data = design.declaration_data(id);
                let free = data.parent.is_some_and(|owner| matches!(design.declaration_data(owner).kind, DeclarationKind::Namespace(_)));
                if !free || !matches!(data.kind, DeclarationKind::Fn(_)) || design.declaration(id).owning_crate().is_std() {
                    continue;
                }
                if let Some(name) = &data.name {
                    *written.entry(name.text.clone()).or_insert(0) += 1;
                }
            }
            written
        });
        let needed = if self.state.design.declaration(function).owning_crate().is_std() { 1 } else { 2 };
        written.get(name).is_some_and(|count| *count >= needed)
    }

    /// The path of the declaration `decl` as the arena names it: its qualified name, prefixed with `std::` when the library
    /// declares it, so a project's own `ops::Add` is not the library's `std::ops::Add`.
    fn declaration_path(&self, decl: DeclarationId) -> String {
        TypeSpelling::Path.declaration(self.state.design, decl).unwrap_or_default()
    }

    /// The name of the item a closure is written in: two items each have a `closure$0`, so the instance names the item too.
    pub(in crate::elaboration) fn closure_owner_name(&self, closure: BodyExpressionId) -> String {
        let owner = self.state.design.expression_node(closure).owner;
        self.state.design.declaration_data(owner).name.as_ref().map_or_else(String::new, |name| name.text.clone())
    }

    /// The position of the closure `closure` among the closures of the item it is written in, in source order.
    pub(in crate::elaboration) fn closure_ordinal(&self, closure: BodyExpressionId) -> usize {
        let owner = self.state.design.expression_node(closure).owner;
        (0..closure.0).filter(|index| {
            let node = self.state.design.expression_node(BodyExpressionId(*index));
            node.owner == owner && matches!(node.kind, crate::pom::BodyExpressionKind::Closure { .. })
        }).count()
    }

    /// The name of the nature a trait `impl` is written for (`impl Resolve<f64> for Total`): a nature is no written
    /// type, so two `impl`s of one trait for two natures tell their methods apart by it.
    pub(in crate::elaboration) fn nature_target_name(&self, implementation: DeclarationId) -> Option<String> {
        let entry = self.state.impls.impls().iter().find(|entry| entry.declaration == implementation)?;
        match &entry.target {
            crate::types::ImplTarget::Declared(decl) => self.state.design.declaration_data(*decl).name.as_ref().map(|n| n.text.clone()),
            _ => None,
        }
    }

    /// `::<f64>` for an `impl` of a trait written with arguments (`impl Convert<f64> for Cell`), empty for any other: two
    /// `impl`s of one trait for one type, written with different arguments, each give a function of one name, and the
    /// arguments tell them apart. Not inlined: it runs once for every instantiation, deep in a recursion.
    #[inline(never)]
    pub(in crate::elaboration) fn trait_arguments_suffix(&self, owner: DeclarationId) -> String {
        let arguments = self.state.impls.impls().iter().find(|entry| entry.declaration == owner).map(|entry| entry.trait_arguments.clone()).unwrap_or_default();
        // a constant is named by its value (`impl A<2, u8>` and `impl A<3, u8>` give `::<2, u8>` and `::<3, u8>`), a type as written
        let header = self.state.constants.impl_header(owner);
        let written: Vec<String> = arguments.iter().enumerate().filter_map(|(position, argument)| match argument {
            GenericArgumentNode::Type(ty) if GenericSignature::constant_named_by(self.state.design, *ty).is_none() => self.state.constants.written_as_declared(*ty).map(|ty| ty.path_name(self.state.design)),
            _ => header.and_then(|header| header.trait_arguments.get(position)).map(|value| value.name(self.state.design)),
        }).collect();
        if written.is_empty() { String::new() } else { format!("::<{}>", written.join(", ")) }
    }
}

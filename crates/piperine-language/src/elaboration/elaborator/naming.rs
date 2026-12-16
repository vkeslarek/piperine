//! The names the elaborator gives what it lowers: the qualified name of an `impl` item, of a closure and of an instance.

use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, GenericArgumentNode};
use crate::types::GenericSignature;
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

    /// The name of `function` as written; a function of an `impl` with no parameters is named by the type the `impl` is for, `Sq.area`, so
    /// two types giving one method name stay two IR functions.
    pub(in crate::elaboration) fn impl_qualified_name(&self, function: DeclarationId) -> String {
        let data = self.state.design.declaration_data(function);
        let own = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let Some(parent) = data.parent else { return own };
        // an `impl` with parameters is told apart by the arguments of its instances
        let DeclarationKind::Impl(owner) = &self.state.design.declaration_data(parent).kind else { return own };
        // an `impl` with parameters is told apart by the arguments of its instances, and a trait `impl` also by its type and
        // its trait arguments (`impl BitAnd for Logic<N>` and `impl BitAnd<UInt<N>, Logic<N>> for Logic<N>` give two `bitand`)
        if self.state.design.declaration_data(parent).generics_span.is_some() && owner.trait_.is_none() {
            return own;
        }
        let suffix = self.trait_arguments_suffix(parent);
        // a trait `impl`'s item beside an inherent item of its name on the same type (`S::z` and `<S as A>::z`) is named by its
        // trait too, so the two print apart
        let own = match self.inherent_twin_trait(parent, &own) {
            Some(trait_name) => format!("{trait_name}.{own}"),
            None => own,
        };
        // the type as written, under no substitution: the name of an instance is the same wherever it is asked
        match self.state.constants.written_as_declared(owner.self_value_type) {
            Some(ty) => format!("{}.{own}{suffix}", ty.source_name(self.state.design)),
            None => match self.nature_target_name(parent) {
                Some(nature) => format!("{nature}.{own}{suffix}"),
                None => own,
            },
        }
    }

    /// The name of the trait the `impl` `owner` implements, when an inherent `impl` for the same type also writes an item named
    /// `name`; `None` for an inherent `impl`, and for a trait `impl` whose item has no inherent twin.
    fn inherent_twin_trait(&self, owner: DeclarationId, name: &str) -> Option<String> {
        let design = self.state.design;
        let impls = self.state.impls.impls();
        let entry = impls.iter().find(|entry| entry.declaration == owner && !entry.derived)?;
        let trait_declaration = entry.trait_declaration?;
        let twin = impls.iter().filter(|other| other.trait_declaration.is_none() && !other.derived && other.target == entry.target).any(|other| {
            design.declaration_data(other.declaration).children.iter().any(|child| design.declaration_data(*child).name.as_ref().is_some_and(|written| written.text == name))
        });
        twin.then(|| design.declaration_data(trait_declaration).name.as_ref().map_or_else(String::new, |written| written.text.clone()))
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
            GenericArgumentNode::Type(ty) if GenericSignature::constant_named_by(self.state.design, *ty).is_none() => self.state.constants.written_as_declared(*ty).map(|ty| ty.source_name(self.state.design)),
            _ => header.and_then(|header| header.trait_arguments.get(position)).map(|value| value.name(self.state.design)),
        }).collect();
        if written.is_empty() { String::new() } else { format!("::<{}>", written.join(", ")) }
    }
}

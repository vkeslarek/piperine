//! The names the elaborator gives what it lowers: the qualified name of an `impl` item, of a closure and of an instance.

use std::collections::BTreeMap;

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, Design, GenericArgumentNode, Reflect};
use crate::types::{GenericSignature, TypeSpelling};
use piperine_ir::FunctionName;
use super::Elaboration;

/// The IR name of every function of a design that no `impl` and no trait holds: a function of a file or of a `mod`, and one
/// written in a block. No two share one, and a name depends on the declarations alone, never on the order files are read in.
#[derive(Debug)]
pub(in crate::elaboration) struct FreeFunctionNames {
    /// The name of each, by its declaration.
    names: BTreeMap<DeclarationId, String>,
}

/// How many free functions have one written name.
#[derive(Debug, Default, Clone, Copy)]
struct NameUses {
    /// Those of the root crate and of its dependencies.
    project: usize,
    /// Those of the namespaces `std` itself holds (`std::analog`), which a design that reads one knows by a bare name.
    library: usize,
}

impl FreeFunctionNames {
    /// The names of the functions of `design`. A function keeps its written name while no other has it. A function of the
    /// library yields to one of a project, and one of a namespace inside a namespace of `std` (`std::spice::jfet`) is named by its
    /// path always, since which of those files a design reads would otherwise decide the name. Two functions of one path (each
    /// in a block of one body) are told apart by their place among them, `f.scale` and `f.scale$1`.
    fn of(design: &Design) -> FreeFunctionNames {
        let functions: Vec<(DeclarationId, &str)> = (0..design.declaration_count() as u32).map(DeclarationId).filter_map(|id| Some((id, Self::written(design, id)?))).collect();
        let mut uses: BTreeMap<&str, NameUses> = BTreeMap::new();
        for (id, name) in &functions {
            let counted = uses.entry(*name).or_default();
            match (design.declaration(*id).owning_crate().is_std(), Self::is_nested(design, *id)) {
                (false, _) => counted.project += 1,
                (true, false) => counted.library += 1,
                (true, true) => {}
            }
        }
        let mut paths: BTreeMap<String, usize> = BTreeMap::new();
        let mut names = BTreeMap::new();
        for (id, name) in functions {
            let counted = uses.get(name).copied().unwrap_or_default();
            let bare = if design.declaration(id).owning_crate().is_std() { !Self::is_nested(design, id) && counted.project == 0 && counted.library == 1 } else { counted.project == 1 };
            if bare {
                names.insert(id, name.to_string());
                continue;
            }
            let path = TypeSpelling::Path.qualified(design, id);
            let before = paths.entry(path.clone()).or_insert(0);
            names.insert(id, if *before == 0 { path } else { format!("{path}${before}") });
            *before += 1;
        }
        FreeFunctionNames { names }
    }

    /// The written name of `declaration`, `None` for one that is no function, or one an `impl` or a trait holds.
    fn written(design: &Design, declaration: DeclarationId) -> Option<&str> {
        let data = design.declaration_data(declaration);
        let held = data.parent.is_some_and(|parent| matches!(design.declaration_data(parent).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)));
        if held || !matches!(data.kind, DeclarationKind::Fn(_)) {
            return None;
        }
        data.name.as_ref().map(|name| name.text.as_str())
    }

    /// Whether `function` is written below the namespaces its crate's root holds: in a namespace of one of them, or in a block.
    fn is_nested(design: &Design, function: DeclarationId) -> bool {
        let mut depth = 0;
        let mut at = design.declaration_data(function).parent;
        while let Some(owner) = at {
            depth += 1;
            at = design.declaration_data(owner).parent;
        }
        depth > 2
    }
}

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
        // `a::f` and `b::f` stay two functions, and a function whose name is its own keeps it (`FreeFunctionNames`)
        let DeclarationKind::Impl(owner) = &self.state.design.declaration_data(parent).kind else {
            return self.state.free_function_names.get_or_init(|| FreeFunctionNames::of(self.state.design)).names.get(&function).cloned().unwrap_or(own);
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

    /// The path of the declaration `decl` as the arena names it: its qualified name, prefixed with `std::` when the library
    /// declares it, so a project's own `ops::Add` is not the library's `std::ops::Add`.
    fn declaration_path(&self, decl: DeclarationId) -> String {
        TypeSpelling::Path.declaration(self.state.design, decl).unwrap_or_default()
    }

    /// The name of the closure `closure`, `closure$scaled$0`: the item it is written in, a function by its IR name and any
    /// other by its path (`analog for a::M`), then its place among the closures of the items of that name, in source order.
    /// So two closures have two names, whatever files their items are in.
    pub(in crate::elaboration) fn closure_name(&self, closure: BodyExpressionId) -> String {
        self.state.closure_names.get_or_init(|| self.closure_names()).get(&closure).cloned().unwrap_or_else(|| "closure".to_string())
    }

    /// The name of every closure of the design ([`Elaboration::closure_name`]).
    fn closure_names(&self) -> BTreeMap<BodyExpressionId, String> {
        let design = self.state.design;
        let mut counted: BTreeMap<String, usize> = BTreeMap::new();
        let mut names = BTreeMap::new();
        for closure in (0..design.expression_count() as u32).map(BodyExpressionId) {
            let node = design.expression_node(closure);
            if !matches!(node.kind, BodyExpressionKind::Closure { .. }) {
                continue;
            }
            let owner = match design.declaration_data(node.owner).kind {
                DeclarationKind::Fn(_) => self.impl_qualified_name(node.owner),
                _ => TypeSpelling::Path.qualified(design, node.owner),
            };
            let place = counted.entry(owner.clone()).or_insert(0);
            names.insert(closure, format!("closure${owner}${place}"));
            *place += 1;
        }
        names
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

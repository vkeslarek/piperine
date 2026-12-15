//! The traits and `impl`s of a design as one table (part I §3.1, §3.7): every trait
//! with its items and supertraits, every inherent `impl`, every trait `impl` and every blanket
//! `impl<T: B> Tr for T`. It answers three questions, each by one method: whether an `impl` applies
//! to a type (what method lookup, `lookup.rs`, asks of each `impl`); the implementation of a trait item for a
//! concrete type, the `impl`'s own item or else the trait's default body; and whether a type
//! implements a trait. A blanket `impl` applies to the types its bounds admit, which the table
//! cannot decide alone, so each question that reaches one takes the check of a bound.

use crate::pom::{DeclarationId, DeclarationKind, Design, GenericArgumentNode, GenericArgumentsNode, GenericParamData, LanguageItem, NumberFamily, PomResolution, PrimitiveType, BodyTypeId, BodyTypeKind};

use super::derives::DerivedTrait;
use crate::types::generics::generics::{GenericBound, GenericSignature};
use crate::types::CheckedType;

/// Whether a type satisfies a bound: what a blanket `impl` asks of the type it may apply to.
pub type BoundOracle<'a> = &'a mut dyn FnMut(&CheckedType, &GenericBound) -> bool;

/// What an `impl` is written for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImplTarget {
    /// A struct, an enum or a nature, by its declaration.
    Declared(DeclarationId),
    /// A built-in scalar or `str` (`impl Describe for f64`).
    Primitive(CheckedType),
    /// `UInt<N>` (`signed` false) or `Int<N>` (`signed` true) of any width: `impl<const N: usize> BitAnd<Logic<N>, Logic<N>> for UInt<N>`.
    Integer {
        /// Whether the targeted integer family is signed.
        signed: bool,
    },
    /// `Float<N>` of any of the four widths: `impl<const N: usize> Float<N>`.
    Float,
    /// An array of any element type and length: `impl<T, const N: usize> [T; N]`.
    Array,
    /// Every type that satisfies these bounds (`impl<T: Repr> Known for T`).
    Blanket(Vec<GenericBound>),
    /// A type the table does not index (a tuple, an array, an unresolved name).
    Other,
}

/// One `impl` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplEntry {
    /// The `impl` declaration; its items are its children.
    pub declaration: DeclarationId,
    /// The trait it implements, `None` for an inherent `impl`.
    pub trait_declaration: Option<DeclarationId>,
    /// The arguments the trait is written with, as written (`impl Resolve<Driven> for Wire`).
    pub trait_arguments: Vec<BodyTypeId>,
    /// The library trait of `std` it implements (`Repr`, `PartialEq`, an operator trait), whose meaning the core gives:
    /// the language item of `trait_decl`. `None` for an inherent `impl` and a model's own trait.
    pub language_trait: Option<LanguageItem>,
    /// What it is written for.
    pub target: ImplTarget,
    /// The type a carrier of the nature holds when the `impl` is written for a nature that takes one: `impl Bit` is
    /// `impl Bit<bool>` (§3.1.8), `impl Bit<f64>` the carriers of `f64`. `None` for every other `impl`.
    pub carried: Option<CheckedType>,
    /// The struct or enum a carrier's value must be when the `impl` is written for a nature with one as its argument
    /// (`impl Bit<Logic>`): the declaration of that type. `None` for every other `impl`.
    pub carried_nominal: Option<DeclarationId>,
    /// The shape of the value type a carrier must have when the `impl` is written for a nature whose argument is an array
    /// or a tuple (`impl Bit<[bool; 2]>`): such an `impl` is no `impl` for every carrier of the nature. `None` for every
    /// other `impl`.
    pub carried_shape: Option<CarriedShape>,
}

/// The shape of a value type written as the argument of a nature in an `impl` header, when it is neither a primitive nor a
/// struct or an enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarriedShape {
    /// `[T; N]`.
    Array,
    /// `(A, B)`.
    Tuple,
}

/// Every trait and `impl` of a design.
#[derive(Debug, Clone)]
pub struct ImplTable<'d> {
    design: &'d Design,
    impls: Vec<ImplEntry>,
    traits: Vec<DeclarationId>,
    /// The structs and enums that write `#[derive(Repr)]`: their impl of `Repr` is the derived one (§2 rule 2), which the
    /// table holds beside the written `impl`s so that the lookup finds `encode`, `decode` and `WIDTH` on them.
    derived_repr: Vec<DeclarationId>,
}

impl<'d> ImplTable<'d> {
    /// The table of `design`: its `impl`s in declaration order.
    pub fn new(design: &'d Design) -> ImplTable<'d> {
        let impls = (0..design.declaration_count()).map(|i| DeclarationId(i as u32)).filter_map(|decl| Self::entry(design, decl)).collect();
        let traits = (0..design.declaration_count()).map(|i| DeclarationId(i as u32)).filter(|decl| matches!(design.declaration_data(*decl).kind, DeclarationKind::Trait(_))).collect();
        let derived_repr = (0..design.declaration_count())
            .map(|i| DeclarationId(i as u32))
            .filter(|decl| matches!(design.declaration_data(*decl).kind, DeclarationKind::Struct(_) | DeclarationKind::Enum(_)) && DerivedTrait::is_listed(design, *decl, LanguageItem::Repr))
            .collect();
        ImplTable { design, impls, traits, derived_repr }
    }

    /// The `impl` blocks, in declaration order.
    pub fn impls(&self) -> &[ImplEntry] {
        &self.impls
    }

    /// The functions that implement the function `function` of a library trait (`BitAnd::bitand`, the language item
    /// `item`) in the `impl`s written for `ty` (`impl BitAnd for Logic`), in declaration order: each `impl`'s item of the
    /// function's name (§3.7.4). A blanket `impl` is not asked; none when `std` declares no such function.
    pub fn library_functions(&self, item: LanguageItem, ty: &CheckedType) -> Vec<DeclarationId> {
        let Some(function) = self.design.language_items().declaration(item) else { return Vec::new() };
        let (Some(trait_decl), Some(name)) = (self.design.declaration_data(function).parent, self.design.declaration_data(function).name.as_ref()) else { return Vec::new() };
        let entries = self.impls.iter().filter(|entry| entry.trait_declaration == Some(trait_decl) && !matches!(entry.target, ImplTarget::Blanket(_)) && self.targets(entry, ty));
        entries.filter_map(|entry| self.item(entry.declaration, &name.text)).collect()
    }

    /// Whether a project's `impl PartialEq` for `ty` is the plain `PartialEq<Self, bool>` (H.8): its `Rhs` is the
    /// type itself (or left out) and its `Out` is `bool` (or left out). The derived `==` of a struct holding `ty`
    /// is defined only then.
    pub fn has_plain_partial_eq(&self, ty: &CheckedType) -> bool {
        let is_bool = |argument: &BodyTypeId| self.design.language_items().names(self.design.type_resolution(*argument), LanguageItem::Bool);
        let is_self = |entry: &ImplEntry, argument: &BodyTypeId| match (&entry.target, self.design.type_resolution(*argument)) {
            (ImplTarget::Declared(own), PomResolution::Declaration(named)) => *own == named,
            _ => false,
        };
        self.impls.iter().filter(|entry| entry.language_trait == Some(LanguageItem::PartialEq) && self.targets(entry, ty)).any(|entry| {
            let rhs_is_self = entry.trait_arguments.first().is_none_or(|rhs| is_self(entry, rhs));
            let out_is_bool = entry.trait_arguments.get(1).is_none_or(|out| is_bool(out));
            rhs_is_self && out_is_bool
        })
    }

    /// Whether a project's `impl Default for ty` exists (H.8).
    pub fn has_written_default(&self, ty: &CheckedType) -> bool {
        !self.library_functions(LanguageItem::DefaultFunction, ty).is_empty()
    }

    /// The traits of the design, in declaration order.
    pub fn traits(&self) -> &[DeclarationId] {
        &self.traits
    }

    /// The item of the `impl` `owner` that implements the item `item` of a library trait (`Repr::encode`): the one of the
    /// same name (§3.7.4). `None` when `owner` has none, or `std` declares no such item.
    pub fn library_item(&self, owner: DeclarationId, item: LanguageItem) -> Option<DeclarationId> {
        let declaration = self.design.language_items().declaration(item)?;
        self.item(owner, &self.design.declaration_data(declaration).name.as_ref()?.text)
    }

    /// The item `name` (a function or a constant) among the children of `owner`.
    pub fn item(&self, owner: DeclarationId, name: &str) -> Option<DeclarationId> {
        self.design.declaration_data(owner).children.iter().copied().find(|child| {
            let data = self.design.declaration_data(*child);
            matches!(data.kind, DeclarationKind::Fn(_) | DeclarationKind::Const(_)) && data.name.as_ref().is_some_and(|n| n.text == name)
        })
    }

    /// The implementation of the trait item `trait_item` (a function or a constant of a trait) for
    /// `ty`: the item of the `impl` of that trait for `ty`, else the trait's own when it has a
    /// body or a value. `None` when `ty` does not implement the trait.
    pub fn implementation(&self, trait_item: DeclarationId, ty: &CheckedType, oracle: BoundOracle<'_>) -> Option<DeclarationId> {
        let trait_decl = self.design.declaration_data(trait_item).parent.filter(|parent| matches!(self.design.declaration_data(*parent).kind, DeclarationKind::Trait(_)))?;
        let name = self.design.declaration_data(trait_item).name.as_ref()?.text.clone();
        let Some(entry) = self.impls.iter().find(|entry| entry.trait_declaration == Some(trait_decl) && self.applies(entry, ty, oracle)) else {
            // a derive has no `impl` block: the trait's own function is the derived one
            return self.derives_trait(ty, trait_decl).then_some(trait_item);
        };
        match self.item(entry.declaration, &name) {
            Some(own) => Some(own),
            None if self.has_default(trait_item) => Some(trait_item),
            None => None,
        }
    }

    /// What every `impl` of the trait of `trait_item` gives for it: the `impl`s' own items. A call through a bound
    /// can reach any of them, so the check reaches them all.
    pub fn implementations_of(&self, trait_item: DeclarationId) -> Vec<DeclarationId> {
        let Some(trait_decl) = self.design.declaration_data(trait_item).parent.filter(|parent| matches!(self.design.declaration_data(*parent).kind, DeclarationKind::Trait(_))) else { return Vec::new() };
        let Some(name) = self.design.declaration_data(trait_item).name.as_ref().map(|name| name.text.clone()) else { return Vec::new() };
        self.impls.iter().filter(|entry| entry.trait_declaration == Some(trait_decl)).filter_map(|entry| self.item(entry.declaration, &name)).collect()
    }

    /// The trait the `impl` block `impl_decl` implements, `None` for an inherent `impl` and for anything else.
    pub fn trait_of_impl(&self, impl_decl: DeclarationId) -> Option<DeclarationId> {
        self.impls.iter().find(|entry| entry.declaration == impl_decl).and_then(|entry| entry.trait_declaration)
    }

    /// Whether `ty` implements the trait `trait_decl`, through an `impl` for it or a blanket one.
    pub fn implements(&self, ty: &CheckedType, trait_decl: DeclarationId, oracle: BoundOracle<'_>) -> bool {
        !self.implementing(ty, trait_decl, oracle).is_empty() || self.derives_trait(ty, trait_decl)
    }

    /// Whether `ty` is a struct or an enum that writes `#[derive(Repr)]` and `trait_decl` is `Repr`: its impl is the derived one.
    pub fn derives_trait(&self, ty: &CheckedType, trait_decl: DeclarationId) -> bool {
        let is_repr = self.design.language_items().item(trait_decl) == Some(LanguageItem::Repr);
        is_repr && matches!(ty, CheckedType::Struct(nominal) | CheckedType::Enum(nominal) if self.derived_repr.contains(&nominal.declaration))
    }

    /// The traits `ty` implements by a `#[derive]`, which has no `impl` block: `Repr` for a type that derives it.
    pub fn derived_traits(&self, ty: &CheckedType) -> Vec<DeclarationId> {
        self.design.language_items().declaration(LanguageItem::Repr).filter(|repr| self.derives_trait(ty, *repr)).into_iter().collect()
    }

    /// The `impl`s of the trait `trait_decl` that apply to `ty`, in declaration order: one for each
    /// list of trait arguments the type implements it with (`Resolve<A>` and `Resolve<B>`).
    pub fn implementing(&self, ty: &CheckedType, trait_decl: DeclarationId, oracle: BoundOracle<'_>) -> Vec<&ImplEntry> {
        self.impls.iter().filter(|entry| entry.trait_declaration == Some(trait_decl) && self.applies(entry, ty, oracle)).collect()
    }

    /// The `impl Repr for T` that lays out `ty` by hand (§2 rule 2), if the project writes one: the impls of `std` for the
    /// built-in types are the layouts of §2 rule 1, which the engine moves unchanged.
    pub fn hand_written_repr(&self, ty: &CheckedType) -> Option<&ImplEntry> {
        self.impls.iter().find(|entry| entry.language_trait == Some(LanguageItem::Repr) && !self.design.is_declared_in_std(entry.declaration) && self.targets(entry, ty))
    }

    /// The traits `trait_decl` requires, as written after its name (§3.7.3).
    pub fn supertraits(&self, trait_decl: DeclarationId) -> Vec<DeclarationId> {
        let DeclarationKind::Trait(data) = &self.design.declaration_data(trait_decl).kind else { return Vec::new() };
        data.supertraits
            .iter()
            .filter_map(|path| match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(decl)) if matches!(self.design.declaration_data(decl).kind, DeclarationKind::Trait(_)) => Some(decl),
                _ => None,
            })
            .collect()
    }

    /// Whether the two `impl`s of one trait are written for types that have a type in common: the
    /// same declaration or scalar, or a blanket `impl` whose bounds the other's type satisfies (two
    /// blanket `impl`s always have one, §3.7.6). Their trait arguments are compared by the caller.
    pub fn overlap(&self, first: &ImplEntry, second: &ImplEntry, oracle: BoundOracle<'_>) -> bool {
        match (&first.target, &second.target) {
            (ImplTarget::Blanket(_), ImplTarget::Blanket(_)) => true,
            (ImplTarget::Blanket(bounds), other) | (other, ImplTarget::Blanket(bounds)) => self.representative(other).is_some_and(|ty| bounds.iter().all(|bound| oracle(&ty, bound))),
            (ImplTarget::Declared(first), ImplTarget::Declared(second)) => first == second,
            (ImplTarget::Primitive(first), ImplTarget::Primitive(second)) => first == second,
            (ImplTarget::Integer { signed: first }, ImplTarget::Integer { signed: second }) => first == second,
            (ImplTarget::Float, ImplTarget::Float) | (ImplTarget::Array, ImplTarget::Array) => true,
            _ => false,
        }
    }

    /// A type the target stands for, to ask a blanket `impl`'s bounds of.
    fn representative(&self, target: &ImplTarget) -> Option<CheckedType> {
        match target {
            ImplTarget::Declared(decl) => Some(match self.design.declaration_data(*decl).kind {
                DeclarationKind::Enum(_) => CheckedType::enumeration(*decl),
                DeclarationKind::Nature(_) => CheckedType::Node(*decl),
                DeclarationKind::Module(_) => CheckedType::module(*decl),
                _ => CheckedType::structure(*decl),
            }),
            ImplTarget::Primitive(ty) => Some(ty.clone()),
            ImplTarget::Integer { signed } => Some(if *signed { CheckedType::Integer(1) } else { CheckedType::UnsignedInteger(1) }),
            ImplTarget::Float => Some(CheckedType::F64),
            ImplTarget::Array | ImplTarget::Blanket(_) | ImplTarget::Other => None,
        }
    }

    /// Whether the trait item has a body (a function) or a value (a constant) of its own.
    pub fn has_default(&self, item: DeclarationId) -> bool {
        match &self.design.declaration_data(item).kind {
            DeclarationKind::Fn(data) => data.body.is_some(),
            DeclarationKind::Const(data) => data.value.is_some(),
            _ => false,
        }
    }

    /// Whether `entry` is written for `ty`, its bounds not asked: a blanket `impl` is written for every type.
    pub fn targets(&self, entry: &ImplEntry, ty: &CheckedType) -> bool {
        match (&entry.target, ty) {
            (ImplTarget::Declared(decl), CheckedType::Struct(nominal) | CheckedType::Enum(nominal)) => nominal.declaration == *decl,
            (ImplTarget::Declared(decl), CheckedType::Node(nature)) => nature == decl,
            // a module type is a template of the module (§3.1.4)
            (ImplTarget::Declared(decl), CheckedType::Module(module)) => module.declaration == *decl,
            (ImplTarget::Declared(decl), CheckedType::Carrier { nature, value }) => nature == decl && entry.carried.as_ref().is_none_or(|carried| carried == &**value) && Self::holds_nominal(entry, value) && Self::holds_shape(entry, value),
            (ImplTarget::Primitive(primitive), other) => primitive == other,
            (ImplTarget::Integer { signed: false }, CheckedType::UnsignedInteger(_) | CheckedType::GenericInteger { signed: false, .. }) => true,
            (ImplTarget::Integer { signed: true }, CheckedType::Integer(_) | CheckedType::GenericInteger { signed: true, .. }) => true,
            (ImplTarget::Float, CheckedType::F16 | CheckedType::F32 | CheckedType::F64 | CheckedType::F128 | CheckedType::GenericFloat { .. }) => true,
            (ImplTarget::Array, CheckedType::Array(..)) => true,
            // `Option`, `Range` and `Iterator` are declarations of `std` the checker holds as its own types
            (ImplTarget::Declared(decl), CheckedType::Option(_)) => self.design.language_items().item(*decl) == Some(LanguageItem::Option),
            (ImplTarget::Declared(decl), CheckedType::Range { .. }) => self.design.language_items().item(*decl) == Some(LanguageItem::Range),
            (ImplTarget::Declared(decl), CheckedType::Iterator { .. }) => self.design.language_items().item(*decl) == Some(LanguageItem::Iterator),
            (ImplTarget::Blanket(_), _) => true,
            _ => false,
        }
    }

    /// Whether `entry` applies to `ty`: written for it, or blanket with every bound satisfied.
    pub fn applies(&self, entry: &ImplEntry, ty: &CheckedType, oracle: BoundOracle<'_>) -> bool {
        match &entry.target {
            ImplTarget::Blanket(bounds) => bounds.iter().all(|bound| oracle(ty, bound)),
            _ => self.targets(entry, ty),
        }
    }

    /// The entry of the declaration `decl` when it is an `impl`.
    fn entry(design: &Design, decl: DeclarationId) -> Option<ImplEntry> {
        let DeclarationKind::Impl(data) = &design.declaration_data(decl).kind else { return None };
        let (trait_decl, trait_arguments) = match data.trait_ {
            Some(path) => {
                let segment = design.path_node(path).segments.last()?;
                let arguments = match &segment.arguments {
                    Some(GenericArgumentsNode::Angle { arguments: args, .. }) => args.iter().filter_map(|arg| if let GenericArgumentNode::Type(ty) = arg { Some(*ty) } else { None }).collect(),
                    _ => Vec::new(),
                };
                match segment.resolution {
                    PomResolution::Declaration(trait_decl) if matches!(design.declaration_data(trait_decl).kind, DeclarationKind::Trait(_)) => (Some(trait_decl), arguments),
                    _ => return None,
                }
            }
            None => (None, Vec::new()),
        };
        let language_trait = trait_decl.and_then(|trait_decl| design.language_items().item(trait_decl));
        Some(ImplEntry { declaration: decl, trait_declaration: trait_decl, trait_arguments, language_trait, target: Self::target(design, decl, data.self_value_type), carried: Self::carried(design, data.self_value_type), carried_nominal: Self::carried_nominal(design, data.self_value_type), carried_shape: Self::carried_shape(design, data.self_value_type) })
    }

    /// The type argument `self_ty` writes after a nature that takes one (`Logic` of `Bit<Logic>`), as a path's last segment
    /// resolves it: the nature and the written argument. `None` for a type that is not a nature that takes one.
    fn carried_argument(design: &Design, self_ty: BodyTypeId) -> Option<(DeclarationId, Option<BodyTypeId>)> {
        let BodyTypeKind::Path(path) = &design.type_node(self_ty).kind else { return None };
        let segment = design.path_node(*path).segments.last()?;
        let PomResolution::Declaration(nature) = segment.resolution else { return None };
        if !matches!(design.declaration_data(nature).kind, DeclarationKind::Nature(_)) || design.declaration_data(nature).generics_span.is_none() {
            return None;
        }
        let written = match &segment.arguments {
            Some(GenericArgumentsNode::Angle { arguments: args, .. }) => args.iter().find_map(|arg| if let GenericArgumentNode::Type(ty) = arg { Some(*ty) } else { None }),
            _ => None,
        };
        Some((nature, written))
    }

    /// The value type of the carriers an `impl` for the nature `self_ty` names is written for: the first type
    /// argument when it is a primitive, `bool` when the nature takes one and none is written (§3.1.8). `None` for
    /// a type that is not a nature that takes one.
    fn carried(design: &Design, self_ty: BodyTypeId) -> Option<CheckedType> {
        match Self::carried_argument(design, self_ty)? {
            (_, None) => Some(CheckedType::Bool),
            (nature, Some(ty)) => match Self::target(design, nature, ty) {
                ImplTarget::Primitive(primitive) => Some(primitive),
                _ => None,
            },
        }
    }

    /// The struct or enum the first type argument of the nature `self_ty` names is, when it is one (`Logic` of `Bit<Logic>`).
    fn carried_nominal(design: &Design, self_ty: BodyTypeId) -> Option<DeclarationId> {
        let (nature, written) = Self::carried_argument(design, self_ty)?;
        match Self::target(design, nature, written?) {
            ImplTarget::Declared(declaration) => Some(declaration),
            _ => None,
        }
    }

    /// The shape of the array or tuple the first type argument of the nature `self_ty` is, when it is one.
    fn carried_shape(design: &Design, self_ty: BodyTypeId) -> Option<CarriedShape> {
        let (_, written) = Self::carried_argument(design, self_ty)?;
        match &design.type_node(written?).kind {
            BodyTypeKind::Array { .. } => Some(CarriedShape::Array),
            BodyTypeKind::Tuple(_) => Some(CarriedShape::Tuple),
            _ => None,
        }
    }

    /// Whether the value type `value` of a carrier has the shape `entry` is written for, when it is written for one.
    fn holds_shape(entry: &ImplEntry, value: &CheckedType) -> bool {
        entry.carried_shape.is_none_or(|shape| matches!((shape, value), (CarriedShape::Array, CheckedType::Array(..)) | (CarriedShape::Tuple, CheckedType::Tuple(_))))
    }

    /// Whether the value type `value` of a carrier is the struct or enum `entry` is written for, when it is written for one.
    fn holds_nominal(entry: &ImplEntry, value: &CheckedType) -> bool {
        entry.carried_nominal.is_none_or(|declaration| matches!(value, CheckedType::Struct(nominal) | CheckedType::Enum(nominal) if nominal.declaration == declaration))
    }

    /// What the self type of the `impl` `decl` names.
    fn target(design: &Design, decl: DeclarationId, self_ty: BodyTypeId) -> ImplTarget {
        let path = match &design.type_node(self_ty).kind {
            BodyTypeKind::Path(path) => path,
            BodyTypeKind::Array { .. } => return ImplTarget::Array,
            _ => return ImplTarget::Other,
        };
        match design.path_node(*path).segments.last().map(|segment| segment.resolution) {
            Some(resolution) if let Some(primitive) = design.language_items().primitive(resolution) => match primitive {
                PrimitiveType::Number { family: NumberFamily::Unsigned, width: None } => ImplTarget::Integer { signed: false },
                PrimitiveType::Number { family: NumberFamily::Signed, width: None } => ImplTarget::Integer { signed: true },
                PrimitiveType::Number { family: NumberFamily::Float, width: None } => ImplTarget::Float,
                other => CheckedType::primitive(other).filter(|ty| *ty != CheckedType::Event).map_or(ImplTarget::Other, ImplTarget::Primitive),
            },
            Some(PomResolution::Declaration(target)) => match &design.declaration_data(target).kind {
                DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) if design.declaration_data(target).parent == Some(decl) => ImplTarget::Blanket(bounds.iter().filter_map(|bound| GenericSignature::bound(design, *bound)).collect()),
                DeclarationKind::Struct(_) | DeclarationKind::Enum(_) | DeclarationKind::Nature(_) | DeclarationKind::Module(_) => ImplTarget::Declared(target),
                _ => ImplTarget::Other,
            },
            _ => ImplTarget::Other,
        }
    }
}

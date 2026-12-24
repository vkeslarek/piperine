//! The traits and `impl`s of a design as one table (part I §3.1, §3.7): every trait
//! with its items and supertraits, every inherent `impl`, every trait `impl` and every blanket
//! `impl<T: B> Tr for T`. It answers three questions, each by one method: whether an `impl` applies
//! to a type (what method lookup, `lookup.rs`, asks of each `impl`); the implementation of a trait item for a
//! concrete type, the `impl`'s own item or else the trait's default body; and whether a type
//! implements a trait. A blanket `impl` applies to the types its bounds admit, which the table
//! cannot decide alone, so each question that reaches one takes the check of a bound.

use std::collections::BTreeMap;

use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind, Design, GenericArgumentNode, GenericArgumentsNode, GenericParamData, LanguageItem, NumberFamily, PomResolution, PrimitiveType, BodyTypeId, BodyTypeKind};

use super::carried_value::CarriedShape;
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
    /// A tuple of this many items, of any types: `impl Sum2 for (f64, f64)`. Which item types the `impl` takes is its self
    /// type's to say, read as for an array.
    Tuple(usize),
    /// Every array and tuple, `()` included, whose parts have the trait: the layouts §2 rule 1 gives them, which no `impl` over one
    /// arity could write for a tuple of any.
    Structural,
    /// Every type that satisfies these bounds (`impl<T: Repr> Known for T`).
    Blanket(Vec<GenericBound>),
    /// A type the table does not index (an unresolved name, a form no `impl` names).
    Other,
}

/// One `impl` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplEntry {
    /// The `impl` declaration; its items are its children.
    pub declaration: DeclarationId,
    /// The trait it implements, `None` for an inherent `impl`.
    pub trait_declaration: Option<DeclarationId>,
    /// The arguments the trait is written with, as written, types and constants by position (`impl Resolve<Driven> for
    /// Wire`, `impl A<2, u8> for S`).
    pub trait_arguments: Vec<GenericArgumentNode>,
    /// The library trait of `std` it implements (`Repr`, `PartialEq`, an operator trait), whose meaning the core gives:
    /// the language item of `trait_decl`. `None` for an inherent `impl` and a model's own trait.
    pub language_trait: Option<LanguageItem>,
    /// What it is written for.
    pub target: ImplTarget,
    /// The value type the carriers are that the `impl` is written for, when it is written for a nature that takes one:
    /// `impl Bit` is `impl Bit<bool>` (§3.1.8), `impl Bit<[bool; 2]>` the carriers of two bools. `None` for every other `impl`.
    pub carried: Option<CarriedShape>,
    /// Whether the entry is no `impl` block, so that its items are the trait's own: a `#[derive(..)]`, whose `declaration` is the
    /// struct or enum that writes it (§2 rule 2), or the layout of arrays and tuples, whose `declaration` is the trait.
    pub derived: bool,
}

/// Every trait and `impl` of a design.
#[derive(Debug, Clone)]
pub struct ImplTable<'d> {
    design: &'d Design,
    impls: Vec<ImplEntry>,
    traits: Vec<DeclarationId>,
}

impl<'d> ImplTable<'d> {
    /// The library traits a `#[derive(..)]` gives an `impl` of. The traits of H.8 (`PartialEq`, `Default`, ..) are held by
    /// the checker's own rules of H.8, which a derive of them switches on; `Repr` is the one whose functions a call reaches.
    const DERIVABLE: [LanguageItem; 1] = [LanguageItem::Repr];

    /// The table of `design`: its `impl`s in declaration order.
    pub fn new(design: &'d Design) -> ImplTable<'d> {
        let written = (0..design.declaration_count()).map(|i| DeclarationId(i as u32)).filter_map(|decl| Self::entry(design, decl));
        let derived = (0..design.declaration_count()).map(|i| DeclarationId(i as u32)).flat_map(|decl| Self::derived_entries(design, decl));
        let impls = written.chain(derived).chain(Self::structural_entry(design)).collect();
        let traits = (0..design.declaration_count()).map(|i| DeclarationId(i as u32)).filter(|decl| matches!(design.declaration_data(*decl).kind, DeclarationKind::Trait(_))).collect();
        ImplTable { design, impls, traits }
    }

    /// The `Repr` of an array and of a tuple (§2 rule 1): the layouts of their parts end to end, held by the type whose parts all
    /// have one. An entry like any other, so a bound, `x.encode()`, `Repr::decode` and a carrier all ask one table.
    fn structural_entry(design: &Design) -> Option<ImplEntry> {
        let declaration = design.language_items().declaration(LanguageItem::Repr)?;
        Some(ImplEntry { declaration, trait_declaration: Some(declaration), trait_arguments: Vec::new(), language_trait: Some(LanguageItem::Repr), target: ImplTarget::Structural, carried: None, derived: true })
    }

    /// The impls a struct or an enum gets from its `#[derive(..)]` (§2 rule 2): one entry for each derivable library trait
    /// it lists, owned by the type, whose items are the trait's own. A derive writes no `impl` block, but it is an `impl`
    /// all the same, so lookup, bounds and coherence read it as any other.
    fn derived_entries(design: &Design, decl: DeclarationId) -> Vec<ImplEntry> {
        if !matches!(design.declaration_data(decl).kind, DeclarationKind::Struct(_) | DeclarationKind::Enum(_)) {
            return Vec::new();
        }
        let listed = Self::DERIVABLE.into_iter().filter(|item| DerivedTrait::is_listed(design, decl, *item));
        listed.filter_map(|item| design.language_items().declaration(item).map(|trait_decl| (item, trait_decl))).map(|(item, trait_decl)| ImplEntry { declaration: decl, trait_declaration: Some(trait_decl), trait_arguments: Vec::new(), language_trait: Some(item), target: ImplTarget::Declared(decl), carried: None, derived: true }).collect()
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

    /// Whether a project's `impl` of the trait of H.8 `item` for `ty` is the plain one a bound `T: Tr` asks (H.8):
    /// `PartialEq<Self, bool>`, `PartialOrd<Self>`, a trait with no argument as written: its `Rhs` is the type itself (or left
    /// out) and its `Out` is `bool` (or left out). The derived `==` of a struct holding `ty` is defined only then, and a
    /// written impl satisfies the bound as a derive does.
    pub fn has_plain_impl(&self, item: LanguageItem, ty: &CheckedType) -> bool {
        let is_bool = |argument: &GenericArgumentNode| matches!(argument, GenericArgumentNode::Type(ty) if self.design.language_items().names(self.design.type_resolution(*ty), LanguageItem::Bool));
        let is_self = |entry: &ImplEntry, argument: &GenericArgumentNode| match (&entry.target, argument) {
            (ImplTarget::Declared(own), GenericArgumentNode::Type(ty)) => self.design.type_resolution(*ty) == PomResolution::Declaration(*own),
            _ => false,
        };
        self.impls.iter().filter(|entry| entry.language_trait == Some(item) && self.targets(entry, ty)).any(|entry| {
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
        self.implementations(trait_item, ty, oracle).into_iter().next().map(|(_, item)| item)
    }

    /// What each `impl` of the trait of `trait_item` that applies to `ty` gives for it, in declaration order, with the `impl`:
    /// its own item, else the trait's default (a derive's is the trait's own function). Two `impl`s of one trait with other
    /// arguments (`impl A<2, u8> for S`, `impl A<3, u8> for S`) give two, even when both take the default.
    pub fn implementations(&self, trait_item: DeclarationId, ty: &CheckedType, oracle: BoundOracle<'_>) -> Vec<(DeclarationId, DeclarationId)> {
        let Some(trait_decl) = self.design.declaration_data(trait_item).parent.filter(|parent| matches!(self.design.declaration_data(*parent).kind, DeclarationKind::Trait(_))) else { return Vec::new() };
        let Some(name) = self.design.declaration_data(trait_item).name.as_ref().map(|name| name.text.clone()) else { return Vec::new() };
        let applying: Vec<&ImplEntry> = self.impls.iter().filter(|entry| entry.trait_declaration == Some(trait_decl) && self.applies(entry, ty, oracle)).collect();
        let given = |entry: &ImplEntry| match self.item(entry.declaration, &name) {
            // a derive has no items of its own: the trait's own function is the derived one
            _ if entry.derived => Some(trait_item),
            Some(own) => Some(own),
            None if self.has_default(trait_item) => Some(trait_item),
            None => None,
        };
        applying.into_iter().filter_map(|entry| given(entry).map(|item| (entry.declaration, item))).collect()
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
        !self.implementing(ty, trait_decl, oracle).is_empty()
    }

    /// The `impl`s of the trait `trait_decl` that apply to `ty`, in declaration order: one for each
    /// list of trait arguments the type implements it with (`Resolve<A>` and `Resolve<B>`).
    pub fn implementing(&self, ty: &CheckedType, trait_decl: DeclarationId, oracle: BoundOracle<'_>) -> Vec<&ImplEntry> {
        self.impls.iter().filter(|entry| entry.trait_declaration == Some(trait_decl) && self.applies(entry, ty, oracle)).collect()
    }

    /// The `impl Repr for T` that lays out `ty` by hand (§2 rule 2), if the project writes one: the impls of `std` for the
    /// built-in types are the layouts of §2 rule 1, which the engine moves unchanged.
    pub fn hand_written_repr(&self, ty: &CheckedType) -> Option<&ImplEntry> {
        self.impls.iter().find(|entry| entry.language_trait == Some(LanguageItem::Repr) && !entry.derived && !self.design.is_declared_in_std(entry.declaration) && self.targets(entry, ty))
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
            (ImplTarget::Tuple(first), ImplTarget::Tuple(second)) => first == second,
            (ImplTarget::Structural, ImplTarget::Array | ImplTarget::Tuple(_)) | (ImplTarget::Array | ImplTarget::Tuple(_), ImplTarget::Structural) => true,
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
            ImplTarget::Array | ImplTarget::Tuple(_) | ImplTarget::Structural | ImplTarget::Blanket(_) | ImplTarget::Other => None,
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
            (ImplTarget::Declared(decl), CheckedType::Carrier { nature, value }) => nature == decl && entry.carried.as_ref().is_none_or(|carried| carried.holds(value)),
            // an integer literal whose sign nothing fixed may be any integer type: each `impl` for one is a candidate the choice
            // weighs (§1.4.2)
            (ImplTarget::Primitive(primitive), CheckedType::OpenInteger(_)) => primitive.is_integer(),
            (ImplTarget::Integer { .. }, CheckedType::OpenInteger(_)) => true,
            (ImplTarget::Primitive(primitive), other) => primitive == other,
            (ImplTarget::Integer { signed: false }, CheckedType::UnsignedInteger(_) | CheckedType::GenericInteger { signed: false, .. }) => true,
            (ImplTarget::Integer { signed: true }, CheckedType::Integer(_) | CheckedType::GenericInteger { signed: true, .. }) => true,
            (ImplTarget::Float, CheckedType::F16 | CheckedType::F32 | CheckedType::F64 | CheckedType::F128 | CheckedType::GenericFloat { .. }) => true,
            (ImplTarget::Array, CheckedType::Array(..)) => true,
            (ImplTarget::Tuple(arity), CheckedType::Tuple(items)) => items.len() == *arity,
            (ImplTarget::Structural, CheckedType::Array(..) | CheckedType::Tuple(_) | CheckedType::Unit) => true,
            // `Range` and `Iterator` are declarations of `std` the checker holds as its own types
            (ImplTarget::Declared(decl), CheckedType::Range { .. }) => self.design.language_items().item(*decl) == Some(LanguageItem::Range),
            (ImplTarget::Declared(decl), CheckedType::Iterator { .. }) => self.design.language_items().item(*decl) == Some(LanguageItem::Iterator),
            (ImplTarget::Blanket(_), _) => true,
            _ => false,
        }
    }

    /// Whether `entry` applies to `ty`: written for it, or blanket with every bound satisfied; the layout of arrays and tuples
    /// applies to one whose every part has a `Repr`, which is the bound `Repr` on the type itself.
    pub fn applies(&self, entry: &ImplEntry, ty: &CheckedType, oracle: BoundOracle<'_>) -> bool {
        match &entry.target {
            ImplTarget::Blanket(bounds) => bounds.iter().all(|bound| oracle(ty, bound)),
            ImplTarget::Structural => self.targets(entry, ty) && oracle(ty, &GenericBound::Repr),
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
                    Some(GenericArgumentsNode::Angle { arguments: args, .. }) => args.clone(),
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
        Some(ImplEntry { declaration: decl, trait_declaration: trait_decl, trait_arguments, language_trait, target: Self::target(design, decl, data.self_value_type), carried: Self::carried(design, data.self_value_type), derived: false })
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

    /// Whether the `impl` `implementation`, written for a nature, is written for the carriers of it that hold `value`: every
    /// carrier of a nature with no parameter, those of the argument it writes for one that takes a type.
    pub(in crate::types) fn carries(&self, implementation: DeclarationId, value: &CheckedType) -> bool {
        let Some(entry) = self.impls.iter().find(|entry| entry.declaration == implementation && !entry.derived) else { return false };
        entry.carried.as_ref().is_none_or(|carried| carried.holds(value))
    }

    /// The design the table is of.
    pub(in crate::types) fn design(&self) -> &'d Design {
        self.design
    }

    /// The array lengths the headers write as an expression, which [`ImplTable::with_lengths`] gives their numbers.
    pub(in crate::types) fn written_lengths(&self) -> Vec<BodyExpressionId> {
        let mut lengths = Vec::new();
        self.impls.iter().filter_map(|entry| entry.carried.as_ref()).for_each(|carried| carried.written_lengths(&mut lengths));
        lengths
    }

    /// This table with each array length a header writes as an expression read as the number `numbers` gives it.
    pub(in crate::types) fn with_lengths(&self, numbers: &BTreeMap<BodyExpressionId, u128>) -> ImplTable<'d> {
        let mut table = self.clone();
        table.impls.iter_mut().filter_map(|entry| entry.carried.as_mut()).for_each(|carried| carried.give_lengths(numbers));
        table
    }

    /// The value type of the carriers an `impl` for the nature `self_ty` names is written for: the first type argument as
    /// written, `bool` when the nature takes one and none is written (§3.1.8). `None` for a type that is not a nature that
    /// takes one.
    fn carried(design: &Design, self_ty: BodyTypeId) -> Option<CarriedShape> {
        match Self::carried_argument(design, self_ty)? {
            (_, None) => Some(CarriedShape::Primitive(CheckedType::Bool)),
            (_, Some(written)) => Some(CarriedShape::of(design, written)),
        }
    }

    /// What the self type of the `impl` `decl` names.
    fn target(design: &Design, decl: DeclarationId, self_ty: BodyTypeId) -> ImplTarget {
        let path = match &design.type_node(self_ty).kind {
            BodyTypeKind::Path(path) => path,
            BodyTypeKind::Array { .. } => return ImplTarget::Array,
            BodyTypeKind::Tuple(items) => return ImplTarget::Tuple(items.len()),
            // `T?` is `Option<T>` in every type position (Appendix B, `type`)
            BodyTypeKind::Optional(_) => return design.language_items().optional_type_declaration().map_or(ImplTarget::Other, ImplTarget::Declared),
            _ => return ImplTarget::Other,
        };
        // an alias heading an `impl` is its module (§8.6.11)
        let written = design.path_node(*path).segments.last().map(|segment| match segment.resolution {
            PomResolution::Declaration(alias) if matches!(design.declaration_data(alias).kind, DeclarationKind::Alias(_)) => design.type_resolution(self_ty),
            resolution => resolution,
        });
        match written {
            Some(resolution) if let Some(primitive) = design.language_items().primitive(resolution) => match primitive {
                PrimitiveType::Number { family: NumberFamily::Unsigned, width: None } => ImplTarget::Integer { signed: false },
                PrimitiveType::Number { family: NumberFamily::Signed, width: None } => ImplTarget::Integer { signed: true },
                PrimitiveType::Number { family: NumberFamily::Float, width: None } => ImplTarget::Float,
                other => CheckedType::primitive(other).map_or(ImplTarget::Other, ImplTarget::Primitive),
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

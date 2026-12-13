//! Handles over value items: `Const` here; functions, structs, enums, traits,
//! impls and imports as the item tasks add them.

use super::body::{ReflectedBlock, ReflectedExpression, ReflectedPath, SourceFile, ReflectedType};
use super::{Declaration, Reflect};
use crate::pom::body::{Literal, LiteralKind};
use crate::pom::declaration::{NamespaceData, NamespaceOrigin, ConstData, DeclarationKind, Direction, FieldData, DeclaredFieldsForm, FnData, FnParamData, GenericParamData, ImplData, StructData, TraitData, UseData, UseTreeNode, DeclaredVariantData};

/// `const NAME: ty = value;`
#[derive(Clone, Copy)]
pub struct Const<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Const<'d> {
    /// Returns the constant data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d ConstData {
        match self.declaration.kind() {
            DeclarationKind::Const(c) => c,
            // `Declaration::as_const` only builds this handle over a constant.
            _ => unreachable!("Const handle over a non-constant declaration"),
        }
    }

    /// The constant's declared type.
    pub fn value_type(self) -> ReflectedType<'d> {
        self.declaration.design().value_type(self.data().value_type)
    }

    /// The value expression; none for a trait's constant declaration.
    pub fn value(self) -> Option<ReflectedExpression<'d>> {
        self.data().value.map(|v| self.declaration.design().expression(v))
    }
}

impl<'d> Reflect<'d> for Const<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl PartialEq for Const<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl std::fmt::Debug for Const<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Const({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    /// Returns a constant handle if this declaration is a constant.
    pub fn as_const(self) -> Option<Const<'d>> {
        matches!(self.kind(), DeclarationKind::Const(_)).then_some(Const { declaration: self })
    }
}

/// `fn name<..>(params) -> ret where cond { body }`
#[derive(Clone, Copy)]
pub struct ReflectedFunction<'d> {
    declaration: Declaration<'d>,
}

impl<'d> ReflectedFunction<'d> {
    /// Returns the function data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d FnData {
        match self.declaration.kind() {
            DeclarationKind::Fn(f) => f,
            // `Declaration::as_function` only builds this handle over a function.
            _ => unreachable!("Function handle over a non-function declaration"),
        }
    }

    /// Whether the function was declared `const`.
    pub fn is_const(self) -> bool {
        self.data().is_const
    }

    /// The ABI string of `extern "C" fn`, without quotes.
    pub fn abi(self) -> Option<&'d str> {
        match &self.data().abi {
            Some(l) => match &l.kind {
                LiteralKind::Str { text, .. } => Some(text.as_str()),
                _ => None,
            },
            None => None,
        }
    }

    /// Is this an `extern "intrinsic" fn`: an item the engine implements, declared only in the crate `std`?
    pub fn is_intrinsic(self) -> bool {
        self.data().abi.as_ref().is_some_and(Literal::is_intrinsic_abi)
    }

    /// The function's generic parameters in source order.
    pub fn generics(self) -> Vec<ReflectedGenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The parameters in source order; a method's `self` comes first.
    pub fn params(self) -> Vec<ReflectedFnParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_fn_param()).collect()
    }

    /// The explicitly declared return type, if present.
    pub fn return_type(self) -> Option<ReflectedType<'d>> {
        self.data().return_type.map(|t| self.declaration.design().value_type(t))
    }

    /// The `where` condition.
    pub fn where_clause(self) -> Option<ReflectedExpression<'d>> {
        self.data().where_.map(|e| self.declaration.design().expression(e))
    }

    /// The body block; none for a declaration ending in `;`. The raw block is
    /// [`ReflectedBlock::node`].
    pub fn body(self) -> Option<ReflectedBlock<'d>> {
        self.data().body.as_ref().map(|b| ReflectedBlock::new(self.declaration.design(), b))
    }
}

/// One parameter of a function.
#[derive(Clone, Copy)]
pub struct ReflectedFnParam<'d> {
    declaration: Declaration<'d>,
}

impl<'d> ReflectedFnParam<'d> {
    /// Returns the parameter data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d FnParamData {
        match self.declaration.kind() {
            DeclarationKind::FnParam(p) => p,
            _ => unreachable!("FnParam handle over a non-parameter declaration"),
        }
    }

    /// Whether this parameter is the `self` receiver.
    pub fn is_self(self) -> bool {
        matches!(self.data(), FnParamData::SelfValue)
    }

    /// The declared type; none for `self` and for a malformed parameter.
    pub fn value_type(self) -> Option<ReflectedType<'d>> {
        match self.data() {
            FnParamData::Named { value_type: ty } | FnParamData::Variadic { value_type: ty } => Some(self.declaration.design().value_type(*ty)),
            FnParamData::SelfValue | FnParamData::Error => None,
        }
    }
}

/// `<T: Bound = Default>` or `<const N: u32 = 4>`.
#[derive(Clone, Copy)]
pub struct ReflectedGenericParam<'d> {
    declaration: Declaration<'d>,
}

impl<'d> ReflectedGenericParam<'d> {
    /// Returns the generic parameter data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d GenericParamData {
        match self.declaration.kind() {
            DeclarationKind::GenericParam(g) => g,
            _ => unreachable!("GenericParam handle over a non-generic declaration"),
        }
    }

    /// Whether this is a const parameter rather than a type parameter.
    pub fn is_const(self) -> bool {
        matches!(self.data(), GenericParamData::Const { .. })
    }

    /// The bounds of a type parameter, in source order.
    pub fn bounds(self) -> Vec<ReflectedPath<'d>> {
        match self.data() {
            GenericParamData::Type { bounds, .. } => bounds.iter().map(|b| self.declaration.design().path(*b)).collect(),
            GenericParamData::Const { .. } => Vec::new(),
        }
    }

    /// The type of a const parameter.
    pub fn const_type(self) -> Option<ReflectedType<'d>> {
        match self.data() {
            GenericParamData::Const { value_type: ty, .. } => Some(self.declaration.design().value_type(*ty)),
            GenericParamData::Type { .. } => None,
        }
    }

    /// The default of a const parameter.
    pub fn default_value(self) -> Option<ReflectedExpression<'d>> {
        match self.data() {
            GenericParamData::Const { default, .. } => default.map(|e| self.declaration.design().expression(e)),
            GenericParamData::Type { .. } => None,
        }
    }
}

impl<'d> Reflect<'d> for ReflectedFunction<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for ReflectedFnParam<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for ReflectedGenericParam<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl PartialEq for ReflectedFunction<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for ReflectedFnParam<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for ReflectedGenericParam<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl std::fmt::Debug for ReflectedFunction<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Function({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for ReflectedFnParam<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ReflectedFnParam({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for ReflectedGenericParam<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GenericParam({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    /// Returns a function handle if this declaration is a function.
    pub fn as_function(self) -> Option<ReflectedFunction<'d>> {
        matches!(self.kind(), DeclarationKind::Fn(_)).then_some(ReflectedFunction { declaration: self })
    }

    /// Returns a function parameter handle if this declaration is a function parameter.
    pub fn as_fn_param(self) -> Option<ReflectedFnParam<'d>> {
        matches!(self.kind(), DeclarationKind::FnParam(_)).then_some(ReflectedFnParam { declaration: self })
    }

    /// Returns a generic parameter handle if this declaration is a generic parameter.
    pub fn as_generic_param(self) -> Option<ReflectedGenericParam<'d>> {
        matches!(self.kind(), DeclarationKind::GenericParam(_)).then_some(ReflectedGenericParam { declaration: self })
    }
}

/// `struct S<..> { fields }`
#[derive(Clone, Copy)]
pub struct Struct<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Struct<'d> {
    /// Returns the struct data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d StructData {
        match self.declaration.kind() {
            DeclarationKind::Struct(s) => s,
            _ => unreachable!("Struct handle over a non-struct declaration"),
        }
    }

    /// Named, tuple or unit, as written.
    pub fn form(self) -> DeclaredFieldsForm {
        self.data().form
    }

    /// Whether the struct is `extern "intrinsic"`: a type of `std` whose layout the core provides (§3 rule 10).
    pub fn is_intrinsic(self) -> bool {
        self.data().is_intrinsic()
    }

    /// Whether the struct is a bundle; none until classification.
    pub fn bundle(self) -> Option<bool> {
        self.data().bundle
    }

    /// Whether a field is a carrier, an array of carriers or a bundle.
    pub fn is_bundle(self) -> bool {
        self.data().bundle == Some(true)
    }

    /// The struct's generic parameters in source order.
    pub fn generics(self) -> Vec<ReflectedGenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The struct's fields in source order.
    pub fn fields(self) -> Vec<ReflectedField<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_field()).collect()
    }

    /// The `impl` blocks written for this struct, inherent and trait impls,
    /// in source order.
    pub fn impls(self) -> Vec<Impl<'d>> {
        self.declaration.impl_blocks()
    }

    /// The function called `name` in one of [`Struct::impls`].
    pub fn method(self, name: &str) -> Option<ReflectedFunction<'d>> {
        Impl::method_named(self.impls(), name)
    }
}

/// A field of a struct or of a variant.
#[derive(Clone, Copy)]
pub struct ReflectedField<'d> {
    declaration: Declaration<'d>,
}

impl<'d> ReflectedField<'d> {
    /// Returns the field data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d FieldData {
        match self.declaration.kind() {
            DeclarationKind::Field(f) => f,
            _ => unreachable!("Field handle over a non-field declaration"),
        }
    }

    /// The field's declared direction, if present.
    pub fn direction(self) -> Option<Direction> {
        self.data().direction
    }

    /// The field's declared type.
    pub fn value_type(self) -> ReflectedType<'d> {
        self.declaration.design().value_type(self.data().value_type)
    }

    /// The initial value written after the field, `= value`.
    pub fn initial_value(self) -> Option<ReflectedExpression<'d>> {
        self.data().initial_value.map(|init| self.declaration.design().expression(init))
    }
}

/// `enum E<..> { variants }`
#[derive(Clone, Copy)]
pub struct Enum<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Enum<'d> {
    /// The `impl` blocks written for this enum, inherent and trait impls,
    /// in source order.
    pub fn impls(self) -> Vec<Impl<'d>> {
        self.declaration.impl_blocks()
    }

    /// The function called `name` in one of [`Enum::impls`].
    pub fn method(self, name: &str) -> Option<ReflectedFunction<'d>> {
        Impl::method_named(self.impls(), name)
    }

    /// The enum's generic parameters in source order.
    pub fn generics(self) -> Vec<ReflectedGenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The enum's variants in source order.
    pub fn variants(self) -> Vec<ReflectedVariant<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_variant()).collect()
    }
}

/// A variant of an enum.
#[derive(Clone, Copy)]
pub struct ReflectedVariant<'d> {
    declaration: Declaration<'d>,
}

impl<'d> ReflectedVariant<'d> {
    /// Returns the variant data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d DeclaredVariantData {
        match self.declaration.kind() {
            DeclarationKind::Variant(v) => v,
            _ => unreachable!("Variant handle over a non-variant declaration"),
        }
    }

    /// The variant's named, tuple or unit form, as written.
    pub fn form(self) -> DeclaredFieldsForm {
        self.data().form
    }

    /// The variant's fields in source order.
    pub fn fields(self) -> Vec<ReflectedField<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_field()).collect()
    }

    /// The `= value` after the variant.
    pub fn discriminant(self) -> Option<ReflectedExpression<'d>> {
        self.data().discriminant.map(|e| self.declaration.design().expression(e))
    }
}

impl<'d> Reflect<'d> for Struct<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for ReflectedField<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for Enum<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for ReflectedVariant<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl PartialEq for Struct<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for ReflectedField<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for Enum<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for ReflectedVariant<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl std::fmt::Debug for Struct<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Struct({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for ReflectedField<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Field({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for Enum<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Enum({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for ReflectedVariant<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Variant({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    /// Returns a struct handle if this declaration is a struct.
    pub fn as_struct(self) -> Option<Struct<'d>> {
        matches!(self.kind(), DeclarationKind::Struct(_)).then_some(Struct { declaration: self })
    }

    /// Returns a field handle if this declaration is a field.
    pub fn as_field(self) -> Option<ReflectedField<'d>> {
        matches!(self.kind(), DeclarationKind::Field(_)).then_some(ReflectedField { declaration: self })
    }

    /// Returns an enum handle if this declaration is an enum.
    pub fn as_enum(self) -> Option<Enum<'d>> {
        matches!(self.kind(), DeclarationKind::Enum(_)).then_some(Enum { declaration: self })
    }

    /// Returns a variant handle if this declaration is an enum variant.
    pub fn as_variant(self) -> Option<ReflectedVariant<'d>> {
        matches!(self.kind(), DeclarationKind::Variant(_)).then_some(ReflectedVariant { declaration: self })
    }
}

/// `trait Name<..>: Super { items }`
#[derive(Clone, Copy)]
pub struct ReflectedTrait<'d> {
    declaration: Declaration<'d>,
}

impl<'d> ReflectedTrait<'d> {
    /// The `impl Trait for Type` blocks of this trait, in source order.
    pub fn impls(self) -> Vec<Impl<'d>> {
        let design = self.declaration.design();
        design
            .impls_in_order()
            .into_iter()
            .filter_map(|i| Declaration::new(design, i).as_impl())
            .filter(|i| i.trait_path().is_some_and(|p| p.resolution() == crate::pom::resolution::PomResolution::Declaration(self.declaration.id())))
            .collect()
    }

    /// Returns the trait data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d TraitData {
        match self.declaration.kind() {
            DeclarationKind::Trait(t) => t,
            _ => unreachable!("Trait handle over a non-trait declaration"),
        }
    }

    /// The trait's generic parameters in source order.
    pub fn generics(self) -> Vec<ReflectedGenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The ABI string of `extern "intrinsic" trait`, without quotes.
    pub fn abi(self) -> Option<&'d str> {
        match &self.data().abi {
            Some(Literal { kind: LiteralKind::Str { text, .. }, .. }) => Some(text.as_str()),
            _ => None,
        }
    }

    /// Whether the trait is `extern "intrinsic"`: a trait of `std` the core provides (§3 rule 10).
    pub fn is_intrinsic(self) -> bool {
        self.data().abi.as_ref().is_some_and(Literal::is_intrinsic_abi)
    }

    /// The declared supertrait paths in source order.
    pub fn supertraits(self) -> Vec<ReflectedPath<'d>> {
        self.data().supertraits.iter().map(|p| self.declaration.design().path(*p)).collect()
    }

    /// The functions and constants, in source order.
    pub fn items(self) -> Vec<Declaration<'d>> {
        self.declaration.children().into_iter().filter(|c| !matches!(c.kind(), DeclarationKind::GenericParam(_))).collect()
    }
}

/// `impl<..> Trait for Type { items }`
#[derive(Clone, Copy)]
pub struct Impl<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Impl<'d> {
    /// The function called `name` in any of `impls`, in source order.
    pub(super) fn method_named(impls: Vec<Impl<'d>>, name: &str) -> Option<ReflectedFunction<'d>> {
        impls.into_iter().flat_map(|i| i.items()).filter_map(Declaration::as_function).find(|f| f.name() == Some(name))
    }

    /// Returns the impl data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d ImplData {
        match self.declaration.kind() {
            DeclarationKind::Impl(i) => i,
            _ => unreachable!("Impl handle over a non-impl declaration"),
        }
    }

    /// The impl's generic parameters in source order.
    pub fn generics(self) -> Vec<ReflectedGenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The trait of `impl Trait for Type`; none for an inherent impl.
    pub fn trait_path(self) -> Option<ReflectedPath<'d>> {
        self.data().trait_.map(|p| self.declaration.design().path(p))
    }

    /// The type for which this impl is written.
    pub fn self_value_type(self) -> ReflectedType<'d> {
        self.declaration.design().value_type(self.data().self_value_type)
    }

    /// The functions and constants, in source order.
    pub fn items(self) -> Vec<Declaration<'d>> {
        self.declaration.children().into_iter().filter(|c| !matches!(c.kind(), DeclarationKind::GenericParam(_))).collect()
    }
}

impl<'d> Reflect<'d> for ReflectedTrait<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for Impl<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl PartialEq for ReflectedTrait<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for Impl<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl std::fmt::Debug for ReflectedTrait<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Trait({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for Impl<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Impl({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    /// Returns a trait handle if this declaration is a trait.
    pub fn as_trait(self) -> Option<ReflectedTrait<'d>> {
        matches!(self.kind(), DeclarationKind::Trait(_)).then_some(ReflectedTrait { declaration: self })
    }

    /// Returns an impl handle if this declaration is an impl block.
    pub fn as_impl(self) -> Option<Impl<'d>> {
        matches!(self.kind(), DeclarationKind::Impl(_)).then_some(Impl { declaration: self })
    }
}

/// `use a::{b, c as d};`
#[derive(Clone, Copy)]
pub struct Use<'d> {
    declaration: Declaration<'d>,
}

/// One flattened leaf of a `use` tree.
#[derive(Clone, Copy, Debug)]
pub struct ImportRef<'d> {
    /// The imported path.
    pub path: ReflectedPath<'d>,
    /// The authored alias, if any.
    pub alias: Option<&'d str>,
    /// Whether the leaf imports all names with `*`.
    pub glob: bool,
}

impl<'d> Use<'d> {
    /// Returns the use data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d UseData {
        match self.declaration.kind() {
            DeclarationKind::Use(u) => u,
            _ => unreachable!("Use handle over a non-use declaration"),
        }
    }

    /// The tree as written.
    pub fn tree(self) -> &'d UseTreeNode {
        &self.data().tree
    }

    /// One entry per leaf, in source order.
    pub fn imports(self) -> Vec<ImportRef<'d>> {
        self.data()
            .imports
            .iter()
            .map(|i| ImportRef {
                path: self.declaration.design().path(i.path),
                alias: i.alias.as_ref().map(|a| a.text.as_str()),
                glob: i.glob,
            })
            .collect()
    }
}

impl<'d> Reflect<'d> for Use<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl PartialEq for Use<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl std::fmt::Debug for Use<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Use({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    /// Returns a use handle if this declaration is a use item.
    pub fn as_use(self) -> Option<Use<'d>> {
        matches!(self.kind(), DeclarationKind::Use(_)).then_some(Use { declaration: self })
    }
}

/// A namespace: a file's top, `mod a { }` or `mod a;`.
#[derive(Clone, Copy)]
pub struct Namespace<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Namespace<'d> {
    /// Returns the namespace data guaranteed by this handle's declaration kind.
    fn data(self) -> &'d NamespaceData {
        match self.declaration.kind() {
            DeclarationKind::Namespace(n) => n,
            _ => unreachable!("Namespace handle over a non-namespace declaration"),
        }
    }

    /// How this namespace was declared or loaded.
    pub fn origin(self) -> &'d NamespaceOrigin {
        &self.data().origin
    }

    /// Every declaration directly inside, in source order.
    pub fn items(self) -> Vec<Declaration<'d>> {
        self.declaration.children()
    }

    /// The namespaces directly inside, in source order.
    pub fn submodules(self) -> Vec<Namespace<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_namespace()).collect()
    }

    /// The file this namespace is the top of: a file's root namespace, or the
    /// file `mod a;` loaded. None for an inline module and for a `mod a;`
    /// whose file was not loaded.
    pub fn source_file(self) -> Option<SourceFile<'d>> {
        match self.origin() {
            NamespaceOrigin::Root => Some(self.file()),
            NamespaceOrigin::External { file } => file.map(|f| SourceFile::new(self.declaration.design(), f)),
            NamespaceOrigin::Inline => None,
        }
    }
}

impl<'d> Reflect<'d> for Namespace<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl PartialEq for Namespace<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl std::fmt::Debug for Namespace<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Namespace({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    /// Returns a namespace handle if this declaration is a namespace.
    pub fn as_namespace(self) -> Option<Namespace<'d>> {
        matches!(self.kind(), DeclarationKind::Namespace(_)).then_some(Namespace { declaration: self })
    }
}

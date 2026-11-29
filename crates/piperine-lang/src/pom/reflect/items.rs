//! Handles over value items: `Const` here; functions, structs, enums, traits,
//! impls and imports as the item tasks add them.

use super::body::{Block, ReflectedExpression, Path, SourceFile, Type};
use super::{Declaration, Reflect};
use crate::pom::body::{Literal, LiteralKind};
use crate::pom::decl::{NamespaceData, NamespaceOrigin, ConstData, DeclarationKind, Direction, FieldData, FieldsForm, FnData, FnParamData, GenericParamData, ImplData, StructData, TraitData, UseData, UseTreeNode, VariantData};

/// `const NAME: ty = value;`
#[derive(Clone, Copy)]
pub struct Const<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Const<'d> {
    fn data(self) -> &'d ConstData {
        match self.declaration.kind() {
            DeclarationKind::Const(c) => c,
            // `Declaration::as_const` only builds this handle over a constant.
            _ => unreachable!("Const handle over a non-constant declaration"),
        }
    }

    pub fn value_type(self) -> Type<'d> {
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
    pub fn as_const(self) -> Option<Const<'d>> {
        matches!(self.kind(), DeclarationKind::Const(_)).then_some(Const { declaration: self })
    }
}

/// `fn name<..>(params) -> ret where cond { body }`
#[derive(Clone, Copy)]
pub struct Function<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Function<'d> {
    fn data(self) -> &'d FnData {
        match self.declaration.kind() {
            DeclarationKind::Fn(f) => f,
            // `Declaration::as_function` only builds this handle over a function.
            _ => unreachable!("Function handle over a non-function declaration"),
        }
    }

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

    pub fn generics(self) -> Vec<GenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The parameters in source order; a method's `self` comes first.
    pub fn params(self) -> Vec<FnParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_fn_param()).collect()
    }

    pub fn return_type(self) -> Option<Type<'d>> {
        self.data().return_type.map(|t| self.declaration.design().value_type(t))
    }

    /// The `where` condition.
    pub fn where_clause(self) -> Option<ReflectedExpression<'d>> {
        self.data().where_.map(|e| self.declaration.design().expression(e))
    }

    /// The body block; none for a declaration ending in `;`. The raw block is
    /// [`Block::node`].
    pub fn body(self) -> Option<Block<'d>> {
        self.data().body.as_ref().map(|b| Block::new(self.declaration.design(), b))
    }
}

/// One parameter of a function.
#[derive(Clone, Copy)]
pub struct FnParam<'d> {
    declaration: Declaration<'d>,
}

impl<'d> FnParam<'d> {
    fn data(self) -> &'d FnParamData {
        match self.declaration.kind() {
            DeclarationKind::FnParam(p) => p,
            _ => unreachable!("FnParam handle over a non-parameter declaration"),
        }
    }

    pub fn is_self(self) -> bool {
        matches!(self.data(), FnParamData::SelfValue)
    }

    /// The declared type; none for `self` and for a malformed parameter.
    pub fn value_type(self) -> Option<Type<'d>> {
        match self.data() {
            FnParamData::Named { value_type: ty } | FnParamData::Variadic { value_type: ty } => Some(self.declaration.design().value_type(*ty)),
            FnParamData::SelfValue | FnParamData::Error => None,
        }
    }
}

/// `<T: Bound = Default>` or `<const N: u32 = 4>`.
#[derive(Clone, Copy)]
pub struct GenericParam<'d> {
    declaration: Declaration<'d>,
}

impl<'d> GenericParam<'d> {
    fn data(self) -> &'d GenericParamData {
        match self.declaration.kind() {
            DeclarationKind::GenericParam(g) => g,
            _ => unreachable!("GenericParam handle over a non-generic declaration"),
        }
    }

    pub fn is_const(self) -> bool {
        matches!(self.data(), GenericParamData::Const { .. })
    }

    /// The bounds of a type parameter, in source order.
    pub fn bounds(self) -> Vec<Path<'d>> {
        match self.data() {
            GenericParamData::Type { bounds, .. } => bounds.iter().map(|b| self.declaration.design().path(*b)).collect(),
            GenericParamData::Const { .. } => Vec::new(),
        }
    }

    /// The type of a const parameter.
    pub fn const_type(self) -> Option<Type<'d>> {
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

impl<'d> Reflect<'d> for Function<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for FnParam<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for GenericParam<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl PartialEq for Function<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for FnParam<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for GenericParam<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl std::fmt::Debug for Function<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Function({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for FnParam<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FnParam({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for GenericParam<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GenericParam({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    pub fn as_function(self) -> Option<Function<'d>> {
        matches!(self.kind(), DeclarationKind::Fn(_)).then_some(Function { declaration: self })
    }

    pub fn as_fn_param(self) -> Option<FnParam<'d>> {
        matches!(self.kind(), DeclarationKind::FnParam(_)).then_some(FnParam { declaration: self })
    }

    pub fn as_generic_param(self) -> Option<GenericParam<'d>> {
        matches!(self.kind(), DeclarationKind::GenericParam(_)).then_some(GenericParam { declaration: self })
    }
}

/// `struct S<..> { fields }`
#[derive(Clone, Copy)]
pub struct Struct<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Struct<'d> {
    fn data(self) -> &'d StructData {
        match self.declaration.kind() {
            DeclarationKind::Struct(s) => s,
            _ => unreachable!("Struct handle over a non-struct declaration"),
        }
    }

    /// Named, tuple or unit, as written.
    pub fn form(self) -> FieldsForm {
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

    pub fn generics(self) -> Vec<GenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    pub fn fields(self) -> Vec<Field<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_field()).collect()
    }

    /// The `impl` blocks written for this struct, inherent and trait impls,
    /// in source order.
    pub fn impls(self) -> Vec<Impl<'d>> {
        self.declaration.impl_blocks()
    }

    /// The function called `name` in one of [`Struct::impls`].
    pub fn method(self, name: &str) -> Option<Function<'d>> {
        Impl::method_named(self.impls(), name)
    }
}

/// A field of a struct or of a variant.
#[derive(Clone, Copy)]
pub struct Field<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Field<'d> {
    fn data(self) -> &'d FieldData {
        match self.declaration.kind() {
            DeclarationKind::Field(f) => f,
            _ => unreachable!("Field handle over a non-field declaration"),
        }
    }

    pub fn directory(self) -> Option<Direction> {
        self.data().directory
    }

    pub fn value_type(self) -> Type<'d> {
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
    pub fn method(self, name: &str) -> Option<Function<'d>> {
        Impl::method_named(self.impls(), name)
    }

    pub fn generics(self) -> Vec<GenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    pub fn variants(self) -> Vec<Variant<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_variant()).collect()
    }
}

/// A variant of an enum.
#[derive(Clone, Copy)]
pub struct Variant<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Variant<'d> {
    fn data(self) -> &'d VariantData {
        match self.declaration.kind() {
            DeclarationKind::Variant(v) => v,
            _ => unreachable!("Variant handle over a non-variant declaration"),
        }
    }

    pub fn form(self) -> FieldsForm {
        self.data().form
    }

    pub fn fields(self) -> Vec<Field<'d>> {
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

impl<'d> Reflect<'d> for Field<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for Enum<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for Variant<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl PartialEq for Struct<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for Field<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for Enum<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for Variant<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl std::fmt::Debug for Struct<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Struct({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for Field<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Field({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for Enum<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Enum({:?})", self.declaration.id())
    }
}

impl std::fmt::Debug for Variant<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Variant({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    pub fn as_struct(self) -> Option<Struct<'d>> {
        matches!(self.kind(), DeclarationKind::Struct(_)).then_some(Struct { declaration: self })
    }

    pub fn as_field(self) -> Option<Field<'d>> {
        matches!(self.kind(), DeclarationKind::Field(_)).then_some(Field { declaration: self })
    }

    pub fn as_enum(self) -> Option<Enum<'d>> {
        matches!(self.kind(), DeclarationKind::Enum(_)).then_some(Enum { declaration: self })
    }

    pub fn as_variant(self) -> Option<Variant<'d>> {
        matches!(self.kind(), DeclarationKind::Variant(_)).then_some(Variant { declaration: self })
    }
}

/// `trait Name<..>: Super { items }`
#[derive(Clone, Copy)]
pub struct Trait<'d> {
    declaration: Declaration<'d>,
}

impl<'d> Trait<'d> {
    /// The `impl Trait for Type` blocks of this trait, in source order.
    pub fn impls(self) -> Vec<Impl<'d>> {
        let design = self.declaration.design();
        design
            .impls_in_order()
            .into_iter()
            .filter_map(|i| Declaration::new(design, i).as_impl())
            .filter(|i| i.trait_path().is_some_and(|p| p.resolution() == crate::pom::resolution::Resolution::Declaration(self.declaration.id())))
            .collect()
    }

    fn data(self) -> &'d TraitData {
        match self.declaration.kind() {
            DeclarationKind::Trait(t) => t,
            _ => unreachable!("Trait handle over a non-trait declaration"),
        }
    }

    pub fn generics(self) -> Vec<GenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    pub fn supertraits(self) -> Vec<Path<'d>> {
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
    pub(super) fn method_named(impls: Vec<Impl<'d>>, name: &str) -> Option<Function<'d>> {
        impls.into_iter().flat_map(|i| i.items()).filter_map(Declaration::as_function).find(|f| f.name() == Some(name))
    }

    fn data(self) -> &'d ImplData {
        match self.declaration.kind() {
            DeclarationKind::Impl(i) => i,
            _ => unreachable!("Impl handle over a non-impl declaration"),
        }
    }

    pub fn generics(self) -> Vec<GenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The trait of `impl Trait for Type`; none for an inherent impl.
    pub fn trait_path(self) -> Option<Path<'d>> {
        self.data().trait_.map(|p| self.declaration.design().path(p))
    }

    pub fn self_value_type(self) -> Type<'d> {
        self.declaration.design().value_type(self.data().self_value_type)
    }

    /// The functions and constants, in source order.
    pub fn items(self) -> Vec<Declaration<'d>> {
        self.declaration.children().into_iter().filter(|c| !matches!(c.kind(), DeclarationKind::GenericParam(_))).collect()
    }
}

impl<'d> Reflect<'d> for Trait<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl<'d> Reflect<'d> for Impl<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}

impl PartialEq for Trait<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl PartialEq for Impl<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}

impl std::fmt::Debug for Trait<'_> {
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
    pub fn as_trait(self) -> Option<Trait<'d>> {
        matches!(self.kind(), DeclarationKind::Trait(_)).then_some(Trait { declaration: self })
    }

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
    pub path: Path<'d>,
    pub alias: Option<&'d str>,
    pub glob: bool,
}

impl<'d> Use<'d> {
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
    fn data(self) -> &'d NamespaceData {
        match self.declaration.kind() {
            DeclarationKind::Namespace(n) => n,
            _ => unreachable!("Namespace handle over a non-namespace declaration"),
        }
    }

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
    pub fn as_namespace(self) -> Option<Namespace<'d>> {
        matches!(self.kind(), DeclarationKind::Namespace(_)).then_some(Namespace { declaration: self })
    }
}

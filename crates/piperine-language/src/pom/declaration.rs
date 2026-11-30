//! Declarations: one node per declared thing or structural container, in one
//! arena. The payload of each kind is its own struct; fields are added by the
//! task that lowers that kind.

use serde::{Deserialize, Serialize};

use super::body::{BlockNode, BehaviorKind, BodyFieldInitializer, Literal, QuantityRole};
use super::resolution::{NatureKind, PortKind};
use super::meta::PomMetadata;
use super::ids::{DeclarationId, BodyExpressionId, FileId, PatternId, PathId, BodyStatementId, BodyTypeId};
use crate::msl::Span;
pub use crate::msl::ast::Direction;

/// An identifier as written, with its range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Name {
    /// The name, without any `r#` prefix.
    pub text: String,
    /// Written `r#name`.
    pub raw: bool,
    pub span: Span,
}

/// One declaration. `children` is in source order and complete: every
/// declaration lexically inside this one, at the first level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclarationData {
    pub kind: DeclarationKind,
    pub name: Option<Name>,
    pub parent: Option<DeclarationId>,
    pub children: Vec<DeclarationId>,
    pub file: FileId,
    pub span: Span,
    /// The range of the `<..>` list when the declaration wrote one (even an
    /// empty one); its parameters are `GenericParam` children.
    pub generics_span: Option<Span>,
    pub public: bool,
    pub meta: PomMetadata,
}

/// What a declaration is, with its payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DeclarationKind {
    Namespace(NamespaceData),
    Use(UseData),
    Const(ConstData),
    Fn(FnData),
    FnParam(FnParamData),
    Struct(StructData),
    Field(FieldData),
    Enum(EnumData),
    Variant(DeclaredVariantData),
    Trait(TraitData),
    Impl(ImplData),
    GenericParam(GenericParamData),
    Nature(DeclaredNatureData),
    Quantity(QuantityData),
    Module(ModuleData),
    Port(PortData),
    Param(ParamData),
    Signal(SignalData),
    Let(LetData),
    Binding(BindingData),
    Definition(DefinitionData),
    Generation(GenerationData),
    Behavior(BehaviorData),
    Reaction(ReactionData),
    /// The span of a malformed item.
    Error,
}

impl DeclarationKind {
    /// The tables an imported declaration of this kind occupies: types, values.
    pub(crate) fn occupies(&self) -> (bool, bool) {
        match self {
            DeclarationKind::Fn(_) | DeclarationKind::Const(_) | DeclarationKind::Variant(_) => (false, true),
            DeclarationKind::Module(_) => (true, true),
            DeclarationKind::Struct(s) => (true, s.form == DeclaredFieldsForm::Unit),
            _ => (true, false),
        }
    }

    /// The variant's name, as `dump()` prints it.
    pub fn label(&self) -> &'static str {
        match self {
            DeclarationKind::Namespace(_) => "Namespace",
            DeclarationKind::Use(_) => "Use",
            DeclarationKind::Const(_) => "Const",
            DeclarationKind::Fn(_) => "Fn",
            DeclarationKind::FnParam(_) => "FnParam",
            DeclarationKind::Struct(_) => "Struct",
            DeclarationKind::Field(_) => "Field",
            DeclarationKind::Enum(_) => "Enum",
            DeclarationKind::Variant(_) => "Variant",
            DeclarationKind::Trait(_) => "Trait",
            DeclarationKind::Impl(_) => "Impl",
            DeclarationKind::GenericParam(_) => "GenericParam",
            DeclarationKind::Nature(_) => "Nature",
            DeclarationKind::Quantity(_) => "Quantity",
            DeclarationKind::Module(_) => "Module",
            DeclarationKind::Port(_) => "Port",
            DeclarationKind::Param(_) => "Param",
            DeclarationKind::Signal(_) => "Signal",
            DeclarationKind::Let(_) => "Let",
            DeclarationKind::Binding(_) => "Binding",
            DeclarationKind::Definition(_) => "Definition",
            DeclarationKind::Generation(_) => "Generation",
            DeclarationKind::Behavior(_) => "Behavior",
            DeclarationKind::Reaction(_) => "Reaction",
            DeclarationKind::Error => "Error",
        }
    }
}

/// Where a namespace comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NamespaceOrigin {
    /// The top of a file.
    Root,
    /// `mod a { ... }`
    Inline,
    /// `mod a;`: `file` is the loaded file, none when no file was loaded.
    External { file: Option<FileId> },
}

/// The source of a namespace declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamespaceData {
    pub origin: NamespaceOrigin,
}

/// `use a::{b, c as d, e::*};`: the tree as written, and the same imports
/// flattened to one entry per leaf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UseData {
    pub tree: UseTreeNode,
    pub imports: Vec<Import>,
}

/// One node of a `use` tree: the path written at this level and what follows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UseTreeNode {
    pub path: Vec<Name>,
    pub kind: UseTreeKind,
    pub span: Span,
}

/// The form following the path at one level of a `use` tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UseTreeKind {
    Simple { alias: Option<Name> },
    Glob,
    Group(Vec<UseTreeNode>),
}

/// One leaf of a `use` tree with its full path (every segment from the root of
/// the tree; a `self` leaf names its prefix, so it has no `self` segment). The
/// path node spans only the segments the leaf itself writes, never the braces
/// or the other leaves around it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Import {
    pub path: PathId,
    pub alias: Option<Name>,
    pub glob: bool,
}

/// `const NAME: ty = value;`; the value is absent in a trait.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConstData {
    pub value_type: BodyTypeId,
    pub value: Option<BodyExpressionId>,
}

/// `fn name<..>(params) -> ret where cond { body }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FnData {
    pub is_const: bool,
    /// `extern "C" fn`: the ABI string.
    pub abi: Option<Literal>,
    pub return_type: Option<BodyTypeId>,
    pub where_: Option<BodyExpressionId>,
    /// None for a declaration ending in `;`.
    pub body: Option<BlockNode>,
}

impl FnData {
    /// Whether the function is `extern "intrinsic"`: a function whose body the simulator provides (§3 rule 10).
    pub fn is_intrinsic(&self) -> bool {
        self.abi.as_ref().is_some_and(Literal::is_intrinsic_abi)
    }
}

/// One parameter of a function.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FnParamData {
    /// `self`
    SelfValue,
    Named { value_type: BodyTypeId },
    /// `..name: F`: the named variadic (§3.2.11).
    Variadic { value_type: BodyTypeId },
    /// A malformed parameter already reported by a diagnostic.
    Error,
}

/// How a struct or a variant lists its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeclaredFieldsForm {
    /// `{ a: T }`
    Named,
    /// `(T, U)`
    Tuple,
    /// no fields
    Unit,
}

/// `struct S<..> { fields }`; the fields are children after the generics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StructData {
    pub form: DeclaredFieldsForm,
    /// `extern "intrinsic" struct`: the ABI string (§3 rule 10).
    pub abi: Option<Literal>,
    /// Classification slot: none until the classification pass sets it.
    pub bundle: Option<bool>,
}

impl StructData {
    /// Whether the struct is `extern "intrinsic"`: a type of `std` whose layout the core provides and that no struct
    /// expression makes (§3 rule 10).
    pub fn is_intrinsic(&self) -> bool {
        self.abi.as_ref().is_some_and(Literal::is_intrinsic_abi)
    }
}

/// `dir name: ty`; the name is absent in a tuple field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldData {
    pub direction: Option<Direction>,
    pub value_type: BodyTypeId,
    /// `= value` of an `in` or `out` field of a bundle: the initial value of the carrier the field becomes on the side that drives it.
    pub initial_value: Option<BodyExpressionId>,
}

/// `enum E<..> { variants }`; the variants are children after the generics.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EnumData {}

/// `Name`, `Name(T)`, `Name { f: T }`, with an optional `= discriminant`;
/// the fields are children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclaredVariantData {
    pub form: DeclaredFieldsForm,
    pub discriminant: Option<BodyExpressionId>,
}

/// `trait Name<..>: Super { items }`; generics and items are children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraitData {
    pub supertraits: Vec<PathId>,
}

/// `impl<..> Trait for Type { items }`; generics and items are children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImplData {
    pub trait_: Option<PathId>,
    pub self_value_type: BodyTypeId,
}

/// `<T: Bound = Default>` or `<const N: u32 = 4>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GenericParamData {
    Type { bounds: Vec<PathId>, default: Option<BodyTypeId> },
    Const { value_type: BodyTypeId, default: Option<BodyExpressionId> },
}

/// `nature Name<..> { potential: Voltage { .. }, flow: Current { .. }, value: T }`;
/// generics and quantities are children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclaredNatureData {
    /// The fields in source order, repeated and mixed ones included.
    pub fields: Vec<NatureFieldNode>,
    /// Computed from the declared fields.
    pub kind: NatureKind,
}

/// One field of a nature, as written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NatureFieldNode {
    /// `potential: Voltage { .. }` or `flow: ..`: the `Quantity` declaration.
    Quantity(DeclarationId),
    /// `value: T`; `span` covers the whole field.
    Value { meta: PomMetadata, value_type: BodyTypeId, span: Span },
}

/// `potential: Voltage { access: v, units: "V" }`: the attribute list as
/// written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuantityData {
    pub role: QuantityRole,
    pub attributes: Vec<BodyFieldInitializer>,
}

/// `[extern "abi"] module Name<..>(ports) -> ret where cond { items result }`;
/// generics, ports and body items are children, in that order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleData {
    pub abi: Option<Literal>,
    pub return_type: Option<BodyTypeId>,
    pub where_: Option<BodyExpressionId>,
    /// The trailing expression: the module's result.
    pub result: Option<BodyExpressionId>,
    /// The behavior blocks bound to this module, in source order; filled by
    /// name resolution.
    pub behaviors: Vec<DeclarationId>,
    /// Every call of this module's body and blocks classified as an
    /// instance, in source order; filled by classification. An instance is a
    /// view over the call, not a node.
    pub instances: Vec<BodyExpressionId>,
}

impl ModuleData {
    /// Whether the module is `extern "intrinsic"`: a core module whose body the simulator provides (§14, §8.5.8).
    pub fn is_intrinsic(&self) -> bool {
        self.abi.as_ref().is_some_and(Literal::is_intrinsic_abi)
    }
}

/// `dir name: ty = default`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortData {
    pub direction: Option<Direction>,
    pub value_type: BodyTypeId,
    pub default: Option<BodyExpressionId>,
    /// Classification slot: unknown until the classification pass sets it.
    pub kind: PortKind,
}

/// `name: ty = default where cond;`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamData {
    pub value_type: BodyTypeId,
    pub default: Option<BodyExpressionId>,
    pub where_: Option<BodyExpressionId>,
}

/// `signal name: ty = init;`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalData {
    pub value_type: BodyTypeId,
    pub initial_value: Option<BodyExpressionId>,
}

/// `let pat = value;` in a module body; the bindings of the pattern are
/// children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LetData {
    pub pattern: PatternId,
    pub value: BodyExpressionId,
}

/// One identifier a pattern introduces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BindingData {
    /// The pattern that introduces it (the whole struct pattern for the
    /// shorthand `S { x }`).
    pub pattern: PatternId,
    pub origin: BindingOrigin,
}

/// The syntactic place a binding comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BindingOrigin {
    /// A module-body `let`.
    BodyLet,
    /// A `let` statement in a block.
    Local,
    ClosureParam,
    MatchArm,
    For,
    /// `if let` / `while let`.
    IfLet,
    /// The pattern of a generation `for`.
    GenerationFor,
}

/// `place = value after delay;`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DefinitionData {
    pub place: BodyExpressionId,
    pub value: BodyExpressionId,
    pub after: Option<BodyExpressionId>,
}

/// `for pat in iter { items }` or `if cond { items } else ..` over module or
/// digital items, held as written: nothing is unrolled. The items are
/// children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GenerationData {
    /// The bindings of `pat` are children before the items.
    For { pattern: PatternId, iter: BodyExpressionId, body: Vec<DeclarationId> },
    If { condition: BodyExpressionId, then: Vec<DeclarationId>, else_: Option<GenerationElseNode> },
}

/// What follows `else` in a generation `if`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GenerationElseNode {
    Block(Vec<DeclarationId>),
    /// `else if ..`: the nested `Generation`, a child of this one.
    If(DeclarationId),
}

/// `analog<N> for Target { .. }` or `digital for Target { .. }`; an analog
/// block's bindings and items, a digital block's reactions and generations,
/// are children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorData {
    pub kind: BehaviorKind,
    pub names: Vec<Name>,
    pub target: PathId,
    /// The statements of an `analog` block; empty for `digital`.
    pub body: Vec<BodyStatementId>,
    /// The module of the same file the target names; filled by name
    /// resolution, none when the target names no usable module.
    pub module: Option<DeclarationId>,
}

/// `on event { ... }`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReactionData {
    pub event: BodyExpressionId,
    pub body: BlockNode,
}

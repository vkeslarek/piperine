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
    /// Source range of the identifier.
    pub span: Span,
}

/// One declaration. `children` is in source order and complete: every
/// declaration lexically inside this one, at the first level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclarationData {
    /// Declaration kind and its payload.
    pub kind: DeclarationKind,
    /// Written name, if the declaration has one.
    pub name: Option<Name>,
    /// Lexically enclosing declaration, if any.
    pub parent: Option<DeclarationId>,
    /// Directly enclosed declarations in source order.
    pub children: Vec<DeclarationId>,
    /// File containing the declaration.
    pub file: FileId,
    /// Source range of the declaration.
    pub span: Span,
    /// The range of the `<..>` list when the declaration wrote one (even an
    /// empty one); its parameters are `GenericParam` children.
    pub generics_span: Option<Span>,
    /// Whether the declaration is public.
    pub public: bool,
    /// Source metadata attached to the declaration.
    pub meta: PomMetadata,
}

/// What a declaration is, with its payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DeclarationKind {
    /// A namespace.
    Namespace(NamespaceData),
    /// A use declaration.
    Use(UseData),
    /// A constant.
    Const(ConstData),
    /// A function.
    Fn(FnData),
    /// A function parameter.
    FnParam(FnParamData),
    /// A struct.
    Struct(StructData),
    /// A struct or variant field.
    Field(FieldData),
    /// An enum.
    Enum(EnumData),
    /// An enum variant.
    Variant(DeclaredVariantData),
    /// A trait.
    Trait(TraitData),
    /// An implementation.
    Impl(ImplData),
    /// A generic parameter.
    GenericParam(GenericParamData),
    /// A nature.
    Nature(DeclaredNatureData),
    /// A nature's potential or flow quantity.
    Quantity(QuantityData),
    /// A module.
    Module(ModuleData),
    /// A module port.
    Port(PortData),
    /// A module parameter.
    Param(ParamData),
    /// A signal.
    Signal(SignalData),
    /// A module-body let declaration.
    Let(LetData),
    /// A pattern binding.
    Binding(BindingData),
    /// A definition.
    Definition(DefinitionData),
    /// A generation construct.
    Generation(GenerationData),
    /// An analog or digital behavior block.
    Behavior(BehaviorData),
    /// A digital reaction.
    Reaction(ReactionData),
    /// `alias Name<G> = Target { bindings };`: a module with some params bound, as written (§8.6).
    Alias(AliasData),
    /// The span of a malformed item.
    Error,
}

impl DeclarationKind {
    /// Whether a doc comment attaches to a declaration of this kind (A.4 rule 1): every kind but a function
    /// parameter (a doc comment there is `E0900`, B.3.6; a generic parameter and `self` take none either, refused
    /// by the parser before any declaration is made). `#[doc]` stands exactly where a doc comment does (A.1).
    pub fn takes_doc_comment(&self) -> bool {
        !matches!(self, DeclarationKind::FnParam(_))
    }

    /// The tables an imported declaration of this kind occupies: types, values.
    pub(crate) fn occupies(&self) -> (bool, bool) {
        match self {
            DeclarationKind::Fn(_) | DeclarationKind::Const(_) | DeclarationKind::Variant(_) => (false, true),
            DeclarationKind::Module(_) | DeclarationKind::Alias(_) => (true, true),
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
            DeclarationKind::Alias(_) => "Alias",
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
    /// `mod a;`: `file` is the loaded file, none when no file was loaded (a `mod` item of `std` no
    /// file read names is not loaded, §3.6.2).
    External {
        /// Loaded file, if one was found and read.
        file: Option<FileId>,
    },
}

/// The source of a namespace declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamespaceData {
    /// How the namespace was declared.
    pub origin: NamespaceOrigin,
}

/// `use a::{b, c as d, e::*};`: the tree as written, and the same imports
/// flattened to one entry per leaf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UseData {
    /// The use tree as written.
    pub tree: UseTreeNode,
    /// Flattened import leaves.
    pub imports: Vec<Import>,
}

/// One node of a `use` tree: the path written at this level and what follows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UseTreeNode {
    /// Path segments written at this level.
    pub path: Vec<Name>,
    /// What follows the path.
    pub kind: UseTreeKind,
    /// Source range of this tree node.
    pub span: Span,
}

/// The form following the path at one level of a `use` tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UseTreeKind {
    /// A single import, optionally renamed.
    Simple {
        /// The written alias, if any.
        alias: Option<Name>,
    },
    /// A glob import (`*`).
    Glob,
    /// A brace-delimited group of nested imports.
    Group(Vec<UseTreeNode>),
}

/// One leaf of a `use` tree with its full path (every segment from the root of
/// the tree; a `self` leaf names its prefix, so it has no `self` segment). The
/// path node spans only the segments the leaf itself writes, never the braces
/// or the other leaves around it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Import {
    /// Full path of the import leaf.
    pub path: PathId,
    /// Written alias, if any.
    pub alias: Option<Name>,
    /// Whether this is a glob import.
    pub glob: bool,
}

/// `const NAME: ty = value;`; the value is absent in a trait.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConstData {
    /// Declared type of the constant.
    pub value_type: BodyTypeId,
    /// Initializer, if present.
    pub value: Option<BodyExpressionId>,
}

/// `fn name<..>(params) -> ret where cond { body }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FnData {
    /// Whether the function is declared `const`.
    pub is_const: bool,
    /// `extern "C" fn`: the ABI string.
    pub abi: Option<Literal>,
    /// Written return type, if present.
    pub return_type: Option<BodyTypeId>,
    /// Written `where` condition, if present.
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
    /// A named, typed parameter.
    Named {
        /// Declared parameter type.
        value_type: BodyTypeId,
    },
    /// `..name: F`: the named variadic (§3.2.11).
    Variadic {
        /// Declared variadic parameter type.
        value_type: BodyTypeId,
    },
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
    /// How the fields are written.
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
    /// Written direction, if present.
    pub direction: Option<Direction>,
    /// Declared field type.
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
    /// How the variant's fields are written.
    pub form: DeclaredFieldsForm,
    /// Written discriminant, if present.
    pub discriminant: Option<BodyExpressionId>,
}

/// `trait Name<..>: Super { items }`; generics and items are children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraitData {
    /// `extern "intrinsic" trait`: the ABI string, kept as written (§3 rule 10).
    pub abi: Option<Literal>,
    /// Written supertrait paths.
    pub supertraits: Vec<PathId>,
}

impl TraitData {
    /// Whether the trait is `extern "intrinsic"`: a trait of `std` the engine implements (§3 rule 10).
    pub fn is_intrinsic(&self) -> bool {
        self.abi.as_ref().is_some_and(Literal::is_intrinsic_abi)
    }
}

/// `impl<..> Trait for Type { items }`; generics and items are children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImplData {
    /// Implemented trait path, absent for an inherent implementation.
    pub trait_: Option<PathId>,
    /// Type being implemented.
    pub self_value_type: BodyTypeId,
}

/// `<T: Bound = Default>` or `<const N: u32 = 4>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GenericParamData {
    /// A type parameter.
    Type {
        /// Written trait bounds.
        bounds: Vec<PathId>,
        /// Default type, if present.
        default: Option<BodyTypeId>,
    },
    /// A constant parameter.
    Const {
        /// Declared type.
        value_type: BodyTypeId,
        /// Default expression, if present.
        default: Option<BodyExpressionId>,
    },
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
    Value {
        /// Metadata attached to the field.
        meta: PomMetadata,
        /// Declared value type.
        value_type: BodyTypeId,
        /// Source range of the whole field.
        span: Span,
    },
}

/// `potential: Voltage { access: v, units: "V" }`: the attribute list as
/// written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuantityData {
    /// Whether this is the potential or flow quantity.
    pub role: QuantityRole,
    /// Written quantity attributes, in source order.
    pub attributes: Vec<BodyFieldInitializer>,
}

/// `alias Name<..> = Target { name: value, .. };` as written (§8.6); its generics are children. Nothing here is the
/// expansion: the chain alias → alias → module is walked through the targets' resolutions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AliasData {
    /// The target as written: a module or another alias, with its generic arguments.
    pub target: PathId,
    /// The binding block as written, in order; `None` when the alias has no block.
    pub bindings: Option<Vec<BodyFieldInitializer>>,
}

/// `[extern "abi"] module Name<..>(ports) -> ret where cond { items result }`;
/// generics, ports and body items are children, in that order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleData {
    /// Written ABI string, if present.
    pub abi: Option<Literal>,
    /// Written return type, if present.
    pub return_type: Option<BodyTypeId>,
    /// Written `where` condition, if present.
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
    /// Written direction, if present.
    pub direction: Option<Direction>,
    /// Declared port type.
    pub value_type: BodyTypeId,
    /// Default expression, if present.
    pub default: Option<BodyExpressionId>,
    /// Classification slot: unknown until the classification pass sets it.
    pub kind: PortKind,
}

/// `name: ty = default where cond;`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamData {
    /// Declared parameter type.
    pub value_type: BodyTypeId,
    /// Default expression, if present.
    pub default: Option<BodyExpressionId>,
    /// Written `where` condition, if present.
    pub where_: Option<BodyExpressionId>,
}

/// `signal name: ty = init;`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalData {
    /// Declared signal type.
    pub value_type: BodyTypeId,
    /// Initializer, if present.
    pub initial_value: Option<BodyExpressionId>,
}

/// `let pat = value;` in a module body; the bindings of the pattern are
/// children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LetData {
    /// Pattern introduced by the declaration.
    pub pattern: PatternId,
    /// Initializer expression.
    pub value: BodyExpressionId,
}

/// One identifier a pattern introduces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BindingData {
    /// The pattern that introduces it (the whole struct pattern for the
    /// shorthand `S { x }`).
    pub pattern: PatternId,
    /// Syntactic context that introduced the binding.
    pub origin: BindingOrigin,
}

/// The syntactic place a binding comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BindingOrigin {
    /// A module-body `let`.
    BodyLet,
    /// A `let` statement in a block.
    Local,
    /// A closure parameter.
    ClosureParam,
    /// A match arm pattern.
    MatchArm,
    /// A block `for` pattern.
    For,
    /// `if let` / `while let`.
    IfLet,
    /// The pattern of a generation `for`.
    GenerationFor,
}

/// `place = value after delay;`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DefinitionData {
    /// Assigned place expression.
    pub place: BodyExpressionId,
    /// Assigned value expression.
    pub value: BodyExpressionId,
    /// Written delay expression, if present.
    pub after: Option<BodyExpressionId>,
}

/// `for pat in iter { items }` or `if cond { items } else ..` over module or
/// digital items, held as written: nothing is unrolled. The items are
/// children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GenerationData {
    /// The bindings of `pat` are children before the items.
    For {
        /// Iteration binding pattern.
        pattern: PatternId,
        /// Iterated expression.
        iter: BodyExpressionId,
        /// Declarations in the loop body.
        body: Vec<DeclarationId>,
    },
    /// A conditional generation construct.
    If {
        /// Condition expression.
        condition: BodyExpressionId,
        /// Declarations in the then branch.
        then: Vec<DeclarationId>,
        /// Else branch, if present.
        else_: Option<GenerationElseNode>,
    },
}

/// What follows `else` in a generation `if`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GenerationElseNode {
    /// A brace-delimited else branch.
    Block(Vec<DeclarationId>),
    /// `else if ..`: the nested `Generation`, a child of this one.
    If(DeclarationId),
}

/// `analog<N> for Target { .. }` or `digital for Target { .. }`; an analog
/// block's bindings and items, a digital block's reactions and generations,
/// are children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorData {
    /// Analog or digital behavior kind.
    pub kind: BehaviorKind,
    /// Names written in the behavior's generic list.
    pub names: Vec<Name>,
    /// Written target module path.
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
    /// Event expression triggering the reaction.
    pub event: BodyExpressionId,
    /// Reaction body.
    pub body: BlockNode,
}

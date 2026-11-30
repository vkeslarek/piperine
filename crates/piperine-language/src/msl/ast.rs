//! The MSL syntax tree: one node per Appendix B.3 production, plus the Rust
//! 2024 value forms the language inherits (`docs/spec/index.md` §0.4).
//!
//! Every node carries its source range in a [`Location`]. `Location` compares equal to
//! any other `Location`, so `==` on nodes is *structural*: that is what the
//! printer's round-trip test needs (a printed tree cannot reproduce the
//! original spans). Compare spans explicitly through `span.0`.
//!
//! # Production to node
//!
//! | B.3 production | Node |
//! | --- | --- |
//! | `item` | [`Item`] / [`ItemKind`] |
//! | `nature_decl` | [`NatureDeclaration`] |
//! | `nature_field` | [`NatureField`] / [`NatureFieldKind`] |
//! | `struct_field` | [`SyntaxField`] (carrier fields make a bundle: the type is a [`SyntaxType`]) |
//! | `impl_block`, `impl_item` | [`ImplBlock`], [`ImplItem`] |
//! | `fn_decl`, `fn_param` | [`FnDeclaration`], [`SyntaxFnParam`] |
//! | `call`, `method_call`, `instance`, `callee` | [`SyntaxExpressionKind::Call`] (`params` is `Some` for an instance), [`SyntaxExpressionKind::MethodCall`]; the callee is any [`SyntaxExpression`] |
//! | `template` | [`SyntaxExpressionKind::Struct`] (name resolution tells a template from a struct expression) |
//! | `module_decl`, `port`, `dir` | [`SyntaxModuleDeclaration`], [`SyntaxPort`], [`Direction`] |
//! | `sigtype` | [`SyntaxType`] with [`SyntaxTypeKind::Flip`] and [`SyntaxTypeKind::Array`] |
//! | `module_item`, `param`, `signal_decl` | [`ModuleItem`] / [`ModuleItemKind`] |
//! | `behavior_block`, `names` | [`BehaviorBlock`], [`BehaviorKind`] |
//! | `digital_item`, `reaction` | [`DigitalItem`] / [`DigitalItemKind`], [`SyntaxReaction`] |
//! | `gen<X>` | [`SyntaxGeneration`] / [`GenerationKind`] / [`GenerationElse`] |
//! | `contribution`, `commit` | [`SyntaxStatementKind::Contribution`], [`SyntaxStatementKind::Commit`] |
//! | `place` | an [`SyntaxExpression`] built of paths, fields and indexes |
//! | `attr_*` | [`SyntaxAttribute`] / [`AttributeInput`] |
//! | `stmt`, `expr`, `type`, `pat`, `block`, `generics`, `generic_arguments`, `path`, `const_item` | [`SyntaxStatement`], [`SyntaxExpression`], [`SyntaxType`], [`SyntaxPattern`], [`SyntaxBlock`], [`Generics`], [`GenericArguments`], [`SyntaxPath`], [`ConstItem`] |

use serde::{Deserialize, Serialize};

use super::span::Span;

/// A node's source range. Equality ignores it; see the module docs.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Location(pub Span);

impl PartialEq for Location {
    fn eq(&self, _: &Location) -> bool {
        true
    }
}

impl Eq for Location {}

impl From<Span> for Location {
    fn from(s: Span) -> Location {
        Location(s)
    }
}

// ---- file, metadata -------------------------------------------------------------------------

/// A whole source file.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    /// `//!` comments at the top of the file.
    pub inner_docs: Vec<SyntaxDoc>,
    pub items: Vec<Item>,
    pub span: Location,
}

/// A doc comment: `///` or `//!` (the text after the marker) or, with
/// `block`, `/** */` or `/*! */` (the text between the markers), verbatim.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxDoc {
    pub text: String,
    pub block: bool,
    pub span: Location,
}

/// An identifier with its range. Contextual keywords are identifiers.
#[derive(Debug, Clone, PartialEq)]
pub struct Identifier {
    /// The name, without any `r#` prefix.
    pub name: String,
    /// Written `r#name`.
    pub raw: bool,
    pub span: Location,
}

impl Identifier {
    /// The name as written: `r#out` for a raw identifier.
    pub fn spelled(&self) -> String {
        if self.raw { format!("r#{}", self.name) } else { self.name.clone() }
    }
}

/// Doc comments and attributes in front of an item, field, port or variant.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SyntaxMetadata {
    pub docs: Vec<SyntaxDoc>,
    pub attributes: Vec<SyntaxAttribute>,
}

/// `#[path]`, `#[path(args)]` or `#[path = expr]`.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxAttribute {
    pub path: SyntaxPath,
    pub input: AttributeInput,
    pub span: Location,
}

/// The input written after an attribute's path, if any.
#[derive(Debug, Clone, PartialEq)]
pub enum AttributeInput {
    None,
    /// `#[doc = "text"]`
    Eq(SyntaxExpression),
    /// `#[derive(Repr, Clone)]`, `#[link("x.osdi", model = "bsim4")]`
    List(Vec<AttributeArgument>),
}

/// A path, literal or named literal in an attribute argument list.
#[derive(Debug, Clone, PartialEq)]
pub enum AttributeArgument {
    Path(SyntaxPath),
    Literal(Literal),
    NameValue(Identifier, Literal),
}

// ---- paths, generics, types -------------------------------------------------------------------

/// An authored sequence of path segments and its source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxPath {
    pub segments: Vec<SyntaxPathSegment>,
    pub span: Location,
}

/// One path segment; `self`, `Self`, `super` and `crate` are segments too.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxPathSegment {
    pub identifier: Identifier,
    /// `Bit<u8>`, `idt::<Heat>` (a turbofish prints the same) or `Fn(Cell)`.
    pub arguments: Option<GenericArguments>,
}

/// Generic arguments written in angle brackets or function-bound syntax.
#[derive(Debug, Clone, PartialEq)]
pub enum GenericArguments {
    Angle { arguments: Vec<GenericArgument>, after_double_colon: bool, span: Location },
    /// The `Fn(P) -> R` bound sugar.
    Parenthesized { inputs: Vec<SyntaxType>, output: Option<Box<SyntaxType>>, span: Location },
}

/// A type or constant expression supplied as a generic argument.
#[derive(Debug, Clone, PartialEq)]
pub enum GenericArgument {
    Type(SyntaxType),
    /// A const argument: a literal or a `{ block }`.
    Const(SyntaxExpression),
}

/// `<T: Repr = bool, const A: u32>` on a declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct Generics {
    pub params: Vec<SyntaxGenericParam>,
    pub span: Location,
}

/// An authored generic parameter with its name and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxGenericParam {
    pub name: Identifier,
    pub kind: GenericParamKind,
    pub span: Location,
}

/// The bounds and default of a type parameter, or the type and default of a constant parameter.
#[derive(Debug, Clone, PartialEq)]
pub enum GenericParamKind {
    /// A type or nature parameter: bounds and default.
    Type { bounds: Vec<SyntaxPath>, default: Option<SyntaxType> },
    /// `const A: u32 = 4`.
    Const { value_type: SyntaxType, default: Option<SyntaxExpression> },
}

/// An authored type and its source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxType {
    pub kind: SyntaxTypeKind,
    pub span: Location,
}

/// The supported forms of an authored type.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxTypeKind {
    Path(SyntaxPath),
    /// `[T; N]`: `len` is a const expression.
    Array { element: Box<SyntaxType>, len: Box<SyntaxExpression> },
    /// `(A, B)`; the empty tuple is `()`.
    Tuple(Vec<SyntaxType>),
    /// `flip T`: reverses every direction of a bundle type.
    Flip(Box<SyntaxType>),
    /// `fn(A, B) -> R`: a function-pointer type (`ret` is `None` for `fn()`).
    FnPointer { params: Vec<SyntaxType>, return_type: Option<Box<SyntaxType>> },
    /// `_`
    Infer,
}

// ---- patterns ---------------------------------------------------------------------------------

/// An authored pattern and its source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxPattern {
    pub kind: SyntaxPatternKind,
    pub span: Location,
}

/// The forms used to match or bind values in source.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxPatternKind {
    /// `_`
    Wild,
    /// `..` inside a tuple, array or tuple-struct pattern.
    Rest,
    /// `x`, `x @ p`.
    Identifier { name: Identifier, sub: Option<Box<SyntaxPattern>> },
    /// A literal, possibly negated: the expression is a `Literal` or a `Unary` of one.
    Literal(Box<SyntaxExpression>),
    /// A path naming a constant or a unit variant: `Phase::Liquid`.
    Path(SyntaxPath),
    Tuple(Vec<SyntaxPattern>),
    /// `Some(x)`, `Phase::Data(n)`.
    TupleStruct { path: SyntaxPath, patterns: Vec<SyntaxPattern> },
    /// `Data { n }`, `Point { x: 0, .. }`.
    Struct { path: SyntaxPath, fields: Vec<FieldPattern>, rest: bool },
    /// `a | b`
    Or(Vec<SyntaxPattern>),
    /// `lo..hi`, `lo..=hi`
    Range { low: Option<Box<SyntaxExpression>>, high: Option<Box<SyntaxExpression>>, inclusive: bool },
    /// `[a, b, ..]`: an array pattern.
    Array(Vec<SyntaxPattern>),
}

/// A named field and optional explicit pattern in a struct pattern.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldPattern {
    pub name: Identifier,
    /// `None` is the shorthand `Point { x }`.
    pub pattern: Option<SyntaxPattern>,
    pub span: Location,
}

// ---- expressions ------------------------------------------------------------------------------

/// An authored expression and its source range.
#[derive(Debug, PartialEq)]
pub struct SyntaxExpression {
    pub kind: SyntaxExpressionKind,
    pub span: Location,
}

/// A flat chain of up to `MAX_CHAIN` links is a tree that deep: cloning an
/// expression grows the stack along it (the derived impls of the children
/// come back through here).
impl Clone for SyntaxExpression {
    fn clone(&self) -> Self {
        crate::stack::Stack::deep(|| SyntaxExpression { kind: self.kind.clone(), span: self.span })
    }
}

/// A literal value as written in source, with its range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Literal {
    pub kind: LiteralKind,
    pub span: Location,
}

impl Literal {
    /// The ABI string of an item whose body or value the core provides (`extern "intrinsic"`, §3 rule 10): accepted in the
    /// crate `std` only.
    pub const INTRINSIC_ABI: &'static str = "intrinsic";

    /// Whether this literal is the ABI string `"intrinsic"`.
    pub fn is_intrinsic_abi(&self) -> bool {
        matches!(&self.kind, LiteralKind::Str { text, .. } if text == Self::INTRINSIC_ABI)
    }

    /// The value of a string literal: escapes processed, a raw string verbatim.
    /// `None` for another kind of literal or a string with an undefined escape.
    pub fn str_value(&self) -> Option<String> {
        let LiteralKind::Str { text, .. } = &self.kind else { return None };
        let (value, bad) = super::lexer::Lexer::unescape(text);
        bad.is_empty().then_some(value)
    }

    /// The value of an integer literal (any radix, underscores and suffix
    /// removed); `None` for another kind of literal or one `E0909` rejects.
    pub fn integer_value(&self) -> Option<u128> {
        match &self.kind {
            LiteralKind::Integer(text) => super::lexer::NumberLiteral::new(text).integer_value(),
            _ => None,
        }
    }

    /// The suffix of an integer or float literal: a type suffix, or a float's
    /// SI letter; `None` when there is none.
    pub fn suffix(&self) -> Option<&str> {
        let suffix = match &self.kind {
            LiteralKind::Integer(text) => super::lexer::NumberLiteral::new(text).integer_suffix_text(),
            LiteralKind::Float { raw, .. } => super::lexer::NumberLiteral::new(raw).float_suffix(),
            _ => "",
        };
        (!suffix.is_empty()).then_some(suffix)
    }
}

/// The value and authored text retained for each kind of literal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "LiteralKindRepr", into = "LiteralKindRepr")]
pub enum LiteralKind {
    /// The text, type suffix included.
    Integer(String),
    /// The value (SI suffix applied) and the original text. Serialized as
    /// the text alone: the value is a function of it and is recomputed on read.
    Float { value: f64, raw: String },
    /// The text between the quotes, escapes unprocessed; a raw string holds
    /// its body with backslash and quote escaped, and its number of `#`.
    Str { text: String, raw_hash_count: Option<u8> },
    Bool(bool),
}

/// The serialized shape of a [`LiteralKind`]: every variant as is, a float as its
/// text only (a JSON number cannot hold `inf`, and the text is the truth).
#[derive(Serialize, Deserialize)]
pub enum LiteralKindRepr {
    Integer(String),
    Float { raw: String },
    Str { text: String, raw_hash_count: Option<u8> },
    Bool(bool),
}

impl From<LiteralKindRepr> for LiteralKind {
    fn from(r: LiteralKindRepr) -> Self {
        match r {
            LiteralKindRepr::Integer(t) => LiteralKind::Integer(t),
            LiteralKindRepr::Float { raw } => LiteralKind::Float { value: super::lexer::NumberLiteral::new(&raw).float_value(), raw },
            LiteralKindRepr::Str { text, raw_hash_count: raw_hashes } => LiteralKind::Str { text, raw_hash_count: raw_hashes },
            LiteralKindRepr::Bool(b) => LiteralKind::Bool(b),
        }
    }
}

impl From<LiteralKind> for LiteralKindRepr {
    fn from(k: LiteralKind) -> Self {
        match k {
            LiteralKind::Integer(t) => LiteralKindRepr::Integer(t),
            LiteralKind::Float { raw, .. } => LiteralKindRepr::Float { raw },
            LiteralKind::Str { text, raw_hash_count: raw_hashes } => LiteralKindRepr::Str { text, raw_hash_count: raw_hashes },
            LiteralKind::Bool(b) => LiteralKindRepr::Bool(b),
        }
    }
}

/// A prefix arithmetic or logical operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyntaxUnaryOperator {
    Neg,
    Not,
}

/// An arithmetic, bitwise, logical or comparison operator between expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOperator {
    Add, Sub, Mul, Div, Rem, BitXor, BitAnd, BitOr, Shl, Shr,
    And, Or, Eq, Ne, LessThan, LessEqual, GreaterThan, GreaterEqual,
}

/// An argument: positional, `name: value` after the positional ones, or `..name` (§3.2.15).
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxArgument {
    pub name: Option<Identifier>,
    /// Written `..name`: `value` is the path `name`, passed whole as the named variadic of the call. The authored
    /// form is kept, as `SyntaxFieldInitializer::shorthand` keeps its own.
    pub forward: bool,
    pub value: SyntaxExpression,
    pub span: Location,
}

/// `name: value` in a struct expression, a template or an instance's param block.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxFieldInitializer {
    pub name: Identifier,
    pub value: SyntaxExpression,
    /// Written `{ r }` for `{ r: r }`: the authored form is kept.
    pub shorthand: bool,
    pub span: Location,
}

/// One match arm, including its pattern, optional guard and body.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxArm {
    pub meta: SyntaxMetadata,
    pub pattern: SyntaxPattern,
    pub guard: Option<SyntaxExpression>,
    pub body: SyntaxExpression,
    pub span: Location,
}

/// A closure parameter's pattern and optional type annotation.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxClosureParam {
    pub pattern: SyntaxPattern,
    pub value_type: Option<SyntaxType>,
    pub span: Location,
}

/// The authored forms of expressions, including control flow and calls.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxExpressionKind {
    Literal(Literal),
    Path(SyntaxPath),
    Unary { op: SyntaxUnaryOperator, expression: Box<SyntaxExpression> },
    Binary { op: BinaryOperator, left: Box<SyntaxExpression>, right: Box<SyntaxExpression> },
    /// `lhs = rhs` (`op: None`) or `lhs += rhs`.
    Assign { op: Option<BinaryOperator>, left: Box<SyntaxExpression>, right: Box<SyntaxExpression> },
    Cast { expression: Box<SyntaxExpression>, value_type: SyntaxType },
    /// `callee(args)`. `params` is the `{ name: value }` block of an instance;
    /// whether the callee names a module is decided by name resolution.
    Call { callee: Box<SyntaxExpression>, arguments: Vec<SyntaxArgument>, params: Option<Vec<SyntaxFieldInitializer>> },
    MethodCall { receiver: Box<SyntaxExpression>, method: Identifier, generics: Option<GenericArguments>, arguments: Vec<SyntaxArgument> },
    /// `e.name`; a tuple index `e.0` has the digits as its name.
    Field { expression: Box<SyntaxExpression>, name: Identifier },
    Index { expression: Box<SyntaxExpression>, index: Box<SyntaxExpression> },
    Range { low: Option<Box<SyntaxExpression>>, high: Option<Box<SyntaxExpression>>, inclusive: bool },
    /// `(e)`, kept so the printer reproduces the grouping.
    Parenthesized(Box<SyntaxExpression>),
    /// `(a, b)`; the unit value is `()`.
    Tuple(Vec<SyntaxExpression>),
    Array(Vec<SyntaxExpression>),
    ArrayRepeat { element: Box<SyntaxExpression>, len: Box<SyntaxExpression> },
    /// `Path { name: value, .. }`: a struct expression, a bundle literal or a template.
    Struct { path: SyntaxPath, fields: Vec<SyntaxFieldInitializer> },
    Block(SyntaxBlock),
    If { condition: Box<SyntaxExpression>, then: SyntaxBlock, else_: Option<Box<SyntaxExpression>> },
    /// `let pat = expr` in a condition.
    Let { pattern: SyntaxPattern, expression: Box<SyntaxExpression> },
    Match { scrutinee: Box<SyntaxExpression>, arms: Vec<SyntaxArm> },
    While { condition: Box<SyntaxExpression>, body: SyntaxBlock },
    Loop { body: SyntaxBlock },
    For { pattern: SyntaxPattern, iter: Box<SyntaxExpression>, body: SyntaxBlock },
    Break(Option<Box<SyntaxExpression>>),
    Continue,
    Return(Option<Box<SyntaxExpression>>),
    Closure { params: Vec<SyntaxClosureParam>, return_type: Option<SyntaxType>, body: Box<SyntaxExpression> },
    /// `e?`
    Try(Box<SyntaxExpression>),
    /// A malformed expression already reported by a diagnostic.
    Error,
}

// ---- statements -------------------------------------------------------------------------------

/// An authored block of statements and its source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxBlock {
    pub statements: Vec<SyntaxStatement>,
    pub span: Location,
}

/// A statement with its metadata and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxStatement {
    /// Outer doc comments and attributes before the statement (an item
    /// statement keeps its own on the item).
    pub meta: SyntaxMetadata,
    pub kind: SyntaxStatementKind,
    pub span: Location,
}

/// The statement forms accepted by the parser before context checks.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxStatementKind {
    /// `let pat: ty = init else { diverge };` (`else_` only with an `init`).
    Let { pattern: SyntaxPattern, value_type: Option<SyntaxType>, initial_value: Option<SyntaxExpression>, else_: Option<SyntaxBlock> },
    /// An expression statement. `semi: false` on the last statement of a
    /// block is the block's value.
    Expression { expression: SyntaxExpression, semi: bool },
    /// A Rust item inside a block (`const`, `fn`, `use`, ...).
    Item(Box<Item>),
    /// `probe +> value;` (B.3 `contribution`).
    Contribution { left: SyntaxExpression, right: SyntaxExpression },
    /// `place <- value [after delay];` (B.3 `commit`).
    Commit { place: SyntaxExpression, value: SyntaxExpression, after: Option<SyntaxExpression> },
    /// A lone `;`.
    Empty,
    /// `signal name: type = init;`, a module-body form. Parsed in any block
    /// so a context check can report it where it is not allowed.
    Signal { name: Identifier, value_type: SyntaxType, initial_value: Option<SyntaxExpression> },
    /// `on event { .. }`, a `digital` form, parsed for the same reason.
    Reaction(SyntaxReaction),
}

// ---- items ------------------------------------------------------------------------------------

/// An authored item with its metadata, visibility and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub meta: SyntaxMetadata,
    pub public: bool,
    pub kind: ItemKind,
    pub span: Location,
}

/// The declarations and behavior blocks accepted as source items.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    Fn(FnDeclaration),
    Struct(StructDeclaration),
    Enum(EnumDeclaration),
    Impl(ImplBlock),
    Trait(TraitDeclaration),
    Const(ConstItem),
    Use(UseTree),
    Mod(ModItem),
    Nature(NatureDeclaration),
    Module(SyntaxModuleDeclaration),
    Behavior(BehaviorBlock),
    /// A malformed item already reported by a diagnostic (a macro definition).
    Error,
}

/// A function signature and its optional authored body.
#[derive(Debug, Clone, PartialEq)]
pub struct FnDeclaration {
    pub is_const: bool,
    /// `extern "C" fn`: the ABI string.
    pub abi: Option<Literal>,
    pub name: Identifier,
    pub generics: Option<Generics>,
    pub params: Vec<SyntaxFnParam>,
    pub return_type: Option<SyntaxType>,
    /// `where expr`: a boolean const expression.
    pub where_: Option<SyntaxExpression>,
    /// `None` for a declaration ending in `;` (an `extern` function).
    pub body: Option<SyntaxBlock>,
}

/// The authored forms of a function parameter.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxFnParam {
    /// `self`
    SelfValue(Location),
    Named { name: Identifier, value_type: SyntaxType, span: Location },
    /// `..name: F`: the named variadic (§3.2.11), written with its two dots.
    Variadic { name: Identifier, value_type: SyntaxType, span: Location },
    /// A malformed parameter already reported by a diagnostic (`E0143`).
    Error(Location),
}

/// The direction written on a port or bundle field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    In,
    Out,
}

/// A `struct` or `enum` variant body.
#[derive(Debug, Clone, PartialEq)]
pub enum Fields {
    Named(Vec<SyntaxField>),
    Tuple(Vec<SyntaxField>),
    Unit,
}

/// `struct_field`: with a carrier type it makes the struct a bundle.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxField {
    pub meta: SyntaxMetadata,
    pub public: bool,
    pub direction: Option<Direction>,
    /// `None` in a tuple field.
    pub name: Option<Identifier>,
    pub value_type: SyntaxType,
    /// `= value` after the type of an `in` or `out` field of a bundle: the initial value of the carrier that field becomes on the side that drives it.
    pub initial_value: Option<SyntaxExpression>,
    pub span: Location,
}

/// An authored struct declaration, including its field form.
#[derive(Debug, Clone, PartialEq)]
pub struct StructDeclaration {
    /// `extern "intrinsic" struct`: the ABI string of a struct whose layout the core provides (§3 rule 10).
    pub abi: Option<Literal>,
    pub name: Identifier,
    pub generics: Option<Generics>,
    pub fields: Fields,
}

/// An authored enumeration and its variants.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumDeclaration {
    pub name: Identifier,
    pub generics: Option<Generics>,
    pub variants: Vec<SyntaxVariant>,
}

/// An enumeration variant with its fields and optional discriminant.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxVariant {
    pub meta: SyntaxMetadata,
    pub name: Identifier,
    pub fields: Fields,
    pub discriminant: Option<SyntaxExpression>,
    pub span: Location,
}

/// An inherent or trait implementation and its authored items.
#[derive(Debug, Clone, PartialEq)]
pub struct ImplBlock {
    pub generics: Option<Generics>,
    /// `impl Trait for Type`: the trait, when `for` is present.
    pub trait_: Option<SyntaxPath>,
    pub self_value_type: SyntaxType,
    pub items: Vec<ImplItem>,
}

/// An implementation or trait item with its metadata and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct ImplItem {
    pub meta: SyntaxMetadata,
    pub public: bool,
    pub kind: ImplItemKind,
    pub span: Location,
}

/// A function or constant declared inside an implementation or trait.
#[derive(Debug, Clone, PartialEq)]
pub enum ImplItemKind {
    Fn(FnDeclaration),
    Const(ConstItem),
}

/// An authored trait, its supertraits and its items.
#[derive(Debug, Clone, PartialEq)]
pub struct TraitDeclaration {
    pub name: Identifier,
    pub generics: Option<Generics>,
    pub supertraits: Vec<SyntaxPath>,
    pub items: Vec<ImplItem>,
}

/// `const NAME: ty = value;`; the value is absent in a trait.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstItem {
    pub name: Identifier,
    pub value_type: SyntaxType,
    pub value: Option<SyntaxExpression>,
}

/// An import path and its authored continuation.
#[derive(Debug, Clone, PartialEq)]
pub struct UseTree {
    pub path: Vec<Identifier>,
    pub kind: UseKind,
    pub span: Location,
}

/// A simple, glob or grouped continuation of an import path.
#[derive(Debug, Clone, PartialEq)]
pub enum UseKind {
    Simple { alias: Option<Identifier> },
    Glob,
    Group(Vec<UseTree>),
}

/// An inline or externally sourced namespace declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct ModItem {
    pub name: Identifier,
    /// `None` for `mod name;`.
    pub items: Option<Vec<Item>>,
}

// ---- natures, modules, behavior ---------------------------------------------------------------

/// An authored nature declaration and its fields.
#[derive(Debug, Clone, PartialEq)]
pub struct NatureDeclaration {
    pub name: Identifier,
    pub generics: Option<Generics>,
    pub fields: Vec<NatureField>,
}

/// A nature field with its metadata and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct NatureField {
    pub meta: SyntaxMetadata,
    pub kind: NatureFieldKind,
    pub span: Location,
}

/// The potential or flow role of a nature quantity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyntaxQuantity {
    Potential,
    Flow,
}

/// A quantity declaration or value type within a nature.
#[derive(Debug, Clone, PartialEq)]
pub enum NatureFieldKind {
    /// `potential: Voltage { access: v, units: "V" }`
    Quantity { which: SyntaxQuantity, name: Identifier, attributes: Vec<SyntaxFieldInitializer> },
    /// `value: T`
    Value(SyntaxType),
}

/// An authored hardware module signature, body and optional result.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxModuleDeclaration {
    /// `extern "osdi" module`: the ABI string.
    pub abi: Option<Literal>,
    pub name: Identifier,
    pub generics: Option<Generics>,
    pub ports: Vec<SyntaxPort>,
    /// `-> T`
    pub return_type: Option<SyntaxType>,
    pub where_: Option<SyntaxExpression>,
    pub body: Vec<ModuleItem>,
    /// A trailing expression: the module's result.
    pub result: Option<SyntaxExpression>,
}

/// A module port with its type, optional direction and default.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxPort {
    pub meta: SyntaxMetadata,
    pub direction: Option<Direction>,
    pub name: Identifier,
    pub value_type: SyntaxType,
    pub default: Option<SyntaxExpression>,
    pub span: Location,
}

/// A module body item with its metadata, visibility and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleItem {
    pub meta: SyntaxMetadata,
    pub public: bool,
    pub kind: ModuleItemKind,
    pub span: Location,
}

/// The declarations, definitions and generation forms in a module body.
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleItemKind {
    /// `name: ty = default where cond;`
    Param { name: Identifier, value_type: SyntaxType, default: Option<SyntaxExpression>, where_: Option<SyntaxExpression> },
    /// `signal name: sigtype = init;`
    Signal { name: Identifier, value_type: SyntaxType, initial_value: Option<SyntaxExpression> },
    Let { pattern: SyntaxPattern, value: SyntaxExpression },
    /// `place = value after delay;`
    Definition { place: SyntaxExpression, value: SyntaxExpression, after: Option<SyntaxExpression> },
    Generation(SyntaxGeneration<ModuleItem>),
    /// A malformed item already reported by a diagnostic.
    Error,
}

/// `gen<X>`: generation `for`/`if` over params, repeating a production `X`.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxGeneration<X> {
    pub kind: GenerationKind<X>,
    pub span: Location,
}

/// An authored conditional or iterative generation over items of type `X`.
#[derive(Debug, Clone, PartialEq)]
pub enum GenerationKind<X> {
    For { pattern: SyntaxPattern, iter: SyntaxExpression, body: Vec<X> },
    If { condition: SyntaxExpression, then: Vec<X>, else_: Option<Box<GenerationElse<X>>> },
}

/// The block or nested conditional following a generation's `else`.
#[derive(Debug, Clone, PartialEq)]
pub enum GenerationElse<X> {
    Block(Vec<X>),
    If(SyntaxGeneration<X>),
}

/// The analog or digital domain of a behavior block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BehaviorKind {
    Analog,
    Digital,
}

/// An authored behavior block and the module it targets.
#[derive(Debug, Clone, PartialEq)]
pub struct BehaviorBlock {
    pub kind: BehaviorKind,
    /// `analog<N, M>`: the generic names of the module, in order.
    pub names: Vec<Identifier>,
    /// The module the block belongs to, with its generic arguments.
    pub target: SyntaxPath,
    pub body: BehaviorBody,
}

/// The statements of an analog block or items of a digital block.
#[derive(Debug, Clone, PartialEq)]
pub enum BehaviorBody {
    Analog(Vec<SyntaxStatement>),
    Digital(Vec<DigitalItem>),
}

/// A digital behavior item with its metadata and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct DigitalItem {
    pub meta: SyntaxMetadata,
    pub kind: DigitalItemKind,
    pub span: Location,
}

/// A reaction or generation in a digital behavior block.
#[derive(Debug, Clone, PartialEq)]
pub enum DigitalItemKind {
    Reaction(SyntaxReaction),
    Generation(SyntaxGeneration<DigitalItem>),
    /// A malformed item already reported by a diagnostic (`E0434`).
    Error,
}

/// `on event { statements and commits }`
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxReaction {
    pub event: SyntaxExpression,
    pub body: SyntaxBlock,
}

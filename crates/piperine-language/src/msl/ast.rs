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
    /// Items in source order.
    pub items: Vec<Item>,
    /// Source range of the file.
    pub span: Location,
}

/// A doc comment: `///` or `//!` (the text after the marker) or, with
/// `block`, `/** */` or `/*! */` (the text between the markers), verbatim.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxDoc {
    /// Comment text without its markers.
    pub text: String,
    /// Whether this is a block comment.
    pub block: bool,
    /// Source range of the comment.
    pub span: Location,
}

/// An identifier with its range. Contextual keywords are identifiers.
#[derive(Debug, Clone, PartialEq)]
pub struct Identifier {
    /// The name, without any `r#` prefix.
    pub name: String,
    /// Written `r#name`.
    pub raw: bool,
    /// Source range of the identifier.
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
    /// Doc comments attached to the node.
    pub docs: Vec<SyntaxDoc>,
    /// Attributes attached to the node.
    pub attributes: Vec<SyntaxAttribute>,
}

/// `#[path]`, `#[path(args)]` or `#[path = expr]`.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxAttribute {
    /// Attribute name.
    pub path: SyntaxPath,
    /// Input following the name.
    pub input: AttributeInput,
    /// Source range of the attribute.
    pub span: Location,
}

/// The input written after an attribute's path, if any.
#[derive(Debug, Clone, PartialEq)]
pub enum AttributeInput {
    /// No input after the path.
    None,
    /// `#[doc = "text"]`
    Eq(SyntaxExpression),
    /// `#[derive(Repr, Clone)]`, `#[link("x.osdi", model = "bsim4")]`
    List(Vec<AttributeArgument>),
}

/// A path, literal or named literal in an attribute argument list.
#[derive(Debug, Clone, PartialEq)]
pub enum AttributeArgument {
    /// A path argument.
    Path(SyntaxPath),
    /// A literal argument.
    Literal(Literal),
    /// A named literal argument.
    NameValue(Identifier, Literal),
}

// ---- paths, generics, types -------------------------------------------------------------------

/// An authored sequence of path segments and its source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxPath {
    /// Segments in source order.
    pub segments: Vec<SyntaxPathSegment>,
    /// Source range of the path.
    pub span: Location,
}

/// One path segment; `self`, `Self`, `super` and `crate` are segments too.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxPathSegment {
    /// Name of this segment.
    pub identifier: Identifier,
    /// `Bit<u8>`, `idt::<Heat>` (a turbofish prints the same) or `Fn(Cell)`.
    pub arguments: Option<GenericArguments>,
}

/// Generic arguments written in angle brackets or function-bound syntax.
#[derive(Debug, Clone, PartialEq)]
pub enum GenericArguments {
    /// Arguments in angle brackets.
    Angle {
        /// Type and constant arguments in source order.
        arguments: Vec<GenericArgument>,
        /// Whether `::` precedes the opening angle bracket.
        after_double_colon: bool,
        /// Source range of the arguments.
        span: Location,
    },
    /// The `Fn(P) -> R` bound sugar.
    Parenthesized {
        /// Input types in source order.
        inputs: Vec<SyntaxType>,
        /// Return type, if written.
        output: Option<Box<SyntaxType>>,
        /// Source range of the arguments.
        span: Location,
    },
}

/// A type or constant expression supplied as a generic argument.
#[derive(Debug, Clone, PartialEq)]
pub enum GenericArgument {
    /// A type argument.
    Type(SyntaxType),
    /// A const argument: a literal or a `{ block }`.
    Const(SyntaxExpression),
}

/// `<T: Repr = bool, const A: u32>` on a declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct Generics {
    /// Parameters in source order.
    pub params: Vec<SyntaxGenericParam>,
    /// Source range of the parameter list.
    pub span: Location,
}

/// An authored generic parameter with its name and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxGenericParam {
    /// Parameter name.
    pub name: Identifier,
    /// Parameter form, bounds and default.
    pub kind: GenericParamKind,
    /// Source range of the parameter.
    pub span: Location,
}

/// The bounds and default of a type parameter, or the type and default of a constant parameter.
#[derive(Debug, Clone, PartialEq)]
pub enum GenericParamKind {
    /// A type or nature parameter: bounds and default.
    Type {
        /// Authored bounds.
        bounds: Vec<SyntaxPath>,
        /// Default type, if written.
        default: Option<SyntaxType>,
    },
    /// `const A: u32 = 4`.
    Const {
        /// Type of the constant parameter.
        value_type: SyntaxType,
        /// Default expression, if written.
        default: Option<SyntaxExpression>,
    },
}

/// An authored type and its source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxType {
    /// Authored type form.
    pub kind: SyntaxTypeKind,
    /// Source range of the type.
    pub span: Location,
}

/// The supported forms of an authored type.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxTypeKind {
    /// A named type.
    Path(SyntaxPath),
    /// `[T; N]`: `len` is a const expression.
    Array {
        /// Element type.
        element: Box<SyntaxType>,
        /// Constant length expression.
        len: Box<SyntaxExpression>,
    },
    /// `(A, B)`; the empty tuple is `()`.
    Tuple(Vec<SyntaxType>),
    /// `flip T`: reverses every direction of a bundle type.
    Flip(Box<SyntaxType>),
    /// `T?`: the type `Option<T>`, written as sugar in every type position (B.3.7, §1.2.15).
    Optional(Box<SyntaxType>),
    /// `fn(A, B) -> R`: a function-pointer type (`ret` is `None` for `fn()`).
    FnPointer {
        /// Parameter types.
        params: Vec<SyntaxType>,
        /// Return type, if written.
        return_type: Option<Box<SyntaxType>>,
    },
    /// `_`
    Infer,
}

// ---- patterns ---------------------------------------------------------------------------------

/// An authored pattern and its source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxPattern {
    /// Authored pattern form.
    pub kind: SyntaxPatternKind,
    /// Source range of the pattern.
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
    Identifier {
        /// Bound name.
        name: Identifier,
        /// Pattern following `@`, if written.
        sub: Option<Box<SyntaxPattern>>,
    },
    /// A literal, possibly negated: the expression is a `Literal` or a `Unary` of one.
    Literal(Box<SyntaxExpression>),
    /// A path naming a constant or a unit variant: `Phase::Liquid`.
    Path(SyntaxPath),
    /// A tuple pattern, including the empty tuple.
    Tuple(Vec<SyntaxPattern>),
    /// `Some(x)`, `Phase::Data(n)`.
    TupleStruct {
        /// Path to the tuple struct or variant.
        path: SyntaxPath,
        /// Component patterns in source order.
        patterns: Vec<SyntaxPattern>,
    },
    /// `Data { n }`, `Point { x: 0, .. }`.
    Struct {
        /// Path to the struct or variant.
        path: SyntaxPath,
        /// Authored field patterns.
        fields: Vec<FieldPattern>,
        /// Whether `..` was written.
        rest: bool,
    },
    /// `a | b`
    Or(Vec<SyntaxPattern>),
    /// `lo..hi`, `lo..=hi`
    Range {
        /// Lower bound, if written.
        low: Option<Box<SyntaxExpression>>,
        /// Upper bound, if written.
        high: Option<Box<SyntaxExpression>>,
        /// Whether the upper bound uses `..=`.
        inclusive: bool,
    },
    /// `[a, b, ..]`: an array pattern.
    Array(Vec<SyntaxPattern>),
}

/// A named field and optional explicit pattern in a struct pattern.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldPattern {
    /// Field name.
    pub name: Identifier,
    /// `None` is the shorthand `Point { x }`.
    pub pattern: Option<SyntaxPattern>,
    /// Source range of the field pattern.
    pub span: Location,
}

// ---- expressions ------------------------------------------------------------------------------

/// An authored expression and its source range.
#[derive(Debug, PartialEq)]
pub struct SyntaxExpression {
    /// Authored expression form.
    pub kind: SyntaxExpressionKind,
    /// Source range of the expression.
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
    /// Literal form and value.
    pub kind: LiteralKind,
    /// Source range of the literal.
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
    Float {
        /// Parsed value with the SI suffix applied.
        value: f64,
        /// Original literal text.
        raw: String,
    },
    /// The text between the quotes, escapes unprocessed; a raw string holds
    /// its body with backslash and quote escaped, and its number of `#`.
    Str {
        /// String body in the lexer's escaped representation.
        text: String,
        /// Number of raw-string hashes, or `None` for a non-raw string.
        raw_hash_count: Option<u8>,
    },
    /// A boolean literal.
    Bool(bool),
}

/// The serialized shape of a [`LiteralKind`]: every variant as is, a float as its
/// text only (a JSON number cannot hold `inf`, and the text is the truth).
#[derive(Serialize, Deserialize)]
pub enum LiteralKindRepr {
    /// Integer literal text, including any suffix.
    Integer(String),
    /// Floating-point literal stored as text.
    Float {
        /// Original literal text.
        raw: String,
    },
    /// String body and raw delimiter information.
    Str {
        /// String body in the lexer's escaped representation.
        text: String,
        /// Number of raw-string hashes, or `None` for a non-raw string.
        raw_hash_count: Option<u8>,
    },
    /// Boolean literal value.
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
    /// Arithmetic negation (`-`).
    Neg,
    /// Logical or bitwise negation (`!`).
    Not,
}

/// An arithmetic, bitwise, logical or comparison operator between expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOperator {
    /// Addition (`+`).
    Add,
    /// Subtraction (`-`).
    Sub,
    /// Multiplication (`*`).
    Mul,
    /// Division (`/`).
    Div,
    /// Remainder (`%`).
    Rem,
    /// Bitwise exclusive OR (`^`).
    BitXor,
    /// Bitwise AND (`&`).
    BitAnd,
    /// Bitwise OR (`|`).
    BitOr,
    /// Left shift (`<<`).
    Shl,
    /// Right shift (`>>`).
    Shr,
    /// Logical AND (`&&`).
    And,
    /// Logical OR (`||`).
    Or,
    /// Equality (`==`).
    Eq,
    /// Inequality (`!=`).
    Ne,
    /// Less than (`<`).
    LessThan,
    /// Less than or equal (`<=`).
    LessEqual,
    /// Greater than (`>`).
    GreaterThan,
    /// Greater than or equal (`>=`).
    GreaterEqual,
}

/// An argument: positional, `name: value` after the positional ones, or `..name` (§3.2.15).
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxArgument {
    /// Argument name, if written.
    pub name: Option<Identifier>,
    /// Written `..name`: `value` is the path `name`, passed whole as the named variadic of the call. The authored
    /// form is kept, as `SyntaxFieldInitializer::shorthand` keeps its own.
    pub forward: bool,
    /// Argument expression.
    pub value: SyntaxExpression,
    /// Source range of the argument.
    pub span: Location,
}

/// `name: value` in a struct expression, a template or an instance's param block.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxFieldInitializer {
    /// Field name.
    pub name: Identifier,
    /// Value expression.
    pub value: SyntaxExpression,
    /// Written `{ r }` for `{ r: r }`: the authored form is kept.
    pub shorthand: bool,
    /// Source range of the initializer.
    pub span: Location,
}

/// One match arm, including its pattern, optional guard and body.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxArm {
    /// Doc comments and attributes on the arm.
    pub meta: SyntaxMetadata,
    /// Pattern matched by the arm.
    pub pattern: SyntaxPattern,
    /// Guard expression, if written.
    pub guard: Option<SyntaxExpression>,
    /// Expression evaluated for the arm.
    pub body: SyntaxExpression,
    /// Source range of the arm.
    pub span: Location,
}

/// A closure parameter's pattern and optional type annotation.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxClosureParam {
    /// Parameter binding pattern.
    pub pattern: SyntaxPattern,
    /// Type annotation, if written.
    pub value_type: Option<SyntaxType>,
    /// Source range of the parameter.
    pub span: Location,
}

/// The authored forms of expressions, including control flow and calls.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxExpressionKind {
    /// A literal expression.
    Literal(Literal),
    /// A path expression.
    Path(SyntaxPath),
    /// A prefix operator applied to an expression.
    Unary {
        /// Prefix operator.
        op: SyntaxUnaryOperator,
        /// Operand.
        expression: Box<SyntaxExpression>,
    },
    /// A binary operation.
    Binary {
        /// Binary operator.
        op: BinaryOperator,
        /// Left operand.
        left: Box<SyntaxExpression>,
        /// Right operand.
        right: Box<SyntaxExpression>,
    },
    /// `lhs = rhs` (`op: None`) or `lhs += rhs`.
    Assign {
        /// Compound operator, or `None` for plain assignment.
        op: Option<BinaryOperator>,
        /// Assignment target.
        left: Box<SyntaxExpression>,
        /// Assigned expression.
        right: Box<SyntaxExpression>,
    },
    /// An `as` cast.
    Cast {
        /// Expression being cast.
        expression: Box<SyntaxExpression>,
        /// Target type.
        value_type: SyntaxType,
    },
    /// `callee(args)`. `params` is the `{ name: value }` block of an instance;
    /// whether the callee names a module is decided by name resolution.
    Call {
        /// Expression being called.
        callee: Box<SyntaxExpression>,
        /// Call arguments in source order.
        arguments: Vec<SyntaxArgument>,
        /// Instance parameter block, if written.
        params: Option<Vec<SyntaxFieldInitializer>>,
    },
    /// A method call on a receiver.
    MethodCall {
        /// Receiver expression.
        receiver: Box<SyntaxExpression>,
        /// Method name.
        method: Identifier,
        /// Generic arguments, if written.
        generics: Option<GenericArguments>,
        /// Call arguments in source order.
        arguments: Vec<SyntaxArgument>,
    },
    /// `e.name`; a tuple index `e.0` has the digits as its name.
    Field {
        /// Expression whose field is selected.
        expression: Box<SyntaxExpression>,
        /// Field name or tuple index.
        name: Identifier,
    },
    /// An indexed expression.
    Index {
        /// Expression being indexed.
        expression: Box<SyntaxExpression>,
        /// Index expression.
        index: Box<SyntaxExpression>,
    },
    /// A range expression.
    Range {
        /// Lower bound, if written.
        low: Option<Box<SyntaxExpression>>,
        /// Upper bound, if written.
        high: Option<Box<SyntaxExpression>>,
        /// Whether the upper bound uses `..=`.
        inclusive: bool,
    },
    /// `(e)`, kept so the printer reproduces the grouping.
    Parenthesized(Box<SyntaxExpression>),
    /// `(a, b)`; the unit value is `()`.
    Tuple(Vec<SyntaxExpression>),
    /// An array literal with explicit elements.
    Array(Vec<SyntaxExpression>),
    /// An array repeat expression `[element; len]`.
    ArrayRepeat {
        /// Repeated expression.
        element: Box<SyntaxExpression>,
        /// Length expression.
        len: Box<SyntaxExpression>,
    },
    /// `Path { name: value, .. }`: a struct expression, a bundle literal or a template.
    Struct {
        /// Path naming the constructed item.
        path: SyntaxPath,
        /// Field initializers in source order.
        fields: Vec<SyntaxFieldInitializer>,
    },
    /// A block expression.
    Block(SyntaxBlock),
    /// An `if` expression.
    If {
        /// Condition expression.
        condition: Box<SyntaxExpression>,
        /// Block executed when the condition holds.
        then: SyntaxBlock,
        /// Else block or nested `if`, if written.
        else_: Option<Box<SyntaxExpression>>,
    },
    /// `let pat = expr` in a condition.
    Let {
        /// Pattern to match.
        pattern: SyntaxPattern,
        /// Expression matched against the pattern.
        expression: Box<SyntaxExpression>,
    },
    /// A `match` expression.
    Match {
        /// Expression being matched.
        scrutinee: Box<SyntaxExpression>,
        /// Arms in source order.
        arms: Vec<SyntaxArm>,
    },
    /// A `while` loop.
    While {
        /// Loop condition.
        condition: Box<SyntaxExpression>,
        /// Loop body.
        body: SyntaxBlock,
    },
    /// An unconditional `loop`.
    Loop {
        /// Loop body.
        body: SyntaxBlock,
    },
    /// A `for` loop.
    For {
        /// Iteration binding pattern.
        pattern: SyntaxPattern,
        /// Iterated expression.
        iter: Box<SyntaxExpression>,
        /// Loop body.
        body: SyntaxBlock,
    },
    /// `break`, optionally with a value.
    Break(Option<Box<SyntaxExpression>>),
    /// `continue`.
    Continue,
    /// `return`, optionally with a value.
    Return(Option<Box<SyntaxExpression>>),
    /// A closure expression.
    Closure {
        /// Parameters in source order.
        params: Vec<SyntaxClosureParam>,
        /// Return type annotation, if written.
        return_type: Option<SyntaxType>,
        /// Closure body expression.
        body: Box<SyntaxExpression>,
    },
    /// `e?`
    Try(Box<SyntaxExpression>),
    /// A malformed expression already reported by a diagnostic.
    Error,
}

// ---- statements -------------------------------------------------------------------------------

/// An authored block of statements and its source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxBlock {
    /// Statements in source order.
    pub statements: Vec<SyntaxStatement>,
    /// Source range of the block.
    pub span: Location,
}

/// A statement with its metadata and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxStatement {
    /// Outer doc comments and attributes before the statement (an item
    /// statement keeps its own on the item).
    pub meta: SyntaxMetadata,
    /// Authored statement form.
    pub kind: SyntaxStatementKind,
    /// Source range of the statement.
    pub span: Location,
}

/// The statement forms accepted by the parser before context checks.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxStatementKind {
    /// `let pat: ty = init else { diverge };` (`else_` only with an `init`).
    Let {
        /// Binding pattern.
        pattern: SyntaxPattern,
        /// Type annotation, if written.
        value_type: Option<SyntaxType>,
        /// Initializer, if written.
        initial_value: Option<SyntaxExpression>,
        /// Else block, if written.
        else_: Option<SyntaxBlock>,
    },
    /// An expression statement. `semi: false` on the last statement of a
    /// block is the block's value.
    Expression {
        /// Statement expression.
        expression: SyntaxExpression,
        /// Whether a semicolon was written.
        semi: bool,
    },
    /// A Rust item inside a block (`const`, `fn`, `use`, ...).
    Item(Box<Item>),
    /// `probe +> value;` (B.3 `contribution`).
    Contribution {
        /// Probe receiving the contribution.
        left: SyntaxExpression,
        /// Contributed expression.
        right: SyntaxExpression,
    },
    /// `place <- value [after delay];` (B.3 `commit`).
    Commit {
        /// Commit target.
        place: SyntaxExpression,
        /// Value to commit.
        value: SyntaxExpression,
        /// Delay expression, if written.
        after: Option<SyntaxExpression>,
    },
    /// A lone `;`.
    Empty,
    /// `signal name: type = init;`, a module-body form. Parsed in any block
    /// so a context check can report it where it is not allowed.
    Signal {
        /// Signal name.
        name: Identifier,
        /// Signal type.
        value_type: SyntaxType,
        /// Initial value, if written.
        initial_value: Option<SyntaxExpression>,
    },
    /// `on event { .. }`, a `digital` form, parsed for the same reason.
    Reaction(SyntaxReaction),
}

// ---- items ------------------------------------------------------------------------------------

/// An authored item with its metadata, visibility and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Doc comments and attributes on the item.
    pub meta: SyntaxMetadata,
    /// Whether `pub` was written.
    pub public: bool,
    /// Authored item form.
    pub kind: ItemKind,
    /// Source range of the item.
    pub span: Location,
}

/// The declarations and behavior blocks accepted as source items.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    /// A function declaration.
    Fn(FnDeclaration),
    /// A struct declaration.
    Struct(StructDeclaration),
    /// An enum declaration.
    Enum(EnumDeclaration),
    /// An implementation block.
    Impl(ImplBlock),
    /// A trait declaration.
    Trait(TraitDeclaration),
    /// A constant declaration.
    Const(ConstItem),
    /// An import declaration.
    Use(UseTree),
    /// A namespace declaration.
    Mod(ModItem),
    /// A nature declaration.
    Nature(NatureDeclaration),
    /// A hardware module declaration.
    Module(SyntaxModuleDeclaration),
    /// A behavior block.
    Behavior(BehaviorBlock),
    /// `alias Name<G> = Target { bindings };`: a module with some params bound (§8.6).
    Alias(AliasDeclaration),
    /// A malformed item already reported by a diagnostic (a macro definition).
    Error,
}

/// `alias Name<G> = Target { name: value, .. };` as written (§8.6).
#[derive(Debug, Clone, PartialEq)]
pub struct AliasDeclaration {
    /// The alias's name.
    pub name: Identifier,
    /// Generic parameters, if written.
    pub generics: Option<Generics>,
    /// The target as written: a module or another alias, with its generic arguments.
    pub target: SyntaxPath,
    /// The binding block as written; `None` when the alias has no block (`alias N = M;`).
    pub bindings: Option<Vec<SyntaxFieldInitializer>>,
}

/// A function signature and its optional authored body.
#[derive(Debug, Clone, PartialEq)]
pub struct FnDeclaration {
    /// Whether `const` was written.
    pub is_const: bool,
    /// `extern "C" fn`: the ABI string.
    pub abi: Option<Literal>,
    /// Function name.
    pub name: Identifier,
    /// Generic parameters, if written.
    pub generics: Option<Generics>,
    /// Function parameters in source order.
    pub params: Vec<SyntaxFnParam>,
    /// Return type annotation, if written.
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
    /// A named, typed parameter.
    Named {
        /// The attributes written in front of the parameter (`#[stage(S)]`, A.1).
        meta: SyntaxMetadata,
        /// Parameter name.
        name: Identifier,
        /// Parameter type.
        value_type: SyntaxType,
        /// Source range of the parameter.
        span: Location,
    },
    /// `..name: F`: the named variadic (§3.2.11), written with its two dots.
    Variadic {
        /// The attributes written in front of the parameter.
        meta: SyntaxMetadata,
        /// Variadic parameter name.
        name: Identifier,
        /// Variadic parameter type.
        value_type: SyntaxType,
        /// Source range of the parameter.
        span: Location,
    },
    /// A malformed parameter already reported by a diagnostic (`E0143`).
    Error(Location),
}

impl SyntaxFnParam {
    /// This parameter with the attributes written in front of it; `self` and a malformed parameter carry none.
    pub fn with_meta(self, written: SyntaxMetadata) -> SyntaxFnParam {
        match self {
            SyntaxFnParam::Named { name, value_type, span, .. } => SyntaxFnParam::Named { meta: written, name, value_type, span },
            SyntaxFnParam::Variadic { name, value_type, span, .. } => SyntaxFnParam::Variadic { meta: written, name, value_type, span },
            other => other,
        }
    }
}

/// The direction written on a port or bundle field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    /// An `in` direction.
    In,
    /// An `out` direction.
    Out,
}

/// A `struct` or `enum` variant body.
#[derive(Debug, Clone, PartialEq)]
pub enum Fields {
    /// Named fields in braces.
    Named(Vec<SyntaxField>),
    /// Unnamed fields in parentheses.
    Tuple(Vec<SyntaxField>),
    /// No field body.
    Unit,
}

/// `struct_field`: with a carrier type it makes the struct a bundle.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxField {
    /// Doc comments and attributes on the field.
    pub meta: SyntaxMetadata,
    /// Whether `pub` was written.
    pub public: bool,
    /// Direction, if written.
    pub direction: Option<Direction>,
    /// `None` in a tuple field.
    pub name: Option<Identifier>,
    /// Field type.
    pub value_type: SyntaxType,
    /// `= value` after the type of an `in` or `out` field of a bundle: the initial value of the carrier that field becomes on the side that drives it.
    pub initial_value: Option<SyntaxExpression>,
    /// Source range of the field.
    pub span: Location,
}

/// An authored struct declaration, including its field form.
#[derive(Debug, Clone, PartialEq)]
pub struct StructDeclaration {
    /// `extern "intrinsic" struct`: the ABI string of a struct whose layout the core provides (§3 rule 10).
    pub abi: Option<Literal>,
    /// Struct name.
    pub name: Identifier,
    /// Generic parameters, if written.
    pub generics: Option<Generics>,
    /// Authored field form.
    pub fields: Fields,
}

/// An authored enumeration and its variants.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumDeclaration {
    /// Enum name.
    pub name: Identifier,
    /// Generic parameters, if written.
    pub generics: Option<Generics>,
    /// Variants in source order.
    pub variants: Vec<SyntaxVariant>,
}

/// An enumeration variant with its fields and optional discriminant.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxVariant {
    /// Doc comments and attributes on the variant.
    pub meta: SyntaxMetadata,
    /// Variant name.
    pub name: Identifier,
    /// Authored field form.
    pub fields: Fields,
    /// Discriminant expression, if written.
    pub discriminant: Option<SyntaxExpression>,
    /// Source range of the variant.
    pub span: Location,
}

/// An inherent or trait implementation and its authored items.
#[derive(Debug, Clone, PartialEq)]
pub struct ImplBlock {
    /// Generic parameters, if written.
    pub generics: Option<Generics>,
    /// `impl Trait for Type`: the trait, when `for` is present.
    pub trait_: Option<SyntaxPath>,
    /// Type being implemented.
    pub self_value_type: SyntaxType,
    /// Implementation items in source order.
    pub items: Vec<ImplItem>,
}

/// An implementation or trait item with its metadata and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct ImplItem {
    /// Doc comments and attributes on the item.
    pub meta: SyntaxMetadata,
    /// Whether `pub` was written.
    pub public: bool,
    /// Authored item form.
    pub kind: ImplItemKind,
    /// Source range of the item.
    pub span: Location,
}

/// A function or constant declared inside an implementation or trait.
#[derive(Debug, Clone, PartialEq)]
pub enum ImplItemKind {
    /// A function declaration.
    Fn(FnDeclaration),
    /// A constant declaration.
    Const(ConstItem),
}

/// An authored trait, its supertraits and its items.
#[derive(Debug, Clone, PartialEq)]
pub struct TraitDeclaration {
    /// `extern "intrinsic" trait`: the ABI string of a trait the core provides (§3 rule 10).
    pub abi: Option<Literal>,
    /// Trait name.
    pub name: Identifier,
    /// Generic parameters, if written.
    pub generics: Option<Generics>,
    /// Authored supertrait paths.
    pub supertraits: Vec<SyntaxPath>,
    /// Trait items in source order.
    pub items: Vec<ImplItem>,
}

/// `const NAME: ty = value;`; the value is absent in a trait.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstItem {
    /// Constant name.
    pub name: Identifier,
    /// Declared type.
    pub value_type: SyntaxType,
    /// Value expression, if written.
    pub value: Option<SyntaxExpression>,
}

/// An import path and its authored continuation.
#[derive(Debug, Clone, PartialEq)]
pub struct UseTree {
    /// Path prefix in source order.
    pub path: Vec<Identifier>,
    /// Continuation after the path prefix.
    pub kind: UseKind,
    /// Source range of the import tree.
    pub span: Location,
}

/// A simple, glob or grouped continuation of an import path.
#[derive(Debug, Clone, PartialEq)]
pub enum UseKind {
    /// A simple import, optionally renamed.
    Simple {
        /// Name following `as`, if written.
        alias: Option<Identifier>,
    },
    /// A glob import (`*`).
    Glob,
    /// A group of nested import trees.
    Group(Vec<UseTree>),
}

/// An inline or externally sourced namespace declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct ModItem {
    /// Namespace name.
    pub name: Identifier,
    /// `None` for `mod name;`.
    pub items: Option<Vec<Item>>,
}

// ---- natures, modules, behavior ---------------------------------------------------------------

/// An authored nature declaration and its fields.
#[derive(Debug, Clone, PartialEq)]
pub struct NatureDeclaration {
    /// Nature name.
    pub name: Identifier,
    /// Generic parameters, if written.
    pub generics: Option<Generics>,
    /// Nature fields in source order; none for `nature N;`, a nature declared by its capabilities.
    pub fields: Vec<NatureField>,
}

/// A nature field with its metadata and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct NatureField {
    /// Doc comments and attributes on the field.
    pub meta: SyntaxMetadata,
    /// Authored nature field form.
    pub kind: NatureFieldKind,
    /// Source range of the field.
    pub span: Location,
}

/// The potential or flow role of a nature quantity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyntaxQuantity {
    /// The `potential` quantity.
    Potential,
    /// The `flow` quantity.
    Flow,
}

/// A quantity declaration or value type within a nature.
#[derive(Debug, Clone, PartialEq)]
pub enum NatureFieldKind {
    /// `potential: Voltage { access: v, units: "V" }`
    Quantity {
        /// Potential or flow role.
        which: SyntaxQuantity,
        /// Quantity name.
        name: Identifier,
        /// Authored quantity attributes.
        attributes: Vec<SyntaxFieldInitializer>,
    },
    /// `value: T`
    Value(SyntaxType),
}

/// An authored hardware module signature, body and optional result.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxModuleDeclaration {
    /// `extern "osdi" module`: the ABI string.
    pub abi: Option<Literal>,
    /// Module name.
    pub name: Identifier,
    /// Generic parameters, if written.
    pub generics: Option<Generics>,
    /// Ports in source order.
    pub ports: Vec<SyntaxPort>,
    /// `-> T`
    pub return_type: Option<SyntaxType>,
    /// `where` expression, if written.
    pub where_: Option<SyntaxExpression>,
    /// Module body items in source order.
    pub body: Vec<ModuleItem>,
    /// A trailing expression: the module's result.
    pub result: Option<SyntaxExpression>,
}

/// A module port with its type, optional direction and default.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxPort {
    /// Doc comments and attributes on the port.
    pub meta: SyntaxMetadata,
    /// Direction, if written.
    pub direction: Option<Direction>,
    /// Port name.
    pub name: Identifier,
    /// Port type.
    pub value_type: SyntaxType,
    /// Default expression, if written.
    pub default: Option<SyntaxExpression>,
    /// Source range of the port.
    pub span: Location,
}

/// A module body item with its metadata, visibility and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleItem {
    /// Doc comments and attributes on the item.
    pub meta: SyntaxMetadata,
    /// Whether `pub` was written.
    pub public: bool,
    /// Authored module item form.
    pub kind: ModuleItemKind,
    /// Source range of the item.
    pub span: Location,
}

/// The declarations, definitions and generation forms in a module body.
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleItemKind {
    /// `name: ty = default where cond;`
    Param {
        /// Parameter name.
        name: Identifier,
        /// Parameter type.
        value_type: SyntaxType,
        /// Default expression, if written.
        default: Option<SyntaxExpression>,
        /// `where` expression, if written.
        where_: Option<SyntaxExpression>,
    },
    /// `signal name: sigtype = init;`
    Signal {
        /// Signal name.
        name: Identifier,
        /// Signal type.
        value_type: SyntaxType,
        /// Initial value, if written.
        initial_value: Option<SyntaxExpression>,
    },
    /// A module-body `let` binding.
    Let {
        /// Binding pattern.
        pattern: SyntaxPattern,
        /// Bound expression.
        value: SyntaxExpression,
    },
    /// `place = value after delay;`
    Definition {
        /// Definition target.
        place: SyntaxExpression,
        /// Defined expression.
        value: SyntaxExpression,
        /// Delay expression, if written.
        after: Option<SyntaxExpression>,
    },
    /// Conditional or iterative generation of module items.
    Generation(SyntaxGeneration<ModuleItem>),
    /// A malformed item already reported by a diagnostic.
    Error,
}

/// `gen<X>`: generation `for`/`if` over params, repeating a production `X`.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxGeneration<X> {
    /// Authored generation form.
    pub kind: GenerationKind<X>,
    /// Source range of the generation.
    pub span: Location,
}

/// An authored conditional or iterative generation over items of type `X`.
#[derive(Debug, Clone, PartialEq)]
pub enum GenerationKind<X> {
    /// Iterative generation.
    For {
        /// Iteration binding pattern.
        pattern: SyntaxPattern,
        /// Iterated expression.
        iter: SyntaxExpression,
        /// Generated body items.
        body: Vec<X>,
    },
    /// Conditional generation.
    If {
        /// Condition expression.
        condition: SyntaxExpression,
        /// Items in the `if` branch.
        then: Vec<X>,
        /// Else branch, if written.
        else_: Option<Box<GenerationElse<X>>>,
    },
}

/// The block or nested conditional following a generation's `else`.
#[derive(Debug, Clone, PartialEq)]
pub enum GenerationElse<X> {
    /// An `else` block of items.
    Block(Vec<X>),
    /// A nested `else if` generation.
    If(SyntaxGeneration<X>),
}

/// The analog or digital domain of a behavior block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BehaviorKind {
    /// Analog behavior.
    Analog,
    /// Digital behavior.
    Digital,
}

/// An authored behavior block and the module it targets.
#[derive(Debug, Clone, PartialEq)]
pub struct BehaviorBlock {
    /// Behavior domain.
    pub kind: BehaviorKind,
    /// `analog<N, M>`: the generic names of the module, in order.
    pub names: Vec<Identifier>,
    /// The module the block belongs to, with its generic arguments.
    pub target: SyntaxPath,
    /// Authored behavior body.
    pub body: BehaviorBody,
}

/// The statements of an analog block or items of a digital block.
#[derive(Debug, Clone, PartialEq)]
pub enum BehaviorBody {
    /// Statements in an analog block.
    Analog(Vec<SyntaxStatement>),
    /// Items in a digital block.
    Digital(Vec<DigitalItem>),
}

/// A digital behavior item with its metadata and source range.
#[derive(Debug, Clone, PartialEq)]
pub struct DigitalItem {
    /// Doc comments and attributes on the item.
    pub meta: SyntaxMetadata,
    /// Authored digital item form.
    pub kind: DigitalItemKind,
    /// Source range of the item.
    pub span: Location,
}

/// A reaction or generation in a digital behavior block.
#[derive(Debug, Clone, PartialEq)]
pub enum DigitalItemKind {
    /// An event reaction.
    Reaction(SyntaxReaction),
    /// Conditional or iterative generation of digital items.
    Generation(SyntaxGeneration<DigitalItem>),
    /// A malformed item already reported by a diagnostic (`E0434`).
    Error,
}

/// `on event { statements and commits }`
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxReaction {
    /// Event expression following `on`.
    pub event: SyntaxExpression,
    /// Reaction body.
    pub body: SyntaxBlock,
}

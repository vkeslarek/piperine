//! Body nodes: every statement, expression, pattern, type and path as an
//! id-addressed node, one variant per syntax-tree variant, nothing desugared.
//! Children are ids into the design's arenas; `owner` is the nearest
//! enclosing declaration.

use serde::{Deserialize, Serialize};

pub use crate::msl::ast::{BehaviorKind, BinOp, Direction, Literal, LiteralKind, SyntaxUnaryOp};
pub use crate::msl::ast::Quantity as QuantityRole;

use super::decl::Name;
use super::ids::{DeclarationId, BodyExpressionId, PatternId, PathId, BodyStatementId, TypeId};
use super::meta::Meta;
use super::resolution::{CallClass, Resolution, StructClass};
use crate::msl::Span;

// ---- paths and generic arguments ----------------------------------------------------------

/// `a::b<T>::c`. A path's resolution is its last segment's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathNode {
    pub segments: Vec<PathSegment>,
    pub span: Span,
    pub owner: DeclarationId,
}

/// One segment; `self`, `Self`, `super` and `crate` are segments too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathSegment {
    pub name: Name,
    pub arguments: Option<GenericArgumentsNode>,
    pub resolution: Resolution,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GenericArgumentsNode {
    /// `<A, B>` or the turbofish `::<A, B>`.
    Angle { arguments: Vec<GenericArgumentNode>, after_double_colon: bool, span: Span },
    /// The `Fn(P) -> R` bound sugar.
    Parenthesized { inputs: Vec<TypeId>, output: Option<TypeId>, span: Span },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GenericArgumentNode {
    Type(TypeId),
    /// A const argument: a literal or a `{ block }`.
    Const(BodyExpressionId),
}

// ---- types ---------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypeNode {
    pub kind: TypeKind,
    pub span: Span,
    pub owner: DeclarationId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TypeKind {
    Path(PathId),
    /// `[T; N]`: `len` is a const expression.
    Array { element: TypeId, len: BodyExpressionId },
    /// `(A, B)`; the empty tuple is `()`.
    Tuple(Vec<TypeId>),
    /// `flip T`
    Flip(TypeId),
    /// `fn(A, B) -> R`; `ret` is `None` for `fn()`.
    FnPointer { params: Vec<TypeId>, return_type: Option<TypeId> },
    /// `_`
    Infer,
}

// ---- patterns ------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatternNode {
    pub kind: BodyPatternKind,
    pub span: Span,
    pub owner: DeclarationId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BodyPatternKind {
    /// `_`
    Wild,
    /// `..`
    Rest,
    /// `x`, `x @ p`. `binding` is the `Binding`
    /// declaration the identifier introduces (the lowering cannot tell a
    /// binder from a constant name; resolution can). `res` is what a plain
    /// name resolves to when it names a constant, a unit variant or a unit
    /// struct (§1): then the pattern is a path and binds nothing. It stays
    /// `Unresolved` for a binder.
    Identifier { name: Name, sub: Option<PatternId>, binding: DeclarationId, resolution: Resolution },
    /// A literal, possibly negated.
    Literal(BodyExpressionId),
    /// A path naming a constant or a unit variant.
    Path(PathId),
    Tuple(Vec<PatternId>),
    TupleStruct { path: PathId, patterns: Vec<PatternId> },
    Struct { path: PathId, fields: Vec<FieldPatternNode>, rest: bool },
    Or(Vec<PatternId>),
    Range { low: Option<BodyExpressionId>, high: Option<BodyExpressionId>, inclusive: bool },
    /// `[a, b, ..]`: an array pattern.
    Array(Vec<PatternId>),
}

/// `name: pat` in a struct pattern. The shorthand `Point { x }` has no `pat`
/// and introduces the `Binding` named by `binding`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldPatternNode {
    pub name: Name,
    pub pattern: Option<PatternId>,
    pub binding: Option<DeclarationId>,
    /// The field of the struct or variant that the name stands for.
    pub resolution: Resolution,
    pub span: Span,
}

// ---- expressions ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpressionNode {
    pub kind: BodyExpressionKind,
    pub span: Span,
    pub owner: DeclarationId,
}

/// An argument: positional, or `name: value` after the positional ones. The
/// name links to the port, param or field it names once the callee is
/// classified.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyArgument {
    pub name: Option<Name>,
    /// Written `..name`: `value` is the path `name`, passed whole as the named variadic of the call.
    pub forward: bool,
    pub value: BodyExpressionId,
    pub resolution: Resolution,
    pub span: Span,
}

/// `name: value` in a struct expression, a template or an instance's param
/// block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyFieldInitializer {
    pub name: Name,
    pub value: BodyExpressionId,
    /// Written `{ r }` for `{ r: r }`.
    pub shorthand: bool,
    pub resolution: Resolution,
    pub span: Span,
}

impl BodyFieldInitializer {
    /// Whether the field was written `name` for `name: name`.
    pub fn is_shorthand(&self) -> bool {
        self.shorthand
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Arm {
    pub meta: Meta,
    pub pattern: PatternId,
    pub guard: Option<BodyExpressionId>,
    pub body: BodyExpressionId,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClosureParam {
    pub pattern: PatternId,
    pub value_type: Option<TypeId>,
    pub span: Span,
}

/// `{ stmts }`, held by value by the node that owns it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockNode {
    pub statements: Vec<BodyStatementId>,
    pub span: Span,
}

/// One variant per `ast::BodyExpressionKind` variant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BodyExpressionKind {
    Literal(Literal),
    Path(PathId),
    Unary { op: SyntaxUnaryOp, expression: BodyExpressionId },
    Binary { op: BinOp, left: BodyExpressionId, right: BodyExpressionId },
    /// `lhs = rhs` (`op: None`) or `lhs += rhs`.
    Assign { op: Option<BinOp>, left: BodyExpressionId, right: BodyExpressionId },
    Cast { expression: BodyExpressionId, value_type: TypeId },
    /// `params` is the `{ name: value }` block of an instance.
    Call { callee: BodyExpressionId, arguments: Vec<BodyArgument>, params: Option<Vec<BodyFieldInitializer>>, class: CallClass },
    MethodCall { receiver: BodyExpressionId, method: Name, generics: Option<GenericArgumentsNode>, arguments: Vec<BodyArgument>, resolution: Resolution },
    /// `e.name`; a tuple index `e.0` has the digits as its name.
    Field { expression: BodyExpressionId, name: Name, resolution: Resolution },
    Index { expression: BodyExpressionId, index: BodyExpressionId },
    Range { low: Option<BodyExpressionId>, high: Option<BodyExpressionId>, inclusive: bool },
    Parenthesized(BodyExpressionId),
    Tuple(Vec<BodyExpressionId>),
    Array(Vec<BodyExpressionId>),
    ArrayRepeat { element: BodyExpressionId, len: BodyExpressionId },
    Struct { path: PathId, fields: Vec<BodyFieldInitializer>, class: StructClass },
    Block(BlockNode),
    If { condition: BodyExpressionId, then: BlockNode, else_: Option<BodyExpressionId> },
    /// `let pat = expr` in a condition.
    Let { pattern: PatternId, expression: BodyExpressionId },
    Match { scrutinee: BodyExpressionId, arms: Vec<Arm> },
    While { condition: BodyExpressionId, body: BlockNode },
    Loop { body: BlockNode },
    For { pattern: PatternId, iter: BodyExpressionId, body: BlockNode },
    Break(Option<BodyExpressionId>),
    Continue,
    Return(Option<BodyExpressionId>),
    Closure { params: Vec<ClosureParam>, return_type: Option<TypeId>, body: BodyExpressionId },
    /// `e?`
    Try(BodyExpressionId),
    /// A malformed expression already reported by a diagnostic.
    Error,
}

// ---- statements ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatementNode {
    /// Outer doc comments and attributes before the statement.
    pub meta: Meta,
    pub kind: BodyStatementKind,
    pub span: Span,
    pub owner: DeclarationId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BodyStatementKind {
    /// `let pat: ty = init else { diverge };`
    Let { pattern: PatternId, value_type: Option<TypeId>, initial_value: Option<BodyExpressionId>, else_: Option<BlockNode> },
    /// `semi: false` on the last statement of a block is the block's value.
    Expression { expression: BodyExpressionId, semi: bool },
    /// An item written inside a block; the declaration is a child of the
    /// enclosing declaration.
    Item(DeclarationId),
    /// `lhs +> rhs;`
    Contribution { left: BodyExpressionId, right: BodyExpressionId },
    /// `place <- value [after delay];`
    Commit { place: BodyExpressionId, value: BodyExpressionId, after: Option<BodyExpressionId> },
    /// A lone `;`.
    Empty,
    /// `signal name: type = init;`: the `Signal` declaration.
    Signal(DeclarationId),
    /// `on event { ... }`: the `Reaction` declaration.
    Reaction(DeclarationId),
}

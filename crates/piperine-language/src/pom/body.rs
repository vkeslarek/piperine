//! Body nodes: every statement, expression, pattern, type and path as an
//! id-addressed node, one variant per syntax-tree variant, nothing desugared.
//! Children are ids into the design's arenas; `owner` is the nearest
//! enclosing declaration.

use serde::{Deserialize, Serialize};

pub use crate::msl::ast::{BehaviorKind, BinaryOperator, Direction, Literal, LiteralKind, SyntaxUnaryOperator};

use super::declaration::Name;
use super::ids::{DeclarationId, BodyExpressionId, PatternId, PathId, BodyStatementId, BodyTypeId};
use super::meta::PomMetadata;
use super::resolution::{CallClass, PomResolution, StructClass};
use crate::msl::Span;

// ---- paths and generic arguments ----------------------------------------------------------

/// `a::b<T>::c`. A path's resolution is its last segment's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathNode {
    /// Segments in source order.
    pub segments: Vec<PathSegment>,
    /// Source range of the path.
    pub span: Span,
    /// Nearest enclosing declaration.
    pub owner: DeclarationId,
}

/// One segment; `self`, `Self`, `super` and `crate` are segments too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathSegment {
    /// Authored segment name.
    pub name: Name,
    /// Generic arguments on this segment, if present.
    pub arguments: Option<GenericArgumentsNode>,
    /// Resolution of this segment.
    pub resolution: PomResolution,
}

/// Authored generic arguments with references to the design's type and expression arenas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GenericArgumentsNode {
    /// `<A, B>` or the turbofish `::<A, B>`.
    Angle {
        /// Arguments in source order.
        arguments: Vec<GenericArgumentNode>,
        /// Whether the arguments follow `::`.
        after_double_colon: bool,
        /// Source range of the arguments.
        span: Span,
    },
    /// The `Fn(P) -> R` bound sugar.
    Parenthesized {
        /// Input types in source order.
        inputs: Vec<BodyTypeId>,
        /// Authored return type, if present.
        output: Option<BodyTypeId>,
        /// Source range of the arguments.
        span: Span,
    },
}

/// A type or constant expression supplied as a generic argument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenericArgumentNode {
    /// A type argument.
    Type(BodyTypeId),
    /// A const argument: a literal or a `{ block }`.
    Const(BodyExpressionId),
}

// ---- types ---------------------------------------------------------------------------------

/// An authored type in the design arena, with its source range and owner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypeNode {
    /// Authored type form.
    pub kind: BodyTypeKind,
    /// Source range of the type.
    pub span: Span,
    /// Nearest enclosing declaration.
    pub owner: DeclarationId,
}

/// Authored type forms whose children refer to design arenas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BodyTypeKind {
    /// A named type path.
    Path(PathId),
    /// `[T; N]`: `len` is a const expression.
    Array {
        /// Element type.
        element: BodyTypeId,
        /// Array length expression.
        len: BodyExpressionId,
    },
    /// `(A, B)`; the empty tuple is `()`.
    Tuple(Vec<BodyTypeId>),
    /// `flip T`
    Flip(BodyTypeId),
    /// `T?`, as written: the type `Option<T>` (§1.2.15).
    Optional(BodyTypeId),
    /// `fn(A, B) -> R`; `ret` is `None` for `fn()`.
    FnPointer {
        /// Parameter types in source order.
        params: Vec<BodyTypeId>,
        /// Authored return type, if present.
        return_type: Option<BodyTypeId>,
    },
    /// `_`
    Infer,
}

// ---- patterns ------------------------------------------------------------------------------

/// An authored pattern in the design arena, with its source range and owner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatternNode {
    /// Authored pattern form.
    pub kind: BodyPatternKind,
    /// Source range of the pattern.
    pub span: Span,
    /// Nearest enclosing declaration.
    pub owner: DeclarationId,
}

/// Authored pattern forms and their binding or name-resolution links.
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
    Identifier {
        /// Authored identifier.
        name: Name,
        /// Pattern following `@`, if present.
        sub: Option<PatternId>,
        /// Binding declaration created during lowering.
        binding: DeclarationId,
        /// Resolution when the name denotes a value rather than a binding.
        resolution: PomResolution,
    },
    /// A literal, possibly negated.
    Literal(BodyExpressionId),
    /// A path naming a constant or a unit variant.
    Path(PathId),
    /// A tuple pattern.
    Tuple(Vec<PatternId>),
    /// A tuple struct or variant pattern.
    TupleStruct {
        /// Path to the struct or variant.
        path: PathId,
        /// Component patterns in source order.
        patterns: Vec<PatternId>,
    },
    /// A struct or struct variant pattern.
    Struct {
        /// Path to the struct or variant.
        path: PathId,
        /// Authored field patterns.
        fields: Vec<FieldPatternNode>,
        /// Whether `..` is present.
        rest: bool,
    },
    /// Alternatives separated by `|`.
    Or(Vec<PatternId>),
    /// A range pattern with optional bounds.
    Range {
        /// Lower bound, if present.
        low: Option<BodyExpressionId>,
        /// Upper bound, if present.
        high: Option<BodyExpressionId>,
        /// Whether the upper bound is inclusive.
        inclusive: bool,
    },
    /// `[a, b, ..]`: an array pattern.
    Array(Vec<PatternId>),
}

/// `name: pat` in a struct pattern. The shorthand `Point { x }` has no `pat`
/// and introduces the `Binding` named by `binding`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldPatternNode {
    /// Authored field name.
    pub name: Name,
    /// Explicit pattern after `:`, if present.
    pub pattern: Option<PatternId>,
    /// Binding introduced by shorthand, if present.
    pub binding: Option<DeclarationId>,
    /// The field of the struct or variant that the name stands for.
    pub resolution: PomResolution,
    /// Source range of the field pattern.
    pub span: Span,
}

// ---- expressions ---------------------------------------------------------------------------

/// An authored expression in the design arena, with its source range and owner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpressionNode {
    /// Authored expression form.
    pub kind: BodyExpressionKind,
    /// Source range of the expression.
    pub span: Span,
    /// Nearest enclosing declaration.
    pub owner: DeclarationId,
}

/// An argument: positional, or `name: value` after the positional ones. The
/// name links to the port, param or field it names once the callee is
/// classified.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyArgument {
    /// Argument name, absent for positional arguments.
    pub name: Option<Name>,
    /// Written `..name`: `value` is the path `name`, passed whole as the named variadic of the call.
    pub forward: bool,
    /// Argument value expression.
    pub value: BodyExpressionId,
    /// Resolution of the argument name.
    pub resolution: PomResolution,
    /// Source range of the argument.
    pub span: Span,
}

/// `name: value` in a struct expression, a template or an instance's param
/// block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyFieldInitializer {
    /// Authored field name.
    pub name: Name,
    /// Initializer expression.
    pub value: BodyExpressionId,
    /// Written `{ r }` for `{ r: r }`.
    pub shorthand: bool,
    /// Resolution of the field name.
    pub resolution: PomResolution,
    /// Source range of the initializer.
    pub span: Span,
}

impl BodyFieldInitializer {
    /// Whether the field was written `name` for `name: name`.
    pub fn is_shorthand(&self) -> bool {
        self.shorthand
    }
}

/// A match arm with its metadata, pattern, optional guard and body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyArm {
    /// Outer documentation and attributes.
    pub meta: PomMetadata,
    /// Arm pattern.
    pub pattern: PatternId,
    /// Guard expression, if present.
    pub guard: Option<BodyExpressionId>,
    /// Arm body expression.
    pub body: BodyExpressionId,
    /// Source range of the arm.
    pub span: Span,
}

/// A closure parameter's pattern and optional authored type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyClosureParam {
    /// Parameter pattern.
    pub pattern: PatternId,
    /// Authored type annotation, if present.
    pub value_type: Option<BodyTypeId>,
    /// Source range of the parameter.
    pub span: Span,
}

/// `{ stmts }`, held by value by the node that owns it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockNode {
    /// Statements in source order.
    pub statements: Vec<BodyStatementId>,
    /// Source range of the block.
    pub span: Span,
}

/// One variant per authored expression form, with children stored in design arenas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BodyExpressionKind {
    /// A literal expression.
    Literal(Literal),
    /// A path expression.
    Path(PathId),
    /// A unary operation.
    Unary {
        /// Authored operator.
        op: SyntaxUnaryOperator,
        /// Operand.
        expression: BodyExpressionId,
    },
    /// A binary operation.
    Binary {
        /// Authored operator.
        op: BinaryOperator,
        /// Left operand.
        left: BodyExpressionId,
        /// Right operand.
        right: BodyExpressionId,
    },
    /// `lhs = rhs` (`op: None`) or `lhs += rhs`.
    Assign {
        /// Compound operator, absent for plain assignment.
        op: Option<BinaryOperator>,
        /// Assignment target.
        left: BodyExpressionId,
        /// Assigned expression.
        right: BodyExpressionId,
    },
    /// A cast expression.
    Cast {
        /// Expression being cast.
        expression: BodyExpressionId,
        /// Authored destination type.
        value_type: BodyTypeId,
    },
    /// `params` is the `{ name: value }` block of an instance.
    Call {
        /// Called expression.
        callee: BodyExpressionId,
        /// Arguments in source order.
        arguments: Vec<BodyArgument>,
        /// Instance parameter block, if present.
        params: Option<Vec<BodyFieldInitializer>>,
        /// Classification of the call.
        class: CallClass,
    },
    /// A method call on a receiver.
    MethodCall {
        /// Receiver expression.
        receiver: BodyExpressionId,
        /// Authored method name.
        method: Name,
        /// Explicit generic arguments, if present.
        generics: Option<GenericArgumentsNode>,
        /// Arguments in source order.
        arguments: Vec<BodyArgument>,
        /// Resolution of the method name.
        resolution: PomResolution,
    },
    /// `e.name`; a tuple index `e.0` has the digits as its name.
    Field {
        /// Expression whose field is accessed.
        expression: BodyExpressionId,
        /// Authored field name or tuple index.
        name: Name,
        /// Resolution of the field.
        resolution: PomResolution,
    },
    /// An indexing expression.
    Index {
        /// Indexed expression.
        expression: BodyExpressionId,
        /// Index expression.
        index: BodyExpressionId,
    },
    /// A range expression with optional bounds.
    Range {
        /// Lower bound, if present.
        low: Option<BodyExpressionId>,
        /// Upper bound, if present.
        high: Option<BodyExpressionId>,
        /// Whether the upper bound is inclusive.
        inclusive: bool,
    },
    /// An expression enclosed in parentheses.
    Parenthesized(BodyExpressionId),
    /// A tuple expression.
    Tuple(Vec<BodyExpressionId>),
    /// An array expression.
    Array(Vec<BodyExpressionId>),
    /// An array repeat expression `[element; len]`.
    ArrayRepeat {
        /// Repeated expression.
        element: BodyExpressionId,
        /// Length expression.
        len: BodyExpressionId,
    },
    /// A struct expression.
    Struct {
        /// Path naming the constructed value.
        path: PathId,
        /// Authored field initializers.
        fields: Vec<BodyFieldInitializer>,
        /// Classification of the struct expression.
        class: StructClass,
    },
    /// A block expression.
    Block(BlockNode),
    /// An `if` expression.
    If {
        /// Condition expression.
        condition: BodyExpressionId,
        /// Block executed when the condition holds.
        then: BlockNode,
        /// Else expression, if present.
        else_: Option<BodyExpressionId>,
    },
    /// `let pat = expr` in a condition.
    Let {
        /// Pattern to match.
        pattern: PatternId,
        /// Expression matched by the pattern.
        expression: BodyExpressionId,
    },
    /// A `match` expression.
    Match {
        /// Expression being matched.
        scrutinee: BodyExpressionId,
        /// Arms in source order.
        arms: Vec<BodyArm>,
    },
    /// A `while` loop.
    While {
        /// Loop condition.
        condition: BodyExpressionId,
        /// Loop body.
        body: BlockNode,
    },
    /// An unconditional loop.
    Loop {
        /// Loop body.
        body: BlockNode,
    },
    /// A `for` loop.
    For {
        /// Pattern bound on each iteration.
        pattern: PatternId,
        /// Iterated expression.
        iter: BodyExpressionId,
        /// Loop body.
        body: BlockNode,
    },
    /// A `break` with an optional value.
    Break(Option<BodyExpressionId>),
    /// A `continue` expression.
    Continue,
    /// A `return` with an optional value.
    Return(Option<BodyExpressionId>),
    /// A closure expression.
    Closure {
        /// Parameters in source order.
        params: Vec<BodyClosureParam>,
        /// Authored return type, if present.
        return_type: Option<BodyTypeId>,
        /// Closure body expression.
        body: BodyExpressionId,
    },
    /// `e?`
    Try(BodyExpressionId),
    /// A malformed expression already reported by a diagnostic.
    Error,
}

// ---- statements ----------------------------------------------------------------------------

/// An authored statement in the design arena, with its metadata and owner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatementNode {
    /// Outer doc comments and attributes before the statement.
    pub meta: PomMetadata,
    /// Authored statement form.
    pub kind: BodyStatementKind,
    /// Source range of the statement.
    pub span: Span,
    /// Nearest enclosing declaration.
    pub owner: DeclarationId,
}

/// Authored statement forms with references to their children and declarations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BodyStatementKind {
    /// `let pat: ty = init else { diverge };`
    Let {
        /// Binding pattern.
        pattern: PatternId,
        /// Authored type annotation, if present.
        value_type: Option<BodyTypeId>,
        /// Initializer expression, if present.
        initial_value: Option<BodyExpressionId>,
        /// Else block, if present.
        else_: Option<BlockNode>,
    },
    /// `semi: false` on the last statement of a block is the block's value.
    Expression {
        /// Statement expression.
        expression: BodyExpressionId,
        /// Whether the expression is followed by a semicolon.
        semi: bool,
    },
    /// An item written inside a block; the declaration is a child of the
    /// enclosing declaration.
    Item(DeclarationId),
    /// `lhs +> rhs;`
    Contribution {
        /// Contribution target.
        left: BodyExpressionId,
        /// Contributed expression.
        right: BodyExpressionId,
    },
    /// `place <- value [after delay];`
    Commit {
        /// Commit target.
        place: BodyExpressionId,
        /// Committed value.
        value: BodyExpressionId,
        /// Delay expression, if present.
        after: Option<BodyExpressionId>,
    },
    /// A lone `;`.
    Empty,
    /// `signal name: type = init;`: the `Signal` declaration.
    Signal(DeclarationId),
    /// `on event { ... }`: the `Reaction` declaration.
    Reaction(DeclarationId),
}

/// The potential or the flow of a continuous nature: which capability, `Potential<Q>` or `Flow<Q>`, a quantity comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProbeRole {
    /// The quantity of `Potential<Q>`.
    Potential,
    /// The quantity of `Flow<Q>`.
    Flow,
}

impl BodyExpressionKind {
    /// The conditions the expression decides by: an `if`'s, a `match`'s scrutinee and guards, a `while`'s, a `for`'s range.
    pub(crate) fn conditions(&self) -> Vec<BodyExpressionId> {
        match self {
            BodyExpressionKind::If { condition, .. } | BodyExpressionKind::While { condition, .. } => vec![*condition],
            BodyExpressionKind::For { iter, .. } => vec![*iter],
            BodyExpressionKind::Match { scrutinee, arms } => std::iter::once(*scrutinee).chain(arms.iter().filter_map(|arm| arm.guard)).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the expression is a loop or an assignment: code that holds one runs in order, over places whose values change.
    pub(crate) fn is_loop_or_assignment(&self) -> bool {
        matches!(self, BodyExpressionKind::For { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::Assign { .. })
    }
}

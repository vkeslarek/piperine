//! Handles over bodies and files: [`SourceFile`] here, expression and
//! statement handles as the body tasks add them.

mod to_ast;

use std::path::Path as FsPath;

use super::super::body::{BodyArgument, BodyExpressionKind, BodyFieldInitializer, ExpressionNode, BodyPatternKind, PatternNode, PathNode, PathSegment, BodyStatementKind, StatementNode, BodyTypeKind, TypeNode};
use super::super::Design;
use super::super::ids::{BodyExpressionId, FileId, PatternId, PathId, BodyStatementId, BodyTypeId};
use super::super::resolution::PomResolution;
use super::{Declaration, ReflectedAttribute};
use crate::pom::meta::PomDoc;
use crate::msl::{Span, ast};

/// A source file of a [`Design`]: its name, text and retained syntax tree.
#[derive(Clone, Copy)]
pub struct SourceFile<'d> {
    design: &'d Design,
    id: FileId,
}

impl<'d> SourceFile<'d> {
    /// Wrap a file id in its owning design.
    pub(crate) fn new(design: &'d Design, id: FileId) -> Self {
        SourceFile { design, id }
    }

    /// The file's id in the design.
    pub fn id(self) -> FileId {
        self.id
    }

    /// The design that owns this file.
    pub(crate) fn design(self) -> &'d Design {
        self.design
    }

    /// The name it was registered under, or its file name on disk.
    pub fn name(self) -> &'d str {
        &self.design.file_data(self.id).name
    }

    /// The path it was read from, virtual or on disk.
    pub fn path(self) -> Option<&'d FsPath> {
        self.design.file_data(self.id).path.as_deref()
    }

    /// The source text retained for this file.
    pub fn text(self) -> &'d str {
        &self.design.file_data(self.id).text
    }

    /// The syntax tree the parser returned, errors recovered.
    pub fn ast(self) -> &'d ast::File {
        &self.design.file_data(self.id).ast
    }

    /// The crate the file belongs to.
    pub fn owning_crate(self) -> super::Crate<'d> {
        super::Crate::new(self.design, self.design.file_data(self.id).crate_id)
    }
}

impl PartialEq for SourceFile<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && self.id == other.id
    }
}

impl std::fmt::Debug for SourceFile<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SourceFile({:?}, {})", self.id, self.name())
    }
}

impl Design {
    /// Every file: the project's (the root, then loaded files), then the standard library's.
    pub fn files(&self) -> Vec<SourceFile<'_>> {
        (0..self.file_count()).map(|i| SourceFile::new(self, FileId(i as u32))).collect()
    }
}

/// An expression node.
#[derive(Clone, Copy)]
pub struct ReflectedExpression<'d> {
    design: &'d Design,
    id: BodyExpressionId,
}

impl<'d> ReflectedExpression<'d> {
    /// Wrap an expression id in its owning design.
    pub(crate) fn new(design: &'d Design, id: BodyExpressionId) -> Self {
        ReflectedExpression { design, id }
    }

    /// The expression's id in the design.
    pub fn id(self) -> BodyExpressionId {
        self.id
    }

    /// The raw expression node in the design arena.
    pub fn node(self) -> &'d ExpressionNode {
        self.design.expression_node(self.id)
    }

    /// The authored expression form.
    pub fn kind(self) -> &'d BodyExpressionKind {
        &self.node().kind
    }

    /// The expression's source range.
    pub fn span(self) -> Span {
        self.node().span
    }

    /// The nearest declaration that contains this expression.
    pub fn enclosing(self) -> Declaration<'d> {
        Declaration::new(self.design, self.node().owner)
    }

    /// The authored text of the expression.
    pub fn text(self) -> &'d str {
        self.enclosing().text_of(self.span())
    }

    /// The direct sub-expressions, in source order. A form that holds a block
    /// lists the expressions of the block's statements; types, patterns and
    /// generic arguments are not expressions.
    pub fn children(self) -> Vec<ReflectedExpression<'d>> {
        crate::pom::BodyWalk::new(self.design).expression_children(self.kind()).into_iter().map(|c| ReflectedExpression::new(self.design, c)).collect()
    }

    /// The expression that lists this one among its [`ReflectedExpression::children`]; none
    /// when no expression contains it (a statement's own expression, a
    /// declaration's value).
    pub fn parent(self) -> Option<ReflectedExpression<'d>> {
        self.design.expression_parent.get(self.id.index()).copied().flatten().map(|p| ReflectedExpression::new(self.design, p))
    }

    /// The nearest statement that holds this expression or an expression
    /// above it: its own statement when a statement lists it among its
    /// [`ReflectedStatement::children`], else the one of its nearest ancestor that has one.
    pub fn statement(self) -> Option<ReflectedStatement<'d>> {
        let mut at = Some(self);
        while let Some(e) = at {
            if let Some(s) = self.design.expression_statement.get(e.id.index()).copied().flatten() {
                return Some(ReflectedStatement::new(self.design, s));
            }
            at = e.parent();
        }
        None
    }

    /// The call arguments of a call or a method call, in source order; empty
    /// for every other expression.
    pub fn arguments(self) -> Vec<ReflectedArgument<'d>> {
        match self.kind() {
            BodyExpressionKind::Call { arguments: args, .. } | BodyExpressionKind::MethodCall { arguments: args, .. } => args.iter().map(|node| ReflectedArgument { design: self.design, node }).collect(),
            _ => Vec::new(),
        }
    }

    /// The `name: value` initializers of a struct expression, of an `emit`
    /// and of a call's param block (`R(a, b) { r: 1k }`), in source order;
    /// empty for every other expression.
    pub fn fields(self) -> Vec<FieldBinding<'d>> {
        match self.kind() {
            BodyExpressionKind::Struct { fields, .. } => fields.iter().map(|node| FieldBinding { design: self.design, node }).collect(),
            BodyExpressionKind::Call { params: Some(fields), .. } => fields.iter().map(|node| FieldBinding { design: self.design, node }).collect(),
            _ => Vec::new(),
        }
    }

    /// The path this expression is, when it is a path expression (`s`, `a::X`).
    pub fn as_path(self) -> Option<ReflectedPath<'d>> {
        match self.kind() {
            BodyExpressionKind::Path(p) => Some(ReflectedPath::new(self.design, *p)),
            _ => None,
        }
    }

    /// What this expression names: a path's last segment, a struct literal's
    /// path, a field access or method call's member, a call's callee. Every
    /// other expression names nothing and answers `Unresolved`.
    pub fn resolution(self) -> PomResolution {
        match self.kind() {
            BodyExpressionKind::Path(p) | BodyExpressionKind::Struct { path: p, .. } => ReflectedPath::new(self.design, *p).resolution(),
            BodyExpressionKind::Field { resolution: res, .. } | BodyExpressionKind::MethodCall { resolution: res, .. } => *res,
            BodyExpressionKind::Call { callee, .. } => ReflectedExpression::new(self.design, *callee).resolution(),
            _ => PomResolution::Unresolved,
        }
    }

    /// The declaration [`ReflectedExpression::resolution`] names, as a handle; none for an
    /// unresolved name, a built-in or a deferred one.
    pub fn target(self) -> Option<Declaration<'d>> {
        match self.resolution() {
            PomResolution::Declaration(id) => Some(self.design.declaration(id)),
            _ => None,
        }
    }

    /// The instance this call is, when it is classified as one.
    pub fn as_instance(self) -> Option<super::ReflectedInstance<'d>> {
        match self.kind() {
            BodyExpressionKind::Call { class: crate::pom::resolution::CallClass::Instance { .. }, .. } => Some(super::ReflectedInstance::new(self.design, self.id)),
            _ => None,
        }
    }
}

/// A call argument: positional, or `name: value`.
#[derive(Clone, Copy)]
pub struct ReflectedArgument<'d> {
    design: &'d Design,
    node: &'d BodyArgument,
}

impl<'d> ReflectedArgument<'d> {
    /// The raw storage node.
    pub fn node(self) -> &'d BodyArgument {
        self.node
    }

    /// The written name; none for a positional argument.
    pub fn name(self) -> Option<&'d str> {
        self.node.name.as_ref().map(|n| n.text.as_str())
    }

    /// The expression supplied as the argument's value.
    pub fn value(self) -> ReflectedExpression<'d> {
        self.design.expression(self.node.value)
    }

    /// The port, param or field the name links to, as classification set it;
    /// none for a positional argument and for a name nothing declares.
    pub fn target(self) -> Option<Declaration<'d>> {
        match self.node.resolution {
            PomResolution::Declaration(id) => Some(self.design.declaration(id)),
            _ => None,
        }
    }

    /// The source range of the argument.
    pub fn span(self) -> Span {
        self.node.span
    }
}

/// `name: value` of a struct expression, an `emit` or an instance's param
/// block.
#[derive(Clone, Copy)]
pub struct FieldBinding<'d> {
    design: &'d Design,
    node: &'d BodyFieldInitializer,
}

impl<'d> FieldBinding<'d> {
    /// Wrap a field initializer of the design.
    pub(crate) fn new(design: &'d Design, node: &'d BodyFieldInitializer) -> Self {
        FieldBinding { design, node }
    }

    /// The raw storage node.
    pub fn node(self) -> &'d BodyFieldInitializer {
        self.node
    }

    /// The written field name.
    pub fn name(self) -> &'d str {
        self.node.name.text.as_str()
    }

    /// The expression supplied as the field's value.
    pub fn value(self) -> ReflectedExpression<'d> {
        self.design.expression(self.node.value)
    }

    /// The param, field or port the name links to, as classification set it;
    /// none for a name nothing declares.
    pub fn target(self) -> Option<Declaration<'d>> {
        match self.node.resolution {
            PomResolution::Declaration(id) => Some(self.design.declaration(id)),
            _ => None,
        }
    }

    /// Whether the field was written `name` for `name: name`.
    pub fn is_shorthand(self) -> bool {
        self.node.shorthand
    }

    /// The source range of the field initializer.
    pub fn span(self) -> Span {
        self.node.span
    }
}

impl PartialEq for ReflectedArgument<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && std::ptr::eq(self.node, other.node)
    }
}

impl std::fmt::Debug for ReflectedArgument<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Argument({:?})", self.node.span)
    }
}

impl PartialEq for FieldBinding<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && std::ptr::eq(self.node, other.node)
    }
}

impl std::fmt::Debug for FieldBinding<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FieldBinding({})", self.node.name.text)
    }
}

/// A statement node.
#[derive(Clone, Copy)]
pub struct ReflectedStatement<'d> {
    design: &'d Design,
    id: BodyStatementId,
}

impl<'d> ReflectedStatement<'d> {
    /// Wrap a statement id in its owning design.
    pub(crate) fn new(design: &'d Design, id: BodyStatementId) -> Self {
        ReflectedStatement { design, id }
    }

    /// The statement's id in the design.
    pub fn id(self) -> BodyStatementId {
        self.id
    }

    /// The raw statement node in the design arena.
    pub fn node(self) -> &'d StatementNode {
        self.design.statement_node(self.id)
    }

    /// The authored statement form.
    pub fn kind(self) -> &'d BodyStatementKind {
        &self.node().kind
    }

    /// The statement's source range.
    pub fn span(self) -> Span {
        self.node().span
    }

    /// The nearest declaration that contains this statement.
    pub fn enclosing(self) -> Declaration<'d> {
        Declaration::new(self.design, self.node().owner)
    }

    /// The authored text of the statement.
    pub fn text(self) -> &'d str {
        self.enclosing().text_of(self.span())
    }

    /// The doc comments written before the statement, one per comment.
    pub fn docs(self) -> &'d [PomDoc] {
        &self.node().meta.docs
    }

    /// The attributes written before the statement.
    pub(crate) fn attributes(self) -> Vec<ReflectedAttribute<'d>> {
        self.node().meta.attributes.iter().map(|node| ReflectedAttribute::new(self.enclosing(), node)).collect()
    }

    /// The expressions this statement holds with no expression above them, in
    /// source order: a `let`'s initializer (and the expressions of its `else`
    /// block's statements), an expression statement's expression, both sides
    /// of a contribution, the place, value and delay of a commit. An item, a
    /// signal, a reaction and a lone `;` hold none; a nested block's
    /// statements are reached through the expression that owns the block.
    pub fn children(self) -> Vec<ReflectedExpression<'d>> {
        crate::pom::BodyWalk::new(self.design).statement_children(self.id).into_iter().map(|e| ReflectedExpression::new(self.design, e)).collect()
    }
}

/// A block of statements: the body of a function or a reaction.
#[derive(Clone, Copy)]
pub struct ReflectedBlock<'d> {
    design: &'d Design,
    node: &'d crate::pom::body::BlockNode,
}

impl<'d> ReflectedBlock<'d> {
    /// Wrap a block node with its owning design.
    pub(crate) fn new(design: &'d Design, node: &'d crate::pom::body::BlockNode) -> Self {
        ReflectedBlock { design, node }
    }

    /// The raw storage block.
    pub fn node(self) -> &'d crate::pom::body::BlockNode {
        self.node
    }

    /// The statements in source order.
    pub fn statements(self) -> Vec<ReflectedStatement<'d>> {
        self.node.statements.iter().map(|s| ReflectedStatement::new(self.design, *s)).collect()
    }

    /// The block's value: the expression of a last statement written without
    /// a `;`.
    pub fn value(self) -> Option<ReflectedExpression<'d>> {
        self.design.block_tail(self.node).map(|value| ReflectedExpression::new(self.design, value))
    }

    /// The range of the braces and everything between them.
    pub fn span(self) -> Span {
        self.node.span
    }
}

impl PartialEq for ReflectedBlock<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && std::ptr::eq(self.node, other.node)
    }
}

impl std::fmt::Debug for ReflectedBlock<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Block({:?})", self.node.span)
    }
}

/// A pattern node.
#[derive(Clone, Copy)]
pub struct ReflectedPattern<'d> {
    design: &'d Design,
    id: PatternId,
}

impl<'d> ReflectedPattern<'d> {
    /// Wrap a pattern id in its owning design.
    pub(crate) fn new(design: &'d Design, id: PatternId) -> Self {
        ReflectedPattern { design, id }
    }

    /// The pattern's id in the design.
    pub fn id(self) -> PatternId {
        self.id
    }

    /// The raw pattern node in the design arena.
    pub fn node(self) -> &'d PatternNode {
        self.design.pattern_node(self.id)
    }

    /// The authored pattern form.
    pub fn kind(self) -> &'d BodyPatternKind {
        &self.node().kind
    }

    /// The pattern's source range.
    pub fn span(self) -> Span {
        self.node().span
    }

    /// The nearest declaration that contains this pattern.
    pub fn enclosing(self) -> Declaration<'d> {
        Declaration::new(self.design, self.node().owner)
    }

    /// The authored text of the pattern.
    pub fn text(self) -> &'d str {
        self.enclosing().text_of(self.span())
    }
}

/// A type node.
#[derive(Clone, Copy)]
pub struct ReflectedType<'d> {
    design: &'d Design,
    id: BodyTypeId,
}

impl<'d> ReflectedType<'d> {
    /// Wrap a type id in its owning design.
    pub(crate) fn new(design: &'d Design, id: BodyTypeId) -> Self {
        ReflectedType { design, id }
    }

    /// The type's id in the design.
    pub fn id(self) -> BodyTypeId {
        self.id
    }

    /// The raw type node in the design arena.
    pub fn node(self) -> &'d TypeNode {
        self.design.type_node(self.id)
    }

    /// The authored type form.
    pub fn kind(self) -> &'d BodyTypeKind {
        &self.node().kind
    }

    /// The type's source range.
    pub fn span(self) -> Span {
        self.node().span
    }

    /// The nearest declaration that contains this type.
    pub fn enclosing(self) -> Declaration<'d> {
        Declaration::new(self.design, self.node().owner)
    }

    /// The authored text of the type.
    pub fn text(self) -> &'d str {
        self.enclosing().text_of(self.span())
    }
}

/// A path node.
#[derive(Clone, Copy)]
pub struct ReflectedPath<'d> {
    design: &'d Design,
    id: PathId,
}

impl<'d> ReflectedPath<'d> {
    /// Wrap a path id in its owning design.
    pub(crate) fn new(design: &'d Design, id: PathId) -> Self {
        ReflectedPath { design, id }
    }

    /// The path's id in the design.
    pub fn id(self) -> PathId {
        self.id
    }

    /// The raw path node in the design arena.
    pub fn node(self) -> &'d PathNode {
        self.design.path_node(self.id)
    }

    /// The path's segments in source order, including their resolution links.
    pub fn segments(self) -> &'d [PathSegment] {
        &self.node().segments
    }

    /// The path's source range.
    pub fn span(self) -> Span {
        self.node().span
    }

    /// The nearest declaration that contains this path.
    pub fn enclosing(self) -> Declaration<'d> {
        Declaration::new(self.design, self.node().owner)
    }

    /// The authored text of the path.
    pub fn text(self) -> &'d str {
        self.enclosing().text_of(self.span())
    }

    /// What the path names: the resolution of its last segment.
    pub fn resolution(self) -> PomResolution {
        self.segments().last().map_or(PomResolution::Unresolved, |s| s.resolution)
    }

    /// The declaration the path names, as a handle; none when the last
    /// segment is unresolved, a built-in or deferred.
    pub fn target(self) -> Option<Declaration<'d>> {
        match self.resolution() {
            PomResolution::Declaration(id) => Some(self.design.declaration(id)),
            _ => None,
        }
    }
}

impl PartialEq for ReflectedExpression<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && self.id == other.id
    }
}

impl std::fmt::Debug for ReflectedExpression<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Expr({:?})", self.id)
    }
}

impl PartialEq for ReflectedStatement<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && self.id == other.id
    }
}

impl std::fmt::Debug for ReflectedStatement<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Stmt({:?})", self.id)
    }
}

impl PartialEq for ReflectedPattern<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && self.id == other.id
    }
}

impl std::fmt::Debug for ReflectedPattern<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pat({:?})", self.id)
    }
}

impl PartialEq for ReflectedType<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && self.id == other.id
    }
}

impl std::fmt::Debug for ReflectedType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Type({:?})", self.id)
    }
}

impl PartialEq for ReflectedPath<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && self.id == other.id
    }
}

impl std::fmt::Debug for ReflectedPath<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Path({:?})", self.id)
    }
}


impl Design {
    /// A handle on the expression with this id.
    pub fn expression(&self, id: BodyExpressionId) -> ReflectedExpression<'_> {
        ReflectedExpression::new(self, id)
    }

    /// A handle on the statement with this id.
    pub fn statement(&self, id: BodyStatementId) -> ReflectedStatement<'_> {
        ReflectedStatement::new(self, id)
    }

    /// A handle on the pattern with this id.
    pub fn pattern(&self, id: PatternId) -> ReflectedPattern<'_> {
        ReflectedPattern::new(self, id)
    }

    /// A handle on the authored type with this id.
    pub fn value_type(&self, id: BodyTypeId) -> ReflectedType<'_> {
        ReflectedType::new(self, id)
    }

    /// A handle on the path with this id.
    pub fn path(&self, id: PathId) -> ReflectedPath<'_> {
        ReflectedPath::new(self, id)
    }
}

/// `lhs +> rhs;`
#[derive(Clone, Copy)]
pub struct ReflectedContribution<'d> {
    statement: ReflectedStatement<'d>,
}

impl<'d> ReflectedContribution<'d> {
    /// Wrap a contribution statement id in its owning design.
    pub(crate) fn new(design: &'d Design, id: BodyStatementId) -> Self {
        ReflectedContribution { statement: ReflectedStatement::new(design, id) }
    }

    /// The underlying contribution statement.
    pub fn statement(self) -> ReflectedStatement<'d> {
        self.statement
    }

    /// The expression on the left of `+>`.
    pub fn left(self) -> ReflectedExpression<'d> {
        match self.statement.kind() {
            BodyStatementKind::Contribution { left: lhs, .. } => self.statement.design.expression(*lhs),
            _ => unreachable!("Contribution handle over a non-contribution statement"),
        }
    }

    /// The expression on the right of `+>`.
    pub fn right(self) -> ReflectedExpression<'d> {
        match self.statement.kind() {
            BodyStatementKind::Contribution { right: rhs, .. } => self.statement.design.expression(*rhs),
            _ => unreachable!("Contribution handle over a non-contribution statement"),
        }
    }
}

/// `place <- value [after delay];`
#[derive(Clone, Copy)]
pub struct ReflectedCommit<'d> {
    statement: ReflectedStatement<'d>,
}

impl<'d> ReflectedCommit<'d> {
    /// Wrap a commit statement id in its owning design.
    pub(crate) fn new(design: &'d Design, id: BodyStatementId) -> Self {
        ReflectedCommit { statement: ReflectedStatement::new(design, id) }
    }

    /// The underlying commit statement.
    pub fn statement(self) -> ReflectedStatement<'d> {
        self.statement
    }

    /// The destination expression on the left of `<-`.
    pub fn place(self) -> ReflectedExpression<'d> {
        match self.statement.kind() {
            BodyStatementKind::Commit { place, .. } => self.statement.design.expression(*place),
            _ => unreachable!("Commit handle over a non-commit statement"),
        }
    }

    /// The value expression on the right of `<-`.
    pub fn value(self) -> ReflectedExpression<'d> {
        match self.statement.kind() {
            BodyStatementKind::Commit { value, .. } => self.statement.design.expression(*value),
            _ => unreachable!("Commit handle over a non-commit statement"),
        }
    }

    /// The delay expression after `after`, if one was written.
    pub fn after(self) -> Option<ReflectedExpression<'d>> {
        match self.statement.kind() {
            BodyStatementKind::Commit { after, .. } => after.map(|e| self.statement.design.expression(e)),
            _ => unreachable!("Commit handle over a non-commit statement"),
        }
    }
}

impl PartialEq for ReflectedContribution<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.statement == other.statement
    }
}

impl std::fmt::Debug for ReflectedContribution<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Contribution({:?})", self.statement.id())
    }
}

impl PartialEq for ReflectedCommit<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.statement == other.statement
    }
}

impl std::fmt::Debug for ReflectedCommit<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Commit({:?})", self.statement.id())
    }
}

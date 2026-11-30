//! Documentation and attributes attached to declarations.

use serde::{Deserialize, Serialize};

use super::body::Literal;
use super::declaration::Name;
use super::ids::{BodyExpressionId, FileId, PathId};
use crate::msl::Span;

/// A doc comment: the text after the marker, or between the markers of a
/// block comment, verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PomDoc {
    pub text: String,
    pub block: bool,
    /// Written as `//!` or `/*! */`: it documents the namespace around it,
    /// not the item after it.
    pub inner: bool,
    /// The file the comment was written in (its `span` is an offset there).
    pub file: FileId,
    pub span: Span,
}

/// What precedes an item, field, port, variant or match arm, in order.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PomMetadata {
    pub docs: Vec<PomDoc>,
    pub attributes: Vec<AttributeNode>,
}

/// `#[path]`, `#[path(args)]` or `#[path = expr]`. The path is stored as
/// written and is not resolved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeNode {
    pub path: PathId,
    pub input: AttributeInputNode,
    pub span: Span,
}

/// An attribute's authored input, with expression and path references into the design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AttributeInputNode {
    None,
    /// `#[doc = "text"]`
    Eq(BodyExpressionId),
    /// `#[derive(Repr, Clone)]`, `#[link("x.osdi", model = "bsim4")]`
    List(Vec<AttributeArgumentNode>),
}

/// A path, literal or named literal in an attribute argument list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AttributeArgumentNode {
    Path(PathId),
    Literal(Literal),
    NameValue(Name, Literal),
}

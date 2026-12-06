//! The handle forms of the reverse tables of [`crate::pom::PomIndex`].

use super::{ReflectedCommit, Definition, ReflectedExpression, ReflectedPattern, ReflectedPath};

/// A node that names a declaration: see [`Reflect::references`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReflectedReference<'d> {
    /// A path (a segment of it resolved to the declaration).
    Path(ReflectedPath<'d>),
    /// A `.name` or `.method()` expression.
    Member(ReflectedExpression<'d>),
    /// An identifier pattern that names it (a constant, a unit variant, a unit struct).
    Pattern(ReflectedPattern<'d>),
}

/// Something that writes a place: see [`Signal::writers`](super::Signal::writers).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReflectedWriter<'d> {
    /// `place = value;` in a module body.
    Definition(Definition<'d>),
    /// `place <- value;` in a reaction.
    Commit(ReflectedCommit<'d>),
}

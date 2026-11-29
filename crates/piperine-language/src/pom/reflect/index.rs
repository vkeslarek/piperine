//! The handle forms of the reverse tables of [`crate::pom::PomIndex`].

use super::{ReflectedCommit, Definition, ReflectedExpression, ReflectedPattern, ReflectedPath};
use crate::pom::reflect::{ReflectedInstance, ReflectedModule, ReflectedPort, Signal};
use super::Reflect;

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

/// Something that writes a place: see [`Signal::writers`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReflectedWriter<'d> {
    /// `place = value;` in a module body.
    Definition(Definition<'d>),
    /// `place <- value;` in a reaction.
    Commit(ReflectedCommit<'d>),
}

impl<'d> Signal<'d> {
    /// Every definition and commit whose place is rooted at this signal
    /// (`s`, `s[i]`, `s.f`, `(s)`), in source order.
    pub fn writers(self) -> Vec<ReflectedWriter<'d>> {
        self.declaration().writers_of()
    }
}

impl<'d> ReflectedPort<'d> {
    /// Every definition and commit whose place is rooted at this port, in
    /// source order.
    pub fn writers(self) -> Vec<ReflectedWriter<'d>> {
        self.declaration().writers_of()
    }
}

impl<'d> ReflectedModule<'d> {
    /// Every instance, in the whole design, whose `module()` is this module,
    /// in source order.
    pub fn instantiated_by(self) -> Vec<ReflectedInstance<'d>> {
        let design = self.declaration().design();
        design.index.instantiated_by(self.declaration().id()).iter().map(|e| ReflectedInstance::new(design, *e)).collect()
    }
}

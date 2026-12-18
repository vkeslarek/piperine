//! Which params a placement or a template must bind (§8.1.17, §8.4.2): one rule for the checker's templates and the
//! elaborator's placements. A param with no default is required unless its type implements `Omittable` (§3.2.2), and a placement
//! that leaves it out reads the type's omitted value (`None` for `T?`, §3.2.10).

use crate::pom::ParamData;

/// A param as the requirement rule reads it: its declaration and whether its type may be left out.
pub struct ParamRequirement<'a> {
    /// The param's declaration.
    declared: &'a ParamData,
    /// Whether the param's type implements `Omittable` (§3.2.2), so a placement that leaves the param out reads its omitted value.
    omittable: bool,
}

impl<'a> ParamRequirement<'a> {
    /// The param `declared`; `omittable` is whether its type implements `Omittable`.
    pub fn new(declared: &'a ParamData, omittable: bool) -> Self {
        ParamRequirement { declared, omittable }
    }

    /// Whether every placement and every template must bind the param (§8.1.17): it has no default and its type has no omitted value.
    pub fn is_required(&self) -> bool {
        self.declared.default.is_none() && !self.omittable
    }
}

//! Who gives a param its value (part III §8.1.17): the last of its default, the block of an alias, the block of its placement and
//! the host. A param with no default is required, except one whose type implements `Omittable` (§3.2.2), which is
//! `Omittable::omitted()` when nothing binds it. A placement binds a required param of its module; the top has no placement, so
//! the host binds it there.

use piperine_ir::TypeConstant;

use super::StructureLowering;
use super::body::ParamPlan;
use crate::elaboration::constants::{CompositeKind, ConstTree};
use crate::msl::Span;
use crate::pom::{FileId, ParamData};
use crate::types::{CheckedType, ParamRequirement};

impl StructureLowering<'_, '_, '_> {
    /// The value of a param `declared` with no default that nothing binds: the `omitted()` of its type, `None` for a required
    /// param (`ParamRequirement`, the rule the checker's templates follow).
    pub(super) fn omitted_param(&mut self, declared: &ParamData) -> Option<TypeConstant> {
        let written = self.typed_written(declared.value_type)?;
        let omitted = self.omitted_value(&written);
        if ParamRequirement::new(declared, omitted.is_some()).is_required() { None } else { omitted }
    }

    /// The constant `Omittable::omitted()` of `ty`; `None` for a type that does not implement `Omittable`.
    pub(super) fn omitted_value(&mut self, ty: &CheckedType) -> Option<TypeConstant> {
        let omitted = self.state.constants.omitted(ty)?;
        // `None` of an `Option` whose payload holds a text or a template (`templates.rs`)
        if self.is_held_type(ty) && ty.optional_payload(self.state.design).is_some() {
            return Some(self.held_constant(ConstTree::Composite { kind: CompositeKind::Option, parts: Vec::new() }));
        }
        let stored = self.values().value_type(ty)?;
        self.digital().tail_constant(omitted.item, omitted.substitution, &stored)
    }

    /// The value the host bound before the run to the required param `plan` of the top `top`, of the param's type. `None` when it
    /// bound none, or after the diagnostic of a value the type does not hold.
    pub(super) fn required_by_the_host(&mut self, top: &str, plan: &ParamPlan, at: (FileId, Span)) -> Option<TypeConstant> {
        let given = self.host_given(top, &plan.name)?;
        self.given_constant(top, plan, &given, at)
    }
}

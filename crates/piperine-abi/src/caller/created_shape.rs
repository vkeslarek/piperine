//! The caller's checks of a shape `create` returned (ABI §8.2): the shape is valid (ABI §10), and it keeps ABI §3.3
//! against the device type's default shape. They are the caller's so that they hold for a library written in any
//! language.

use crate::raw::RawShape;
use crate::shape::specification::{DiscretePinSpecification, LinkageKind};
use crate::shape::view::ShapeView;
use crate::validate::Validator;

/// A created shape and the default shape it is checked against.
pub(super) struct CreatedShape<'s> {
    /// The shape `create` returned.
    created: &'s RawShape<'s>,
    /// The device type's default shape.
    default: &'s RawShape<'s>,
}

impl<'s> CreatedShape<'s> {
    /// The pair to check.
    pub(super) fn of(created: &'s RawShape<'s>, default: &'s RawShape<'s>) -> CreatedShape<'s> {
        CreatedShape { created, default }
    }

    /// Validates the created shape, then compares its parameters with the default shape's; the first defect is the
    /// answer, as text naming what differs.
    pub(super) fn check(&self) -> Result<(), String> {
        Validator::check(self.created).map_err(|refusal| format!("the created shape is refused: {refusal}"))?;
        let created = ShapeView::of(self.created).map_err(|unreadable| format!("the created shape is unreadable: {unreadable}"))?;
        let default = ShapeView::of(self.default).map_err(|unreadable| format!("the default shape is unreadable: {unreadable}"))?;
        let wanted = Self::parameters(&default);
        let given = Self::parameters(&created);
        for parameter in &wanted {
            Self::check_present(parameter, &given)?;
        }
        match given.iter().find(|parameter| !wanted.iter().any(|other| other.name == parameter.name)) {
            Some(extra) => Err(format!("the created shape has the parameter `{}`, which the default shape does not have", extra.name)),
            None => Ok(()),
        }
    }

    /// The parameters of a shape: its discrete pins of linkage `PARAMETER`.
    fn parameters<'a>(view: &'a ShapeView<'a>) -> Vec<&'a DiscretePinSpecification<'a>> {
        view.discrete_pins().map(|(_, pin)| pin).filter(|pin| pin.linkage.kind() == LinkageKind::Parameter).collect()
    }

    /// The parameter `wanted` is in `given` once, with an equal layout and an equal element count.
    fn check_present(wanted: &DiscretePinSpecification<'_>, given: &[&DiscretePinSpecification<'_>]) -> Result<(), String> {
        let Some(found) = given.iter().find(|candidate| candidate.name == wanted.name) else {
            return Err(format!("the created shape lacks the parameter `{}` of the default shape", wanted.name));
        };
        if !found.layout.equals(wanted.layout) {
            return Err(format!("the parameter `{}` has another layout than in the default shape", wanted.name));
        }
        if found.element_count != wanted.element_count {
            return Err(format!(
                "the parameter `{}` has element count {:?}, the default shape's is {:?}",
                wanted.name, found.element_count, wanted.element_count
            ));
        }
        Ok(())
    }
}

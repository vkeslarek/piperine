//! Lowering of module structure (§8): [`StructureLowering`] and the state it keeps.

mod anonymous;
mod anonymous_heads;
pub(super) mod body;
mod deferred_where;
pub(super) mod bundles;
pub(super) mod bundle_references;
pub(super) mod callables;
mod children;
mod chosen_arms;
pub(super) mod choices;
pub(super) mod frame_params;
pub(crate) mod function_reads;
pub(super) mod generated_arrays;
mod external;
pub(super) mod generation;
mod generic_bodies;
pub(super) mod hoist;
mod hoisted_ports;
pub(super) mod multipliers;
mod operators;
pub(super) mod override_text;
mod param_binding;
mod placement;
pub(super) mod reach;
pub(super) mod state;
pub(super) mod structural;
pub(super) mod templates;
mod initial_params;
mod initial_values;
mod value_inputs;

use std::ops::{Deref, DerefMut};

use super::elaborator::Elaboration;

/// Lowers module structure (§8): the owner of the methods of `elaboration/structure/`. It borrows the whole run: a body places children, which lower their own bodies and read through each other.
pub(in crate::elaboration) struct StructureLowering<'e, 'd, 't> {
    /// The run this view lowers through.
    elaboration: &'e mut Elaboration<'d, 't>,
}

impl<'e, 'd, 't> StructureLowering<'e, 'd, 't> {
    /// The structure lowering of `elaboration`.
    pub(in crate::elaboration) fn new(elaboration: &'e mut Elaboration<'d, 't>) -> Self {
        StructureLowering { elaboration }
    }
}

impl<'d, 't> Deref for StructureLowering<'_, 'd, 't> {
    type Target = Elaboration<'d, 't>;

    /// The run the view lowers through: what is no concern of its own (reporting, emitting, the other concerns) is asked of it.
    fn deref(&self) -> &Elaboration<'d, 't> {
        self.elaboration
    }
}

impl<'d, 't> DerefMut for StructureLowering<'_, 'd, 't> {
    /// The run the view lowers through, for writing.
    fn deref_mut(&mut self) -> &mut Elaboration<'d, 't> {
        self.elaboration
    }
}

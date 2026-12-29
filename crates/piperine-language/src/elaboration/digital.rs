//! Lowering of discrete code (§12, §13): [`DigitalLowering`] and the state it keeps.

pub(super) mod array_places;
pub(super) mod carrier_arrays;
pub(super) mod carriers;
mod chosen_positions;
mod drive_loops;
mod frame_carriers;
pub(super) mod drive_overlaps;
pub(super) mod drives;
pub(super) mod element_commits;
mod element_coverage;
pub(super) mod elements;
pub(super) mod emitting_callables;
mod event_part_values;
mod generated_elements;
mod event_reads;
pub(super) mod event_values;
pub(super) mod events;
pub(super) mod components;
pub(super) mod kept_initial_values;
pub(super) mod loops;
pub(super) mod part_histories;
mod reactions;
pub(super) mod recorded_calls;
pub(super) mod records;
pub(super) mod references;
pub(super) mod stream_fields;
pub(super) mod resolved_drives;
pub(super) mod resolvers;
pub(super) mod field_definitions;
pub(super) mod separate_elements;
pub(super) mod signal_where;
pub(super) mod state;
mod written_arrays;

use std::ops::{Deref, DerefMut};

use super::elaborator::Elaboration;

/// Lowers discrete code (§12, §13): the owner of the methods of `elaboration/digital/`. It borrows the whole run: carriers, drives, events and reactions are read by the value code they sit in.
pub(in crate::elaboration) struct DigitalLowering<'e, 'd, 't> {
    /// The run this view lowers through.
    elaboration: &'e mut Elaboration<'d, 't>,
}

impl<'e, 'd, 't> DigitalLowering<'e, 'd, 't> {
    /// The digital lowering of `elaboration`.
    pub(in crate::elaboration) fn new(elaboration: &'e mut Elaboration<'d, 't>) -> Self {
        DigitalLowering { elaboration }
    }
}

impl<'d, 't> Deref for DigitalLowering<'_, 'd, 't> {
    type Target = Elaboration<'d, 't>;

    /// The run the view lowers through: what is no concern of its own (reporting, emitting, the other concerns) is asked of it.
    fn deref(&self) -> &Elaboration<'d, 't> {
        self.elaboration
    }
}

impl<'d, 't> DerefMut for DigitalLowering<'_, 'd, 't> {
    /// The run the view lowers through, for writing.
    fn deref_mut(&mut self) -> &mut Elaboration<'d, 't> {
        self.elaboration
    }
}

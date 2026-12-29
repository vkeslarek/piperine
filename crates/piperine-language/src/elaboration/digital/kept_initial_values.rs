//! The initial value a bundle's field writes (`struct Pipe { out q: Bit<u8> = 9 }`): the signal carries the field whoever drives it,
//! so the value holds in place of the one an `out` port that holds the drive writes (part II §7 rule 10, §5.2.6). A carrier of the
//! body that has one is noted here, for a scalar field, an element of an array of bundles and a field that is an array alike; a
//! placement hoisted on some of its elements takes their part of it, and `Body::keeps_initial_value` says it to the plan, for the
//! elements a child of its own body is given.

use super::DigitalLowering;
use piperine_ir::{AggregateData, CarrierRole, CarrierWindow, TypeConstant, ValueType};

use crate::pom::DeclarationId;

impl DigitalLowering<'_, '_, '_> {
    /// Notes whether the value carrier `index` starts at, given by `decl`, is the one a bundle's field writes. A carrier that
    /// combines its drives has none that holds for all of them: each drive has a first commit of its own (§5.2.12).
    pub(super) fn note_kept_initial_value(&mut self, decl: DeclarationId, index: u32) {
        let written = self.state.design.leaf_owner(decl).is_some() && self.writes_initial_value(decl);
        let structure = &mut self.state.digital.structure;
        let held = &structure.carriers[index as usize];
        if written && held.initial_value.is_some() && !matches!(held.role, CarrierRole::Resolved { .. }) {
            structure.kept_initial_values.insert(index);
        }
    }

    /// Starts `own`, the carrier an `out` port of a hoisted placement is, at what a bundle's field writes for the elements `window`
    /// of the caller's array `caller` that the port is given. An array with no such value leaves the port's own.
    pub(in crate::elaboration) fn keep_initial_value_of_window(&mut self, own: u32, (caller, window): (u32, CarrierWindow)) {
        if !self.state.digital.structure.kept_initial_values.contains(&caller) {
            return;
        }
        let Some(start) = self.window_start(caller, window) else { return };
        let structure = &mut self.state.digital.structure;
        structure.carriers[own as usize].initial_value = Some(start);
        structure.defaulted.remove(&own);
        structure.kept_initial_values.insert(own);
    }

    /// What the elements `window` of the array of carriers `caller` start at: one value for each when the array has one for each of
    /// its elements, else the value they all share.
    fn window_start(&mut self, caller: u32, window: CarrierWindow) -> Option<TypeConstant> {
        let held = self.state.digital.structure.carriers[caller as usize].clone();
        let start = held.initial_value?;
        let Some(length) = window.length else { return self.element_start(&held, start, window.first) };
        if !self.has_a_start_for_each(&held, start) {
            return Some(start);
        }
        let parts = (window.first..window.first + length).map(|at| self.element_start(&held, start, at)).collect::<Option<Vec<_>>>()?;
        Some(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ValueType::Array(Box::new(held.value_type), length), variant: None, parts })))
    }
}

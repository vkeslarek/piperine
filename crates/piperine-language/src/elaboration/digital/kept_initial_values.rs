//! The initial value a bundle's field writes (`struct Pipe { out q: Bit<u8> = 9 }`): the signal carries the field whoever drives it,
//! so the value holds in place of the one an `out` port that holds the drive writes (part II §7 rule 10, §5.2.6). A carrier of the
//! body that has one is noted here, for a scalar field, an element of an array of bundles and a field that is an array alike;
//! `Body::keeps_initial_value` says it to the plan, for the elements a child of the body is given.

use super::DigitalLowering;
use piperine_ir::CarrierRole;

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
}

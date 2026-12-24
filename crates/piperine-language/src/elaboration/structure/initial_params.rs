//! The params that an initial value the body folds reads and nothing of the structure does (§8.1.2, §5.1.9): that of an array, of a value
//! with parts, of a carrier that combines its drives and of an operator; any other starts at a param (`live_starts.rs`). The value is in
//! the body, so such a param is a key of its module: a value given before the run is a body of its own. It is not structural: every other read of
//! it reads the param in place, and a host writes it during a run, which commits no initial value again.
//!
//! `KeyParams` tells these keys from the structural ones. The bindings of a body and the frames of its operators hold them apart
//! (`Bindings::bind_initial`, `CarrierFrame::initial_params`), so no fold but the one of an initial value reads one as a constant: a
//! condition folded over it would keep one branch for a whole sweep.

use piperine_ir::TypeConstant;

use crate::elaboration::constants::Bindings;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::DeclarationId;

use super::StructureLowering;

impl StructureLowering<'_, '_, '_> {
    /// Binds the key param `key` of a body to `value`: for every fold when it is structural, for the initial values alone when it is not.
    pub(super) fn bind_key(&self, bindings: &mut Bindings, key: DeclarationId, value: TypeConstant) {
        match self.state.structure.keys.is_initial(key) {
            true => self.bind_initial_param(bindings, key, value),
            false => self.bind_param(bindings, key, value),
        }
    }

    /// What the value a placement written in `scope` gives the key param `key` of its child folds over: the constants of the scope, and
    /// for a key of initial values alone the ones the initial values of the placer read too.
    pub(super) fn key_bindings(&self, scope: &ElaboratorScope, key: DeclarationId) -> Bindings {
        let bindings = scope.values.keys.overlaid(&scope.values.unrolled);
        match self.state.structure.keys.is_initial(key) {
            true => bindings.for_initial_values(),
            false => bindings,
        }
    }

    /// What the default of the key param `key` folds over at a placement whose earlier keys hold `earlier`: for a key of initial values
    /// alone, the others of that kind too, since its default may read them.
    pub(super) fn default_bindings_of_key(&self, key: DeclarationId, earlier: &Bindings) -> Bindings {
        match self.state.structure.keys.is_initial(key) {
            true => earlier.for_initial_values(),
            false => earlier.clone(),
        }
    }
}

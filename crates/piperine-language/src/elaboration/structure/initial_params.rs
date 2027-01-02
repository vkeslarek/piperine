//! The params that an initial value reads and nothing of the structure does (§8.1.2, §5.1.9). An initial value is folded into the body,
//! so such a param is a key of its module: a value given before the run is a body of its own. It is not structural: every other read of
//! it reads the param in place, and a host writes it during a run, which commits no initial value again.
//!
//! `KeyParams` tells these keys from the structural ones. The bindings of a body and the frames of its operators hold them apart
//! (`Bindings::bind_initial`, `CarrierFrame::initial_params`), so no fold but the one of an initial value reads one as a constant: a
//! condition folded over it would keep one branch for a whole sweep.

use piperine_ir::TypeConstant;

use crate::elaboration::constants::{Bindings, HeldVariant};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::DeclarationId;

use super::StructureLowering;

impl StructureLowering<'_, '_, '_> {
    /// Binds the key param `key` of a body to `value`: for every fold when it is structural, for the initial values alone when it is
    /// not, and by the variant of `value` when that alone is structural (an initial value that reads it folds the value too).
    pub(super) fn bind_key(&self, bindings: &mut Bindings, key: DeclarationId, value: TypeConstant) {
        if self.state.structure.keys.is_variant(key)
            && let Some(held) = self.variant_held(value)
        {
            bindings.bind_variant(key, held);
            if self.state.structure.keys.is_initial(key) {
                self.bind_initial_param(bindings, key, value);
            }
            return;
        }
        match self.state.structure.keys.is_initial(key) {
            true => self.bind_initial_param(bindings, key, value),
            false => self.bind_param(bindings, key, value),
        }
    }

    /// The variant the constant `value` is, when it is a value of an enum with fields.
    fn variant_held(&self, value: TypeConstant) -> Option<HeldVariant> {
        HeldVariant::of(&self.imported_tree(value))
    }

    /// Binds the key param `key` of a body to what `values` holds of it: its value, or the variant alone. `None` when it holds
    /// neither.
    pub(super) fn bind_key_from(&self, bindings: &mut Bindings, key: DeclarationId, values: &Bindings) -> Option<()> {
        match values.key_value(key) {
            Some(value) => self.bind_key(bindings, key, value),
            None => bindings.bind_variant(key, values.variant(key)?),
        }
        Some(())
    }

    /// The text that tells the body of one value of the key param `key` from that of another: of its variant when that alone
    /// is structural. `None` when `values` holds nothing of it.
    pub(super) fn key_text_of(&self, key: DeclarationId, values: &Bindings) -> Option<String> {
        let keys = &self.state.structure.keys;
        if keys.is_variant(key) && !keys.is_initial(key) {
            let held = values.variant(key).or_else(|| self.variant_held(values.key_value(key)?));
            if let Some(held) = held {
                return Some(format!("v{}", held.position));
            }
        }
        values.key_value(key).map(|value| self.key_text(value))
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

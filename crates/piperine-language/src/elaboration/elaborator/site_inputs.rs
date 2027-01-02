//! The body locals the elaboration sets aside while it lowers the inputs of a site (`analog/site_inputs.rs`).

use crate::elaboration::elaborator::{Elaboration, ElaboratorScope};

impl Elaboration<'_, '_> {
    /// Sets the locals of the body, which `scope` holds, apart while code with a table of its own is lowered: a site that code is
    /// the first to read keeps its inputs over the body's locals ([`AnalogLowering::lower_site_inputs`]), whichever scope reads it.
    /// `false` when they are apart already, for code inside such code; the answer is given to [`Self::unpark_body_locals`].
    pub(in crate::elaboration) fn park_body_locals(&mut self, scope: &mut ElaboratorScope) -> bool {
        let parked = &mut self.state.digital.structure.parked_locals;
        if parked.is_some() {
            return false;
        }
        *parked = Some(std::mem::take(&mut scope.values.locals));
        true
    }

    /// Gives `scope` the locals of the body back, when `parked` says that it is where they were.
    pub(in crate::elaboration) fn unpark_body_locals(&mut self, scope: &mut ElaboratorScope, parked: bool) {
        if parked {
            scope.values.locals = self.state.digital.structure.parked_locals.take().unwrap_or_default();
        }
    }
}

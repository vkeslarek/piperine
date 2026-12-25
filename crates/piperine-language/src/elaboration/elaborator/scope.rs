//! What names the code being lowered: [`ElaboratorScope`], one part per concern.

use crate::elaboration::analog::state::AnalogScope;
use crate::elaboration::digital::state::DigitalScope;
use crate::elaboration::value::state::ValueScope;
use crate::pom::FileId;

/// What names the code being lowered: the owner's params and locals (its nodes are those of its
/// frame, `Frame::nodes`), one part per concern.
pub(in crate::elaboration) struct ElaboratorScope {
    /// The file, params, locals, frame and control flow of the code: what value lowering reads and writes.
    pub(in crate::elaboration) values: ValueScope,
    /// The branch and site context of the code: what analog lowering reads and writes.
    pub(in crate::elaboration) analog: AnalogScope,
    /// The carrier context of the code: what discrete lowering reads and writes.
    pub(in crate::elaboration) digital: DigitalScope,
}

impl ElaboratorScope {
    /// A scope for code of the body outside its `analog` block and its functions (a drive, a
    /// reaction): the names of `scope` (params, frame), with no local of its own.
    pub(in crate::elaboration) fn sub_scope(scope: &ElaboratorScope) -> ElaboratorScope {
        let mut sub = ElaboratorScope::new(scope.values.file);
        sub.values.position = scope.values.position;
        sub.values.params = scope.values.params.clone();
        sub.values.keys = scope.values.keys.clone();
        sub.values.frame = scope.values.frame;
        sub.values.unrolled = scope.values.unrolled.clone();
        sub.values.loop_ordinals = scope.values.loop_ordinals.clone();
        sub.values.committed_value = scope.values.committed_value;
        sub.values.environment = scope.values.environment.clone();
        sub.values.callables = scope.values.callables.clone();
        sub.values.in_a_call = scope.values.in_a_call;
        sub.values.callable_environments = scope.values.callable_environments.clone();
        sub.digital.ordinals = scope.digital.ordinals.clone();
        sub.digital.array_indexes = scope.digital.array_indexes.clone();
        sub.digital.in_reaction = scope.digital.in_reaction;
        sub
    }

    /// Exchanges with `other` the tables a body has one of: its locals, its `limit` and `ac_stim` sites, its branches and the sums of its
    /// flows. Code of a block lowered in a scope of its own adds to them while it has them, and gives them back by the same exchange.
    pub(in crate::elaboration) fn lend_block_tables(&mut self, other: &mut ElaboratorScope) {
        std::mem::swap(&mut self.values.locals, &mut other.values.locals);
        std::mem::swap(&mut self.analog.limits, &mut other.analog.limits);
        std::mem::swap(&mut self.analog.stimuli, &mut other.analog.stimuli);
        std::mem::swap(&mut self.analog.branches, &mut other.analog.branches);
        std::mem::swap(&mut self.analog.flow_sums, &mut other.analog.flow_sums);
    }

    /// The scope of code written in `file`: no param, no local, frame 0, outside every analog block, loop and function.
    pub(in crate::elaboration) fn new(file: FileId) -> Self {
        ElaboratorScope { values: ValueScope::new(file), analog: AnalogScope::default(), digital: DigitalScope::default() }
    }
}

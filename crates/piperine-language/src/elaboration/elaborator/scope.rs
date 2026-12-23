//! What names the code being lowered: [`ElaboratorScope`], one part per concern.

use crate::elaboration::analog::state::AnalogScope;
use crate::elaboration::digital::state::DigitalScope;
use crate::elaboration::value::state::ValueScope;
use crate::elaboration::value::environment::BoundEnvironment;
use crate::pom::{DeclarationId, FileId};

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
    /// Whether a block-local `let` is read as the value it holds, not as a local: code that stands alone, and the replay of
    /// a loop (`replays.rs`).
    pub(in crate::elaboration) fn reads_lets_as_values(&self) -> bool {
        self.digital.no_locals || self.values.in_replay
    }

    /// Takes over what a standalone scope made from a copy of this one's (`standalone_scope`) added: the `ac_stim` sites
    /// and the statements that write them, the branches a flow read numbered, and the flow leaves. So a stimulus or a
    /// flow read inside a value a primitive evaluates on its own (a `noise` density, a `delay` input, a `ddt` state, a
    /// `ddx` value) is a site or a branch of the body. The `limit` sites it made stay its own: a `limit` there is read
    /// at a solution (`at_solution`) or differentiated through, never evaluated.
    pub(in crate::elaboration) fn adopt_standalone(&mut self, standalone: &mut ElaboratorScope) {
        self.analog.stimuli = standalone.analog.stimuli.clone();
        self.analog.branches = standalone.analog.branches.clone();
        self.analog.flow_leaves.append(&mut standalone.analog.flow_leaves);
        self.analog.hoisted_steps.append(&mut standalone.analog.hoisted_steps);
        self.analog.bounds = standalone.analog.bounds;
    }

    /// The `limit` sites made so far, and the calls that made them, given to `standalone`, a scope the body of a function or of a
    /// closure is lowered in where its call stands, or taken back from it: a `limit` there is a site of the body.
    pub(in crate::elaboration) fn exchange_limit_sites(&mut self, standalone: &mut ElaboratorScope) {
        std::mem::swap(&mut self.analog.limits, &mut standalone.analog.limits);
        std::mem::swap(&mut self.analog.limit_calls, &mut standalone.analog.limit_calls);
    }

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
        sub.digital.ordinals = scope.digital.ordinals.clone();
        sub
    }

    /// The scope of code written in `file`: no param, no local, frame 0, outside every analog block, loop and function.
    pub(in crate::elaboration) fn new(file: FileId) -> Self {
        ElaboratorScope { values: ValueScope::new(file), analog: AnalogScope::default(), digital: DigitalScope::default() }
    }

    /// The environment the scope reads its `let`s in now.
    pub(in crate::elaboration) fn current_environment(&self) -> BoundEnvironment {
        BoundEnvironment {
            assigned_values: self.values.assigned_values.clone(),
            unreadable: self.values.unreadable.clone(),
            replay_held: self.values.replay_held.clone(),
            limit_results: self.analog.limit_results.clone(),
        }
    }

    /// Makes `environment` the one the scope reads its `let`s in, and gives the one it replaces.
    fn exchange_environment(&mut self, environment: BoundEnvironment) -> BoundEnvironment {
        BoundEnvironment {
            assigned_values: std::mem::replace(&mut self.values.assigned_values, environment.assigned_values),
            unreadable: std::mem::replace(&mut self.values.unreadable, environment.unreadable),
            replay_held: std::mem::replace(&mut self.values.replay_held, environment.replay_held),
            limit_results: std::mem::replace(&mut self.analog.limit_results, environment.limit_results),
        }
    }

    /// Enters the environment the `let` `binding` was bound in; the result is what to give [`Self::restore_environment`]
    /// once the source has been read.
    pub(in crate::elaboration) fn enter_environment_of(&mut self, binding: DeclarationId) -> Option<BoundEnvironment> {
        let bound = self.values.let_environment.get(&binding).cloned()?;
        Some(self.enter_environment(&bound))
    }

    /// Enters `environment`, a copy of what the `let`s held at one point; the result is what to give
    /// [`Self::restore_environment`] once the code read there has been lowered.
    pub(in crate::elaboration) fn enter_environment(&mut self, environment: &BoundEnvironment) -> BoundEnvironment {
        self.exchange_environment(BoundEnvironment {
            assigned_values: environment.assigned_values.clone(),
            unreadable: environment.unreadable.clone(),
            replay_held: environment.replay_held.clone(),
            limit_results: environment.limit_results.clone(),
        })
    }

    /// Leaves the environment [`Self::enter_environment_of`] entered.
    pub(in crate::elaboration) fn restore_environment(&mut self, entered: Option<BoundEnvironment>) {
        if let Some(outer) = entered {
            self.exchange_environment(outer);
        }
    }
}

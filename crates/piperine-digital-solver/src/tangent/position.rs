//! What the tangents of an engine are at one point of a run, and their place in a checkpoint and in a mark: a step that is taken
//! back takes its tangents back with it, the observations' rule for the records included.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::net::DigitalNetId;

use super::doubt::ImmediateStatement;
use super::held::{HeldReals, ParamTangents};
use super::leaves::RealTable;
use super::rounding::ToldRounding;
use super::{CarrierTangents, ParamSeeds, SampleTangents, RealTangent, TangentCause};

/// The tangents of an engine at one point. What is large is shared until it is written, so taking one copies little.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TangentState {
    /// The params of the request and what each derives.
    pub(super) seeds: Arc<Vec<ParamSeeds>>,
    /// Where the nets of the engine's plan hold reals.
    pub(super) reals: Arc<RealTable>,
    /// By param: the derivatives the nets hold.
    pub(super) held: Arc<Vec<ParamTangents>>,
    /// By param: the same once the held settle commits land; `None` with none held.
    pub(super) handed: Option<Arc<Vec<HeldReals>>>,
    /// What the nets the analog side reads passed through in the instant.
    pub(super) passing: PassingTangents,
    /// By param: `dt/dp` of the earliest pending commit.
    pub(super) due: Vec<Option<RealTangent>>,
    /// How what the instant about to run reads moves, as the owner gave it.
    pub(super) samples: Arc<SampleTangents>,
    /// By param: `dt/dp` of the instant being run.
    pub(super) instant: Vec<RealTangent>,
    /// The positions of the order whose functions read what moves otherwise than when they were last differentiated.
    pub(super) stale: BTreeSet<u32>,
    /// What the instances round, as the owner told it.
    pub(super) rounded: Arc<ToldRounding>,
    /// The nets whose seeds were replaced since the last walk of the order: their readers are stale.
    pub(super) reseeded: Vec<DigitalNetId>,
    /// The statements that never delay a commit, as the owner told them.
    pub(super) immediate: Arc<BTreeSet<ImmediateStatement>>,
    /// The events that may fire at the next instant to run, by param and cause, as the owner said.
    pub(super) coming: Vec<(DigitalNetId, usize, TangentCause)>,
}

/// The derivatives of the values the analog-read nets passed through within one instant: `PassingValues`, for the tangents.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PassingTangents {
    /// By net that changed: by param, the reals of what it holds since that move.
    held: BTreeMap<DigitalNetId, Vec<Vec<(u32, RealTangent)>>>,
    /// By net that lost a value: the same of the first one it lost.
    passed: BTreeMap<DigitalNetId, Vec<Vec<(u32, RealTangent)>>>,
}

impl PassingTangents {
    /// Notes that `net` changed at the end of a microstep to a value whose reals move by `tangents`, by param.
    pub(super) fn changed(&mut self, net: DigitalNetId, tangents: Vec<Vec<(u32, RealTangent)>>) {
        if let Some(lost) = self.held.insert(net, tangents) {
            self.passed.entry(net).or_insert(lost);
        }
    }

    /// The reals of the first value `net` lost that move with param `param`; `None` when it lost none.
    pub(super) fn passed(&self, param: usize, net: DigitalNetId) -> Option<&[(u32, RealTangent)]> {
        self.passed.get(&net).and_then(|params| params.get(param)).map(Vec::as_slice)
    }
}

/// The tangents of an engine as a checkpoint or a mark keeps them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TangentPosition {
    /// What the nets and the instant held.
    state: TangentState,
    /// How many record derivatives had been made, those taken included.
    made: usize,
}

impl TangentPosition {
    /// The position of `tangents` now.
    pub(crate) fn of(tangents: &CarrierTangents) -> TangentPosition {
        TangentPosition { state: tangents.state.clone(), made: tangents.taken + tangents.records.len() }
    }

    /// `current` put back as it was here: the records made since are forgotten, and those already taken stay taken.
    pub(crate) fn restore(&self, current: Option<CarrierTangents>) -> CarrierTangents {
        let (mut records, taken) = current.map_or((Vec::new(), self.made), |current| (current.records, current.taken));
        records.truncate(self.made.saturating_sub(taken));
        CarrierTangents { state: self.state.clone(), records, taken }
    }
}

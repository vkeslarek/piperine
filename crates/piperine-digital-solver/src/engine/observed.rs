//! The nets only a variable of the host reads: an operating-point variable is evaluated at an accepted solution and moves nothing
//! of the run, so a net no function of the solve reads makes no time point and no jump when it changes (docs/spec §17.2 rule 2).
//! The engine notes the ones that changed, and the owner takes their bytes before it evaluates the variables.

use std::collections::{BTreeMap, BTreeSet};

use crate::engine::EngineDigital;
use crate::net::DigitalNetId;

/// What the engine notes of the nets only a variable of the host reads.
#[derive(Debug, Default, Clone)]
pub(crate) struct ObservedNets {
    /// The nets that changed since the owner took them last. An instant rewound leaves its nets here: they are read as they stand.
    moved: BTreeSet<DigitalNetId>,
    /// The engine went back since the owner took them last: any of them may read otherwise than the owner was told.
    rewound: bool,
    /// A change of one ends the look-ahead (`EngineDigital::land_on_observed`).
    lands: bool,
    /// One changed in the instant the look-ahead ran last.
    ahead: bool,
}

impl ObservedNets {
    /// Notes that `net` changed.
    pub(crate) fn note(&mut self, net: DigitalNetId) {
        self.moved.insert(net);
        self.ahead = true;
    }

    /// Starts an instant of a look-ahead: none has changed in it.
    pub(crate) fn open_ahead(&mut self) {
        self.ahead = false;
    }

    /// Whether the instant the look-ahead ran is one the run ends a step at, for the host to read the variables there.
    pub(crate) fn lands_ahead(&self) -> bool {
        self.lands && self.ahead
    }
}

impl EngineDigital {
    /// From now on an instant that changes a net only a variable of the host reads is a landing (`DigitalLandingCause::Observed`)
    /// and no time point: for a design with nothing continuous of its own, whose variables change at such instants alone.
    pub fn land_on_observed(&mut self, lands: bool) {
        self.observed.lands = lands;
    }

    /// The owner went back to one of its marks: the next `take_observed` gives every net only a variable of the host reads.
    pub fn observe_again(&mut self) {
        self.observed.rewound = true;
    }

    /// The nets only a variable of the host reads that may have changed since the last call, in id order, each with the bytes the
    /// analog side reads of it now, the commits a settle phase holds included.
    pub fn take_observed(&mut self) -> Vec<(DigitalNetId, Vec<u8>)> {
        let mut moved = std::mem::take(&mut self.observed.moved);
        if std::mem::take(&mut self.observed.rewound) {
            moved.extend(self.plan.analysis().observed_nets());
        }
        let mut values: BTreeMap<DigitalNetId, Vec<u8>> = moved.into_iter().map(|net| (net, self.read_analog(net))).collect();
        // what a settle phase holds is read at the next time point, as the solve that arrives there reads it (docs/spec §15 S2)
        let specifications = self.plan.analysis().observed_specifications();
        if !specifications.is_empty() {
            values.extend(self.settle_commits.boundary(specifications, &self.store));
        }
        values.into_iter().collect()
    }
}

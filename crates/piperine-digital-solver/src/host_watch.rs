//! What the host watches and forces while a run pauses for it: the watches on nets and the stop at a time that suspend
//! an instant, and the forces that lie over a net.

use crate::engine::EngineDigital;
use crate::error::DigitalError;
use crate::net::DigitalNetId;
use crate::tick::DigitalTick;

/// When a watch on a net fires, judged at the end of each microstep, after its functions and its reactions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchCondition {
    /// The net changed; the initial value at the start counts.
    Change,
    /// The net went from false to true; the first value it holds is no edge.
    Rise,
    /// The net went from true to false; the first value it holds is no edge.
    Fall,
    /// The net changed to these bytes.
    Equals(Vec<u8>),
    /// A commit to the record net applied in the microstep.
    Record,
}

/// One watch of the host's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostWatch {
    /// The net watched, and the element of an array net.
    pub place: (DigitalNetId, Option<u64>),
    /// When it fires.
    pub condition: WatchCondition,
}

/// Where an instant suspended for a wait of the host's (`EngineOutcome::host_stop`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EngineHostStop {
    /// The index of each wait whose watch fired in the microstep; empty at a stop asked for by its time.
    pub fired: Vec<u32>,
    /// The microstep it suspended after.
    pub microstep: u32,
}

impl EngineDigital {
    /// What the host waits for from now on, in place of the last call's: each watch with the index of its wait, and the
    /// tick whose instant suspends after its microstep 0.
    pub fn watch_host(&mut self, watches: Vec<(u32, HostWatch)>, stop: Option<DigitalTick>) {
        if !watches.is_empty() || stop.is_some() {
            unimplemented!("the engine watches no net for the host yet: host-iii T7 writes it");
        }
    }

    /// The instant `tick`, about to run, suspends after its microstep 0.
    pub fn stop_first_microstep(&mut self, tick: DigitalTick) {
        unimplemented!("the engine does not suspend the instant {} after its microstep 0 yet: host-iii T7 writes it", tick.0);
    }

    /// Forces `net`, or its `element`, to `bytes` from `at` on: due as a host commit is (`EngineDigital::host_commit`).
    pub fn host_force(&mut self, _net: DigitalNetId, _element: Option<u64>, _bytes: &[u8], _at: DigitalTick) -> Result<(), DigitalError> {
        Err(DigitalError::Unsupported { what: "a force on a net (host-iii T6 writes it)" })
    }

    /// Releases `net`, or its `element`, from its force at `at`: it takes the value its writers last gave.
    pub fn host_release(&mut self, _net: DigitalNetId, _element: Option<u64>, _at: DigitalTick) -> Result<(), DigitalError> {
        Err(DigitalError::Unsupported { what: "a release of a net (host-iii T6 writes it)" })
    }
}

//! What the host watches and forces while a run pauses for it: the watches on nets and the stop at a time that suspend
//! an instant, and the forces that lie over a net.

use crate::engine::{EngineDigital, HostEntry};
use crate::error::DigitalError;
use crate::net::{DigitalNetId, DigitalNetKind};
use crate::queue::PendingKind;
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
    /// The net keeps the bytes whatever its writers give it, until a release; a second force replaces the bytes.
    ///
    /// Refused by name, and nothing changes: a place that is no discrete net or element of an array net, bytes that are
    /// not the whole of it, a param, a record stream, and any net of a plan that holds a fused unit.
    pub fn host_force(&mut self, net: DigitalNetId, element: Option<u64>, bytes: &[u8], at: DigitalTick) -> Result<(), DigitalError> {
        let size = self.forceable_size(net, element)?;
        if bytes.len() != size as usize {
            return Err(self.host_refusal(net, "a force gives the whole value of the net"));
        }
        self.push_host(HostEntry { kind: PendingKind::Force, net, element, offset: 0, bytes }, at)
    }

    /// Releases `net`, or its `element`, from its force at `at`: it takes the value its writers last gave.
    /// Refused by name, and nothing changes, when the place is not forced by then.
    pub fn host_release(&mut self, net: DigitalNetId, element: Option<u64>, at: DigitalTick) -> Result<(), DigitalError> {
        self.forceable_size(net, element)?;
        let forced = match self.queue.last_force(net, element, self.host_due(at)) {
            Some(asked) => asked == PendingKind::Force,
            None => self.store.under_force(net, element).is_some(),
        };
        if !forced {
            return Err(self.host_refusal(net, "it is not forced and no force of it is due by then"));
        }
        self.push_host(HostEntry { kind: PendingKind::Release, net, element, offset: 0, bytes: &[] }, at)
    }

    /// The size of the value of `net`, or of its `element`, when the host may force it; the refusal when it may not.
    fn forceable_size(&self, net: DigitalNetId, element: Option<u64>) -> Result<u32, DigitalError> {
        let Some(spec) = self.plan.nets.get(net.0 as usize) else {
            return Err(DigitalError::HostWrite { net: format!("#{}", net.0), reason: "no such net" });
        };
        let refused = if self.plan.holds_units() {
            "a net cannot be forced beside fused units; to force it, run the design unfused (the host's `RequestOptions::fusion` set to members)"
        } else if spec.kind == DigitalNetKind::Event {
            "an event net holds no value to force"
        } else if spec.record {
            "a record stream holds no value to force"
        } else if self.plan.analysis().is_param_net(net) {
            "a param is set, not forced"
        } else {
            match element {
                None if spec.count > 0 => "an array net is forced one element at a time",
                Some(element) if element >= spec.count => "the net has no such element",
                _ => return Ok(spec.size),
            }
        };
        Err(self.host_refusal(net, refused))
    }

    /// The refusal of what the host asks of `net`.
    fn host_refusal(&self, net: DigitalNetId, reason: &'static str) -> DigitalError {
        DigitalError::HostWrite { net: self.plan.nets[net.0 as usize].name.clone(), reason }
    }
}

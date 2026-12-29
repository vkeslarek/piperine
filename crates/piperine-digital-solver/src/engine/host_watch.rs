//! The engine's host watches, forces and releases (`host_watch.rs`).

use crate::engine::{EngineDigital, HostEntry};
use crate::error::DigitalError;
use crate::net::{DigitalNetId, DigitalNetKind};
use crate::queue::{Instant, PendingKind};
use crate::tick::DigitalTick;
use crate::host_watch::*;

impl EngineDigital {
    /// What the host waits for from now on, in place of the last call's: each watch with the index of its wait, and the
    /// tick whose instant suspends after its microstep 0. Every net named is one of the plan's.
    pub fn watch_host(&mut self, watches: Vec<(u32, HostWatch)>, stop: Option<DigitalTick>) {
        let watches = watches.into_iter().map(|(wait, watch)| ArmedWatch::new(&self.plan, &self.store, wait, watch)).collect();
        self.host_waits = HostWaits { watches, stop, first: None, ..HostWaits::default() };
    }

    /// The waits, by index, a force or a release of the host's fires from now on, in the microstep it takes effect in:
    /// said after `watch_host`, whose next call forgets them.
    pub fn watch_forces(&mut self, waits: Vec<u32>) {
        self.host_waits.forces = waits;
    }

    /// What suspends the instant after the microstep `here`, whose reactions ran: the watches that fired, and, after
    /// the microstep 0 of an instant that `opens` there, the time the host waits for.
    pub(crate) fn host_stop_after(&mut self, here: Instant, opens: bool) -> Option<EngineHostStop> {
        let fired = self.host_waits.fired(&self.store, &self.queue, here);
        let (at, microstep) = here;
        let timed = opens && microstep == 0 && self.host_waits.stops_at(at);
        if timed {
            self.host_waits.first = None;
        }
        (timed || !fired.is_empty()).then_some(EngineHostStop { fired, microstep })
    }

    /// The instant `tick`, about to run, suspends after its microstep 0.
    pub fn stop_first_microstep(&mut self, tick: DigitalTick) {
        self.host_waits.first = Some(tick);
    }

    /// Forces `net`, or its `element`, to `bytes` from `at` on: due as a host commit is (`EngineDigital::host_commit`).
    /// The net keeps the bytes whatever its writers give it, until a release; a second force replaces the bytes.
    ///
    /// Refused by name, and nothing changes: a place that is no discrete net or element of an array net, bytes that are
    /// not the whole of it, a param, a record stream, and, in a plan that holds a fused unit, any net on a pin of an instance.
    pub fn host_force(&mut self, net: DigitalNetId, element: Option<u64>, bytes: &[u8], at: DigitalTick) -> Result<(), DigitalError> {
        self.check_force(net, element, bytes.len())?;
        self.push_host(HostEntry { kind: PendingKind::Force, net, element, offset: 0, bytes }, at)
    }

    /// What `host_force` refuses a force of `net`, or of its `element`, to a value of `length` bytes for. Nothing changes.
    pub fn check_force(&self, net: DigitalNetId, element: Option<u64>, length: usize) -> Result<(), DigitalError> {
        if length != self.forceable_size(net, element)? as usize {
            return Err(self.host_refusal(net, "a force gives the whole value of the net"));
        }
        Ok(())
    }

    /// Releases `net`, or its `element`, from its force at `at`: it takes the value its writers last gave.
    /// Refused by name, and nothing changes, when the place is not forced by then.
    pub fn host_release(&mut self, net: DigitalNetId, element: Option<u64>, at: DigitalTick) -> Result<(), DigitalError> {
        self.check_release(net, element, at)?;
        self.push_host(HostEntry { kind: PendingKind::Release, net, element, offset: 0, bytes: &[] }, at)
    }

    /// What `host_release` refuses a release of `net`, or of its `element`, at `at` for. Nothing changes.
    pub fn check_release(&self, net: DigitalNetId, element: Option<u64>, at: DigitalTick) -> Result<(), DigitalError> {
        self.forceable_size(net, element)?;
        let forced = match self.queue.last_force(net, element, self.host_due(at)) {
            Some(asked) => asked == PendingKind::Force,
            None => self.store.under_force(net, element).is_some(),
        };
        if !forced {
            return Err(self.host_refusal(net, "it is not forced and no force of it is due by then"));
        }
        Ok(())
    }

    /// The size of the value of `net`, or of its `element`, when the host may force it; the refusal when it may not.
    fn forceable_size(&self, net: DigitalNetId, element: Option<u64>) -> Result<u32, DigitalError> {
        if net.is_param_field() {
            return Err(self.host_refusal(net, "a param is set, not forced"));
        }
        let Some(spec) = self.plan.nets.get(net.0 as usize) else {
            return Err(DigitalError::HostWrite { net: format!("#{}", net.0), reason: "no such net" });
        };
        let refused = if self.plan.holds_units() && self.plan.is_on_a_pin(net) {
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
        DigitalError::HostWrite { net: self.plan.net_name(net), reason }
    }
}

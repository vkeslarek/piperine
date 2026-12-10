//! One microstep over a bound plan, as the modules of this target that call the functions and the reactions directly
//! (not through `EngineDigital`) run it: the plan, the state a microstep reads and writes, and the steps of one.

use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::observe::ObservationBuffer;
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::queue::{Instant, Queue};
use piperine_digital_solver::run::{DirtyOrder, Fired, FunctionRun, InstantEnvironment, Phase, ReactionRun};
use piperine_digital_solver::settle::SettleCommits;
use piperine_digital_solver::store::Store;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// A bound plan and the state its functions and reactions run on, standing for a few microsteps of the instant at
/// tick 5.
pub struct MicrostepEnvironment {
    /// The plan.
    pub plan: DigitalPlan,
    /// The nets' bytes.
    pub store: Store,
    /// The functions still to run.
    pub dirty: DirtyOrder,
    /// The commits the reactions made.
    pub queue: Queue,
    /// What the microsteps observed.
    pub observation: ObservationBuffer,
    /// The settle commits the reactions of a settle phase hold.
    pub settle_commits: SettleCommits,
    /// The commit counter of the reactions.
    pub calls: u32,
    /// The microstep the environment is at.
    pub step: u32,
}

impl MicrostepEnvironment {
    /// The tick of every microstep.
    pub const TICK: DigitalTick = DigitalTick(5);

    /// The state of `plan`: nothing written, nothing fired, no function dirty.
    pub fn new(plan: DigitalPlan) -> MicrostepEnvironment {
        let store = Store::new(&plan.nets);
        let dirty = DirtyOrder::none(&plan);
        MicrostepEnvironment { plan, store, dirty, queue: Queue::new(), observation: ObservationBuffer::new(), settle_commits: SettleCommits::default(), calls: 0, step: 0 }
    }

    /// The state of the plan `devices` bind into by name.
    pub fn of_devices(devices: Vec<Placed<'_>>) -> MicrostepEnvironment {
        MicrostepEnvironment::new(PlanBinding::bind_by_name(devices, TickResolution::default()).expect("the fixture plan binds"))
    }

    /// The same state with every function dirty, as at the first instant of a run.
    pub fn all_dirty(mut self) -> MicrostepEnvironment {
        self.dirty = DirtyOrder::all(&self.plan);
        self
    }

    /// The instant of the current microstep.
    pub fn at(&self) -> Instant {
        (MicrostepEnvironment::TICK, self.step)
    }

    /// The net called `name`.
    pub fn net(&self, name: &str) -> DigitalNetId {
        PlanBinding::net_named(&self.plan, name)
    }

    /// The bytes of the net called `name`.
    pub fn value(&self, name: &str) -> Vec<u8> {
        self.store.value(self.net(name)).to_vec()
    }

    /// The host writes `bytes` to the net called `name` in the current microstep.
    pub fn write(&mut self, name: &str, bytes: &[u8]) {
        let (net, at) = (self.net(name), self.at());
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation).write_net(net, 0, bytes, at);
    }

    /// Fires the event net `net` in the current microstep.
    pub fn fire_net(&mut self, net: DigitalNetId) {
        let at = self.at();
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation).fire_net(net, at);
    }

    /// Fires the event net called `name` in the current microstep.
    pub fn fire(&mut self, name: &str) {
        self.fire_net(self.net(name));
    }

    /// Runs the dirty functions of the current microstep and ends its observations.
    pub fn run(&mut self) -> Result<(), DigitalError> {
        let (ambient, at) = (InstantEnvironment::at(MicrostepEnvironment::TICK, 1e-15), self.at());
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation).run(at, &ambient)?;
        self.observation.flush();
        Ok(())
    }

    /// Starts the next microstep.
    pub fn next_microstep(&mut self) {
        self.store.begin_microstep();
        self.step += 1;
    }

    /// Runs the reactions of the current microstep in `phase`, called with `HORIZON` `horizon` before the other
    /// reactions' commits cut it, and ends its observations.
    pub fn react_in(&mut self, phase: Phase, horizon: DigitalTick) -> Result<Fired, DigitalError> {
        let ambient = InstantEnvironment { horizon, ..InstantEnvironment::at(MicrostepEnvironment::TICK, 1e-15) };
        let at = self.at();
        let ran = ReactionRun {
            plan: &mut self.plan,
            store: &self.store,
            samples: &[],
            ambient: &ambient,
            at,
            queue: &mut self.queue,
            observer: &mut self.observation,
            call: &mut self.calls,
            settle_commits: &mut self.settle_commits,
        }
        .run(phase);
        self.observation.flush();
        ran
    }

    /// Runs the reactions of the current microstep, with `HORIZON` the instant's own tick.
    pub fn react(&mut self) -> Result<Fired, DigitalError> {
        self.react_in(Phase::Microstep, MicrostepEnvironment::TICK)
    }

    /// Every pending commit as (net name, bytes, due), in due order; the queue is left empty.
    pub fn pending(&mut self) -> Vec<(String, Vec<u8>, Instant)> {
        let mut out = Vec::new();
        while let Some(due) = self.queue.next_due() {
            for p in self.queue.take_due(due) {
                out.push((self.plan.nets[p.net.0 as usize].name.clone(), p.bytes.to_vec(), p.due));
            }
        }
        out
    }
}

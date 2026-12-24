//! The crossings under a guard made only of discrete carriers (docs/spec §13 rule 5, §17.3 rule 5): while the guard is false the
//! solver does not locate the crossing, so it makes no time point.
//!
//! The engine finds them from the shapes alone: an event net a `CROSS` watch fires that no reaction hears, whose readers are functions
//! that read the values of discrete pins beside it and write event pins. Whether one is closed is asked of the functions themselves,
//! on the state the look-ahead left and rewound after.

use crate::engine::{EngineDigital, EngineHorizon, EngineMode, Mark};
use crate::net::{DigitalNetId, DigitalNetKind, DigitalNetSpec};
use crate::pin_tables::PinPlace;
use crate::plan::{BoundShape, DigitalBinding};
use crate::reading::{CellReading, CellSource, FunctionReading, PinAspect};
use crate::tick::DigitalTick;

/// A crossing whose guard reads the values of discrete pins alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CrossingGate {
    /// The event net the `CROSS` watch fires.
    crossing: DigitalNetId,
    /// The nets the guard reads.
    guard: Vec<DigitalNetId>,
    /// The event nets that fire when the guard holds.
    heard: Vec<DigitalNetId>,
}

impl CrossingGate {
    /// The gates among `nets`, the nets of the instances `inputs`, in id order.
    pub(crate) fn of(nets: &[DigitalNetSpec], inputs: &[BoundShape<'_>]) -> Vec<CrossingGate> {
        let crossings = (0..nets.len() as u32).map(DigitalNetId).filter(|net| nets[net.0 as usize].crossing);
        crossings.filter_map(|crossing| Self::over(crossing, nets, inputs)).collect()
    }

    /// The gate of `crossing`; `None` when a reaction reads the crossing, when nothing does, or when what does reads more than the
    /// values of discrete pins or writes more than events.
    fn over(crossing: DigitalNetId, nets: &[DigitalNetSpec], inputs: &[BoundShape<'_>]) -> Option<CrossingGate> {
        let mut gate = CrossingGate { crossing, guard: Vec::new(), heard: Vec::new() };
        for input in inputs {
            let net_of = |pin: PinPlace| input.pins.get(pin).and_then(DigitalBinding::net);
            let reads_it = |reads: &[CellReading]| reads.iter().filter_map(CellReading::pin).any(|pin| net_of(pin) == Some(crossing));
            if input.reading.reactions.iter().any(|reaction| reaction.on.iter().any(|pin| net_of(*pin) == Some(crossing)) || reads_it(&reaction.reads)) {
                return None;
            }
            for function in input.reading.functions.iter().filter(|function| reads_it(&function.reads)) {
                gate.join(function, &net_of, nets)?;
            }
        }
        (!gate.heard.is_empty()).then_some(gate)
    }

    /// Adds `function`, which reads the crossing; `None` when it is no guard over discrete values.
    fn join(&mut self, function: &FunctionReading, net_of: &impl Fn(PinPlace) -> Option<DigitalNetId>, nets: &[DigitalNetSpec]) -> Option<()> {
        for read in &function.reads {
            let CellSource::Pin { pin, aspect } = read.source else { return None };
            let net = net_of(pin);
            if net == Some(self.crossing) {
                continue;
            }
            if aspect != PinAspect::Value || !matches!(pin, PinPlace::Discrete(_)) {
                return None;
            }
            self.guard.extend(net);
        }
        for write in &function.writes {
            let net = write.pin().and_then(net_of).filter(|net| nets[net.0 as usize].kind == DigitalNetKind::Event)?;
            self.heard.push(net);
        }
        Some(())
    }
}

/// The crossings whose guard is false over a step of the owner's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EngineClosedCrossings {
    /// Those whose guard is false from the start of the step to its end, its end included: not located in it.
    pub over_the_step: Vec<DigitalNetId>,
    /// Those whose guard is false at the end of the step, with the commits due there: one that is made there is heard by nothing.
    pub at_the_end: Vec<DigitalNetId>,
}

impl EngineDigital {
    /// The crossings whose guard is false over the step from `start`, a mark taken where it begins, to `end`, whose instant has not
    /// run: the look-ahead ran the instants between. Nothing of the engine changes.
    pub fn closed_crossings(&mut self, start: &Mark, end: DigitalTick) -> EngineClosedCrossings {
        let gates = self.plan.analysis().crossing_gates().to_vec();
        if gates.is_empty() {
            return EngineClosedCrossings::default();
        }
        let before = self.heard_crossings(&gates, end, false);
        let after = if self.queue.due_at((end, 0)).next().is_some() { self.heard_crossings(&gates, end, true) } else { before.clone() };
        let mut closed = EngineClosedCrossings::default();
        for (at, gate) in gates.iter().enumerate().filter(|(at, _)| !after[*at]) {
            closed.at_the_end.push(gate.crossing);
            if !before[at] && !gate.guard.iter().any(|net| self.store.changed_since(*net, &start.store)) {
                closed.over_the_step.push(gate.crossing);
            }
        }
        closed
    }

    /// Whether each crossing of `gates` would be heard at `(at, 0)`, asked of the functions with every one fired, on the state as it
    /// stands or with the commits due there when `applies_due` says so. One whose guard faults is heard: the instant reports it.
    fn heard_crossings(&mut self, gates: &[CrossingGate], at: DigitalTick, applies_due: bool) -> Vec<bool> {
        let here = (at, 0);
        let mark = self.mark();
        self.store.begin_microstep();
        if applies_due {
            self.apply_due(here);
        }
        for gate in gates {
            self.function_run().fire_net(gate.crossing, here);
        }
        let ambient = self.microstep_ambient(at, EngineHorizon::uniform(at), EngineMode::default());
        let faulted = self.function_run().run(here, &ambient).is_err();
        let heard = gates.iter().map(|gate| faulted || gate.heard.iter().any(|net| self.store.fired(*net))).collect();
        self.rewind(&mark);
        self.release(mark);
        heard
    }
}

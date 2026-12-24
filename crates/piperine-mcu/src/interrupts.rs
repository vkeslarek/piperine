//! The interrupts of the simulated chip: the handler of each source, which sources are enabled, and those that wait to be
//! served.
//!
//! A peripheral raises a source on its bus; the clock marks it pending here and serves it at the end of the present call,
//! or inside the wait at the instant of the cause. Handlers run on the firmware's thread, one after another in the order
//! of their causes: a handler does not interrupt a handler, and none runs inside a critical section. An enabled edge of
//! a pin watches the pin, and `EdgeInterrupts` raises it at the crossing, whether a driver holds the pin or not.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_embedded::chip::ProvidesInterrupts;
use piperine_embedded::configuration::Edge;
use piperine_embedded::description::PinId;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};

use crate::clock::FirmwareClock;
use crate::peripheral::{Attention, PadIndex, PadLevel, PadMask, Peripheral, PeripheralBus};
use crate::simulated::Simulated;
use crate::tick::Tick;

/// What serves an interrupt.
#[derive(Clone)]
pub enum InterruptHandler {
    /// A plain function, as on a chip.
    Function(fn(InterruptSource)),
    /// A closure of the firmware's thread, which only the simulator takes.
    Closure(Rc<dyn Fn(InterruptSource)>),
}

/// An interrupt that waits to be served.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingInterrupt {
    /// The source.
    source: InterruptSource,
    /// The instant of its first cause since it was last served.
    at: Tick,
}

/// The handlers and the pending interrupts of one firmware, held by its clock.
///
/// A source has one pending flag, as on a chip: a cause that comes while the flag is set runs the handler once, not twice.
/// The flag goes down when the handler starts, so a cause that comes while the handler runs is served after it.
#[derive(Default)]
pub struct InterruptDispatch {
    /// The handler of each source that has one.
    handlers: Vec<(InterruptSource, InterruptHandler)>,
    /// The enabled sources.
    enabled: Vec<InterruptSource>,
    /// The pending interrupts, in the order they were raised.
    pending: Vec<PendingInterrupt>,
    /// The source whose handler runs.
    running: Option<InterruptSource>,
    /// How many critical sections hold.
    masks: usize,
}

impl InterruptDispatch {
    /// Sets the handler of `source`, in place of the one before.
    pub fn set(&mut self, source: InterruptSource, handler: InterruptHandler) {
        match self.handlers.iter_mut().find(|(known, _)| *known == source) {
            Some((_, present)) => *present = handler,
            None => self.handlers.push((source, handler)),
        }
    }

    /// Enables or disables `source`; disabling it drops what of it is pending.
    pub fn enable(&mut self, source: InterruptSource, enabled: bool) {
        self.enabled.retain(|known| *known != source);
        if enabled {
            self.enabled.push(source);
        } else {
            self.pending.retain(|waiting| waiting.source != source);
        }
    }

    /// Whether `source` is enabled.
    pub fn is_enabled(&self, source: InterruptSource) -> bool {
        self.enabled.contains(&source)
    }

    /// Marks `source` pending at the instant `at` of its cause, if it is enabled. One already pending keeps its instant.
    pub fn pend(&mut self, source: InterruptSource, at: Tick) {
        if self.is_enabled(source) && !self.pending.iter().any(|waiting| waiting.source == source) {
            self.pending.push(PendingInterrupt { source, at });
        }
    }

    /// Takes the next interrupt to serve, the earliest cause first and those of one instant in the order they were raised,
    /// and marks its handler running; `None` when none is pending, a handler runs or a critical section holds. A source
    /// that is enabled and has no handler is a panic of the firmware naming it: the interrupt would be lost.
    pub fn begin(&mut self) -> Option<(InterruptSource, InterruptHandler)> {
        if self.running.is_some() || self.masks > 0 {
            return None;
        }
        // `min_by_key` gives the first of several equal ones.
        let (index, next) = self.pending.iter().copied().enumerate().min_by_key(|(_, waiting)| waiting.at)?;
        let Some((source, handler)) = self.handlers.iter().find(|(known, _)| *known == next.source).cloned() else {
            panic!("the interrupt {:?} is enabled and came at tick {}, and it has no handler", next.source, next.at.0);
        };
        self.pending.remove(index);
        self.running = Some(source);
        Some((source, handler))
    }

    /// The handler `begin` gave has returned.
    pub fn end(&mut self) {
        self.running = None;
    }

    /// The source whose handler runs, for the message of a watchdog.
    pub fn running(&self) -> Option<InterruptSource> {
        self.running
    }

    /// Enters a critical section; sections nest.
    pub fn mask(&mut self) {
        self.masks += 1;
    }

    /// Leaves a critical section; true when it was the outermost, after which the clock delivers. The end of a section that
    /// did not start is a panic: the handlers would never be held back again.
    pub fn unmask(&mut self) -> bool {
        let Some(masks) = self.masks.checked_sub(1) else {
            panic!("a critical section ended that did not start");
        };
        self.masks = masks;
        masks == 0
    }

    /// The pads of the enabled edges, which the clock watches.
    pub fn watched(&self) -> PadMask {
        self.enabled.iter().fold(PadMask::NONE, |pads, source| match source {
            InterruptSource::Pin(pin, _) => pads.union(PadMask::of(PadIndex::of(*pin))),
            _ => pads,
        })
    }
}

/// One enabled edge of a pin.
#[derive(Clone, Copy, Debug)]
struct ArmedEdge {
    /// The pin.
    pin: PinId,
    /// The edge asked for.
    edge: Edge,
    /// The crossings of the pad counted when it was last looked at.
    count: u32,
    /// Its level then.
    level: PadLevel,
}

impl ArmedEdge {
    /// The edge `edge` of `pin`, for the crossings after the present instant of `bus`.
    fn new(pin: PinId, edge: Edge, bus: &PeripheralBus<'_>) -> ArmedEdge {
        let pad = PadIndex::of(pin);
        ArmedEdge { pin, edge, count: bus.edges(pad), level: bus.level(pad) }
    }

    /// Whether the edge asked for is among the crossings since the last look.
    ///
    /// A pad's crossings alternate, so a changed level means an odd number of them. One that falls in the microstep in which
    /// the pad begins to be watched changes the level and is not counted: the number is then one more than the count says.
    /// The first level of a pad that had none is no crossing.
    fn take(&mut self, bus: &PeripheralBus<'_>) -> bool {
        let pad = PadIndex::of(self.pin);
        let (count, level) = (bus.edges(pad), bus.level(pad));
        let counted = count.wrapping_sub(self.count);
        let changed = self.level != level;
        let missed = self.level != PadLevel::Unknown && changed != (counted % 2 == 1);
        (self.count, self.level) = (count, level);
        match (counted, missed) {
            (0, false) => false,
            (1, false) | (0, true) => self.edge == Edge::Any || self.edge == self.last(),
            _ => true,
        }
    }

    /// The edge that took the pad to its level.
    fn last(&self) -> Edge {
        match self.level {
            PadLevel::High => Edge::Rising,
            PadLevel::Low => Edge::Falling,
            PadLevel::Unknown => panic!("pin {} crossed a threshold and has no level", self.pin.0),
        }
    }
}

/// The hardware between the pads and the interrupts of their edges: it raises each enabled one at the instant of its
/// crossing. It watches the pads of the enabled edges and no other, so with none enabled it is idle.
#[derive(Default)]
struct EdgeInterrupts {
    /// The enabled edges, in the order they were enabled.
    armed: Vec<ArmedEdge>,
}

impl EdgeInterrupts {
    /// Raises `armed` from now on.
    fn arm(&mut self, armed: ArmedEdge) {
        self.disarm(armed.pin, armed.edge);
        self.armed.push(armed);
    }

    /// Raises `edge` of `pin` no more.
    fn disarm(&mut self, pin: PinId, edge: Edge) {
        self.armed.retain(|armed| armed.pin != pin || armed.edge != edge);
    }
}

impl Peripheral for EdgeInterrupts {
    /// Raises the enabled edges among the crossings not seen yet.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        let mut pads = PadMask::NONE;
        for armed in &mut self.armed {
            if armed.take(bus) {
                bus.raise(InterruptSource::Pin(armed.pin, armed.edge));
            }
            pads = pads.union(PadMask::of(PadIndex::of(armed.pin)));
        }
        Attention::pads(pads)
    }
}

/// The table of handlers as a firmware sees it.
pub struct SimulatedInterrupts {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
    /// What raises the edges of the pins; made at the first one enabled.
    edges: Option<Rc<RefCell<EdgeInterrupts>>>,
}

impl SimulatedInterrupts {
    /// The table of the firmware whose clock is `clock`.
    pub(crate) fn over(clock: Rc<FirmwareClock>) -> SimulatedInterrupts {
        SimulatedInterrupts { clock, edges: None }
    }

    /// Sets a closure as the handler of `source`: what a chip cannot take, for a firmware of the simulator alone.
    pub fn on_closure(&mut self, source: InterruptSource, handler: impl Fn(InterruptSource) + 'static) {
        self.clock.interrupts().borrow_mut().set(source, InterruptHandler::Closure(Rc::new(handler)));
    }

    /// Enables the interrupt of `edge` of `pin` from the firmware time on. The firmware may be ahead of the circuit, so it
    /// first waits for the circuit to reach it: a crossing before this call is not an edge the firmware asked for. One
    /// already enabled stays as it is, so that a crossing not served yet is not lost.
    fn arm(&mut self, pin: PinId, edge: Edge) {
        let source = InterruptSource::Pin(pin, edge);
        if self.clock.interrupts().borrow().is_enabled(source) {
            return;
        }
        self.clock.catch_up();
        let armed = self.clock.on_bus(|bus| ArmedEdge::new(pin, edge, bus));
        self.clock.interrupts().borrow_mut().enable(source, true);
        let clock = &self.clock;
        self.edges.get_or_insert_with(|| clock.attach(EdgeInterrupts::default())).borrow_mut().arm(armed);
        self.clock.touch();
    }

    /// Disables the interrupt of `edge` of `pin`, and drops one that is pending.
    fn disarm(&mut self, pin: PinId, edge: Edge) {
        self.clock.interrupts().borrow_mut().enable(InterruptSource::Pin(pin, edge), false);
        if let Some(edges) = &self.edges {
            edges.borrow_mut().disarm(pin, edge);
            self.clock.touch();
        }
    }
}

impl FirmwareClock {
    /// Waits for the circuit to reach the firmware time, with no cost: on return the inputs are those of this instant. A
    /// handler served in the meantime may take the firmware time further, and then the circuit is waited for again.
    pub(crate) fn catch_up(&self) {
        loop {
            let instant = self.now();
            let mut met = false;
            self.block_until(Some(instant), PadMask::NONE, &mut |_| std::mem::replace(&mut met, true));
            if self.now() == instant {
                return;
            }
        }
    }
}

impl InterruptTable for SimulatedInterrupts {
    /// Sets the function as the handler of `source`.
    fn on(&mut self, source: InterruptSource, handler: fn(InterruptSource)) {
        self.clock.interrupts().borrow_mut().set(source, InterruptHandler::Function(handler));
    }

    /// Enables `source`. The edge of a pin is watched from now on, and no call of the firmware runs ahead of the circuit
    /// while it is.
    fn enable(&mut self, source: InterruptSource) {
        match source {
            InterruptSource::Pin(pin, edge) => self.arm(pin, edge),
            _ => self.clock.interrupts().borrow_mut().enable(source, true),
        }
    }

    /// Disables `source`.
    fn disable(&mut self, source: InterruptSource) {
        match source {
            InterruptSource::Pin(pin, edge) => self.disarm(pin, edge),
            _ => self.clock.interrupts().borrow_mut().enable(source, false),
        }
    }
}

impl ProvidesInterrupts for Simulated {
    type Interrupts = SimulatedInterrupts;

    /// The table of this firmware.
    fn interrupts(&mut self) -> &mut SimulatedInterrupts {
        &mut self.interrupts
    }
}

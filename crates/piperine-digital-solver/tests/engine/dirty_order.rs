//! The functions of a microstep come from a worklist of dirty steps in the order's order (DP-P4 AC 2 and 5): a walk
//! visits the steps that are dirty and no other, a mark and the "is an instant due" test cost what is dirty, and a
//! seeded design calls its functions and observes its changes exactly as the full walk of the order did.

use piperine_abi::layout::{HIGH, LOW};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_device_fixtures::digital::{And2, CallCounts, DataFlipFlop, DriveDisjunction, Inverter, Or2, Timer};
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::observe::ObservationBuffer;
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::run::{DirtyOrder, FunctionRun, InstantEnvironment};
use piperine_digital_solver::store::Store;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

use crate::engine_binding::EngineBinding;

/// The instant every microstep of the chains runs at.
const AT: (DigitalTick, u32) = (DigitalTick(5), 0);

/// `CHAINS` chains of `LENGTH` inverters, chain `c` from net `in{c}` through `c{c}_{k}`.
struct InverterChains {
    plan: DigitalPlan,
    store: Store,
    dirty: DirtyOrder,
    observation: ObservationBuffer,
}

/// How many chains `InverterChains` builds.
const CHAINS: usize = 40;
/// How many inverters each chain holds.
const LENGTH: usize = 5;

impl InverterChains {
    /// The chains, every function run once so that nothing is dirty.
    fn settled() -> InverterChains {
        let names: Vec<(String, String, String)> = (0..CHAINS)
            .flat_map(|c| (0..LENGTH).map(move |k| (format!("inv{c}_{k}"), if k == 0 { format!("in{c}") } else { format!("c{c}_{}", k - 1) }, format!("c{c}_{k}"))))
            .collect();
        let devices: Vec<Placed<'_>> = names.iter().map(|(name, a, y)| (name.as_str(), Inverter::handle(), vec![("a", a.as_str()), ("y", y.as_str())])).collect();
        let plan = PlanBinding::bind_by_name(devices, TickResolution::default()).expect("the chains bind");
        let store = Store::new(&plan.nets);
        let dirty = DirtyOrder::all(&plan);
        let mut chains = InverterChains { plan, store, dirty, observation: ObservationBuffer::new() };
        chains.run();
        chains
    }

    /// Runs the dirty functions of the microstep.
    fn run(&mut self) {
        let ambient = InstantEnvironment::at(AT.0, 1e-15);
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation).run(AT, &ambient).expect("inverters do not fail");
    }

    /// Writes `bytes` to the net called `name`.
    fn write(&mut self, name: &str, bytes: &[u8]) {
        let net = PlanBinding::net_named(&self.plan, name);
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation).write_net(net, 0, bytes, AT);
    }
}

#[test]
fn the_functions_of_a_microstep_come_from_the_dirty_order() {
    let mut chains = InverterChains::settled();
    assert!(chains.dirty.is_empty());
    let (visited, calls) = (chains.dirty.visited(), CallCounts::of("inverter").0);
    chains.write("in7", &HIGH);
    assert_eq!(chains.dirty.len(), 1, "the write dirtied the first inverter of chain 7 alone");
    chains.run();
    assert_eq!(CallCounts::of("inverter").0 - calls, LENGTH as u32, "the five inverters of chain 7 ran, no other");
    assert_eq!(chains.dirty.visited() - visited, LENGTH as u64, "the walk visited the steps it ran, not the 200 of the order");
    assert!(chains.dirty.is_empty());
    assert_eq!(chains.store.value(PlanBinding::net_named(&chains.plan, "c7_4")), LOW, "five inversions of HIGH");
}

#[test]
fn a_mark_and_a_due_test_cost_what_is_dirty() {
    let mut chains = InverterChains::settled();
    chains.write("in3", &HIGH);
    chains.write("in30", &HIGH);
    let content = chains.dirty.content();
    assert_eq!(content.len(), 2, "the saved content is the two dirty steps, not the 200 of the order");
    chains.run();
    assert!(chains.dirty.is_empty());
    chains.dirty.restore(&content);
    assert_eq!(chains.dirty.len(), 2, "a restore brings back the two");
    assert_eq!(chains.dirty.content(), content);

    // an engine whose functions all ran saves no dirty step in a mark, and is due at nothing
    let mut engine = EngineBinding::started(EngineBinding::engine(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")]), ("and", And2::handle(), vec![("a", "a"), ("b", "y"), ("y", "z")])]));
    assert_eq!(engine.next_due(), None, "no function waits and nothing is queued");
    let mark = engine.mark();
    assert_eq!(mark.dirty_steps(), 0);
    engine.release(mark);
}

/// A design drawn from a fixed seed: a clock, flip-flops, gates over earlier nets, and a relaxing latch.
struct SeededDesign {
    /// The state of the generator.
    state: u64,
}

/// How many gates the seeded design holds.
const GATES: usize = 30;
/// How many flip-flops it holds.
const FLOPS: usize = 6;

impl SeededDesign {
    /// The next number below `bound` (a 64-bit linear congruential generator).
    fn below(&mut self, bound: usize) -> usize {
        self.state = self.state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.state >> 33) as usize) % bound
    }

    /// The devices as `(name, kind, pins)`, `kind` 0 to 2 an inverter, an and and an or, 3 a flip-flop, 4 the
    /// resolver, 5 the latch's and, 6 the clock.
    fn devices(&mut self) -> Vec<(String, usize, Vec<(&'static str, String)>)> {
        let mut nets: Vec<String> = std::iter::once("clk".to_string()).chain((0..FLOPS).map(|f| format!("q{f}"))).collect();
        let mut devices = vec![("clock".to_string(), 6, vec![("out", "clk".to_string())])];
        for g in 0..GATES {
            let kind = self.below(3);
            let a = nets[self.below(nets.len())].clone();
            let pins = match kind {
                0 => vec![("a", a), ("y", format!("g{g}"))],
                _ => vec![("a", a), ("b", nets[self.below(nets.len())].clone()), ("y", format!("g{g}"))],
            };
            devices.push((format!("gate{g}"), kind, pins));
            nets.push(format!("g{g}"));
        }
        for f in 0..FLOPS {
            let d = format!("g{}", 10 + self.below(GATES - 10));
            devices.push((format!("ff{f}"), 3, vec![("clk", "clk".to_string()), ("d", d), ("q", format!("q{f}"))]));
        }
        devices.push(("res".to_string(), 4, vec![("d0", "d0".to_string()), ("d1", "g5".to_string()), ("v", "v".to_string())]));
        devices.push(("keep".to_string(), 5, vec![("a", "v".to_string()), ("b", "g7".to_string()), ("y", "d0".to_string())]));
        devices
    }

    /// The engine of the design the seed draws.
    fn engine(seed: u64) -> EngineDigital {
        let drawn = SeededDesign { state: seed }.devices();
        let placed: Vec<Placed<'_>> = drawn
            .iter()
            .map(|(name, kind, pins)| {
                let handle = match kind {
                    0 => Inverter::handle(),
                    1 => And2::handle(),
                    2 => Or2::handle(),
                    3 => DataFlipFlop::handle(),
                    4 => DriveDisjunction::handle(),
                    5 => And2::handle(),
                    _ => Timer::handle(),
                };
                (name.as_str(), handle, pins.iter().map(|(pin, net)| (*pin, net.as_str())).collect())
            })
            .collect();
        EngineDigital::new(PlanBinding::bind_by_name(placed, TickResolution::default()).expect("the seeded design binds"), DigitalLimits::default(), TimePointRule::default())
    }

    /// Every observation of the first `instants` instants of the design, one line each, and the calls each kind of
    /// device received.
    fn trace(seed: u64, instants: usize) -> (Vec<String>, Vec<(u32, u32)>) {
        CallCounts::reset();
        let mut engine = SeededDesign::engine(seed);
        engine.start().expect("starts");
        let mut lines = Vec::new();
        for _ in 0..instants {
            let Some(at) = engine.next_due() else { break };
            engine.run_instant(at, &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).expect("the instant runs");
            lines.extend(engine.drain_observations().iter().map(|observation| format!("{observation:?}")));
        }
        let calls = ["inverter", "and2", "or2", "dff", "resolver", "timer"].iter().map(|device| CallCounts::of(device)).collect();
        (lines, calls)
    }

    /// The FNV-1a fingerprint of `lines`, each closed by a newline.
    fn fingerprint(lines: &[String]) -> u64 {
        lines.iter().flat_map(|line| line.bytes().chain(std::iter::once(b'\n'))).fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3))
    }
}

#[test]
fn the_calls_of_a_seeded_design_are_those_of_the_full_walk() {
    // pinned from the flag walk over the whole order, before the dirty order replaced it
    let (lines, calls) = SeededDesign::trace(0x5eed, 40);
    assert_eq!((lines.len(), SeededDesign::fingerprint(&lines)), (PINNED_LINES, PINNED_FINGERPRINT), "{lines:#?}");
    assert_eq!(calls, PINNED_CALLS);
}

/// How many observations the flag walk made over the seeded design's first 40 instants.
const PINNED_LINES: usize = 519;
/// Their fingerprint.
const PINNED_FINGERPRINT: u64 = 0x34ec_389d_233f_2f21;
/// The `(eval, react)` calls of the inverters, ands, ors, flip-flops, the resolver and the clock.
const PINNED_CALLS: [(u32, u32); 6] = [(5, 0), (94, 0), (167, 0), (240, 120), (1, 0), (0, 40)];

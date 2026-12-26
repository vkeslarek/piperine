//! The least delay of a commit as a value of the parameter cone (ABI §7.5, Annex D): the promise follows a host write of
//! the param it is computed from, a rewind and a restored checkpoint bring back the promise of the store they restore,
//! and bind refuses a pin that nothing keeps constant during an analysis.

use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, F64};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, ReactionSpecification, Read, Write,
};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// Ticks of the default resolution (1 fs) in a nanosecond.
const NS: i64 = 1_000_000;

/// A half period as an oscillator writes it: `half = 0.5 / f`, a function of the parameter cone, and a reaction that
/// commits `out` after `scale * 0.5 / f` through a site that promises `half`.
///
/// discrete pins: f=0 (PARAM F64, 1 MHz), scale=1 (PARAM F64, 1), half=2 (private F64), out=3 (PORT BIT); go (PORT event)
struct Oscillator;

impl Oscillator {
    /// The shape, built once.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let frequency = 1e6_f64.to_le_bytes();
        let one = 1.0_f64.to_le_bytes();
        let f = builder.discrete_pin(DiscretePinSpecification::new("f", &F64, Linkage::parameter()).initial_value(&frequency));
        let scale = builder.discrete_pin(DiscretePinSpecification::new("scale", &F64, Linkage::parameter()).initial_value(&one));
        let half = builder.discrete_pin(DiscretePinSpecification::new("half", &F64, Linkage::private()));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(0)));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(1)));
        let mut period = FunctionSpecification::new("half");
        period.read::<f64>(Read::discrete_pin_value(f));
        period.write::<f64>(Write::discrete_pin_value(half));
        builder.function(period);
        let mut toggle = ReactionSpecification::new("toggle");
        toggle.triggered_by(go);
        toggle.read::<f64>(Read::discrete_pin_value(f));
        toggle.read::<f64>(Read::discrete_pin_value(scale));
        toggle.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1).minimum_delay(half));
        builder.reaction(toggle);
        builder.freeze().expect("the oscillator freezes")
    }

    /// An instance.
    fn handle() -> DeviceHandle {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        DeviceHandle::create(ShapeParts::module_of::<Oscillator>(&MODULE, "oscillator"), &[]).expect("the oscillator creates")
    }

    /// A started engine over one instance whose `out` the analog side reads, under the rule that lands on reach.
    fn engine() -> EngineDigital {
        let plan = PlanBinding::bind_by_name_with(Self::placed(), TickResolution::default(), |nets| {
            nets.iter_mut().filter(|net| net.name == "o.out").for_each(|net| net.analog_reads = true);
        })
        .expect("binds");
        let mut engine = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::Declared);
        engine.start().expect("starts");
        Self::instant(&mut engine, DigitalTick(0)).expect("the first instant runs");
        engine
    }

    /// One instance `o` with its own nets.
    fn placed() -> Vec<Placed<'static>> {
        vec![("o", Self::handle(), vec![])]
    }

    /// Runs the instant `at`.
    fn instant(engine: &mut EngineDigital, at: DigitalTick) -> Result<(), DigitalError> {
        engine.run_instant(at, &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).map(|_| ())
    }

    /// The host sets the param of net `name` to `value` at `at`.
    fn set(engine: &mut EngineDigital, name: &str, value: f64, at: DigitalTick) {
        let net = PlanBinding::net_named(engine.plan(), name);
        engine.host_commit(net, 0, &value.to_le_bytes(), at).expect("a param is written");
    }

    /// Fires `go` at `at` and runs the instant.
    fn go(engine: &mut EngineDigital, at: DigitalTick) -> Result<(), DigitalError> {
        let go = PlanBinding::net_named(engine.plan(), "o.go");
        engine.fire(go, at)?;
        Self::instant(engine, at)
    }

    /// Whether the site's promise holds now, and whether the reaction is one that touches the analog side.
    fn flags(engine: &EngineDigital) -> (bool, bool) {
        let analysis = engine.plan().analysis();
        (analysis.later(0, 0, 0), analysis.probes(0, 0))
    }

    /// What the refusal of a broken promise says.
    fn refusal(outcome: Result<(), DigitalError>) -> String {
        match outcome {
            Err(DigitalError::Fault { message, .. }) => message,
            other => panic!("expected the fault of a broken promise, got {other:?}"),
        }
    }
}

impl DeviceImplementation for Oscillator {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Oscillator::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Oscillator, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let f = frame.read::<f64>(ReadPosition::at(0))?;
        frame.write(WritePosition::at(0), &(0.5 / f))?;
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let f = frame.read::<f64>(ReadPosition::at(0))?;
        let scale = frame.read::<f64>(ReadPosition::at(1))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&[1], scale * (0.5 / f))?;
        Ok(ReactionOutcome::Continue)
    }
}

#[test]
fn the_promise_follows_a_host_write_of_its_param() {
    let mut engine = Oscillator::engine();
    assert_eq!(Oscillator::flags(&engine), (true, false), "500 ns is a promise, so the commit lands in no instant of its own");
    // 0.5 / 1e16 is 50 as: under one tick of 1 fs
    Oscillator::set(&mut engine, "o.f", 1e16, DigitalTick(10 * NS));
    Oscillator::instant(&mut engine, DigitalTick(10 * NS)).unwrap();
    assert_eq!(Oscillator::flags(&engine), (false, true), "under a tick there is no promise");
    Oscillator::set(&mut engine, "o.f", 2e6, DigitalTick(20 * NS));
    Oscillator::instant(&mut engine, DigitalTick(20 * NS)).unwrap();
    assert_eq!(Oscillator::flags(&engine), (true, false));
    Oscillator::go(&mut engine, DigitalTick(30 * NS)).expect("250 ns keeps the promise of 250 ns");
    Oscillator::set(&mut engine, "o.scale", 0.5, DigitalTick(40 * NS));
    let refused = Oscillator::refusal(Oscillator::go(&mut engine, DigitalTick(40 * NS)));
    assert!(refused.contains("LATER") && refused.contains("0.00000025 s"), "{refused}");
}

#[test]
fn a_write_and_a_reaction_of_one_instant_read_the_new_promise() {
    let mut engine = Oscillator::engine();
    // the cone runs before the reactions: the commit of 2000 ns is judged by the promise of 2000 ns, and that of 250 ns by 250 ns
    Oscillator::set(&mut engine, "o.f", 2.5e5, DigitalTick(10 * NS));
    Oscillator::go(&mut engine, DigitalTick(10 * NS)).expect("the new frequency and its promise");
    Oscillator::set(&mut engine, "o.f", 2e6, DigitalTick(20 * NS));
    Oscillator::go(&mut engine, DigitalTick(20 * NS)).expect("the shorter delay and its promise");
}

#[test]
fn a_pending_commit_keeps_its_due_time() {
    let mut engine = Oscillator::engine();
    Oscillator::go(&mut engine, DigitalTick(10 * NS)).unwrap();
    assert_eq!(engine.next_due(), Some(DigitalTick(510 * NS)));
    Oscillator::set(&mut engine, "o.f", 2e6, DigitalTick(20 * NS));
    Oscillator::instant(&mut engine, DigitalTick(20 * NS)).unwrap();
    assert_eq!(engine.next_due(), Some(DigitalTick(510 * NS)), "only commits made after the write have the new promise");
}

#[test]
fn a_delay_of_zero_promises_nothing() {
    let mut engine = Oscillator::engine();
    Oscillator::set(&mut engine, "o.f", f64::INFINITY, DigitalTick(10 * NS));
    Oscillator::instant(&mut engine, DigitalTick(10 * NS)).unwrap();
    assert_eq!(Oscillator::flags(&engine), (false, true));
    Oscillator::go(&mut engine, DigitalTick(20 * NS)).expect("a delay of 0 is the next microstep, and breaks no promise");
}

#[test]
fn a_rewind_brings_back_the_promise_of_the_store_it_restores() {
    let mut engine = Oscillator::engine();
    let mark = engine.mark();
    Oscillator::set(&mut engine, "o.f", 1e16, DigitalTick(10 * NS));
    Oscillator::instant(&mut engine, DigitalTick(10 * NS)).unwrap();
    assert_eq!(Oscillator::flags(&engine), (false, true));
    engine.rewind(&mark);
    assert_eq!(Oscillator::flags(&engine), (true, false), "the flags are those of the restored store");
    // the rejected write is written again, and rejected again
    Oscillator::set(&mut engine, "o.f", 2e6, DigitalTick(10 * NS));
    Oscillator::instant(&mut engine, DigitalTick(10 * NS)).unwrap();
    engine.rewind(&mark);
    engine.release(mark);
    Oscillator::set(&mut engine, "o.scale", 0.5, DigitalTick(10 * NS));
    let refused = Oscillator::refusal(Oscillator::go(&mut engine, DigitalTick(10 * NS)));
    assert!(refused.contains("0.0000005 s"), "the promise of 1 MHz again: {refused}");
}

#[test]
fn a_restored_checkpoint_brings_back_its_promise() {
    let mut engine = Oscillator::engine();
    let checkpoint = engine.checkpoint();
    Oscillator::set(&mut engine, "o.f", 1e16, DigitalTick(10 * NS));
    Oscillator::instant(&mut engine, DigitalTick(10 * NS)).unwrap();
    assert_eq!(Oscillator::flags(&engine), (false, true));
    let changed = engine.checkpoint();
    engine.restore(&checkpoint);
    assert_eq!(Oscillator::flags(&engine), (true, false));
    Oscillator::go(&mut engine, DigitalTick(10 * NS)).expect("500 ns keeps the promise of 1 MHz");
    engine.restore(&changed);
    assert_eq!(Oscillator::flags(&engine), (false, true), "forward to a checkpoint of another promise");
}

#[test]
fn a_run_started_again_forgets_the_promise_of_the_last_one() {
    let mut engine = Oscillator::engine();
    Oscillator::set(&mut engine, "o.f", 2e6, DigitalTick(10 * NS));
    Oscillator::instant(&mut engine, DigitalTick(10 * NS)).unwrap();
    engine.start().unwrap();
    assert_eq!(Oscillator::flags(&engine), (false, true), "nothing is computed before the first instant");
    Oscillator::instant(&mut engine, DigitalTick(0)).unwrap();
    assert_eq!(Oscillator::flags(&engine), (true, false));
    Oscillator::set(&mut engine, "o.scale", 0.5, DigitalTick(10 * NS));
    let refused = Oscillator::refusal(Oscillator::go(&mut engine, DigitalTick(10 * NS)));
    assert!(refused.contains("0.0000005 s"), "{refused}");
}

/// What the least delay of a `Bounded` device's commit is read from.
#[derive(Clone, Copy)]
enum BoundKind {
    /// A `PORT` pin, which the host writes.
    Port,
    /// A private pin a reaction commits to.
    Committed,
    /// A private pin nothing writes, holding 1 ns.
    Constant,
}

/// One reaction on `go` whose commit to `out` reads its least delay from the pin `BoundKind` says.
///
/// discrete pins: least=0 (F64), out=1 (PORT BIT); go (PORT event)
struct Bounded;

impl Bounded {
    /// The shape that reads its promise as `kind` says.
    fn shape(kind: BoundKind) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let nanosecond = 1e-9_f64.to_le_bytes();
        let linkage = match kind {
            BoundKind::Port => Linkage::port(2),
            BoundKind::Committed | BoundKind::Constant => Linkage::private(),
        };
        let least = builder.discrete_pin(DiscretePinSpecification::new("least", &F64, linkage).initial_value(&nanosecond));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(0)));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(1)));
        let mut set = ReactionSpecification::new("set");
        set.triggered_by(go);
        set.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1).minimum_delay(least));
        if let BoundKind::Committed = kind {
            set.commit_site(CommitSiteSpecification::discrete_pin(least, 0, 8));
        }
        builder.reaction(set);
        builder.freeze().expect("the bounded device freezes")
    }

    /// Binds one instance of the shape of `kind`.
    fn bind(kind: BoundKind) -> Result<(), DigitalError> {
        let (module, name): (&'static RawDeviceType, _) = match kind {
            BoundKind::Port => (ShapeParts::module_of::<PortBounded>(&PORT, "port_bounded"), "port"),
            BoundKind::Committed => (ShapeParts::module_of::<CommittedBounded>(&COMMITTED, "committed_bounded"), "committed"),
            BoundKind::Constant => (ShapeParts::module_of::<ConstantBounded>(&CONSTANT, "constant_bounded"), "constant"),
        };
        let handle = DeviceHandle::create(module, &[]).expect("the device creates");
        PlanBinding::bind_by_name(vec![(name, handle, vec![])], TickResolution::default()).map(|_| ())
    }
}

static PORT: OnceLock<RawDeviceType> = OnceLock::new();
static COMMITTED: OnceLock<RawDeviceType> = OnceLock::new();
static CONSTANT: OnceLock<RawDeviceType> = OnceLock::new();

/// The device of `BoundKind::Port`.
struct PortBounded;
/// The device of `BoundKind::Committed`.
struct CommittedBounded;
/// The device of `BoundKind::Constant`.
struct ConstantBounded;

impl DeviceImplementation for PortBounded {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, || Bounded::shape(BoundKind::Port))
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((PortBounded, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, _: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

impl DeviceImplementation for CommittedBounded {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, || Bounded::shape(BoundKind::Committed))
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((CommittedBounded, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, _: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

impl DeviceImplementation for ConstantBounded {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, || Bounded::shape(BoundKind::Constant))
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ConstantBounded, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, _: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

#[test]
fn bind_refuses_a_least_delay_read_from_a_net_that_may_change() {
    for (kind, net) in [(BoundKind::Port, "port.least"), (BoundKind::Committed, "committed.least")] {
        match Bounded::bind(kind) {
            Err(DigitalError::Bind { rule: "delay", what }) => assert!(what.join(" ").contains(net), "{what:?}"),
            other => panic!("expected the refusal of {net}, got {other:?}"),
        }
    }
    Bounded::bind(BoundKind::Constant).expect("a pin nothing writes holds its value for the whole run");
}

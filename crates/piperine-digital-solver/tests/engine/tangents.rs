//! The tangents the engine carries beside its values: a reaction differenced along what it reads, its commits in the queue, the records, and what a checkpoint gives back.

use std::cell::RefCell;
use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BYTE, F64};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{List, RawDeviceType, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition};
use piperine_abi::shape::specification::{CommitSiteSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification, Linkage, Read, ReactionSpecification};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::tangent::rounding::{RoundedCall, RoundedSite};
use piperine_digital_solver::tangent::{CarrierTangents, ParamSeeds, SampleTangents, RealTangent, TangentCause, TangentSeed};
use piperine_digital_solver::tick::DigitalTick;

use super::engine_binding::EngineBinding;

thread_local! {
    /// How many reactions of the devices here this thread called.
    static CALLS: RefCell<u32> = const { RefCell::new(0) };
}

/// The field of an `f32`.
static SINGLE_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("v"), leaf: leaf::F32, offset: 0, count: 1 }];
/// The layout of an `f32`.
static SINGLE: ShapeLayout = ShapeLayout { size: 4, align: 4, fields: List::from_slice(&SINGLE_FIELDS) };

/// What `p` starts at.
static TWO: [u8; 8] = 2.0f64.to_le_bytes();
/// What `x` starts at.
static THREE: [u8; 8] = 3.0f64.to_le_bytes();
/// What `integral` starts at.
static ONE: [u8; 8] = 1.0f64.to_le_bytes();
/// What `d` starts at, seconds.
static NANOSECOND: [u8; 8] = 1e-9f64.to_le_bytes();

/// Reactions of the param `p` (2), of `x` (3) and of `d` (1 ns), each on an event and a target of its own:
/// `scale`: `scaled <- x * p after d * p`; `count`: `single <- p`, and `level <- 1` only when `p >= 2`;
/// `round`: `whole <- trunc(p + 0.5)`, `beside <- p`; `integrate`: `integral <- integral.prev() + p * x`;
/// `race`: `early <- p after d * p`, `late <- x after 2 ns`; `note`: records `3 * p`, then `x`;
/// `shape`: `jump <- 1` above `p = 2` and 0 up to it, `corner <- |p - 2|`, `curve <- exp(10 * (p - 2))`;
/// `round_off`: `thin <- p as f32`, `thick <- p + x`.
struct Motions;
static MOTIONS: OnceLock<RawDeviceType> = OnceLock::new();

impl Motions {
    /// A real port called `name` at port `position`, which starts at `start`.
    fn real(builder: &mut ShapeBuilder, name: &'static str, position: u32, start: &'static [u8; 8]) -> DiscretePinIndex {
        builder.discrete_pin(DiscretePinSpecification::new(name, &F64, Linkage::port(position)).initial_value(start))
    }

    /// Adds the reaction called `name` on an event of the same name at port `position`, which reads `reads`, each a real, and commits
    /// to `targets`, each a pin and its bytes.
    fn reaction(builder: &mut ShapeBuilder, name: &'static str, position: u32, reads: &[Read], targets: &[(DiscretePinIndex, u32)]) {
        let event = builder.event_pin(EventPinSpecification::new(name, Linkage::port(position)));
        let mut reaction = ReactionSpecification::new(name);
        reaction.triggered_by(event);
        for read in reads {
            reaction.read::<f64>(*read);
        }
        for (pin, length) in targets {
            reaction.commit_site(CommitSiteSpecification::discrete_pin(*pin, 0, *length));
        }
        builder.reaction(reaction);
    }

    /// The shape every `Motions` shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = Motions::real(&mut builder, "p", 0, &TWO);
        let x = Motions::real(&mut builder, "x", 1, &THREE);
        let d = Motions::real(&mut builder, "d", 2, &NANOSECOND);
        let integral = Motions::real(&mut builder, "integral", 3, &ONE);
        let real = |builder: &mut ShapeBuilder, name, position| builder.discrete_pin(DiscretePinSpecification::new(name, &F64, Linkage::port(position)));
        let byte = |builder: &mut ShapeBuilder, name, position| builder.discrete_pin(DiscretePinSpecification::new(name, &BYTE, Linkage::port(position)));
        let (scaled, single, beside) = (real(&mut builder, "scaled", 4), real(&mut builder, "single", 5), real(&mut builder, "beside", 6));
        let (early, late) = (real(&mut builder, "early", 7), real(&mut builder, "late", 8));
        let (level, whole) = (byte(&mut builder, "level", 9), byte(&mut builder, "whole", 10));
        let log = builder.discrete_pin(DiscretePinSpecification::new("log", &F64, Linkage::port(11)).flag(DiscretePinFlag::RecordStream));
        let reads = [Read::discrete_pin_value(p), Read::discrete_pin_value(x), Read::discrete_pin_value(d)];
        Motions::reaction(&mut builder, "scale", 12, &reads, &[(scaled, 8)]);
        Motions::reaction(&mut builder, "count", 13, &reads, &[(single, 8), (level, 1)]);
        Motions::reaction(&mut builder, "round", 14, &reads, &[(whole, 1), (beside, 8)]);
        let last = [reads[0], reads[1], Read::discrete_pin_previous(integral)];
        Motions::reaction(&mut builder, "integrate", 15, &last, &[(integral, 8)]);
        Motions::reaction(&mut builder, "race", 16, &reads, &[(early, 8), (late, 8)]);
        Motions::reaction(&mut builder, "note", 17, &reads, &[(log, 8)]);
        let (jump, corner, curve) = (real(&mut builder, "jump", 18), real(&mut builder, "corner", 19), real(&mut builder, "curve", 20));
        Motions::reaction(&mut builder, "shape", 21, &reads, &[(jump, 8), (corner, 8), (curve, 8)]);
        let thin = builder.discrete_pin(DiscretePinSpecification::new("thin", &SINGLE, Linkage::port(22)));
        let thick = real(&mut builder, "thick", 23);
        Motions::reaction(&mut builder, "round_off", 24, &reads, &[(thin, 4), (thick, 8)]);
        builder.freeze().expect("the motions shape freezes")
    }

    /// An instance of the device.
    fn handle() -> DeviceHandle {
        DeviceHandle::create(ShapeParts::module_of::<Motions>(&MOTIONS, "motions"), &[]).expect("the motions device creates")
    }
}

impl DeviceImplementation for Motions {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Motions::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Motions, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CALLS.with_borrow_mut(|calls| *calls += 1);
        let (p, x, third) = (frame.read::<f64>(ReadPosition::at(0))?, frame.read::<f64>(ReadPosition::at(1))?, frame.read::<f64>(ReadPosition::at(2))?);
        let site = |at| frame.commit_site(CommitSiteIndex::at(at));
        match reaction.position() {
            0 => site(0).commit(&(x * p), third * p)?,
            1 => {
                site(0).commit(&p, 0.0)?;
                if p >= 2.0 {
                    site(1).commit(&1u8, 0.0)?;
                }
            }
            2 => {
                site(0).commit(&((p + 0.5) as u8), 0.0)?;
                site(1).commit(&p, 0.0)?;
            }
            3 => site(0).commit(&(third + p * x), 0.0)?,
            4 => {
                site(0).commit(&p, third * p)?;
                site(1).commit(&x, 2e-9)?;
            }
            5 => {
                site(0).commit(&(3.0 * p), 0.0)?;
                site(0).commit(&x, 0.0)?;
            }
            6 => {
                site(0).commit(&if p > 2.0 { 1.0f64 } else { 0.0 }, 0.0)?;
                site(1).commit(&(p - 2.0).abs(), 0.0)?;
                site(2).commit(&(10.0 * (p - 2.0)).exp(), 0.0)?;
            }
            _ => {
                site(0).commit(&(p as f32), 0.0)?;
                site(1).commit(&(p + x), 0.0)?;
            }
        }
        Ok(ReactionOutcome::Continue)
    }
}

/// An `IRREVERSIBLE` reaction `send`: on `go`, `out <- 2 * p`.
struct Sender;
static SENDER: OnceLock<RawDeviceType> = OnceLock::new();

impl Sender {
    /// The shape every `Sender` shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = Motions::real(&mut builder, "p", 0, &TWO);
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &F64, Linkage::port(1)));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(2)));
        let mut send = ReactionSpecification::new("send");
        send.irreversible();
        send.triggered_by(go);
        send.read::<f64>(Read::discrete_pin_value(p));
        send.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 8));
        builder.reaction(send);
        builder.freeze().expect("the sender shape freezes")
    }

    /// An instance of the device.
    fn handle() -> DeviceHandle {
        DeviceHandle::create(ShapeParts::module_of::<Sender>(&SENDER, "sender"), &[]).expect("the sender device creates")
    }
}

impl DeviceImplementation for Sender {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Sender::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Sender, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let p = frame.read::<f64>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&(2.0 * p), 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// An engine over one device `m`, and what a test asks of its tangents with respect to `m.p`.
pub(crate) struct TangentRun {
    /// The engine.
    pub(crate) engine: EngineDigital,
}

impl TangentRun {
    /// The tick of a delay of 2 ns made at time 0, at the 1 fs of the engine.
    const TWO_NANOSECONDS: DigitalTick = DigitalTick(2_000_000);

    /// The request for the param `m.p` of `engine`.
    fn request(engine: &EngineDigital) -> CarrierTangents {
        let seed = TangentSeed { net: EngineBinding::net(engine, "m.p"), leaf: 0, value: 1.0 };
        CarrierTangents::new(&[ParamSeeds { nets: vec![seed] }])
    }

    /// The engine over `device`, started and past its first instant, which carries the tangents of its net `m.p`.
    pub(crate) fn of(device: DeviceHandle) -> TangentRun {
        TangentRun::asking(device, |request| request)
    }

    /// See [`of`](Self::of), with the request as `told` leaves it.
    pub(crate) fn asking(device: DeviceHandle, told: impl FnOnce(CarrierTangents) -> CarrierTangents) -> TangentRun {
        let mut engine = EngineBinding::engine(vec![("m", device, vec![])]);
        let request = told(TangentRun::request(&engine));
        engine.carry_tangents(request).expect("the design carries tangents");
        engine.start().expect("the engine starts");
        let mut run = TangentRun { engine };
        run.instant(DigitalTick(0), 0.0).expect("the first instant runs");
        run
    }

    /// The engine over `Motions` with no gradient, started and past its first instant.
    fn without() -> TangentRun {
        TangentRun { engine: EngineBinding::started(EngineBinding::engine(vec![("m", Motions::handle(), vec![])])) }
    }

    /// Runs the instant `at`, which moves by `time`.
    pub(crate) fn instant(&mut self, at: DigitalTick, time: f64) -> Result<(), DigitalError> {
        if let Some(tangents) = self.engine.tangents_mut() {
            tangents.give_samples(SampleTangents { scales: vec![2.0], time: vec![RealTangent::Known(time)], samples: vec![Vec::new()], tolerances: Vec::new() });
        }
        self.engine.run_instant(at, &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).map(|_| ())
    }

    /// Fires the event `m.<event>` at tick `at` and runs that instant, which does not move.
    pub(crate) fn fire(&mut self, event: &str, at: i64) {
        let net = EngineBinding::net(&self.engine, &format!("m.{event}"));
        self.engine.fire(net, DigitalTick(at)).expect("an event fires");
        self.instant(DigitalTick(at), 0.0).expect("the instant runs");
    }

    /// Commits `value` to the real net `m.<net>` at tick `at`, as the host.
    pub(crate) fn set(&mut self, net: &str, value: f64, at: i64) {
        let net = EngineBinding::net(&self.engine, &format!("m.{net}"));
        self.engine.host_commit(net, 0, &value.to_le_bytes(), DigitalTick(at)).expect("the host commits");
    }

    /// The derivative of the real `m.<net>` holds.
    pub(crate) fn tangent(&self, net: &str) -> RealTangent {
        let net = EngineBinding::net(&self.engine, &format!("m.{net}"));
        self.engine.tangents().expect("a run with gradients").carrier(0, net, 0)
    }

    /// The real `m.<net>` holds.
    pub(crate) fn value(&self, net: &str) -> f64 {
        let net = EngineBinding::net(&self.engine, &format!("m.{net}"));
        f64::from_le_bytes(self.engine.read(net).try_into().expect("a real is 8 bytes"))
    }

    /// Asserts that `tangent` is `expected` to 1e-8 of it.
    pub(crate) fn assert_near(tangent: RealTangent, expected: f64) {
        match tangent {
            RealTangent::Known(known) => assert!((known - expected).abs() <= 1e-8 * expected.abs(), "{known} is not {expected}"),
            RealTangent::Missing(cause) => panic!("missing for {cause:?}, expected {expected}"),
        }
    }
}

#[test]
fn a_delayed_commit_moves_in_value_and_in_time() {
    // scaled = x * p and due = now + d * p: d(scaled)/dp = x = 3 and d(due)/dp = d = 1e-9
    let mut run = TangentRun::of(Motions::handle());
    run.fire("scale", 10);
    assert_eq!(run.tangent("scaled"), RealTangent::Known(0.0), "nothing landed yet");
    let due = run.engine.tangents().and_then(|tangents| tangents.due(0)).expect("a commit is pending");
    TangentRun::assert_near(due, 1e-9);
    let at = DigitalTick(10 + TangentRun::TWO_NANOSECONDS.0);
    assert_eq!(run.engine.next_due(), Some(at));
    let RealTangent::Known(motion) = due else { panic!("the due time has a derivative") };
    run.instant(at, motion).expect("the instant runs");
    assert_eq!(run.value("scaled"), 6.0);
    TangentRun::assert_near(run.tangent("scaled"), 3.0);
}

#[test]
fn a_commit_count_that_changes_has_no_derivative_and_names_its_reaction() {
    // at p = 2 exactly the second commit is there on one side of p alone
    let mut run = TangentRun::of(Motions::handle());
    run.fire("count", 10);
    let cause = TangentCause::CommitsChange { instance: 0, reaction: 1 };
    assert_eq!(run.tangent("single"), RealTangent::Missing(cause));
    assert_eq!(run.tangent("level"), RealTangent::Missing(cause), "a net in doubt is missing whatever it holds");
}

#[test]
fn a_commit_that_may_have_been_made_leaves_its_net_in_doubt() {
    // p starts less than either step below 2: this run commits no level, and one with a larger p does
    let mut engine = EngineBinding::engine(vec![("m", Motions::handle(), vec![])]);
    let request = TangentRun::request(&engine);
    engine.carry_tangents(request).expect("the design carries tangents");
    engine.start().expect("the engine starts");
    let mut run = TangentRun { engine };
    run.set("p", 2.0 - 1e-12, 0); // over the initial commit, so it is the first value of p
    run.instant(DigitalTick(0), 0.0).expect("the instant runs");
    TangentRun::assert_near(run.tangent("p"), 1.0);
    run.fire("count", 10);
    assert_eq!(run.engine.read(EngineBinding::net(&run.engine, "m.level")), [0], "no commit reached it");
    assert_eq!(run.tangent("level"), RealTangent::Missing(TangentCause::CommitsChange { instance: 0, reaction: 1 }));
}

#[test]
fn a_commit_that_is_not_real_sets_none() {
    // whole = trunc(p + 0.5) is 2 on both sides of p = 2
    let mut run = TangentRun::of(Motions::handle());
    run.fire("round", 10);
    assert_eq!(run.tangent("whole"), RealTangent::Known(0.0));
    TangentRun::assert_near(run.tangent("beside"), 1.0);
}

#[test]
fn the_previous_value_of_a_carrier_carries_the_tangent_it_had() {
    // integral = integral.prev() + p * x. The first time prev() is the 1 it started at: 1 + 2 * 3 = 7, derivative x = 3
    let mut run = TangentRun::of(Motions::handle());
    run.fire("integrate", 10);
    assert_eq!(run.value("integral"), 7.0);
    TangentRun::assert_near(run.tangent("integral"), 3.0);
    // prev() is the value before the last change, 1 still: 1 + 2 * 5 = 11, derivative x = 5
    run.set("x", 5.0, 20);
    run.fire("integrate", 20);
    assert_eq!(run.value("integral"), 11.0);
    TangentRun::assert_near(run.tangent("integral"), 5.0);
    // now it is 7, which moves by 3: 7 + 2 * 5 = 17, derivative 3 + 5 = 8
    run.fire("integrate", 30);
    assert_eq!(run.value("integral"), 17.0);
    TangentRun::assert_near(run.tangent("integral"), 8.0);
}

#[test]
fn commits_due_together_that_move_apart_have_no_order() {
    // early is due after d * p, which moves by 1e-9 with p; late 2 ns on, which does not
    let mut run = TangentRun::of(Motions::handle());
    run.fire("race", 10);
    let due = run.engine.tangents().and_then(|tangents| tangents.due(0));
    assert_eq!(due, Some(RealTangent::Missing(TangentCause::OrderChanges { instance: 0, reaction: 4 })));
}

#[test]
fn each_record_has_a_derivative_of_its_own() {
    // the two records of one statement: 3 * p, derivative 3, and x, derivative 0
    let mut run = TangentRun::of(Motions::handle());
    run.fire("note", 10);
    let records: Vec<_> = run.engine.tangents_mut().expect("a run with gradients").records().collect();
    assert_eq!(records.len(), 2, "one for each real of each record, 0 included");
    assert_eq!((records[0].record.reaction, records[0].record.earlier, records[1].record.earlier), (5, 0, 1));
    TangentRun::assert_near(records[0].value, 3.0);
    assert_eq!(records[1].value, RealTangent::Known(0.0));
}

#[test]
fn an_irreversible_reaction_is_refused_by_name() {
    // it runs and commits as ever; what it wrote from a param that moves has no derivative, for a cause that names its instance
    let mut run = TangentRun::of(Sender::handle());
    run.fire("go", 10);
    assert_eq!(run.value("out"), 4.0);
    let RealTangent::Missing(cause) = run.tangent("out") else { panic!("the reaction cannot be called again") };
    assert_eq!(cause, TangentCause::CalledOnce { instance: 0, reaction: 0 });
    let words = cause.no_derivative(run.engine.plan()).expect("the cause is of the design");
    assert!(words.contains("`m` is IRREVERSIBLE"), "{words}");
}

#[test]
fn a_jump_and_a_corner_have_no_derivative_and_a_steep_curve_has() {
    // at p = 2: the jump and the corner are there; d exp(10 (p - 2)) / dp = 10
    let mut run = TangentRun::of(Motions::handle());
    run.fire("shape", 10);
    let cause = TangentCause::NoSlope { instance: 0, call: RoundedCall::Reaction(6) };
    assert_eq!(run.tangent("jump"), RealTangent::Missing(cause));
    assert_eq!(run.tangent("corner"), RealTangent::Missing(cause));
    TangentRun::assert_near(run.tangent("curve"), 10.0);
}

#[test]
fn a_rounded_read_loses_its_own_write_when_it_moves() {
    // `thin` rounds p, which moves; `thick` is told to round x, which does not, and moves by 1 with p
    let site = |read, write, reason| RoundedSite { instance: 0, call: RoundedCall::Reaction(7), read, write, delay: false, cause: TangentCause::Given(reason) };
    let mut run = TangentRun::asking(Motions::handle(), |request| request.with_rounded(vec![site(0, 0, 4), site(1, 1, 5)], vec![0]));
    run.fire("round_off", 10);
    assert_eq!(run.tangent("thin"), RealTangent::Missing(TangentCause::Given(4)));
    TangentRun::assert_near(run.tangent("thick"), 1.0);
}

#[test]
fn an_f32_written_by_code_nobody_described_has_no_derivative() {
    let mut run = TangentRun::of(Motions::handle());
    run.fire("round_off", 10);
    let thin = EngineBinding::net(&run.engine, "m.thin");
    assert_eq!(run.tangent("thin"), RealTangent::Missing(TangentCause::Narrow { net: thin.0 }));
    TangentRun::assert_near(run.tangent("thick"), 1.0);
}

#[test]
fn a_retake_gives_the_same_tangents() {
    let mut run = TangentRun::of(Motions::handle());
    let before = run.engine.checkpoint();
    run.fire("integrate", 10);
    let first = run.engine.tangents().cloned();
    run.engine.restore(&before);
    assert_eq!(run.tangent("integral"), RealTangent::Known(0.0), "the tangents went back with the values");
    run.fire("integrate", 10);
    assert_eq!(run.engine.tangents().cloned(), first);
    let mark = run.engine.mark();
    run.fire("scale", 20);
    run.engine.rewind(&mark);
    run.engine.release(mark);
    assert_eq!(run.engine.tangents().cloned(), first);
}

#[test]
fn the_calls_of_a_difference_leave_no_trace_and_a_run_without_gradients_makes_none() {
    let (mut with, mut without) = (TangentRun::of(Motions::handle()), TangentRun::without());
    CALLS.set(0);
    without.fire("scale", 10);
    assert_eq!(CALLS.replace(0), 1, "one reaction, called once");
    with.fire("scale", 10);
    assert_eq!(CALLS.replace(0), 7, "called again with p ahead and behind, at the first two steps and at the shortest");
    for (event, at) in [("count", 20), ("note", 30)] {
        with.fire(event, at);
        without.fire(event, at);
    }
    assert_eq!(with.engine.observations(), without.engine.observations());
    assert_eq!(with.engine.next_due(), without.engine.next_due());
    assert_eq!(with.value("single").to_bits(), without.value("single").to_bits());
}

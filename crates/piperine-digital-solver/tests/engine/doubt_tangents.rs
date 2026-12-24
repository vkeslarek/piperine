//! How long a net stays without a derivative once a commit to it may have been made: a commit that may land before that one does not
//! end it, and what reads the net, or what it held before, has no derivative while it lasts. In each test the net or its reader holds a value
//! that does not move, so that a doubt that is lost shows as a derivative of 0.

use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::F64;
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_digital_solver::tangent::doubt::ImmediateStatement;
use piperine_digital_solver::tangent::rounding::RoundedCall;
use piperine_digital_solver::tangent::{RealTangent, TangentCause};
use piperine_digital_solver::tick::DigitalTick;

use super::engine_binding::EngineBinding;
use super::tangents::TangentRun;

/// What `p` starts at.
static TWO: [u8; 8] = 2.0f64.to_le_bytes();
/// What `x` starts at.
static THREE: [u8; 8] = 3.0f64.to_le_bytes();

/// Commits of `x` (3), which does not move with the param `p` (2), and what reads their target.
///
/// Definitions: 0 `above`, 1 when `target > 10` and else 0; 1 `before = target.prev()`; 2 the event `sure`, when `x` changed; 3 the event
/// `maybe`, when `x` changed and `p > 2`, which at `p = 2` does not fire and does for any larger one.
/// Reactions: 0 on `late`, `target <- x` after 1 ns; 1 on `now`, `target <- x` and `both <- x`; 2 on `sure` or `maybe`, `either <- 2` when
/// `maybe` fired and else 1; 3 on `maybe`, `both <- 5`; 4 on `sure`, `both <- 7`; 5 on `delay`, `bent <- 9` after `1 + |p - 2|` ns and
/// `split <- 9` after 1 ns, or 2 ns when `p > 2`.
struct Chances;
static CHANCES: OnceLock<RawDeviceType> = OnceLock::new();

impl Chances {
    /// The ticks of a delay of 1 ns, at the 1 fs of the engine.
    const NANOSECOND: i64 = 1_000_000;

    /// A real port called `name` at port `position`.
    fn real(builder: &mut ShapeBuilder, name: &'static str, position: u32) -> DiscretePinIndex {
        builder.discrete_pin(DiscretePinSpecification::new(name, &F64, Linkage::port(position)))
    }

    /// Adds the reaction called `name` on the events `on`, which reads `reads` and commits to `targets`.
    fn reaction(builder: &mut ShapeBuilder, name: &'static str, on: &[EventPinIndex], read: Read, targets: &[DiscretePinIndex]) {
        let mut reaction = ReactionSpecification::new(name);
        for event in on {
            reaction.triggered_by(*event);
        }
        match on.len() {
            1 => reaction.read::<f64>(read),
            _ => reaction.read::<u8>(read),
        };
        for target in targets {
            reaction.commit_site(CommitSiteSpecification::discrete_pin(*target, 0, 8));
        }
        builder.reaction(reaction);
    }

    /// Adds the definitions of `above` and `before` from `target`.
    fn readers(builder: &mut ShapeBuilder, target: DiscretePinIndex) {
        let reads = [("above", 3, Read::discrete_pin_value(target)), ("before", 4, Read::discrete_pin_previous(target))];
        for (name, position, read) in reads {
            let pin = Chances::real(builder, name, position);
            let mut function = FunctionSpecification::new(name);
            function.read::<f64>(read);
            function.write::<f64>(Write::discrete_pin_value(pin));
            builder.function(function);
        }
    }

    /// Adds the definitions of the events `sure` and `maybe`.
    fn firings(builder: &mut ShapeBuilder, p: DiscretePinIndex, x: DiscretePinIndex) -> (EventPinIndex, EventPinIndex) {
        let mut event = |name, position| {
            let pin = builder.event_pin(EventPinSpecification::new(name, Linkage::port(position)));
            let mut function = FunctionSpecification::new(name);
            function.read::<u8>(Read::discrete_pin_changed(x));
            function.read::<f64>(Read::discrete_pin_value(p));
            function.write::<u8>(Write::event_pin_fired(pin));
            builder.function(function);
            pin
        };
        (event("sure", 7), event("maybe", 8))
    }

    /// The shape every `Chances` shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.discrete_pin(DiscretePinSpecification::new("p", &F64, Linkage::port(0)).initial_value(&TWO));
        let x = builder.discrete_pin(DiscretePinSpecification::new("x", &F64, Linkage::port(1)).initial_value(&THREE));
        let target = Chances::real(&mut builder, "target", 2);
        Chances::readers(&mut builder, target);
        let (both, either) = (Chances::real(&mut builder, "both", 5), Chances::real(&mut builder, "either", 6));
        let (sure, maybe) = Chances::firings(&mut builder, p, x);
        let late = builder.event_pin(EventPinSpecification::new("late", Linkage::port(9)));
        let now = builder.event_pin(EventPinSpecification::new("now", Linkage::port(10)));
        let value = Read::discrete_pin_value(x);
        Chances::reaction(&mut builder, "late", &[late], value, &[target]);
        Chances::reaction(&mut builder, "now", &[now], value, &[target, both]);
        Chances::reaction(&mut builder, "either", &[sure, maybe], Read::event_pin_fired(maybe), &[either]);
        Chances::reaction(&mut builder, "maybe", &[maybe], value, &[both]);
        Chances::reaction(&mut builder, "sure", &[sure], value, &[both]);
        let delay = builder.event_pin(EventPinSpecification::new("delay", Linkage::port(11)));
        let (bent, split) = (Chances::real(&mut builder, "bent", 12), Chances::real(&mut builder, "split", 13));
        Chances::reaction(&mut builder, "delay", &[delay], Read::discrete_pin_value(p), &[bent, split]);
        builder.freeze().expect("the chances shape freezes")
    }

    /// The run over one of these, told that every reaction but `late` commits at once.
    fn run() -> TangentRun {
        let device = DeviceHandle::create(ShapeParts::module_of::<Chances>(&CHANCES, "chances"), &[]).expect("the chances device creates");
        let at_once = [(1, 0), (1, 1), (2, 0), (3, 0), (4, 0)];
        TangentRun::asking(device, |request| request.with_immediate(at_once.map(|(reaction, statement)| ImmediateStatement { instance: 0, reaction, statement })))
    }

    /// Says in `run` that the event `m.<event>` may fire at the next instant; the cause given.
    fn may_fire(run: &mut TangentRun, event: &str) -> TangentCause {
        let (net, cause) = (EngineBinding::net(&run.engine, &format!("m.{event}")), TangentCause::Given(7));
        run.engine.lose_writes(net, 0, cause).expect("the engine carries tangents");
        cause
    }
}

impl DeviceImplementation for Chances {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Chances::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Chances, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let target = WritePosition::at(0);
        match function.position() {
            0 => {
                let above = if frame.read::<f64>(ReadPosition::at(0))? > 10.0 { 1.0f64 } else { 0.0 };
                frame.write(target, &above)
            }
            1 => {
                let before = frame.read::<f64>(ReadPosition::at(0))?;
                frame.write(target, &before)
            }
            event => {
                let changed = frame.read::<u8>(ReadPosition::at(0))? != 0;
                let p = frame.read::<f64>(ReadPosition::at(1))?;
                frame.write(target, &u8::from(changed && (event == 2 || p > 2.0)))
            }
        }
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let site = |at| frame.commit_site(CommitSiteIndex::at(at));
        let x = || frame.read::<f64>(ReadPosition::at(0));
        match reaction.position() {
            0 => site(0).commit(&x()?, 1e-9)?,
            1 => {
                site(0).commit(&x()?, 0.0)?;
                site(1).commit(&x()?, 0.0)?;
            }
            2 => {
                let fired = frame.read::<u8>(ReadPosition::at(0))? != 0;
                site(0).commit(&if fired { 2.0f64 } else { 1.0 }, 0.0)?;
            }
            3 => site(0).commit(&5.0f64, 0.0)?,
            4 => site(0).commit(&7.0f64, 0.0)?,
            _ => {
                let p = frame.read::<f64>(ReadPosition::at(0))?;
                site(0).commit(&9.0f64, (1.0 + (p - 2.0).abs()) * 1e-9)?;
                site(1).commit(&9.0f64, if p > 2.0 { 2e-9 } else { 1e-9 })?;
            }
        }
        Ok(ReactionOutcome::Continue)
    }
}

#[test]
fn a_commit_made_before_a_delayed_one_may_land_does_not_end_the_doubt() {
    // `late` at tick 10 would commit 1 ns later, after what `now` commits at tick 20
    let mut run = Chances::run();
    let cause = Chances::may_fire(&mut run, "late");
    run.instant(DigitalTick(10), 0.0).expect("the instant runs");
    run.fire("now", 20);
    assert_eq!(run.value("target"), 3.0);
    assert_eq!(run.tangent("target"), RealTangent::Missing(cause));
}

#[test]
fn a_commit_due_at_the_instant_an_event_may_fire_at_does_not_end_the_doubt() {
    // the pending commit of `late` lands in the first microstep of the instant, and `now` would commit in the next one
    let mut run = Chances::run();
    run.fire("late", 10);
    let cause = Chances::may_fire(&mut run, "now");
    run.instant(DigitalTick(10 + Chances::NANOSECOND), 0.0).expect("the instant runs");
    assert_eq!(run.value("target"), 3.0, "the pending commit landed");
    assert_eq!(run.tangent("target"), RealTangent::Missing(cause));
    run.fire("now", Chances::NANOSECOND + 20);
    assert_eq!(run.tangent("target"), RealTangent::Known(0.0), "one made at a later tick lands after both");
}

#[test]
fn a_commit_made_in_the_microstep_an_event_may_fire_in_does_not_end_the_doubt() {
    // `sure` fires and commits 7 to `both`; with a larger p `maybe` fires beside it and commits 5
    let mut run = Chances::run();
    run.set("x", 4.0, 10);
    run.instant(DigitalTick(10), 0.0).expect("the instant runs");
    assert_eq!(run.value("both"), 7.0);
    assert_eq!(run.tangent("both"), RealTangent::Missing(TangentCause::OutputChanges { instance: 0, function: 3 }));
}

#[test]
fn a_reaction_that_asks_whether_an_event_fired_that_may_have_is_in_doubt() {
    // `sure` runs it in any case, and it commits 1 or 2 as `maybe` fired or not
    let mut run = Chances::run();
    run.set("x", 4.0, 10);
    run.instant(DigitalTick(10), 0.0).expect("the instant runs");
    assert_eq!(run.value("either"), 1.0);
    assert_eq!(run.tangent("either"), RealTangent::Missing(TangentCause::OutputChanges { instance: 0, function: 3 }));
}

#[test]
fn a_threshold_over_a_real_in_doubt_is_in_doubt() {
    // `target` holds 0, far below the 10 of the threshold: no small move of it says what another commit would give
    let mut run = Chances::run();
    let cause = Chances::may_fire(&mut run, "now");
    run.instant(DigitalTick(10), 0.0).expect("the instant runs");
    assert_eq!((run.value("target"), run.value("above")), (0.0, 0.0));
    assert_eq!(run.tangent("above"), RealTangent::Missing(cause));
}

#[test]
fn the_previous_value_of_a_net_in_doubt_is_in_doubt() {
    // had `now` committed, `target.prev()` would be what `target` holds now
    let mut run = Chances::run();
    let cause = Chances::may_fire(&mut run, "now");
    run.instant(DigitalTick(10), 0.0).expect("the instant runs");
    assert_eq!(run.tangent("before"), RealTangent::Missing(cause));
}

#[test]
fn a_commit_of_the_same_bytes_leaves_the_previous_value_in_doubt() {
    // `target` went from 0 to 3 at tick 10, may have been written at 20, and is given 3 again at 30: it holds 3 for certain, and whether
    // it changed on the way nobody knows
    let mut run = Chances::run();
    run.fire("now", 10);
    let cause = Chances::may_fire(&mut run, "now");
    run.instant(DigitalTick(20), 0.0).expect("the instant runs");
    assert_eq!(run.tangent("before"), RealTangent::Missing(cause));
    run.fire("now", 30);
    assert_eq!(run.tangent("target"), RealTangent::Known(0.0));
    let RealTangent::Missing(_) = run.tangent("before") else { panic!("the change nobody saw is forgotten") };
}

#[test]
fn a_delay_with_a_corner_loses_its_time_and_one_that_jumps_its_net() {
    // at p = 2 neither delay has a derivative. `bent` is written near 1 ns on after any small move of p; `split` 1 ns later for a larger one
    let mut run = Chances::run();
    run.fire("delay", 10);
    let cause = TangentCause::NoSlope { instance: 0, call: RoundedCall::Reaction(5) };
    assert_eq!(run.engine.tangents().and_then(|tangents| tangents.due(0)), Some(RealTangent::Missing(cause)));
    assert_eq!((run.tangent("bent"), run.tangent("split")), (RealTangent::Known(0.0), RealTangent::Missing(cause)), "before either lands");
    run.instant(DigitalTick(10 + Chances::NANOSECOND), 0.0).expect("the instant runs");
    assert_eq!((run.value("bent"), run.value("split")), (9.0, 9.0));
    assert_eq!((run.tangent("bent"), run.tangent("split")), (RealTangent::Known(0.0), RealTangent::Missing(cause)));
}

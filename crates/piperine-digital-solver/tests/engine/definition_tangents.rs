//! The tangents through the definitions and `resolve`: a sum of drives and the drives of the others, a value that is not real, a
//! read with no derivative, a relaxing cycle, an event that may not fire, and what the owner reads and says between two instants.

use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BYTE, F64};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{List, RawDeviceType, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write,
};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_digital_solver::tangent::doubt::ImmediateStatement;
use piperine_digital_solver::tangent::{ParamSeeds, RealTangent, TangentCause, TangentSeed};
use piperine_digital_solver::tick::DigitalTick;

use super::engine_binding::EngineBinding;
use super::tangents::TangentRun;

/// The fields of an `Option<f64>`: its tag, then the payload of `Some`.
static OPTION_FIELDS: [ShapeField; 2] = [
    ShapeField { name: Str::from_static("tag"), leaf: leaf::U8, offset: 0, count: 1 },
    ShapeField { name: Str::from_static("Some.0"), leaf: leaf::F64, offset: 8, count: 1 },
];
/// The layout of an `Option<f64>`.
static OPTION: ShapeLayout = ShapeLayout { size: 16, align: 8, fields: List::from_slice(&OPTION_FIELDS) };

/// What `p` starts at.
static TWO: [u8; 8] = 2.0f64.to_le_bytes();
/// What `x` starts at.
static THREE: [u8; 8] = 3.0f64.to_le_bytes();
/// What `z` starts at.
static ZERO: [u8; 8] = 0.0f64.to_le_bytes();

/// Definitions of the param `p` (2), of `x` (3) and of `z` (0), by the index of the function:
/// 0 `a = p * x`; 1 `b = p`; 2 `sum = a + b`, the `resolve` of two drives; 3 `others = b`, what the drive `a` reads of the others;
/// 4 `whole = trunc(p + 0.5)`; 5 `after = whole * x`; 6 `option = Some(p)`; 7 `payload`, the one in `option`; 8 `masked = held * z`;
/// 9 `seen = held + x`; 10 `first = p + min(second, 1)` and 11 `second = first`, a relaxing cycle;
/// 12 the event `strike`, when `x` changed and `p >= 2`. On `go`, `held <- x`; on `strike`, `struck <- x`.
struct Relations;
static RELATIONS: OnceLock<RawDeviceType> = OnceLock::new();

impl Relations {
    /// A real port called `name` at port `position`, which starts at `start` when given.
    fn real(builder: &mut ShapeBuilder, name: &'static str, position: u32, start: Option<&'static [u8; 8]>) -> DiscretePinIndex {
        let pin = DiscretePinSpecification::new(name, &F64, Linkage::port(position));
        builder.discrete_pin(match start {
            Some(start) => pin.initial_value(start),
            None => pin,
        })
    }

    /// Adds the definition of the real `target` from the reals `reads`.
    fn definition(builder: &mut ShapeBuilder, name: &'static str, target: DiscretePinIndex, reads: &[DiscretePinIndex]) {
        let mut function = FunctionSpecification::new(name);
        for read in reads {
            function.read::<f64>(Read::discrete_pin_value(*read));
        }
        function.write::<f64>(Write::discrete_pin_value(target));
        builder.function(function);
    }

    /// Adds `whole`, what reads it, `option` and what reads that.
    fn values_that_are_not_real(builder: &mut ShapeBuilder, p: DiscretePinIndex, x: DiscretePinIndex) {
        let whole = builder.discrete_pin(DiscretePinSpecification::new("whole", &BYTE, Linkage::port(7)));
        let option = builder.discrete_pin(DiscretePinSpecification::new("option", &OPTION, Linkage::port(8)));
        let (after, payload) = (Relations::real(builder, "after", 9, None), Relations::real(builder, "payload", 10, None));
        let mut rounds = FunctionSpecification::new("whole");
        rounds.read::<f64>(Read::discrete_pin_value(p));
        rounds.write::<u8>(Write::discrete_pin_value(whole));
        builder.function(rounds);
        let mut scales = FunctionSpecification::new("after");
        scales.read::<u8>(Read::discrete_pin_value(whole));
        scales.read::<f64>(Read::discrete_pin_value(x));
        scales.write::<f64>(Write::discrete_pin_value(after));
        builder.function(scales);
        let mut wraps = FunctionSpecification::new("option");
        wraps.read::<f64>(Read::discrete_pin_value(p));
        wraps.write_bytes(Write::discrete_pin_value(option), 16);
        builder.function(wraps);
        let mut unwraps = FunctionSpecification::new("payload");
        unwraps.read_bytes(Read::discrete_pin_value(option), 16);
        unwraps.write::<f64>(Write::discrete_pin_value(payload));
        builder.function(unwraps);
    }

    /// Adds the cycle `first`, `second`.
    fn cycle(builder: &mut ShapeBuilder, p: DiscretePinIndex) {
        let first = builder.discrete_pin(DiscretePinSpecification::new("first", &F64, Linkage::port(14)).flag(DiscretePinFlag::RelaxedLoopAllowed));
        let second = builder.discrete_pin(DiscretePinSpecification::new("second", &F64, Linkage::port(15)).flag(DiscretePinFlag::RelaxedLoopAllowed));
        Relations::definition(builder, "first", first, &[p, second]);
        Relations::definition(builder, "second", second, &[first]);
    }

    /// Adds the events `go` and `strike`, the definition of the second, and the reactions that commit `x` on each.
    fn events(builder: &mut ShapeBuilder, p: DiscretePinIndex, x: DiscretePinIndex, held: DiscretePinIndex) {
        let struck = Relations::real(builder, "struck", 16, None);
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(17)));
        let strike = builder.event_pin(EventPinSpecification::new("strike", Linkage::port(18)));
        let mut strikes = FunctionSpecification::new("strike");
        strikes.read::<f64>(Read::discrete_pin_value(p));
        strikes.read::<u8>(Read::discrete_pin_changed(x));
        strikes.write::<u8>(Write::event_pin_fired(strike));
        builder.function(strikes);
        for (name, event, target) in [("holds", go, held), ("struck", strike, struck)] {
            let mut reaction = ReactionSpecification::new(name);
            reaction.triggered_by(event);
            reaction.read::<f64>(Read::discrete_pin_value(x));
            reaction.commit_site(CommitSiteSpecification::discrete_pin(target, 0, 8));
            builder.reaction(reaction);
        }
    }

    /// The shape every `Relations` shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = Relations::real(&mut builder, "p", 0, Some(&TWO));
        let x = Relations::real(&mut builder, "x", 1, Some(&THREE));
        let z = Relations::real(&mut builder, "z", 2, Some(&ZERO));
        let (a, b) = (Relations::real(&mut builder, "a", 3, None), Relations::real(&mut builder, "b", 4, None));
        let (sum, others) = (Relations::real(&mut builder, "sum", 5, None), Relations::real(&mut builder, "others", 6, None));
        Relations::definition(&mut builder, "a", a, &[p, x]);
        Relations::definition(&mut builder, "b", b, &[p]);
        Relations::definition(&mut builder, "sum", sum, &[a, b]);
        Relations::definition(&mut builder, "others", others, &[b]);
        Relations::values_that_are_not_real(&mut builder, p, x);
        let held = Relations::real(&mut builder, "held", 11, None);
        let (masked, seen) = (Relations::real(&mut builder, "masked", 12, None), Relations::real(&mut builder, "seen", 13, None));
        Relations::definition(&mut builder, "masked", masked, &[held, z]);
        Relations::definition(&mut builder, "seen", seen, &[held, x]);
        Relations::cycle(&mut builder, p);
        Relations::events(&mut builder, p, x, held);
        builder.freeze().expect("the relations shape freezes")
    }

    /// An instance of the device.
    fn handle() -> DeviceHandle {
        DeviceHandle::create(ShapeParts::module_of::<Relations>(&RELATIONS, "relations"), &[]).expect("the relations device creates")
    }

    /// The real function `function` defines, of the reals `frame` holds.
    fn defined(function: u32, frame: &FunctionFrameLens<'_>) -> Result<f64, Fault> {
        let real = |position| frame.read::<f64>(ReadPosition::at(position));
        Ok(match function {
            0 | 8 => real(0)? * real(1)?,
            1 | 3 | 11 => real(0)?,
            2 | 9 => real(0)? + real(1)?,
            _ => real(0)? + real(1)?.min(1.0),
        })
    }
}

impl DeviceImplementation for Relations {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Relations::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Relations, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let target = WritePosition::at(0);
        match function.position() {
            4 => {
                let whole = (frame.read::<f64>(ReadPosition::at(0))? + 0.5) as u8;
                frame.write(target, &whole)
            }
            5 => {
                let after = f64::from(frame.read::<u8>(ReadPosition::at(0))?) * frame.read::<f64>(ReadPosition::at(1))?;
                frame.write(target, &after)
            }
            6 => {
                let payload = frame.read::<f64>(ReadPosition::at(0))?;
                frame.with_write_bytes(target, |bytes| {
                    bytes.fill(0);
                    bytes[0] = 1;
                    bytes[8..16].copy_from_slice(&payload.to_le_bytes());
                })
            }
            7 => {
                let mut payload = [0; 8];
                frame.with_bytes(ReadPosition::at(0), |bytes| payload.copy_from_slice(&bytes[8..16]))?;
                frame.write(target, &f64::from_le_bytes(payload))
            }
            12 => {
                let strikes = frame.read::<f64>(ReadPosition::at(0))? >= 2.0 && frame.read::<u8>(ReadPosition::at(1))? != 0;
                frame.write(target, &u8::from(strikes))
            }
            real => {
                let value = Relations::defined(real, frame)?;
                frame.write(target, &value)
            }
        }
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let x = frame.read::<f64>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&x, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

#[test]
fn the_sum_of_two_drives_moves_by_the_sum_of_their_tangents() {
    // a = p * x moves by x = 3 and b = p by 1
    let run = TangentRun::of(Relations::handle());
    assert_eq!(run.value("sum"), 8.0);
    TangentRun::assert_near(run.tangent("sum"), 4.0);
}

#[test]
fn the_others_of_a_drive_carry_their_tangent() {
    let run = TangentRun::of(Relations::handle());
    TangentRun::assert_near(run.tangent("others"), 1.0);
    let others = EngineBinding::net(&run.engine, "m.others");
    let handed = run.engine.tangents().expect("a run with gradients").handed(0, others).expect("the net is handed");
    assert_eq!(handed.iter().map(|(byte, _)| *byte).collect::<Vec<_>>(), [0]);
    TangentRun::assert_near(handed[0].1, 1.0);
}

#[test]
fn a_logic_carrier_gives_none_to_its_reader_and_a_real_in_an_option_is_refused() {
    // whole is 2 on both sides of p = 2. The payload of the Option is p, so it moves by 1: refused by name (LRM 23.3), and never 0
    let run = TangentRun::of(Relations::handle());
    assert_eq!((run.value("after"), run.value("payload")), (6.0, 2.0));
    for net in ["whole", "after"] {
        assert_eq!(run.tangent(net), RealTangent::Known(0.0), "{net}");
    }
    let option = EngineBinding::net(&run.engine, "m.option").0;
    assert_eq!(run.tangent("payload"), RealTangent::Missing(TangentCause::InVariant { net: option }));
}

#[test]
fn a_relaxing_cycle_repeats_its_tangents_as_its_values() {
    // second settles at p + 1 = 3, above the 1 the cycle takes of it: both move as p
    let run = TangentRun::of(Relations::handle());
    assert_eq!((run.value("first"), run.value("second")), (3.0, 3.0));
    TangentRun::assert_near(run.tangent("first"), 1.0);
    TangentRun::assert_near(run.tangent("second"), 1.0);
}

#[test]
fn an_event_that_did_not_fire_loses_what_it_would_have_written() {
    let at_once = ImmediateStatement { instance: 0, reaction: 0, statement: 0 };
    let mut run = TangentRun::asking(Relations::handle(), |request| request.with_immediate([at_once]));
    let (go, cause) = (EngineBinding::net(&run.engine, "m.go"), TangentCause::Given(7));
    run.engine.lose_writes(go, 0, cause).expect("the engine carries tangents");
    for net in ["held", "seen"] {
        assert_eq!(run.tangent(net), RealTangent::Missing(cause), "{net}");
    }
    TangentRun::assert_near(run.tangent("sum"), 4.0);
    run.instant(DigitalTick(5), 0.0).expect("the instant runs");
    assert_eq!(run.tangent("seen"), RealTangent::Missing(cause), "it adds what is missing");
    assert_eq!(run.tangent("masked"), RealTangent::Missing(cause), "what multiplies it is 0 here, and nothing proves it is after a move");
    run.fire("go", 10);
    assert_eq!((run.tangent("held"), run.tangent("seen")), (RealTangent::Known(0.0), RealTangent::Known(0.0)), "a commit made later ends the doubt");
}

#[test]
fn what_an_event_in_doubt_writes_has_no_derivative() {
    // at p = 2 exactly the change of x strikes on one side of p alone
    let mut run = TangentRun::of(Relations::handle());
    run.set("x", 5.0, 10);
    run.instant(DigitalTick(10), 0.0).expect("the instant runs");
    assert_eq!(run.value("struck"), 5.0);
    assert_eq!(run.tangent("struck"), RealTangent::Missing(TangentCause::OutputChanges { instance: 0, function: 12 }));
}

#[test]
fn the_seeds_of_the_next_point_replace_those_before() {
    // the param now moves p by 2: sum moves by 2 * (3 + 1) = 8
    let mut run = TangentRun::of(Relations::handle());
    let seed = TangentSeed { net: EngineBinding::net(&run.engine, "m.p"), leaf: 0, value: 2.0 };
    let tangents = run.engine.tangents_mut().expect("a run with gradients");
    tangents.reseed(&[ParamSeeds { nets: vec![seed] }]).expect("the request has as many params");
    run.instant(DigitalTick(10), 0.0).expect("the instant runs");
    TangentRun::assert_near(run.tangent("p"), 2.0);
    TangentRun::assert_near(run.tangent("sum"), 8.0);
    assert!(run.engine.tangents_mut().expect("a run with gradients").reseed(&[]).is_err(), "another number of params is no next point");
}

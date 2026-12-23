//! A device type that carries its data:
//! `RawDeviceType::made_by(name, &'static factory)` returns a device type whose
//! `data` is the factory and whose default shape is the factory's; its `create`
//! goes through the factory with the same value checks and shape validation
//! as `implemented_by::<D>`; its `evaluate`/`react` run the instance the factory made,
//! a panic or a `Fault` being a `FAULT` with no unwinding; `destroy` drops the
//! instance. One factory type, two device types with different data, two results.

use std::cell::Cell as StdCell;
use std::ffi::c_void;

use piperine_abi::caller::{RequestedCommit, DeviceHandle};
use piperine_abi::device::{DeviceFactory, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, F64, HIGH};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{RawDeviceType, RawShape, linkage_kind, status};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, ContinuousPinIndex, DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read,
    ReactionSpecification, TermEnd, TermOperator, TermSpecification, Write,
};

thread_local! {
    static DROPS: StdCell<usize> = const { StdCell::new(0) };
}

const ONE: [u8; 8] = 1.0f64.to_le_bytes();

/// The factory: one type, its gain `k` a value.
struct Gain {
    factor: f64,
    prototype: SharedShape,
}

/// What `Gain::create` makes.
struct Scaled {
    factor: f64,
    scale: f64,
}

impl Drop for Scaled {
    fn drop(&mut self) {
        DROPS.with(|d| d.set(d.get() + 1));
    }
}

impl Gain {
    fn module(name: &'static str, k: f64) -> (&'static Gain, &'static RawDeviceType) {
        let g: &'static Gain = Box::leak(Box::new(Gain { factor: k, prototype: GainFactory::gain_shape() }));
        (g, Box::leak(Box::new(RawDeviceType::made_by(name, g))))
    }
}

impl DeviceFactory for Gain {
    type Instance = Scaled;

    fn default_shape(&self) -> &SharedShape {
        &self.prototype
    }

    fn create(&self, values: &ParameterValues<'_>) -> Result<(Scaled, SharedShape), Fault> {
        let scale = values.real(DiscretePinIndex::at(0)).unwrap_or(1.0);
        Ok((Scaled { factor: self.factor, scale }, GainFactory::gain_shape()))
    }

    fn evaluate(instance: &Scaled, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => {
                let (x, scale) = (frame.read::<f64>(ReadPosition::at(0))?, frame.read::<f64>(ReadPosition::at(1))?);
                assert_eq!(scale, instance.scale, "the param net holds the created value");
                frame.write(WritePosition::at(0), &(instance.factor * scale * x))?;
                frame.partials(&[instance.factor * scale, instance.factor * x])
            }
            1 => panic!("gain {} panicked on purpose", instance.factor),
            _ => Err(Fault::new(17, format!("gain {} faulted", instance.factor))),
        }
    }

    fn react(instance: &Scaled, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        match reaction.position() {
            0 => {
                frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, instance.factor * 1e-9)?;
                Ok(ReactionOutcome::Continue)
            }
            1 => Ok(ReactionOutcome::Finish),
            _ => panic!("reaction of gain {} panicked on purpose", instance.factor),
        }
    }
}

/// A factory whose created shape is malformed (a term whose positive end is a pin that does not exist): written
/// without the checks of `freeze`, because the builder refuses to freeze such a shape.
struct BrokenGain {
    prototype: SharedShape,
}

impl DeviceFactory for BrokenGain {
    type Instance = Scaled;

    fn default_shape(&self) -> &SharedShape {
        &self.prototype
    }

    fn create(&self, _: &ParameterValues<'_>) -> Result<(Scaled, SharedShape), Fault> {
        Ok((Scaled { factor: 3.0, scale: 1.0 }, GainFactory::broken_shape()))
    }

    fn evaluate(_: &Scaled, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(_: &Scaled, _: ReactionIndex, _: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

#[test]
fn made_by_carries_the_factory() {
    let (g2, m2) = Gain::module("gain2", 2.0);
    let (g5, m5) = Gain::module("gain5", 5.0);
    assert_eq!(m2.data(), (g2 as *const Gain).cast::<c_void>(), "data is the factory");
    assert_eq!(m5.data(), (g5 as *const Gain).cast::<c_void>(), "data is the factory");
    assert_ne!(m2.data(), m5.data());
    assert_eq!(m2.default_shape_pointer(), g2.default_shape().raw() as *const RawShape<'_> as *const RawShape<'static>);
    assert_eq!(m5.default_shape_pointer(), g5.default_shape().raw() as *const RawShape<'_> as *const RawShape<'static>);
    assert_eq!(m2.name().as_str(), "gain2");
    assert_eq!(m5.name().as_str(), "gain5");
    let prototype = m2.default_shape();
    assert_eq!((prototype.continuous_pins.len(), prototype.discrete_pins.len(), prototype.event_pins.len()), (1, 2, 1));
    assert_eq!(prototype.discrete_pins.get(0).map(|p| p.linkage.linkage_kind), Some(linkage_kind::PARAMETER));
}

#[test]
fn create_goes_through_the_factory_and_validates() {
    let (_, m) = Gain::module("gain3", 3.0);

    // The values reach the factory's `create`: scale 4 instead of the default 1.
    let h = DeviceHandle::create(m, &[(0, &4.0f64.to_le_bytes())]).expect("create with a value");
    assert_eq!(GainFactory::out(&h, 0.5, 4.0), (6.0, [12.0, 1.5]), "k·scale·x with k = 3, scale = 4");
    let d = DeviceHandle::create(m, &[]).expect("create at defaults");
    assert_eq!(GainFactory::out(&d, 0.5, 1.0), (1.5, [3.0, 1.5]), "k·scale·x with the default scale 1");

    // The value checks of `implemented_by::<D>`.
    let err = DeviceHandle::create(m, &[(1, &[0u8; 8])]).expect_err("a value for a port");
    assert_eq!(err.status, status::FAULT);
    assert!(err.message.contains("not a PARAMETER discrete pin"), "{}", err.message);
    let err = DeviceHandle::create(m, &[(0, &[0u8; 4])]).expect_err("a value of the wrong length");
    assert_eq!(err.status, status::FAULT);
    assert!(err.message.contains("has 4 bytes, its layout 8"), "{}", err.message);

    // The default shape is validated at load (ABI §10), before any instance.
    let invalid: &'static BrokenGain = Box::leak(Box::new(BrokenGain { prototype: GainFactory::broken_shape() }));
    let m = Box::leak(Box::new(RawDeviceType::made_by("invalid", invalid)));
    let err = DeviceHandle::create(m, &[]).expect_err("an invalid default shape");
    assert_eq!(err.status, status::FAULT);
    assert!(err.message.starts_with("device type `invalid`: the default shape is refused"), "{}", err.message);

    // The created shape is validated, against a valid default shape.
    let broken: &'static BrokenGain = Box::leak(Box::new(BrokenGain { prototype: GainFactory::gain_shape() }));
    let m = Box::leak(Box::new(RawDeviceType::made_by("broken", broken)));
    let err = DeviceHandle::create(m, &[]).expect_err("an invalid created shape");
    assert_eq!(err.status, status::FAULT);
    assert!(err.message.starts_with("the created shape is invalid"), "{}", err.message);
}

#[test]
fn eval_and_react_run_the_created_instance() {
    let (_, m2) = Gain::module("gain2", 2.0);
    let (_, m5) = Gain::module("gain5", 5.0);
    let before = DROPS.with(|d| d.get());
    {
        let a = DeviceHandle::create(m2, &[]).expect("create");
        let mut b = DeviceHandle::create(m5, &[]).expect("create");

        // One factory type, two results: each device type evaluates with its own k.
        assert_eq!(GainFactory::out(&a, 1.5, 1.0), (3.0, [2.0, 3.0]));
        assert_eq!(GainFactory::out(&b, 1.5, 1.0), (7.5, [5.0, 7.5]));

        // A panic in the factory's eval is a FAULT with its message; nothing unwinds.
        let err = a.evaluate(1, &[], &mut [], &[], &mut []).expect_err("a panic");
        assert_eq!(err.status, status::FAULT);
        assert_eq!(err.message, "panic: gain 2 panicked on purpose");
        let err = b.evaluate(2, &[], &mut [], &[], &mut []).expect_err("a fault");
        assert_eq!((err.status, err.code, err.message.as_str()), (status::FAULT, 17, "gain 5 faulted"));
        assert_eq!(GainFactory::out(&b, 1.0, 1.0), (5.0, [5.0, 5.0]), "the instance survives the panic and the fault");

        // React runs the created instance: the commit carries its own k.
        let mut seen = Vec::new();
        let mut host = |c: RequestedCommit<'_>| {
            seen.push((c.commit_site, c.bytes.to_vec(), c.after));
            status::OK
        };
        assert_eq!(b.react(0, &[], &mut host), Ok(ReactionOutcome::Continue));
        assert_eq!(b.react(1, &[], &mut host), Ok(ReactionOutcome::Finish));
        let err = b.react(2, &[], &mut host).expect_err("a panic in react");
        assert_eq!(err.status, status::FAULT);
        assert_eq!(err.message, "panic: reaction of gain 5 panicked on purpose");
        assert_eq!(seen, vec![(0, HIGH.to_vec(), 5e-9)]);
        assert_eq!(DROPS.with(|d| d.get()), before, "no instance dropped while its handle lives");
    }
    assert_eq!(DROPS.with(|d| d.get()), before + 2, "destroy drops both instances");
}

/// The gain device the factory tests create.
pub struct GainFactory;

impl GainFactory {
    /// pins: scale=0 (PARAM F64, default 1.0), x=1 (PORT continuous), q=2 (PORT BIT), e=3 (PRIVATE event)
    /// term T0 FLOW {x, GROUND}
    /// fn 0 "out": reads [x, scale] writes [T0] partials (0←0) (0←1): k·scale·x
    /// fn 1 "boom": panics.   fn 2 "fault": returns a Fault with code 17.
    /// reaction 0 "drive": on [e] writes [S0 {q}]: commits HIGH after k ns
    /// reaction 1 "stop": on [e] returns Finish.   reaction 2 "boom": panics.
    fn gain_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let scale = builder.discrete_pin(DiscretePinSpecification::new("scale", &F64, Linkage::parameter()).initial_value(&ONE));
        let x = builder.continuous_pin(ContinuousPinSpecification::new("x", Linkage::port(0)));
        let q = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(1)));
        let e = builder.event_pin(EventPinSpecification::new("e", Linkage::private()));
        let out = builder.term(TermSpecification::new("out", TermOperator::Direct, TermEnd::Pin(x), TermEnd::Ground));
        let mut code = FunctionSpecification::new("out");
        let read_x = code.read::<f64>(Read::continuous_pin_value(x));
        let read_scale = code.read::<f64>(Read::discrete_pin_value(scale));
        let write = code.write::<f64>(Write::term_value(out));
        code.partial(write, read_x);
        code.partial(write, read_scale);
        builder.function(code);
        builder.function(FunctionSpecification::new("boom"));
        builder.function(FunctionSpecification::new("fault"));
        let mut drive = ReactionSpecification::new("drive");
        drive.triggered_by(e);
        drive.commit_site(CommitSiteSpecification::discrete_pin(q, 0, 1));
        builder.reaction(drive);
        for name in ["stop", "boom"] {
            let mut reaction = ReactionSpecification::new(name);
            reaction.triggered_by(e);
            builder.reaction(reaction);
        }
        builder.freeze().expect("the gain shape freezes")
    }

    /// The gain shape with a term whose positive end is the continuous pin 99, which does not exist: an invalid shape.
    fn broken_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let scale = builder.discrete_pin(DiscretePinSpecification::new("scale", &F64, Linkage::parameter()).initial_value(&ONE));
        let x = builder.continuous_pin(ContinuousPinSpecification::new("x", Linkage::port(0)));
        let q = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(1)));
        let e = builder.event_pin(EventPinSpecification::new("e", Linkage::private()));
        let out = builder.term(TermSpecification::new("out", TermOperator::Direct, TermEnd::Pin(ContinuousPinIndex::at(99)), TermEnd::Ground));
        let mut code = FunctionSpecification::new("out");
        let read_x = code.read::<f64>(Read::continuous_pin_value(x));
        let read_scale = code.read::<f64>(Read::discrete_pin_value(scale));
        let write = code.write::<f64>(Write::term_value(out));
        code.partial(write, read_x);
        code.partial(write, read_scale);
        builder.function(code);
        let mut drive = ReactionSpecification::new("drive");
        drive.triggered_by(e);
        drive.commit_site(CommitSiteSpecification::discrete_pin(q, 0, 1));
        builder.reaction(drive);
        builder.written_unchecked()
    }

    /// Runs function 0 at `x` with the given scale read; returns (output, jac).
    fn out(h: &DeviceHandle, x: f64, scale: f64) -> (f64, [f64; 2]) {
        let (xb, sb) = (x.to_le_bytes(), scale.to_le_bytes());
        let mut o = [0u8; 8];
        let mut jac = [0.0; 2];
        h.evaluate(0, &[&xb, &sb], &mut [&mut o], &[1, 1], &mut jac).expect("function 0 runs");
        (f64::from_le_bytes(o), jac)
    }
}

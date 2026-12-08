//! The devices of the solver target `jump_retake`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read,
    ReactionSpecification, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "jump_retake.rs";
const ONE_VOLT: [u8; 8] = 1.0_f64.to_le_bytes();

/// A source of `vref * code + m1 + m2 + m3` volts: the three modes add a volt each.
/// pins: vref=0 (PARAM F64, 1); code=1, m1=2, m2=3, m3=4 (PORT BIT); out=5 (PORT); f=6 (PRIVATE)
/// terms: T0 FLOW{out, GROUND} "i", T1 FLOW{f, GROUND} "eq"
pub struct Gate;
static GATE: OnceLock<RawDeviceType> = OnceLock::new();

impl Gate {
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let vref = ShapeParts::real_parameter(&mut builder, "vref", Some(&ONE_VOLT));
        let code = builder.discrete_pin(DiscretePinSpecification::new("code", &BIT, Linkage::port(0)));
        let modes: Vec<_> = [("m1", 1), ("m2", 2), ("m3", 3)]
            .into_iter()
            .map(|(name, position)| builder.discrete_pin(DiscretePinSpecification::new(name, &BIT, Linkage::port(position))))
            .collect();
        let out = builder.continuous_pin(ContinuousPinSpecification::new("out", Linkage::port(4)));
        let branch = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(out), TermEnd::Ground).origin(ORIGIN));
        let equation = builder.term(TermSpecification::new("eq", TermOperator::Direct, TermEnd::Pin(branch), TermEnd::Ground).origin(ORIGIN));
        let mut gate = FunctionSpecification::new("gate").origin(ORIGIN);
        gate.read::<u8>(Read::discrete_pin_value(code));
        for mode in modes {
            gate.read::<u8>(Read::discrete_pin_value(mode));
        }
        let read_out = gate.read::<f64>(Read::continuous_pin_value(out));
        let read_branch = gate.read::<f64>(Read::continuous_pin_value(branch));
        let read_vref = gate.read::<f64>(Read::discrete_pin_value(vref));
        let write_current = gate.write::<f64>(Write::term_value(current));
        let write_equation = gate.write::<f64>(Write::term_value(equation));
        gate.partial(write_current, read_branch);
        gate.partial(write_equation, read_out);
        gate.partial(write_equation, read_vref);
        builder.function(gate);
        builder.freeze().expect("the gate freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Gate>(&GATE, "Gate")
    }
}

impl DeviceImplementation for Gate {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Gate::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Gate, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let bit = |position: u32| frame.read::<u8>(ReadPosition::at(position)).map(f64::from);
        let (code, modes) = (bit(0)?, bit(1)? + bit(2)? + bit(3)?);
        let (out, branch, vref) = (ShapeParts::real(frame, 4)?, ShapeParts::real(frame, 5)?, ShapeParts::real(frame, 6)?);
        frame.write(WritePosition::at(0), &branch)?;
        frame.write(WritePosition::at(1), &(out - (code * vref + modes)))?;
        frame.partials(&[1.0, 1.0, -code])
    }
}

/// Sets `out` HIGH in the settle phase of every time point: a settle commit (§15 S1), read by the
/// step that arrives at the next time point.
/// pins: settle=0 (GLOBAL SETTLE event); out=1 (PORT BIT, init LOW)   reaction 0: on [settle] writes [S0 {out}]
pub struct SettleSetter;
static SETTLE_SETTER: OnceLock<RawDeviceType> = OnceLock::new();

impl SettleSetter {
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(0)).initial_value(&LOW));
        let mut set = ReactionSpecification::new("set").origin(ORIGIN);
        set.triggered_by(settle);
        set.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        builder.reaction(set);
        builder.freeze().expect("the settle setter freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<SettleSetter>(&SETTLE_SETTER, "SettleSetter")
    }
}

impl DeviceImplementation for SettleSetter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SettleSetter::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SettleSetter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// Copies `src` to `dst` in the settle phase of every time point, as a settle commit: it writes
/// the final discrete state of the instant.
/// pins: settle=0 (GLOBAL SETTLE event); src=1 (PORT BIT); dst=2 (PORT BIT, init LOW)
/// reaction 0: on [settle] reads [src] writes [S0 {dst}]
pub struct SettleMirror;
static SETTLE_MIRROR: OnceLock<RawDeviceType> = OnceLock::new();

impl SettleMirror {
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
        let src = builder.discrete_pin(DiscretePinSpecification::new("src", &BIT, Linkage::port(0)));
        let dst = builder.discrete_pin(DiscretePinSpecification::new("dst", &BIT, Linkage::port(1)).initial_value(&LOW));
        let mut copy = ReactionSpecification::new("copy").origin(ORIGIN);
        copy.triggered_by(settle);
        copy.read::<u8>(Read::discrete_pin_value(src));
        copy.commit_site(CommitSiteSpecification::discrete_pin(dst, 0, 1));
        builder.reaction(copy);
        builder.freeze().expect("the settle mirror freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<SettleMirror>(&SETTLE_MIRROR, "SettleMirror")
    }
}

impl DeviceImplementation for SettleMirror {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SettleMirror::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SettleMirror, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let value = frame.read::<u8>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&value, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

//! The devices of the solver target `environment`, one type per device.

use std::cell::RefCell;
use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, F64};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read,
    ReactionSpecification, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "environment.rs";

thread_local! {
    /// `(temperature, gmin, source_scale)` as each reaction call read them.
    pub static READ: RefCell<Vec<[f64; 3]>> = const { RefCell::new(Vec::new()) };
}

/// Reads the environment.
/// pins: t=0 (GLOBAL TEMPERATURE F64); fg=1, fs=2, rt=3, rg=4, rs=5 (PORT F64);
///       start=6 (GLOBAL START); go=7 (PORT event)
/// fn 0 "env": reads [GMIN, SOURCE_SCALE] writes [fg, fs]
/// reaction 0 "env": on [start, go] reads [t, GMIN, SOURCE_SCALE] writes [S0 {rt}, S1 {rg}, S2 {rs}]
pub struct EnvironmentProbeDevice;
static PROBE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for EnvironmentProbeDevice {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, EnvironmentShapes::probe_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((EnvironmentProbeDevice, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (g, s) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &g)?;
        frame.write(WritePosition::at(1), &s)
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let read = [frame.read::<f64>(ReadPosition::at(0))?, frame.read::<f64>(ReadPosition::at(1))?, frame.read::<f64>(ReadPosition::at(2))?];
        READ.with(|reads| reads.borrow_mut().push(read));
        for (site, value) in read.into_iter().enumerate() {
            frame.commit_site(CommitSiteIndex::at(site as u32)).commit(&value, 0.0)?;
        }
        Ok(ReactionOutcome::Continue)
    }
}

/// Draws `gmin · 1e9` amperes out of `p`, `gmin` its ambient `GMIN`: into 1 kΩ, v(p) = gmin · 1e12.
/// pins: p=0 (PORT continuous);  terms: T0 FLOW{p, GROUND} "i";  fn 0: reads [p, GMIN] writes [T0]
pub struct GminLoad;
static LOAD: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for GminLoad {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, EnvironmentShapes::load_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((GminLoad, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let gmin = ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &(-gmin * 1.0e9))
    }
}

// ─── The analysis flags of an operating point (FIX-11) ──────────────────────

thread_local! {
    /// `[dc, tran, ac, noise]` as each `START` reaction of `FlagProbe` read its global pins.
    pub static FLAGS: RefCell<Vec<[bool; 4]>> = const { RefCell::new(Vec::new()) };
}

/// Reads the analysis globals in a reaction.
/// pins: dc=0, tran=1, ac=2, noise=3 (GLOBAL BIT); start=4 (GLOBAL START)
/// reaction 0 "flags": on [start] reads [dc, tran, ac, noise]
pub struct FlagProbe;
static FLAG_PROBE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for FlagProbe {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, EnvironmentShapes::flag_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((FlagProbe, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let mut read = [false; 4];
        for (position, flag) in read.iter_mut().enumerate() {
            *flag = frame.read::<u8>(ReadPosition::at(position as u32))? == 1;
        }
        FLAGS.with(|flags| flags.borrow_mut().push(read));
        Ok(ReactionOutcome::Continue)
    }
}

impl EnvironmentProbeDevice {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<EnvironmentProbeDevice>(&PROBE, "EnvProbe")
    }
}

impl FlagProbe {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<FlagProbe>(&FLAG_PROBE, "FlagProbe")
    }
}

impl GminLoad {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<GminLoad>(&LOAD, "GminLoad")
    }
}

/// The shapes the `environment` devices are built from.
pub struct EnvironmentShapes;

impl EnvironmentShapes {
    /// The shape of `EnvironmentProbeDevice`, built once and shared by every instance.
    pub fn probe_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let t = builder.discrete_pin(DiscretePinSpecification::new("t", &F64, Linkage::temperature()));
        let [fg, fs, rt, rg, rs] = [("fg", 0), ("fs", 1), ("rt", 2), ("rg", 3), ("rs", 4)]
            .map(|(name, position)| builder.discrete_pin(DiscretePinSpecification::new(name, &F64, Linkage::port(position))));
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(5)));
        let mut env = FunctionSpecification::new("env").origin(ORIGIN);
        env.read::<f64>(Read::minimum_conductance());
        env.read::<f64>(Read::source_scale());
        env.write::<f64>(Write::discrete_pin_value(fg));
        env.write::<f64>(Write::discrete_pin_value(fs));
        builder.function(env);
        let mut reaction = ReactionSpecification::new("env").origin(ORIGIN);
        reaction.triggered_by(start);
        reaction.triggered_by(go);
        reaction.read::<f64>(Read::discrete_pin_value(t));
        reaction.read::<f64>(Read::minimum_conductance());
        reaction.read::<f64>(Read::source_scale());
        for pin in [rt, rg, rs] {
            reaction.commit_site(CommitSiteSpecification::discrete_pin(pin, 0, 8));
        }
        builder.reaction(reaction);
        builder.freeze().expect("the environment probe freezes")
    }

    /// The shape of `GminLoad`, built once and shared by every instance.
    pub fn load_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground).origin(ORIGIN));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        code.read::<f64>(Read::continuous_pin_value(p));
        code.read::<f64>(Read::minimum_conductance());
        code.write::<f64>(Write::term_value(current));
        builder.function(code);
        builder.freeze().expect("the gmin load freezes")
    }

    /// The shape of `FlagProbe`, built once and shared by every instance.
    pub fn flag_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let flags = [("dc", Linkage::analysis_dc()), ("tran", Linkage::analysis_transient()), ("ac", Linkage::analysis_ac()), ("noise", Linkage::analysis_noise())]
            .map(|(name, linkage)| builder.discrete_pin(DiscretePinSpecification::new(name, &BIT, linkage)));
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()));
        let mut report = ReactionSpecification::new("flags").origin(ORIGIN);
        report.triggered_by(start);
        for pin in flags {
            report.read::<u8>(Read::discrete_pin_value(pin));
        }
        builder.reaction(report);
        builder.freeze().expect("the flag probe freezes")
    }
}

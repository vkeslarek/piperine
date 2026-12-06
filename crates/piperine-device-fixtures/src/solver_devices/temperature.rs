//! The devices of the solver target `temperature`, one type per device.

use std::sync::{Arc, OnceLock};
use piperine_abi::device::{Device, DeviceEval, Fault, DeviceValues};
use piperine_abi::raw::{ShapeCell, DEFAULT, CallModule, RawShape, cell, global, op, part, role};
use piperine_abi::layout::F64;
use piperine_abi::shape::{ShapeFunctionSpec, PinSpec, ShapeBuffer, ShapeRef, TermSpec};
use piperine_abi::thunk::module;

const ORIGIN: &str = "temperature.rs";

/// A current of `T · 1 µA` drawn out of `p` into `n`, `T` the `TEMPERATURE`
/// global.
/// pins: t=0 (GLOBAL TEMPERATURE F64); p=1, n=2 (PORT)
/// terms: T0 FLOW{p, n}; fn 0: reads [t] writes [T0], no partial (constant in the unknowns)
pub struct Thermal;
static THERMO_SHAPE: OnceLock<ShapeRef> = OnceLock::new();
static THERMO: OnceLock<CallModule> = OnceLock::new();

impl Device for Thermal {
    fn prototype() -> &'static RawShape<'static> {
        THERMO_SHAPE.get_or_init(TemperatureShapes::thermal_shape).shape()
    }
    fn create(_: &DeviceValues<'_>) -> Result<(Self, ShapeRef), Fault> {
        Ok((Thermal, Arc::clone(THERMO_SHAPE.get_or_init(TemperatureShapes::thermal_shape))))
    }
    fn eval(&self, _k: u32, cx: &mut DeviceEval) -> Result<(), Fault> {
        let t = cx.f64(0);
        cx.set(0, -t * 1.0e-6);
        Ok(())
    }
}
impl Thermal {
    /// The module of the device, built once.
    pub fn module() -> &'static CallModule {
        THERMO.get_or_init(|| module::<Thermal>("Thermo"))
    }
}

/// The shapes the `temperature` devices are built from.
pub struct TemperatureShapes;

impl TemperatureShapes {
    /// The shape of `Thermal`, built once and shared by every instance.
    pub fn thermal_shape() -> ShapeRef {
        let mut s = ShapeBuffer::new();
        s.pin(PinSpec { global: global::TEMPERATURE, ..PinSpec::discrete("t", role::GLOBAL, &F64) });
        let p = s.pin(PinSpec::continuous("p", role::PORT));
        let n = s.pin(PinSpec::continuous("n", role::PORT));
        let t0 = s.term(TermSpec { name: "i", origin: ORIGIN, op: op::FLOW, plus: p, minus: n, abstol: DEFAULT, max: DEFAULT });
        s.function(ShapeFunctionSpec {
            name: "i",
            origin: ORIGIN,
            reads: vec![ShapeCell { kind: cell::PIN, index: 0, part: part::VALUE }],
            writes: vec![ShapeCell { kind: cell::TERM, index: t0, part: part::VALUE }],
            ..ShapeFunctionSpec::default()
        });
        s.freeze()
    }
}

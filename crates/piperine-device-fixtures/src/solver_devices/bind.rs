//! The devices of the solver target `bind`, one type per device.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::{BYTE, F64};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinFlag, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const R_DEFAULT: [u8; 8] = 1.0e3_f64.to_le_bytes();

/// pins: r=0 (PARAM F64, default 1e3); a=1 (PORT, abstol 1e-9); b=2 (PORT, abstol 4e-10);
/// code=3, other=4 (PORT BYTE); temp=5 (GLOBAL TEMPERATURE); k=6 (GLOBAL NAMED);
/// i=7 (PRIVATE continuous)
/// terms: T0 FLOW{a, b}
/// fn 0 "i": reads [a, b, r, code, temp, k, i] writes [T0]   (`other` is read by no function)
pub struct BoundValuesProbe;
static MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for BoundValuesProbe {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, BindShapes::probe_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((BoundValuesProbe, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        frame.write(WritePosition::at(0), &0.0_f64)
    }
}

// ---------------------------------------------------------------------------
// One create per placement
// ---------------------------------------------------------------------------

/// The `create` calls `CreateCounter` has received in this process.
pub static CREATES: AtomicUsize = AtomicUsize::new(0);

/// pins: a=0 (PORT continuous), nothing else; counts its `create` calls.
pub struct CreateCounter;
static COUNTING_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for CreateCounter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, BindShapes::counting_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        CREATES.fetch_add(1, Ordering::SeqCst);
        Ok((CreateCounter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

impl CreateCounter {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<CreateCounter>(&COUNTING_MODULE, "counting")
    }
}

impl BoundValuesProbe {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<BoundValuesProbe>(&MODULE, "probe")
    }
}

// ---------------------------------------------------------------------------
// A kernel that reads a port
// ---------------------------------------------------------------------------

/// A convolution whose kernel reads a discrete port: what bind refuses, since a net a port
/// connects is no parameter (ABI §7.3 condition 4, Annex D "Create and bind").
/// pins: scale=0 (PORT F64); a=1, o=2 (PORT continuous)
/// terms: T0 CONVOLUTION {o, GROUND} "y" = v(a)
/// fn 0 "value": reads [a] writes [T0] partials (0←0)=1;  fn 1 "kernel": reads [T0.LAG, scale] writes
/// [T0.KERNEL];  fn 2 "steady": reads [scale] writes [T0.STEADY];  fn 3 "response": reads [FREQ] writes
/// [T0.RESPONSE]
pub struct PortKernel;
static PORT_KERNEL_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for PortKernel {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, BindShapes::port_kernel_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((PortKernel, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => {
                frame.write(WritePosition::at(0), &frame.read::<f64>(ReadPosition::at(0))?)?;
                frame.partials(&[1.0])
            }
            3 => frame.write(WritePosition::at(0), &[1.0_f64, 0.0]),
            _ => frame.write(WritePosition::at(0), &0.0_f64),
        }
    }
}

impl PortKernel {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<PortKernel>(&PORT_KERNEL_MODULE, "port_kernel")
    }
}

/// The shapes the `bind` devices are built from.
pub struct BindShapes;

impl BindShapes {
    /// The shape of `BoundValuesProbe`, built once and shared by every instance.
    pub fn probe_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = ShapeParts::real_parameter(&mut builder, "r", Some(&R_DEFAULT));
        let a = builder.continuous_pin(ContinuousPinSpecification::new("a", Linkage::port(0)).potential_tolerance(1.0e-9));
        let b = builder.continuous_pin(ContinuousPinSpecification::new("b", Linkage::port(1)).potential_tolerance(4.0e-10));
        let code = builder.discrete_pin(DiscretePinSpecification::new("code", &BYTE, Linkage::port(2)));
        builder.discrete_pin(DiscretePinSpecification::new("other", &BYTE, Linkage::port(3)));
        let temp = builder.discrete_pin(DiscretePinSpecification::new("temp", &F64, Linkage::temperature()));
        let k = builder.discrete_pin(DiscretePinSpecification::new("k", &F64, Linkage::session_parameter()));
        let i = builder.continuous_pin(ContinuousPinSpecification::new("i", Linkage::private()));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(a), TermEnd::Pin(b)).origin("bind.rs"));
        let mut code_function = FunctionSpecification::new("i");
        code_function.read::<f64>(Read::continuous_pin_value(a));
        code_function.read::<f64>(Read::continuous_pin_value(b));
        code_function.read::<f64>(Read::discrete_pin_value(r));
        code_function.read::<u8>(Read::discrete_pin_value(code));
        code_function.read::<f64>(Read::discrete_pin_value(temp));
        code_function.read::<f64>(Read::discrete_pin_value(k));
        code_function.read::<f64>(Read::continuous_pin_value(i));
        code_function.write::<f64>(Write::term_value(current));
        builder.function(code_function);
        builder.freeze().expect("the bound-values probe freezes")
    }

    /// The shape of `PortKernel`, built once and shared by every instance.
    pub fn port_kernel_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let scale = builder.discrete_pin(DiscretePinSpecification::new("scale", &F64, Linkage::port(0)));
        let a = builder.continuous_pin(ContinuousPinSpecification::new("a", Linkage::port(1)));
        let o = builder.continuous_pin(ContinuousPinSpecification::new("o", Linkage::port(2)));
        let y = builder.term(TermSpecification::new("y", TermOperator::Convolution, TermEnd::Pin(o), TermEnd::Ground).origin("bind.rs:port_kernel"));
        let mut value = FunctionSpecification::new("value");
        let read = value.read::<f64>(Read::continuous_pin_value(a));
        let write = value.write::<f64>(Write::term_value(y));
        value.partial(write, read);
        builder.function(value);
        let mut kernel = FunctionSpecification::new("kernel");
        kernel.read::<f64>(Read::term_kernel_lag(y));
        kernel.read::<f64>(Read::discrete_pin_value(scale));
        kernel.write::<f64>(Write::term_kernel_value(y));
        builder.function(kernel);
        let mut steady = FunctionSpecification::new("steady");
        steady.read::<f64>(Read::discrete_pin_value(scale));
        steady.write::<f64>(Write::term_steady_gain(y));
        builder.function(steady);
        let mut response = FunctionSpecification::new("response");
        response.read::<f64>(Read::frequency());
        response.write::<[f64; 2]>(Write::term_response(y));
        builder.function(response);
        builder.freeze().expect("the port kernel freezes")
    }

    /// The shape of `CreateCounter`, built once and shared by every instance.
    pub fn counting_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("a", Linkage::port(0)));
        builder.freeze().expect("the create counter freezes")
    }
}

/// Pins that say something of the net they are on, and no code.
/// pins: branch=0 (PRIVATE continuous, potential tolerance 1e-3, flow tolerance 1e-15); port=1 (PORT continuous, flow tolerance 2e-14);
/// silent=0 (PORT BYTE); structural=1 (PORT BYTE, STRUCTURAL, starts at 7); untracked=2 (PORT BYTE, UNTRACKED, starts at 9);
/// relaxed=3 (PORT BYTE, RELAXED_LOOP_ALLOWED)
pub struct NetPins;

impl NetPins {
    /// The shape of `NetPins`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("branch", Linkage::private()).potential_tolerance(1e-3).flow_tolerance(1e-15));
        builder.continuous_pin(ContinuousPinSpecification::new("port", Linkage::port(0)).flow_tolerance(2e-14));
        let byte = |name, position| DiscretePinSpecification::new(name, &BYTE, Linkage::port(position));
        builder.discrete_pin(byte("silent", 1));
        builder.discrete_pin(byte("structural", 2).flag(DiscretePinFlag::Structural).initial_value(&[7]));
        builder.discrete_pin(byte("untracked", 3).flag(DiscretePinFlag::Untracked).initial_value(&[9]));
        builder.discrete_pin(byte("relaxed", 4).flag(DiscretePinFlag::RelaxedLoopAllowed));
        builder.freeze().expect("the shape of the net pins freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        ShapeParts::module_of::<NetPins>(&MODULE, "net_pins")
    }
}

impl DeviceImplementation for NetPins {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, NetPins::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((NetPins, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

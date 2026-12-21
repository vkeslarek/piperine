//! The hand-written cosim device of `McuIo`'s interface: one factory per `McuIoDifference`, so one Rust type serves the
//! device of `McuIo`'s shape and every mismatch device. In a transient its reaction `run` commits one serial record,
//! `ready`, at the instant it runs; outside a transient it commits nothing. It never commits a port.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceFactory, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::TextLeaf;
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::SharedShape;
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex};

use crate::mcu_io_shape::{McuIoDifference, McuIoPins, McuIoShape, SERIAL_CAPACITY};

/// The text of the one serial record the device commits in a transient.
pub const READY_LINE: &str = "ready";

/// The factory of the device that carries one `McuIoDifference`: its shape, built once.
pub struct CosimDevice {
    /// The difference from `McuIo`'s shape.
    difference: McuIoDifference,
    /// The shape and the positions its reaction uses, built at the first use.
    shape: OnceLock<(SharedShape, McuIoPins)>,
}

/// One factory per difference, in the order of `McuIoDifference::ALL`.
static DEVICES: [CosimDevice; 11] = [
    CosimDevice::of(McuIoDifference::ALL[0]),
    CosimDevice::of(McuIoDifference::ALL[1]),
    CosimDevice::of(McuIoDifference::ALL[2]),
    CosimDevice::of(McuIoDifference::ALL[3]),
    CosimDevice::of(McuIoDifference::ALL[4]),
    CosimDevice::of(McuIoDifference::ALL[5]),
    CosimDevice::of(McuIoDifference::ALL[6]),
    CosimDevice::of(McuIoDifference::ALL[7]),
    CosimDevice::of(McuIoDifference::ALL[8]),
    CosimDevice::of(McuIoDifference::ALL[9]),
    CosimDevice::of(McuIoDifference::ALL[10]),
];

impl CosimDevice {
    /// The factory of `difference`, its shape not built yet.
    const fn of(difference: McuIoDifference) -> CosimDevice {
        CosimDevice { difference, shape: OnceLock::new() }
    }

    /// The device type that carries `difference`, named `difference.device_name()`.
    pub fn device_type(difference: McuIoDifference) -> RawDeviceType {
        let factory = DEVICES.iter().find(|device| device.difference == difference)
            .unwrap_or_else(|| panic!("the difference {} has no device in DEVICES", difference.device_name()));
        RawDeviceType::made_by(difference.device_name(), factory)
    }

    /// The shape and the positions of its reaction, built once.
    fn built(&self) -> &(SharedShape, McuIoPins) {
        self.shape.get_or_init(|| McuIoShape::frozen(self.difference))
    }
}

/// An instance: the positions its reaction uses.
pub struct CosimInstance {
    /// The read of `transient` and the commit site on `serial`.
    pins: McuIoPins,
}

impl DeviceFactory for CosimDevice {
    type Instance = CosimInstance;

    fn default_shape(&self) -> &SharedShape {
        &self.built().0
    }

    fn create(&self, _values: &ParameterValues<'_>) -> Result<(CosimInstance, SharedShape), Fault> {
        let (shape, pins) = self.built();
        Ok((CosimInstance { pins: *pins }, shape.clone()))
    }

    fn evaluate(_instance: &CosimInstance, function: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Err(Fault::unknown_function(function))
    }

    fn react(instance: &CosimInstance, _reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        if frame.read::<u8>(instance.pins.transient)? != 0 {
            let record = TextLeaf::written(READY_LINE, SERIAL_CAPACITY as usize);
            frame.commit_site(instance.pins.serial).commit_bytes_at(0, &record, 0.0)?;
        }
        Ok(ReactionOutcome::Continue)
    }
}

//! The interface shape of an external body (Part III §8.5.11): the pins a foreign device must offer for the body, laid
//! out by the rules every body's pins follow (`PinLayout`, `ArrayPin`). Its params come first, as `PARAMETER` pins in
//! declaration order; then one `PORT` discrete pin per carrier, in port order, with its layout, element count and
//! initial value. It has no terms, functions or reactions: the device brings its own. The ABI records no direction,
//! so the plan keeps each port's beside the shape.

use piperine_ir::{Body, CarrierRole};

use super::BodyPlan;
use super::builder::BodyPlanBuilder;
use crate::error::PlanError;
use crate::gradient::BodyGradientReads;

/// Which way a port of an external body carries its value, seen from the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterfaceDirection {
    /// The device reads the port (an `in` port): no reaction of the device commits it.
    In,
    /// The device writes the port (an `out` port): some reaction of the device commits it.
    Out,
}

/// One port of an interface shape: its `PORT` position and its direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InterfacePort {
    /// The port position of its pin (the connection number of its `PORT` linkage).
    pub position: u32,
    /// Which way it carries its value.
    pub direction: InterfaceDirection,
}

impl BodyPlan {
    /// The interface shape of the external body `body`, with the direction of each port; an error for a body that is not
    /// external, or whose carrier is not an `in` or `out` port.
    pub fn interface(body: Body<'_>) -> Result<BodyPlan, PlanError> {
        if body.external().is_none() {
            return Err(PlanError::new(body.name(), "only an external body has an interface shape".to_string()));
        }
        let ports = Self::interface_ports_of(body)?;
        BodyPlanBuilder::new(body, &BodyGradientReads::default())?.interface(ports)
    }

    /// The position and direction of each port of the interface, in port order; empty for a plan that is not an
    /// interface.
    pub fn interface_ports(&self) -> &[InterfacePort] {
        &self.ports
    }

    /// The port of each carrier of `body`, in carrier order: every carrier of an external body is a port.
    fn interface_ports_of(body: Body<'_>) -> Result<Vec<InterfacePort>, PlanError> {
        body.carriers()
            .iter()
            .enumerate()
            .map(|(position, carrier)| {
                let direction = match carrier.role {
                    CarrierRole::In => InterfaceDirection::In,
                    CarrierRole::Out => InterfaceDirection::Out,
                    _ => return Err(PlanError::new(body.name(), format!("carrier {} of an external body is not an `in` or `out` port", carrier.name))),
                };
                Ok(InterfacePort { position: position as u32, direction })
            })
            .collect()
    }
}

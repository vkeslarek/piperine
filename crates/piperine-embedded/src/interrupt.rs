//! Interrupts, which `embedded-hal` 1.0 leaves out: a cause, and the function of the firmware it calls.
//!
//! A handler is a plain `fn`, so it reaches the firmware's state through a `static` behind a critical section, as on a
//! chip.

use crate::configuration::Edge;
use crate::description::{AdcPin, BusId, PinId, PortId, TimerId};
use crate::power_pwm::TriggerSource;

/// The cause of an interrupt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InterruptSource {
    /// An edge of a pin.
    Pin(PinId, Edge),
    /// The end of a timer's period.
    Timer(TimerId),
    /// An instant of a PWM's period.
    Pwm(TriggerSource),
    /// The break input of a power PWM tripped.
    Break(TimerId),
    /// A capture channel latched an edge.
    Capture(TimerId),
    /// An ADC input has a new code.
    Adc(AdcPin),
    /// An I2C or SPI transaction ended, or a target port was addressed.
    Bus(BusId),
    /// A serial port or a CAN controller received something.
    Received(PortId),
    /// A serial port or a CAN controller has sent all it had.
    Sent(PortId),
    /// The calendar reached its alarm.
    Alarm,
}

/// The handlers of a chip's interrupts.
pub trait InterruptTable {
    /// Sets the handler of `source`, which replaces the one before; the source stays as it was, enabled or not.
    fn on(&mut self, source: InterruptSource, handler: fn(InterruptSource));

    /// Lets `source` call its handler.
    fn enable(&mut self, source: InterruptSource);

    /// Stops `source` from calling its handler; a cause that waits to be served is dropped.
    fn disable(&mut self, source: InterruptSource);
}

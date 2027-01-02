#![no_std]
use embedded_hal_bus::spi::ExclusiveDevice;
use piperine_embedded::bus::{SpiConfig, SpiPins};
use piperine_embedded::hal::spi::MODE_0;
use piperine_embedded::{Chip, Hertz, Level, PinId, ProvidesGpio, ProvidesSpi};
/// Where the memory is.
pub struct Wiring {
    /// The bus.
    pub flash: SpiPins,
    /// The select pin.
    pub flash_select: PinId,
}
/// The listing.
pub fn reach<C: ProvidesSpi + ProvidesGpio>(mut chip: C, wiring: Wiring) {
let bus = chip.spi(wiring.flash, &SpiConfig::default().with_mode(MODE_0).with_frequency(Hertz::mega(8))).expect("the SPI bus");
let select = chip.output(wiring.flash_select, Level::High).expect("the select pin");
let device = ExclusiveDevice::new(bus, select, chip.delay()).expect("the select pin goes high");
let _ = device;
}

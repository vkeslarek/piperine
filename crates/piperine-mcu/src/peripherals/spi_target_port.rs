//! The target side of SPI in Rust: a simulated chip that is a peripheral of another.

use piperine_embedded::bus::{SpiConfig, SpiPins};
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::{BusId, PinId};
use piperine_embedded::interrupt::InterruptSource;

use crate::drivers::DriverHandle;
use crate::peripheral::{Attention, PadIndex, Peripheral, PeripheralBus};
use crate::peripherals::spi_controller::SpiPads;
use crate::simulated::Simulated;

/// A target selected by its own pad. The names of the pads are the controller's: it drives `miso` while selected.
pub struct SpiTargetPort;

impl SpiTargetPort {
    /// The target on `pads`, selected while `select` is low; the mode and the bit order are those of `config`.
    pub fn new(_bus: BusId, _pads: SpiPads, _select: PadIndex, _config: &SpiConfig) -> SpiTargetPort {
        panic!("not built yet (mcu-toolkit T39): the target side of SPI")
    }

    /// The bytes of the next selection, 0 past them.
    pub fn reply(&mut self, _bytes: Vec<u8>) {
        panic!("not built yet (mcu-toolkit T39): the reply of an SPI target")
    }

    /// Whether a selection has ended.
    pub fn is_done(&self) -> bool {
        panic!("not built yet (mcu-toolkit T39): the end of a selection")
    }

    /// Takes the bytes received in the oldest selection that ended.
    pub fn take(&mut self) -> Option<Vec<u8>> {
        panic!("not built yet (mcu-toolkit T39): the bytes of a selection")
    }

    /// The interrupt raised at the end of a selection.
    pub fn source(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T39): the interrupt of an SPI target")
    }
}

impl Peripheral for SpiTargetPort {
    /// Follows the clock while selected, and gives or takes the bits.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T39): the bits of an SPI target")
    }
}

impl Simulated {
    /// Takes the bus and the pins of `pins` as a target that `select`, low, selects.
    pub fn spi_target(&mut self, _pins: SpiPins, _select: PinId, _config: &SpiConfig) -> Result<DriverHandle<SpiTargetPort>, ConfigError> {
        panic!("not built yet (mcu-toolkit T39): the target side of SPI")
    }
}

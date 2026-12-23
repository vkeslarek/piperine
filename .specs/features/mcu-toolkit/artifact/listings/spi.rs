// Uma flash SPI com o driver w25q32jv 0.5.1 (SpiDevice + dois OutputPin) e o CS pelo embedded-hal-bus.
use embedded_hal_bus::spi::ExclusiveDevice;
use embedded_piperine::bus::{SpiConfig, SpiPins};
use embedded_piperine::hal::spi::MODE_0;
use w25q32jv::W25q32jv;

let bus = chip.spi(wiring.flash, &SpiConfig::default().with_mode(MODE_0).with_frequency(Hertz::mega(8)))?;
let chip_select = chip.output(wiring.flash_select, Level::High)?;
let device = ExclusiveDevice::new(bus, chip_select, chip.delay()).expect("o CS sobe");
let hold = chip.output(wiring.flash_hold, Level::High)?;
let write_protect = chip.output(wiring.flash_protect, Level::High)?;
let mut flash = W25q32jv::new(device, hold, write_protect).expect("os dois pinos sobem");
let id = flash.device_id().expect("a flash responde");     // [u8; 8] lido da flash modelada, no modo 0

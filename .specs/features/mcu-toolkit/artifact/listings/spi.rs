// Uma flash SPI com o driver w25q32jv 0.5.1 (SpiDevice + dois OutputPin) e o CS pelo embedded-hal-bus.
use embedded_hal_bus::spi::ExclusiveDevice;
use piperine_mcu::spi::SpiConfig;
use embedded_hal::spi::MODE_0;
use w25q32jv::W25q32jv;

let bus = mcu.spi(0, mcu.pad(18), mcu.pad(23), mcu.pad(19), SpiConfig::new(MODE_0).frequency_hz(8_000_000));
let chip_select = mcu.pad(15).into_push_pull_output();
let device = ExclusiveDevice::new(bus, chip_select, mcu.delay()).expect("o CS sobe");
let hold = mcu.pad(13).into_push_pull_output();
let write_protect = mcu.pad(14).into_push_pull_output();
let mut flash = W25q32jv::new(device, hold, write_protect).expect("os dois pinos sobem");
let id = flash.device_id().expect("a flash responde");     // [u8; 8] lido da flash modelada, no modo 0

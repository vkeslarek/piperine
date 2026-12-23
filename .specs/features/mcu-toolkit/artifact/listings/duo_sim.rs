// sim/src/lib.rs -- o alvo simulador
use embedded_piperine::ChipDescription;
use embedded_piperine_esp32::description::ESP32_WROOM_32E;
use fonte_firmware::Supply;
use fonte_firmware::boards::Wiring;
use piperine_mcu::{Simulated, SimulatedFirmware};

pub struct Fonte;

impl SimulatedFirmware for Fonte {
    /// O chip simulado toma a forma do módulo real: mesmos pinos, mesmas contagens, mesmos limites.
    const DESCRIPTION: &'static ChipDescription = &ESP32_WROOM_32E;

    fn run(chip: Simulated) -> ! {
        Supply::run(chip, &Wiring::BENCH_SUPPLY)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const piperine_mcu::piperine_abi::raw::RawLibrary {
    Simulated::export::<Fonte>()
}

// esp32/src/main.rs -- o alvo real
#![no_std]
#![no_main]

use embedded_piperine_esp32::Esp32;
use fonte_firmware::Supply;
use fonte_firmware::boards::Wiring;

#[esp_hal::main]
fn main() -> ! {
    let chip = Esp32::take(esp_hal::init(esp_hal::Config::default()));
    Supply::run(chip, &Wiring::BENCH_SUPPLY)          // a MESMA chamada do simulador
}
// Faltam aqui as duas coisas que o modelo de projeto do esp-hal (esp-generate) põe em todo binário:
// o panic handler e o descritor do app. Não mudam com o firmware.

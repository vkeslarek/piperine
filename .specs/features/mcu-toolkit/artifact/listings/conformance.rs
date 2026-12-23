// A suíte de conformidade é um firmware genérico: roda no simulador e na placa.
use embedded_piperine::conformance::{Jig, Suite};

// No simulador (cargo test): o jig é uma placa MSL com os jumpers da suíte.
impl SimulatedFirmware for Conformance {
    const DESCRIPTION: &'static ChipDescription = &ESP32_WROOM_32E;
    fn run(chip: Simulated) -> ! {
        Suite::run(chip, &Jig::ESP32_WROOM_32E)
    }
}

// Na placa (binário do crate de suporte): os mesmos jumpers com fios, e as linhas saem na serial.
#[esp_hal::main]
fn main() -> ! {
    Suite::run(Esp32::take(esp_hal::init(esp_hal::Config::default())), &Jig::ESP32_WROOM_32E)
}

// O que as duas imprimem:
//   PASS gpio.output_reads_back        GPIO18 -> GPIO35
//   PASS power_pwm.frequency           200000 Hz medido por captura em GPIO35, dentro de 1 contagem
//   PASS power_pwm.dead_time           50 ns pedidos; par nunca ativo ao mesmo tempo
//   PASS adc.dac_loopback              DAC 25 -> ADC 34, dentro de 2 LSB + erro declarado
//   FAIL uart.loopback: nada recebido em 10 ms (jumper GPIO17 -> GPIO16 ausente?)

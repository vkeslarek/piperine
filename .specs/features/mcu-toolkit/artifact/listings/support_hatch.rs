// A saída de emergência: o periférico que o piperine-embedded não cobre, pelo HAL do próprio chip.
// Este trecho nomeia o chip, então deixa de ser portátil, e o tipo diz isso.
impl Supply {
    pub fn touch_wakeup(chip: &mut piperine_embedded_esp32::Esp32) {
        let native = chip.native();                    // &mut esp_hal::peripherals::Peripherals
        // ... o que o esp-hal oferecer para o periférico de toque, direto ...
    }
}

// No simulador, a mesma porta dá o registro de periféricos do núcleo: um periférico seu,
// escrito contra o trait `Peripheral` (seção 9), entra por aqui.

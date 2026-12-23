// embedded-piperine-esp32/src/description.rs -- dados. Nenhuma dependência além do embedded-piperine.
use embedded_piperine::description::*;

/// ESP32-WROOM-32E. Números da folha de dados do módulo e do chip (versões citadas na documentação
/// do crate quando ele for escrito; os valores abaixo são o formato, não a transcrição conferida).
pub const ESP32_WROOM_32E: ChipDescription = ChipDescription {
    name: "ESP32-WROOM-32E",
    package: "module-38",
    architecture: Architecture::Xtensa,
    pins: &[
        PinDescription { id: PinId(16), name: "GPIO16", bank: Bank::VDD_3V3, functions: &[Input, Output, OpenDrain, Any] },
        PinDescription { id: PinId(17), name: "GPIO17", bank: Bank::VDD_3V3, functions: &[Input, Output, OpenDrain, Any] },
        PinDescription { id: PinId(25), name: "GPIO25", bank: Bank::VDD_3V3, functions: &[Input, Output, OpenDrain, Any, Dac { channel: 0 }] },
        PinDescription { id: PinId(34), name: "GPIO34", bank: Bank::VDD_3V3, functions: &[Input, Adc { converter: 0, channel: 6 }] },
        // ... um por pino do módulo
    ],
    clocks: Clocks { core: Hertz::mega(240), power_timer: Hertz::mega(160), bus: Hertz::mega(80) },
    peripherals: PeripheralCounts { power_timers: 6, i2c: 2, spi: 2, uart: 3, can: 1, adc_converters: 2, dac_channels: 2, .. },
    adc: AdcLimits { bits: 12, minimum_sample_time_ns: 0, maximum_rate: Hertz::kilo(0) },   // a medir / da folha de dados
    limits: Limits { flash_bytes: 4 * 1024 * 1024, ram_bytes: 0, stack_bytes: 0 },          // RAM e pilha: da folha de dados e do linker
    costs: CostTable::UNCALIBRATED,
};

// embedded-piperine traz o padrão: 64 pinos, toda função em todo pino, sem limite.
// pub const GENERIC: ChipDescription = ...;

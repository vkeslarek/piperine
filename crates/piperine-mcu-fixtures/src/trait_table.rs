//! `TraitTable`: the one list of the traits a driver may ask for and the simulated handle that has each, read by the test
//! of the Rust side and by the documentation.

/// One trait and the handle that has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraitRow {
    /// The crate and its version, as `embedded-hal 1.0.0`.
    pub library: &'static str,
    /// The trait, as `i2c::I2c<TenBitAddress>`: its module in the crate and its name.
    pub capability: &'static str,
    /// The handle of `piperine-mcu`.
    pub handle: &'static str,
    /// The test that holds what the trait promises on that handle.
    pub contract_test: &'static str,
}

/// The table.
pub struct TraitTable;

impl TraitTable {
    /// The traits of the crates that no handle has, each with why. The error traits (`Error`, `ErrorType`) and the
    /// address mode of I2C are not abilities of a chip: they come with the trait that uses them.
    pub const LEFT_OUT: [(&'static str, &'static str); 4] = [
        ("Seek", "a serial line has no position"),
        ("Error", "the error of another trait, implemented beside it"),
        ("ErrorType", "names the error of another trait, implemented beside it"),
        ("AddressMode", "sealed by `embedded-hal`: the two address widths of `I2c`"),
    ];

    /// Every row, in the order of the crates.
    pub fn rows() -> &'static [TraitRow] {
        &ROWS
    }
}

/// The rows.
static ROWS: [TraitRow; 37] = [
    TraitRow { library: "embedded-hal 1.0.0", capability: "delay::DelayNs", handle: "SimulatedDelay", contract_test: "a_call_costs_what_its_kind_costs" },
    TraitRow { library: "embedded-hal 1.0.0", capability: "digital::InputPin", handle: "SimulatedInput", contract_test: "a_level_never_decided_is_the_error_unknown" },
    TraitRow { library: "embedded-hal 1.0.0", capability: "digital::OutputPin", handle: "SimulatedOutput", contract_test: "a_push_pull_pad_is_a_supply_behind_ron_over_its_own_vss" },
    TraitRow { library: "embedded-hal 1.0.0", capability: "digital::StatefulOutputPin", handle: "SimulatedOutput", contract_test: "a_push_pull_pad_is_a_supply_behind_ron_over_its_own_vss" },
    TraitRow { library: "embedded-hal 1.0.0", capability: "i2c::I2c<SevenBitAddress>", handle: "SimulatedI2c", contract_test: "an_i2c_transaction_is_the_waveform_of_its_contract" },
    TraitRow { library: "embedded-hal 1.0.0", capability: "i2c::I2c<TenBitAddress>", handle: "SimulatedI2c", contract_test: "a_ten_bit_address_is_two_bytes" },
    TraitRow { library: "embedded-hal 1.0.0", capability: "pwm::SetDutyCycle", handle: "SimulatedPwm", contract_test: "a_duty_lands_at_the_boundary_and_the_phase_stays" },
    TraitRow { library: "embedded-hal 1.0.0", capability: "spi::SpiBus<u8>", handle: "SimulatedSpi", contract_test: "each_spi_mode_clocks_and_samples_at_its_edges" },
    TraitRow { library: "embedded-hal 1.0.0", capability: "spi::SpiBus<u16>", handle: "SimulatedSpi", contract_test: "each_spi_mode_clocks_and_samples_at_its_edges" },
    TraitRow { library: "embedded-hal 1.0.0", capability: "spi::SpiDevice", handle: "SimulatedSpiDevice", contract_test: "a_device_transaction_deselects_also_after_a_failure" },
    TraitRow { library: "embedded-hal-async 1.0.0", capability: "delay::DelayNs", handle: "SimulatedDelay", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-hal-async 1.0.0", capability: "digital::Wait", handle: "SimulatedInput", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-hal-async 1.0.0", capability: "i2c::I2c", handle: "SimulatedI2c", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-hal-async 1.0.0", capability: "spi::SpiBus", handle: "SimulatedSpi", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-hal-async 1.0.0", capability: "spi::SpiDevice", handle: "SimulatedSpiDevice", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-hal-nb 1.0.0", capability: "serial::Read", handle: "SimulatedUart", contract_test: "a_polled_call_would_block_and_costs_a_poll" },
    TraitRow { library: "embedded-hal-nb 1.0.0", capability: "serial::Write", handle: "SimulatedUart", contract_test: "a_polled_call_would_block_and_costs_a_poll" },
    TraitRow { library: "embedded-hal-nb 1.0.0", capability: "spi::FullDuplex", handle: "SimulatedSpi", contract_test: "a_polled_call_would_block_and_costs_a_poll" },
    TraitRow { library: "embedded-io 0.7.1", capability: "Read", handle: "SimulatedUart", contract_test: "the_uart_speaks_every_serial_trait" },
    TraitRow { library: "embedded-io 0.7.1", capability: "BufRead", handle: "SimulatedUart", contract_test: "the_uart_speaks_every_serial_trait" },
    TraitRow { library: "embedded-io 0.7.1", capability: "Write", handle: "SimulatedUart", contract_test: "the_uart_speaks_every_serial_trait" },
    TraitRow { library: "embedded-io 0.7.1", capability: "ReadReady", handle: "SimulatedUart", contract_test: "the_uart_speaks_every_serial_trait" },
    TraitRow { library: "embedded-io 0.7.1", capability: "WriteReady", handle: "SimulatedUart", contract_test: "the_uart_speaks_every_serial_trait" },
    TraitRow { library: "embedded-io 0.6.1", capability: "Read", handle: "SimulatedUart", contract_test: "the_uart_speaks_every_serial_trait" },
    TraitRow { library: "embedded-io 0.6.1", capability: "BufRead", handle: "SimulatedUart", contract_test: "the_uart_speaks_every_serial_trait" },
    TraitRow { library: "embedded-io 0.6.1", capability: "Write", handle: "SimulatedUart", contract_test: "the_uart_speaks_every_serial_trait" },
    TraitRow { library: "embedded-io 0.6.1", capability: "ReadReady", handle: "SimulatedUart", contract_test: "the_uart_speaks_every_serial_trait" },
    TraitRow { library: "embedded-io 0.6.1", capability: "WriteReady", handle: "SimulatedUart", contract_test: "the_uart_speaks_every_serial_trait" },
    TraitRow { library: "embedded-io-async 0.7.0", capability: "Read", handle: "SimulatedUart", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-io-async 0.7.0", capability: "BufRead", handle: "SimulatedUart", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-io-async 0.7.0", capability: "Write", handle: "SimulatedUart", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-io-async 0.6.1", capability: "Read", handle: "SimulatedUart", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-io-async 0.6.1", capability: "BufRead", handle: "SimulatedUart", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-io-async 0.6.1", capability: "Write", handle: "SimulatedUart", contract_test: "every_async_trait_runs_on_the_same_handles" },
    TraitRow { library: "embedded-can 0.4.1", capability: "Frame", handle: "CanFrame", contract_test: "a_can_frame_of_each_kind_goes_through" },
    TraitRow { library: "embedded-can 0.4.1", capability: "blocking::Can", handle: "SimulatedCan", contract_test: "a_can_frame_of_each_kind_goes_through" },
    TraitRow { library: "embedded-can 0.4.1", capability: "nb::Can", handle: "SimulatedCan", contract_test: "a_can_frame_of_each_kind_goes_through" },
];

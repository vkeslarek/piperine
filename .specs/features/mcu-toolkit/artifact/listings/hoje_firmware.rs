// crates/piperine-mcu-fixtures/src/firmwares.rs
/// Each 1 ms: toggles GPIO 0, reads GPIO 1 and ADC 0 and prints `gpio1=<0|1|x> adc0=<code>`.
pub struct InputReport {
    /// GPIO 0, toggled each pass.
    toggled: OutputPin,
    /// GPIO 1, pulled down.
    button: InputPin,
    /// ADC channel 0.
    adc: AdcChannel,
    /// The serial line.
    serial: Serial,
}

impl Firmware for InputReport {
    fn setup(mcu: &mut Mcu) -> InputReport {
        InputReport { toggled: mcu.output(0), button: mcu.input(1, Pull::Down), adc: mcu.adc(0), serial: mcu.serial() }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        self.toggled.toggle().expect("a toggle cannot fail");
        let level = match self.button.is_high() {
            Ok(high) => if high { "1" } else { "0" },
            Err(_) => "x",
        };
        let code = self.adc.read().expect("the ADC answers a code in range");
        writeln!(self.serial, "gpio1={level} adc0={code}").expect("a serial line is written");
        mcu.delay_ms(1);
    }
}

// crates/piperine-mcu-fixtures/examples/mcu_reader.rs
/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    InputReport::export()
}

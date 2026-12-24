//! `BenchDesigns`: the MSL sources of the designs the end-to-end tests run on a firmware library, one copy read by the
//! integrated suite (`tests/integrated/mcu_cosim.rs`) and the CLI's tests (`crates/piperine-cli/tests/commands/cosim.rs`).

use crate::fixture_library::McuFixtureLibrary;

/// The designs of the end-to-end tests of a firmware with its circuit.
pub struct BenchDesigns;

impl BenchDesigns {
    /// The reader bench: `Mcu` running `mcu_reader` (built on the first call), a square wave of period 5 ms (high
    /// from 2.5 ms) behind 1 kΩ on GPIO 1, and ADC channel 2 on a divider of 10 kΩ
    /// from the 3.3 V supply and 20 kΩ to ground, the supply its reference. The
    /// top is `Top`; the firmware instance is `Top.mcu.core`.
    pub fn reader() -> String {
        format!(
            "use std::mcu::{{Mcu, McuIo}};\n\
             module Resistor(p: Electrical, n: Electrical) {{ r: f64; }}\n\
             analog for Resistor {{ i(p, n) +> v(p, n) / r; }}\n\
             module Supply(p: Electrical) {{ volts: f64; }}\n\
             analog for Supply {{ v(p) +> volts; }}\n\
             module Square(p: Electrical) {{ half: f64; high: f64; signal up: Bit = false; }}\n\
             digital for Square {{ on every(half, half) {{ up <- !up; }} }}\n\
             analog for Square {{ v(p) +> if up {{ high }} else {{ 0.0 }}; }}\n\
             #[link(\"{}\")]\nextern \"cosim\" module Reader(io: McuIo) {{}}\n\
             module Top() {{\n    signal gpio: [Electrical; 18];\n    signal adc: [Electrical; 4];\n    signal dac: [Electrical; 2];\n    \
             signal vdd: Electrical;\n    signal wave: Electrical;\n    let supply = Supply(vdd) {{ volts: 3.3 }};\n    \
             let mcu = Mcu(gpio, adc, dac, vdd, vdd, gnd) {{ firmware: Reader }};\n    \
             let square = Square(wave) {{ half: 2.5m, high: 3.3 }};\n    let feed = Resistor(wave, gpio[1]) {{ r: 1k }};\n    \
             let upper = Resistor(vdd, adc[2]) {{ r: 10k }};\n    let lower = Resistor(adc[2], gnd) {{ r: 20k }};\n}}\n",
            McuFixtureLibrary::path(McuFixtureLibrary::READER).display()
        )
    }
}

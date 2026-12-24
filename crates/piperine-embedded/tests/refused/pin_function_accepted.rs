//! The twin of `pin_function_refused.rs`: the same wiring constant on a pin that has the DAC.

use piperine_embedded::{ChipDescription, DacPin};

/// The chip of the board: 18 pins, ADC inputs on pins 0 to 3, DAC outputs on pins 16 and 17.
pub const CHIP: ChipDescription = ChipDescription::generic(18, 4, 2);

/// The line of the refused build.
pub const OUTPUT: DacPin = CHIP.dac_pin(16);

//! A wiring constant that asks a pin for a function it lacks: pin 3 of this chip has no DAC.

use piperine_embedded::{ChipDescription, DacPin};

/// The chip of the board: 18 pins, ADC inputs on pins 0 to 3, DAC outputs on pins 16 and 17.
pub const CHIP: ChipDescription = ChipDescription::generic(18, 4, 2);

/// The line the build stops at.
pub const OUTPUT: DacPin = CHIP.dac_pin(3);

//! The DAC: a code is an output of the firmware time.

use std::fmt;
use std::rc::Rc;

use piperine_embedded::chip::{Chip, ProvidesDac};
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::dac::{AnalogOutput, DacConfig};
use piperine_embedded::description::DacPin;

use crate::clock::FirmwareClock;
use crate::simulated::{Claim, Simulated};
use crate::tick::CallKind;

/// A code over the range of the DAC; the output kept its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeOutOfRange {
    /// The code.
    pub code: u16,
    /// The greatest code.
    pub max_code: u16,
}

impl fmt::Display for CodeOutOfRange {
    /// Names the code and the range.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the DAC code {} is out of the range 0..={}", self.code, self.max_code)
    }
}

impl std::error::Error for CodeOutOfRange {}

/// One output of the DAC.
pub struct SimulatedDac {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
    /// The channel.
    channel: usize,
    /// The greatest code.
    max_code: u16,
}

impl SimulatedDac {
    /// The bit of the channel's word that puts the output on its pad; a channel nobody took is off it.
    const ON_ITS_PAD: u32 = 1 << 31;

    /// Commits `code` at the firmware time, a call of the kind register.
    fn set(&self, code: u16) {
        self.clock.on_bus(|bus| bus.output(self.channel, SimulatedDac::ON_ITS_PAD | u32::from(code), bus.now()));
        self.clock.call(CallKind::Register);
    }
}

impl AnalogOutput for SimulatedDac {
    type Error = CodeOutOfRange;

    /// Sets the output to `code` at the firmware time, a call of the kind register. A code over the range is the error,
    /// and nothing is written.
    fn write(&mut self, code: u16) -> Result<(), CodeOutOfRange> {
        if code > self.max_code {
            return Err(CodeOutOfRange { code, max_code: self.max_code });
        }
        self.set(code);
        Ok(())
    }

    /// The greatest code.
    fn max_code(&self) -> u16 {
        self.max_code
    }
}

impl ProvidesDac for Simulated {
    type Dac = SimulatedDac;

    /// Takes the channel of `pin` and puts its output on the pad, at code 0: a call of the kind register.
    fn dac(&mut self, pin: DacPin, config: &DacConfig) -> Result<SimulatedDac, ConfigError> {
        let limits = self.description().dac;
        if let Some(asked) = config.reference.filter(|asked| *asked != limits.reference) {
            return Err(ConfigError::ReferenceCannot { asked, wired: limits.reference });
        }
        self.claim(Claim::DacOutput(pin), "the DAC")?;
        let max_code = ((1u32 << limits.bits) - 1) as u16;
        let output = SimulatedDac { clock: Rc::clone(self.clock()), channel: usize::from(pin.channel()), max_code };
        output.set(0);
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use piperine_embedded::chip::ProvidesDac;
    use piperine_embedded::dac::{AnalogOutput, DacConfig};
    use piperine_embedded::description::ChipDescription;

    use super::CodeOutOfRange;
    use crate::link::{Commit, Site, SiteBytes};
    use crate::scripted::ScriptedSolver;
    use crate::simulated::Simulated;
    use crate::tick::Tick;

    #[test]
    fn out_of_range_names_the_code_and_the_range() {
        let refused = CodeOutOfRange { code: 256, max_code: 255 };
        assert_eq!(refused.to_string(), "the DAC code 256 is out of the range 0..=255");
    }

    #[test]
    fn dac_code_above_range_is_out_of_range_and_changes_nothing() {
        let results = Arc::new(Mutex::new(Vec::new()));
        let firmware_results = Arc::clone(&results);
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let pin = ChipDescription::GENERIC.dac_pin(16);
            let mut dac = chip.dac(pin, &DacConfig::default()).expect("pin 16 is a DAC output");
            let refused = dac.write(256);
            let accepted = dac.write(255);
            let refused_again = dac.write(u16::MAX);
            firmware_results.lock().expect("one writer").push((dac.max_code(), [refused, accepted, refused_again]));
        });
        // Taking the output puts it on its pad at code 0, at tick 0, and costs a call of 10 ticks; a refused write costs nothing
        // and commits nothing, so the accepted code is written at tick 10. Bit 31 of the word is the output's, 2^31.
        let word = |code: u32, at| Commit { site: Site::DacCode, element: 0, bytes: SiteBytes::Word(2_147_483_648 + code), at: Tick(at) };
        assert_eq!(solver.commits(2), [word(0, 0), word(255, 10)]);
        let refused = |code| Err(CodeOutOfRange { code, max_code: 255 });
        assert_eq!(*results.lock().expect("one writer"), vec![(255, [refused(256), Ok(()), refused(u16::MAX)])]);
    }
}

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

impl AnalogOutput for SimulatedDac {
    type Error = CodeOutOfRange;

    /// Sets the output to `code` at the firmware time, a call of the kind register. A code over the range is the error,
    /// and nothing is written.
    fn write(&mut self, code: u16) -> Result<(), CodeOutOfRange> {
        if code > self.max_code {
            return Err(CodeOutOfRange { code, max_code: self.max_code });
        }
        self.clock.on_bus(|bus| bus.output(self.channel, u32::from(code), bus.now()));
        self.clock.call(CallKind::Register);
        Ok(())
    }

    /// The greatest code.
    fn max_code(&self) -> u16 {
        self.max_code
    }
}

impl ProvidesDac for Simulated {
    type Dac = SimulatedDac;

    /// Takes the channel of `pin`, at code 0.
    fn dac(&mut self, pin: DacPin, config: &DacConfig) -> Result<SimulatedDac, ConfigError> {
        let limits = self.description().dac;
        if let Some(asked) = config.reference.filter(|asked| *asked != limits.reference) {
            return Err(ConfigError::ReferenceCannot { asked, wired: limits.reference });
        }
        self.claim(Claim::DacOutput(pin), "the DAC")?;
        let max_code = ((1u32 << limits.bits) - 1) as u16;
        Ok(SimulatedDac { clock: Rc::clone(self.clock()), channel: usize::from(pin.channel()), max_code })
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
        // Taking the output and a refused write cost nothing, so the accepted code is written at tick 0, and it alone.
        assert_eq!(solver.commits(1), [Commit { site: Site::DacCode, element: 0, bytes: SiteBytes::Word(255), at: Tick(0) }]);
        let refused = |code| Err(CodeOutOfRange { code, max_code: 255 });
        assert_eq!(*results.lock().expect("one writer"), vec![(255, [refused(256), Ok(()), refused(u16::MAX)])]);
    }
}

//! The PWM for power stages: complementary pairs with a dead time, and the break input.

use piperine_embedded::chip::{ProvidesBreakInput, ProvidesPowerPwm};
use piperine_embedded::configuration::Hertz;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::TimerId;
use piperine_embedded::power_pwm::{BreakConfig, BreakInput, LegPins, PowerPwm, PowerPwmConfig, PwmEvent, TriggerSource};

use crate::drivers::DriverHandle;
use crate::drivers::pwm::SimulatedPwm;
use crate::peripherals::pwm_timer::PwmTimer;
use crate::simulated::Simulated;

/// A timer whose outputs are pairs, the low side the complement of the high one.
pub struct SimulatedPowerPwm;

impl SimulatedPowerPwm {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<PwmTimer> {
        panic!("not built yet (mcu-toolkit T31): the timer of a power PWM")
    }

    /// Takes `pins` as the next leg, in phase with the others.
    pub fn add_leg(&mut self, _chip: &mut Simulated, _pins: LegPins) -> Result<(), ConfigError> {
        panic!("not built yet (mcu-toolkit T31): another leg of a power PWM")
    }
}

impl PowerPwm for SimulatedPowerPwm {
    type Error = ConfigError;
    type Leg = SimulatedPwm;

    /// The leg `index`, 0 the first. An index with no leg is a panic of the firmware.
    fn leg(&mut self, _index: usize) -> &mut SimulatedPwm {
        panic!("not built yet (mcu-toolkit T31): a leg of a power PWM")
    }

    /// The counts of a period.
    fn period_counts(&self) -> u32 {
        panic!("not built yet (mcu-toolkit T31): the counts of a power PWM")
    }

    /// Changes the frequency from the next period on.
    fn set_frequency(&mut self, _frequency: Hertz) -> Result<(), ConfigError> {
        panic!("not built yet (mcu-toolkit T31): the frequency of a power PWM")
    }

    /// Lets every leg switch.
    fn enable_outputs(&mut self) {
        panic!("not built yet (mcu-toolkit T31): the outputs of a power PWM")
    }

    /// Puts every leg to its idle levels.
    fn disable_outputs(&mut self) {
        panic!("not built yet (mcu-toolkit T31): the outputs of a power PWM")
    }

    /// What starts a conversion at `event`.
    fn trigger(&self, _event: PwmEvent) -> TriggerSource {
        panic!("not built yet (mcu-toolkit T31): the trigger of a power PWM")
    }
}

impl BreakInput for SimulatedPowerPwm {
    /// Whether the break has tripped.
    fn tripped(&self) -> bool {
        panic!("not built yet (mcu-toolkit T32): the state of the break input")
    }

    /// Lets the legs switch again.
    fn clear(&mut self) {
        panic!("not built yet (mcu-toolkit T32): the clearing of the break input")
    }
}

impl ProvidesPowerPwm for Simulated {
    type PowerPwm = SimulatedPowerPwm;

    /// Takes `timer` and `pins` as its leg 0, at the idle levels until the outputs are enabled.
    fn power_pwm(&mut self, _timer: TimerId, _pins: LegPins, _config: &PowerPwmConfig) -> Result<SimulatedPowerPwm, ConfigError> {
        panic!("not built yet (mcu-toolkit T31): a power PWM")
    }
}

impl ProvidesBreakInput for Simulated {
    /// Watches the pin of `config`, which puts every leg of `pwm` to its idle levels.
    fn break_input(&mut self, _pwm: &mut SimulatedPowerPwm, _config: &BreakConfig) -> Result<(), ConfigError> {
        panic!("not built yet (mcu-toolkit T32): a break input")
    }
}

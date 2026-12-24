//! The calendar: simulated seconds, with an alarm.

use piperine_embedded::calendar::Calendar;
use piperine_embedded::chip::ProvidesCalendar;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::interrupt::InterruptSource;

use crate::simulated::Simulated;

/// The calendar of the chip, at 0 when the firmware starts.
pub struct SimulatedCalendar;

impl Calendar for SimulatedCalendar {
    /// The seconds.
    fn seconds(&self) -> u64 {
        panic!("not built yet (mcu-toolkit T55): the calendar")
    }

    /// Sets the seconds.
    fn set_seconds(&mut self, _seconds: u64) {
        panic!("not built yet (mcu-toolkit T55): the setting of the calendar")
    }

    /// Raises the interrupt given at `at_seconds`, in place of the alarm before.
    fn alarm(&mut self, _at_seconds: u64) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T55): the alarm of the calendar")
    }
}

impl ProvidesCalendar for Simulated {
    type Calendar = SimulatedCalendar;

    /// Takes the calendar.
    fn calendar(&mut self) -> Result<SimulatedCalendar, ConfigError> {
        panic!("not built yet (mcu-toolkit T55): the calendar")
    }
}

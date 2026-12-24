//! The conformance suite: a firmware, generic over the chip, that checks what each capability promises and reports a line
//! per check on a serial port. A support crate proves itself with it on a board whose jumpers are those of a `Jig`; the
//! simulator runs the same suite on a jig written in MSL.
//!
//! `report` writes the lines; `gpio`, `converters`, `modulators` and `buses` hold the checks of their capabilities.

pub mod buses;
pub mod converters;
pub mod gpio;
pub mod modulators;
pub mod report;

use crate::bus::UartPins;
use crate::chip::{Chip, ProvidesAdc, ProvidesGpio, ProvidesI2c, ProvidesPowerPwm, ProvidesUart};

/// The jumpers of a board under test: which pins the suite uses, and what each is wired to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Jig {
    /// The serial port the lines go out on.
    pub console: UartPins,
}

impl Jig {
    /// A jig with a console on `console` and no other jumper.
    pub const fn with_console(console: UartPins) -> Jig {
        Jig { console }
    }
}

/// The suite.
pub struct Suite;

impl Suite {
    /// Runs every check of the capabilities each support crate gives, reports `PASS name` or `FAIL name: detail` for each,
    /// and idles.
    pub fn run<C>(_chip: C, _jig: &Jig) -> !
    where
        C: Chip + ProvidesGpio + ProvidesUart + ProvidesI2c + ProvidesAdc + ProvidesPowerPwm,
    {
        panic!("not built yet (mcu-toolkit T60): the conformance suite")
    }
}

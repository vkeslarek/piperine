//! `Heartbeat`, a firmware written against the `embedded-hal` traits alone, as a driver for any chip is: it runs on
//! the generic MCU (example `mcu_heartbeat`) and, in the unit tests, against a mock of the traits.
//!
//! Each step mirrors the button onto the LED and waits 500 µs; every fourth step it blinks the LED off for 100 µs
//! first, a heartbeat on top of the mirror.

use piperine_embedded::chip::{Chip, ProvidesGpio};
use piperine_embedded::configuration::{Level, Pull};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital;
use piperine_mcu::drivers::gpio::{SimulatedInput, SimulatedOutput};
use piperine_mcu::simulated::{Simulated, SimulatedDelay};
use piperine_mcu::sketch::Sketch;

use crate::firmwares::FixtureChip;

/// The LED, the button and the delay of the heartbeat, of any `embedded-hal` implementation.
pub struct Heartbeat<Led, Button, Delay> {
    /// The LED.
    led: Led,
    /// The button.
    button: Button,
    /// The delay.
    delay: Delay,
    /// The steps so far.
    steps: u32,
}

impl<Led: digital::OutputPin, Button: digital::InputPin, Delay: DelayNs> Heartbeat<Led, Button, Delay> {
    /// The heartbeat over these handles.
    pub fn new(led: Led, button: Button, delay: Delay) -> Self {
        Heartbeat { led, button, delay, steps: 0 }
    }

    /// One step: every fourth, the LED off for 100 µs; then the LED follows the button (low when its level is
    /// unknown) and the step waits 500 µs.
    pub fn step(&mut self) {
        if self.steps.is_multiple_of(4) {
            self.led.set_low().expect("a write of the LED does not fail");
            self.delay.delay_us(100);
        }
        let pressed = self.button.is_high().unwrap_or(false);
        let written = if pressed { self.led.set_high() } else { self.led.set_low() };
        written.expect("a write of the LED does not fail");
        self.delay.delay_us(500);
        self.steps += 1;
    }
}

impl Sketch for Heartbeat<SimulatedOutput, SimulatedInput, SimulatedDelay> {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    /// The LED on GPIO 4, the button on GPIO 5 (pulled down).
    fn setup(chip: &mut Simulated) -> Self {
        let led = chip.output(PinId(4), Level::Low).expect("GPIO 4 is an output");
        let button = chip.input(PinId(5), Pull::Down).expect("GPIO 5 is an input");
        Heartbeat::new(led, button, chip.delay())
    }

    fn loop_once(&mut self, _chip: &mut Simulated) {
        self.step();
    }
}

#[cfg(test)]
mod tests {
    use super::Heartbeat;
    use piperine_embedded::hal::delay::DelayNs;
    use piperine_embedded::hal::digital::{ErrorType, InputPin, OutputPin};
    use std::cell::RefCell;
    use std::convert::Infallible;
    use std::rc::Rc;

    /// What the heartbeat did to the mock, in order.
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum PadCall {
        /// The LED written high (`true`) or low.
        Led(bool),
        /// The button read.
        Button,
        /// A wait of this many nanoseconds.
        Wait(u32),
    }

    /// The mock's journal and the button's levels to answer, shared by the three mock handles.
    #[derive(Default)]
    struct MockBoard {
        /// The calls, in order.
        calls: Vec<PadCall>,
        /// The levels the button reads, one per read.
        presses: Vec<bool>,
    }

    /// A mock handle (LED, button or delay) over the shared board.
    struct MockHandle(Rc<RefCell<MockBoard>>);

    impl ErrorType for MockHandle {
        type Error = Infallible;
    }

    impl OutputPin for MockHandle {
        fn set_low(&mut self) -> Result<(), Infallible> {
            self.0.borrow_mut().calls.push(PadCall::Led(false));
            Ok(())
        }

        fn set_high(&mut self) -> Result<(), Infallible> {
            self.0.borrow_mut().calls.push(PadCall::Led(true));
            Ok(())
        }
    }

    impl InputPin for MockHandle {
        fn is_high(&mut self) -> Result<bool, Infallible> {
            let mut board = self.0.borrow_mut();
            board.calls.push(PadCall::Button);
            Ok(if board.presses.is_empty() { false } else { board.presses.remove(0) })
        }

        fn is_low(&mut self) -> Result<bool, Infallible> {
            self.is_high().map(|high| !high)
        }
    }

    impl DelayNs for MockHandle {
        fn delay_ns(&mut self, ns: u32) {
            self.0.borrow_mut().calls.push(PadCall::Wait(ns));
        }
    }

    #[test]
    fn generic_firmware_runs_against_the_mock() {
        let board = Rc::new(RefCell::new(MockBoard { calls: Vec::new(), presses: vec![true, false, true, true, false] }));
        let handle = || MockHandle(Rc::clone(&board));
        let mut heartbeat = Heartbeat::new(handle(), handle(), handle());
        for _ in 0..5 {
            heartbeat.step();
        }
        use PadCall::{Button, Led, Wait};
        let expected = vec![
            Led(false), Wait(100_000), Button, Led(true), Wait(500_000),
            Button, Led(false), Wait(500_000),
            Button, Led(true), Wait(500_000),
            Button, Led(true), Wait(500_000),
            Led(false), Wait(100_000), Button, Led(false), Wait(500_000),
        ];
        assert_eq!(board.borrow().calls, expected);
    }
}

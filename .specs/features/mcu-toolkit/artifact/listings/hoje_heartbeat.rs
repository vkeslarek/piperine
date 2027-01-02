// crates/piperine-mcu-fixtures/src/heartbeat.rs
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

impl Firmware for Heartbeat<OutputPin, InputPin, McuDelay> {
    /// The LED on GPIO 4, the button on GPIO 5 (pulled down).
    fn setup(mcu: &mut Mcu) -> Self {
        Heartbeat::new(mcu.output(4), mcu.input(5, piperine_mcu::digital::Pull::Down), mcu.delay())
    }

    fn loop_once(&mut self, _mcu: &mut Mcu) {
        self.step();
    }
}

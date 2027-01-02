use piperine_embedded::hal::digital::{InputPin, OutputPin};
use piperine_embedded::{Level, PinId, ProvidesGpio, Pull};

/// Lights a LED while a button is held.
pub struct Follow;

impl Follow {
    /// Follows `button` with `led`, for ever.
    pub fn run<C: ProvidesGpio>(mut chip: C, button: PinId, led: PinId) -> ! {
        let mut button = chip.input(button, Pull::Up).expect("the pin is an input");
        let mut led = chip.output(led, Level::Low).expect("the pin is an output");
        loop {
            let pressed = button.is_low().expect("the pin has a level");
            let _ = if pressed { led.set_high() } else { led.set_low() };
        }
    }
}

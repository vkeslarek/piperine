//! `Mcu`, what the firmware's `setup` and `loop_once` receive: it hands out the pins and channels, each once.
//!
//! A pin or a channel that does not exist, or one taken twice, is a panic of the firmware naming it, so a run
//! fault with its message.

use std::rc::Rc;

use crate::clock::FirmwareClock;
use crate::digital::{FlexPin, InputPin, OutputPin, Pull};
use crate::link::PIN_COUNT;

/// Which channels of one kind the firmware has taken.
struct ChannelTable {
    /// The kind, as a message names it (`GPIO`, `ADC channel`).
    kind: &'static str,
    /// One flag per channel: taken.
    taken: Vec<bool>,
}

impl ChannelTable {
    /// `count` channels of `kind`, none taken.
    fn new(kind: &'static str, count: usize) -> ChannelTable {
        ChannelTable { kind, taken: vec![false; count] }
    }

    /// Takes channel `index`; one that does not exist, or one already taken, is a panic naming it.
    fn take(&mut self, index: usize) {
        let count = self.taken.len();
        let Some(taken) = self.taken.get_mut(index) else {
            panic!("{} {index} does not exist: the generic MCU has {} 0 to {}", self.kind, self.kind, count - 1);
        };
        if *taken {
            panic!("{} {index} is taken twice: each pin and channel is taken once", self.kind);
        }
        *taken = true;
    }
}

/// The generic MCU as the firmware sees it: the source of its pins and channels.
pub struct Mcu {
    /// The firmware's clock, shared with every handle.
    clock: Rc<FirmwareClock>,
    /// The GPIO pads taken.
    gpio: ChannelTable,
}

impl Mcu {
    /// The MCU of the firmware whose clock is `clock`, every pin and channel free.
    pub fn new(clock: Rc<FirmwareClock>) -> Mcu {
        Mcu { clock, gpio: ChannelTable::new("GPIO", PIN_COUNT) }
    }

    /// Takes GPIO `pin` as a push-pull output, driven low (a call).
    pub fn output(&mut self, pin: usize) -> OutputPin {
        self.gpio.take(pin);
        OutputPin::taken(pin, Rc::clone(&self.clock))
    }

    /// Takes GPIO `pin` as an input with `pull` (a call).
    pub fn input(&mut self, pin: usize, pull: Pull) -> InputPin {
        self.gpio.take(pin);
        InputPin::taken(pin, pull, Rc::clone(&self.clock))
    }

    /// Takes GPIO `pin` as a flexible pin, released with no pull (a call).
    pub fn flex(&mut self, pin: usize) -> FlexPin {
        self.gpio.take(pin);
        FlexPin::taken(pin, Rc::clone(&self.clock))
    }
}

#[cfg(test)]
mod tests {
    use super::Mcu;
    use crate::digital::{PinError, Pull};
    use crate::link::{Effect, LinkFault, PIN_COUNT, Wait, Yield};
    use crate::scripted::ScriptedSolver;
    use crate::tick::Tick;
    use embedded_hal::digital::{Error, ErrorKind, InputPin, OutputPin, StatefulOutputPin};
    use std::sync::{Arc, Mutex};

    /// Generic users of the `embedded-hal` traits, as a driver written for any chip is.
    struct HalUse;

    impl HalUse {
        /// Drives a pin high then low through `OutputPin`.
        fn pulse<P: OutputPin>(pin: &mut P) {
            pin.set_high().expect("a write cannot fail");
            pin.set_low().expect("a write cannot fail");
        }

        /// Toggles a pin through `StatefulOutputPin` and returns whether it is now set high.
        fn toggle<P: StatefulOutputPin>(pin: &mut P) -> bool {
            pin.toggle().expect("a toggle cannot fail");
            pin.is_set_high().expect("the set level is known")
        }

        /// Reads a pin through `InputPin`.
        fn sense<P: InputPin>(pin: &mut P) -> Result<bool, P::Error> {
            pin.is_high()
        }
    }

    /// The effects the tests expect.
    struct Expect;

    impl Expect {
        /// Pad `pin` driven with `mode` at `at`.
        fn drive(pin: usize, mode: u8, at: u64) -> Effect {
            Effect::Drive { pin, mode, at: Tick(at) }
        }

        /// Pad `pin` pulled with `pull` at `at`.
        fn pull(pin: usize, pull: u8, at: u64) -> Effect {
            Effect::Pull { pin, pull, at: Tick(at) }
        }

        /// Every pad at `level`.
        fn levels(level: u8) -> [u8; PIN_COUNT] {
            [level; PIN_COUNT]
        }
    }

    #[test]
    fn handles_implement_the_embedded_hal_traits() {
        let reads = Arc::new(Mutex::new(Vec::new()));
        let firmware_reads = Arc::clone(&reads);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let mut output = mcu.output(0);
            let mut input = mcu.input(1, Pull::Up);
            let mut flex = mcu.flex(2);
            flex.set_as_output();
            HalUse::pulse(&mut output);
            HalUse::pulse(&mut flex);
            let toggled = [HalUse::toggle(&mut output), HalUse::toggle(&mut flex)];
            let sensed = [HalUse::sense(&mut input), HalUse::sense(&mut flex)];
            firmware_reads.lock().expect("one writer").push((toggled, sensed));
        });
        // Taking: output low at 0, input released and pulled up at 10, flex (nothing) at 20; flex as output (low)
        // at 30; the pulses at 40, 50 and 60, 70; the toggles at 80 and 90; the first read at 100.
        let first = solver.resume(0).expect("the firmware yields");
        let effects = vec![
            Expect::drive(0, 0, 0),
            Expect::drive(1, 2, 10),
            Expect::pull(1, 1, 10),
            Expect::drive(2, 0, 30),
            Expect::drive(0, 1, 40),
            Expect::drive(0, 0, 50),
            Expect::drive(2, 1, 60),
            Expect::drive(2, 0, 70),
            Expect::drive(0, 1, 80),
            Expect::drive(2, 1, 90),
        ];
        assert_eq!(first, Yield { effects, wait: Wait::Digital { at: Tick(100) } });
        let second = solver.resume_with(solver.resume_at(100, Expect::levels(1), None)).expect("the firmware yields");
        assert_eq!(second.wait, Wait::Digital { at: Tick(110) });
        solver.resume_with(solver.resume_at(110, Expect::levels(0), None)).expect("the firmware yields");
        assert_eq!(*reads.lock().expect("one writer"), vec![([true, true], [Ok(true), Ok(false)])]);
    }

    #[test]
    fn taking_a_channel_twice_or_out_of_range_panics_naming_it() {
        let cases: [(&str, fn(&mut Mcu)); 4] = [
            ("GPIO 16 does not exist: the generic MCU has GPIO 0 to 15", |mcu| drop(mcu.output(16))),
            ("GPIO 99 does not exist: the generic MCU has GPIO 0 to 15", |mcu| drop(mcu.flex(99))),
            ("GPIO 3 is taken twice: each pin and channel is taken once", |mcu| {
                let _first = mcu.output(3);
                drop(mcu.input(3, Pull::Floating));
            }),
            ("GPIO 15 is taken twice: each pin and channel is taken once", |mcu| {
                let _first = mcu.flex(15);
                drop(mcu.flex(15));
            }),
        ];
        for (message, take) in cases {
            let mut solver = ScriptedSolver::run_mcu(take);
            let fault = solver.resume(0).expect_err("the firmware panics");
            assert!(matches!(&fault, LinkFault::Panicked { message: said, .. } if said == message), "{message}: {fault:?}");
        }
    }

    #[test]
    fn unknown_level_reads_as_pin_error_unknown() {
        let reads = Arc::new(Mutex::new(Vec::new()));
        let firmware_reads = Arc::clone(&reads);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let mut input = mcu.input(5, Pull::Floating);
            let read = [input.is_high(), input.is_low()];
            firmware_reads.lock().expect("one writer").push(read);
        });
        solver.resume(0).expect("the firmware yields");
        let mut levels = Expect::levels(0);
        levels[5] = 2;
        solver.resume_with(solver.resume_at(10, levels, None)).expect("the firmware yields");
        solver.resume_with(solver.resume_at(20, levels, None)).expect("the firmware yields");
        let unknown = PinError::Unknown { pin: 5 };
        assert_eq!(*reads.lock().expect("one writer"), vec![[Err(unknown), Err(unknown)]]);
        assert_eq!(unknown.kind(), ErrorKind::Other);
        assert_eq!(unknown.to_string(), "the level of GPIO 5 is unknown (X or Z)");
    }

    #[test]
    fn flex_pin_modes_map_to_drive_and_pull_codes() {
        let mut solver = ScriptedSolver::run_mcu(|mcu: &mut Mcu| {
            let mut flex = mcu.flex(7);
            flex.set_as_input(Pull::Down);
            flex.set_high().expect("a write cannot fail");
            flex.set_as_output();
            flex.set_low().expect("a write cannot fail");
            flex.set_as_open_drain();
            flex.set_high().expect("a write cannot fail");
            flex.release();
            flex.set_as_input(Pull::Up);
            flex.set_as_input(Pull::Floating);
            flex.set_as_open_drain();
            flex.set_low().expect("a write cannot fail");
            flex.is_high().expect("the level is known");
        });
        let first = solver.resume(0).expect("the firmware yields");
        let effects = vec![
            // Input with a pull-down: released, pull 2.
            Expect::drive(7, 2, 10),
            Expect::pull(7, 2, 10),
            // A level set while released is kept (the call at 20 writes nothing); as an output it drives it.
            Expect::drive(7, 1, 30),
            Expect::drive(7, 0, 40),
            // Open drain at low drives low; at high it releases.
            Expect::drive(7, 0, 50),
            Expect::drive(7, 2, 60),
            // Released; then inputs pulled up and floating.
            Expect::drive(7, 2, 70),
            Expect::drive(7, 2, 80),
            Expect::pull(7, 1, 80),
            Expect::drive(7, 2, 90),
            Expect::pull(7, 0, 90),
            // Open drain with the level high is released; the call ends at 110, past the horizon 100.
            Expect::drive(7, 2, 100),
        ];
        assert_eq!(first, Yield { effects, wait: Wait::Time { at: Tick(110) } });
        // Open drain at low drives low.
        let second = solver.resume(110).expect("the firmware yields");
        assert_eq!(second, Yield { effects: vec![Expect::drive(7, 0, 110)], wait: Wait::Digital { at: Tick(120) } });
    }
}

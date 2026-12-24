//! `Simulated`, the chip a firmware is given in the simulator, and the record of what it has claimed.
//!
//! The capabilities are implemented beside their drivers, one file each under `drivers`: this one holds what they share.
//! A driver claims its pins and its instance, makes its peripheral or takes the one another driver of the same instance
//! made (`Simulated::shared`), and keeps the handle.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::rc::Rc;

use piperine_abi::raw::RawLibrary;
use piperine_embedded::chip::Chip;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::{AdcPin, BusId, ChipDescription, DacPin, PeripheralKind, PinFunction, PinId, PortId, TimerId};
use piperine_embedded::hal::delay::DelayNs;

use crate::clock::FirmwareClock;
use crate::firmware::{McuLibraries, SimulatedFirmware};
use crate::interrupts::SimulatedInterrupts;
use crate::peripheral::{PadMask, Peripheral};
use crate::tick::{CallKind, Tick, TimeUnit};

mod simulator_only;

/// What a driver takes for itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    /// A pin, for a function it must have.
    Pin(PinId, PinFunction),
    /// An ADC input: its channel and its pin.
    AdcInput(AdcPin),
    /// A DAC output: its channel and its pin.
    DacOutput(DacPin),
    /// A timer.
    Timer(TimerId),
    /// An I2C or SPI bus.
    Bus(BusId),
    /// A serial port or a CAN controller.
    Port(PortId),
    /// The watchdog.
    Watchdog,
    /// The calendar.
    Calendar,
    /// The random source.
    Random,
}

/// What one driver took of the chip, as an index of its kind.
struct TakenPart {
    /// The kind: a pin, a channel or an instance.
    kind: PeripheralKind,
    /// The index.
    index: u8,
    /// The user, for the message of the second one.
    user: &'static str,
}

/// A thing the drivers of one instance share, by its type and the index of the instance.
struct SharedHandle {
    /// The type of the value.
    kind: TypeId,
    /// The instance.
    index: u8,
    /// The `Rc<RefCell<_>>` of the value.
    handle: Rc<dyn Any>,
}

/// The chip a firmware runs on in the simulator. It implements every capability; its description refuses what the simulated
/// part lacks.
pub struct Simulated {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
    /// The part simulated.
    description: &'static ChipDescription,
    /// The table of handlers.
    pub(crate) interrupts: SimulatedInterrupts,
    /// What the drivers have taken.
    taken: Vec<TakenPart>,
    /// What the drivers share.
    shared: Vec<SharedHandle>,
}

impl Simulated {
    /// The chip described by `description`, over the clock of the firmware's thread.
    pub fn new(clock: Rc<FirmwareClock>, description: &'static ChipDescription) -> Simulated {
        Simulated { interrupts: SimulatedInterrupts::over(Rc::clone(&clock)), clock, description, taken: Vec::new(), shared: Vec::new() }
    }

    /// The library `piperine_abi_1` returns for the firmware `F`: the same one at every call.
    pub fn export<F: SimulatedFirmware>() -> *const RawLibrary {
        McuLibraries::of::<F>()
    }

    /// The firmware's clock.
    pub fn clock(&self) -> &Rc<FirmwareClock> {
        &self.clock
    }

    /// Takes `what` for `user`, a name a message can use (`the PWM of timer 0`). What the description lacks and an instance
    /// already taken are the error; a pin given to two users is a panic of the firmware naming the pin and both.
    /// An ADC input or a DAC output is its pin too. A refused claim takes nothing.
    pub fn claim(&mut self, what: Claim, user: &'static str) -> Result<(), ConfigError> {
        match what {
            Claim::Pin(pin, function) => {
                self.description.check(pin, function)?;
                self.take_pin(pin, user);
                Ok(())
            }
            Claim::AdcInput(input) => {
                self.description.check(input.pin(), PinFunction::Adc { converter: input.converter(), channel: input.channel() })?;
                self.take_pin(input.pin(), user);
                Ok(())
            }
            Claim::DacOutput(output) => {
                self.description.check(output.pin(), PinFunction::Dac { channel: output.channel() })?;
                self.take_pin(output.pin(), user);
                Ok(())
            }
            Claim::Timer(timer) => self.take_instance(timer.kind(), timer.index(), user),
            Claim::Bus(bus) => self.take_instance(bus.kind(), bus.index(), user),
            Claim::Port(port) => self.take_instance(port.kind(), port.index(), user),
            Claim::Watchdog => self.take_instance(PeripheralKind::Watchdog, 0, user),
            Claim::Calendar => self.take_instance(PeripheralKind::Calendar, 0, user),
            Claim::Random => self.take_instance(PeripheralKind::Random, 0, user),
        }
    }

    /// The user of the part `kind` of index `index`, if one has it.
    fn user_of(&self, kind: PeripheralKind, index: u8) -> Option<&'static str> {
        self.taken.iter().find(|taken| taken.kind == kind && taken.index == index).map(|taken| taken.user)
    }

    /// Takes `pin`, which the description has, for `user`; a pin already taken is a panic of the firmware.
    fn take_pin(&mut self, pin: PinId, user: &'static str) {
        if let Some(first) = self.user_of(PeripheralKind::Pin, pin.0) {
            let name = self.description.pin(pin).map_or("a pin", |pin| pin.name);
            panic!("pin {} ({name}) is given to two users: {first}, then {user}", pin.0);
        }
        self.taken.push(TakenPart { kind: PeripheralKind::Pin, index: pin.0, user });
    }

    /// Takes the instance `index` of `kind` for `user`; one the chip lacks, or already taken, is the error.
    fn take_instance(&mut self, kind: PeripheralKind, index: u8, user: &'static str) -> Result<(), ConfigError> {
        self.description.check_instance(kind, index)?;
        if self.user_of(kind, index).is_some() {
            return Err(ConfigError::AlreadyTaken { kind, index });
        }
        self.taken.push(TakenPart { kind, index, user });
        Ok(())
    }

    /// The value of type `T` the drivers of instance `index` share, made by `make` at the first call.
    pub fn shared<T: 'static>(&mut self, index: u8, make: impl FnOnce(&FirmwareClock) -> Rc<RefCell<T>>) -> Rc<RefCell<T>> {
        let kind = TypeId::of::<T>();
        let held = self.shared.iter().find(|shared| shared.kind == kind && shared.index == index);
        if let Some(handle) = held.and_then(|shared| Rc::clone(&shared.handle).downcast().ok()) {
            return handle;
        }
        let handle = make(&self.clock);
        self.shared.push(SharedHandle { kind, index, handle: handle.clone() });
        handle
    }

    /// The peripheral of type `P` the drivers of instance `index` share, made and attached at the first call: the timer of
    /// several PWM channels, the converter of several inputs.
    pub fn shared_peripheral<P: Peripheral + 'static>(&mut self, index: u8, make: impl FnOnce() -> P) -> Rc<RefCell<P>> {
        self.shared(index, |clock| clock.attach(make()))
    }
}

impl Chip for Simulated {
    type Native = Rc<FirmwareClock>;
    type Delay = SimulatedDelay;

    /// The part simulated.
    fn description(&self) -> &'static ChipDescription {
        self.description
    }

    /// A delay handle.
    fn delay(&mut self) -> SimulatedDelay {
        SimulatedDelay { clock: Rc::clone(&self.clock) }
    }

    /// The microseconds since the firmware started, rounded down; a restart starts them again. The question is a call of the kind register: a loop that asks for
    /// the time and nothing else still advances it.
    fn uptime_us(&self) -> u64 {
        let at = self.clock.call(CallKind::Register);
        self.clock.timing().resolution.whole_units(at.since(self.clock.started()), TimeUnit::Microsecond)
    }

    /// Advances the firmware time by `microseconds`, as a delay does.
    fn spend_us(&mut self, microseconds: u32) {
        self.delay().delay_us(microseconds);
    }

    /// The kernel: a firmware of the simulator alone attaches a `Peripheral` of its own here.
    fn native(&mut self) -> &mut Rc<FirmwareClock> {
        &mut self.clock
    }
}

/// The delays of the firmware, in simulated time: a delay of `d` returns at `t + d`, rounded up to ticks once, and costs
/// nothing else.
pub struct SimulatedDelay {
    /// The firmware's clock.
    pub(crate) clock: Rc<FirmwareClock>,
}

impl SimulatedDelay {
    /// Waits `count` `unit`s.
    fn wait(&self, count: u32, unit: TimeUnit) {
        let end = self.end(count, unit);
        self.clock.block_until(Some(end), PadMask::NONE, &mut |now| now >= end);
    }

    /// The instant `count` `unit`s from now. A span past the range of ticks is a panic of the firmware naming it.
    pub(crate) fn end(&self, count: u32, unit: TimeUnit) -> Tick {
        match self.clock.timing().resolution.units_up(u64::from(count), unit) {
            Some(span) => self.clock.now().after(span),
            None => panic!("a delay of {count} {unit:?} is more than {} ticks", u64::MAX),
        }
    }
}

impl DelayNs for SimulatedDelay {
    /// Waits `ns` nanoseconds.
    fn delay_ns(&mut self, ns: u32) {
        self.wait(ns, TimeUnit::Nanosecond);
    }

    /// Waits `us` microseconds, rounded up once.
    fn delay_us(&mut self, us: u32) {
        self.wait(us, TimeUnit::Microsecond);
    }

    /// Waits `ms` milliseconds, rounded up once.
    fn delay_ms(&mut self, ms: u32) {
        self.wait(ms, TimeUnit::Millisecond);
    }
}

impl DelayNs for Simulated {
    /// Waits `ns` nanoseconds.
    fn delay_ns(&mut self, ns: u32) {
        self.delay().delay_ns(ns);
    }

    /// Waits `us` microseconds, rounded up once.
    fn delay_us(&mut self, us: u32) {
        self.delay().delay_us(us);
    }

    /// Waits `ms` milliseconds, rounded up once.
    fn delay_ms(&mut self, ms: u32) {
        self.delay().delay_ms(ms);
    }
}

#[cfg(test)]
mod tests {
    use super::{Claim, Simulated};
    use crate::link::LinkFault;
    use crate::scripted::ScriptedSolver;
    use crate::tick::{FirmwareTiming, Tick, TickLength, TimingParams};
    use piperine_embedded::chip::Chip;
    use piperine_embedded::configuration_error::ConfigError;
    use piperine_embedded::description::{ChipDescription, CostTable, PeripheralKind, PinFunction, PinId};
    use piperine_embedded::hal::delay::DelayNs;
    use std::sync::{Arc, Mutex};

    /// The generic chip.
    const CHIP: ChipDescription = ChipDescription::GENERIC;

    /// Answers of a firmware under test, taken out of its thread.
    type Answers<T> = Arc<Mutex<Vec<T>>>;

    #[test]
    fn taking_an_instance_twice_or_out_of_range_is_the_error_and_a_pin_twice_a_panic_naming_it() {
        let answers: Answers<Result<(), ConfigError>> = Arc::new(Mutex::new(Vec::new()));
        let firmware_answers = Arc::clone(&answers);
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let claims = [
                Claim::Pin(PinId(64), PinFunction::Output),
                Claim::Pin(PinId(20), PinFunction::Adc { converter: 0, channel: 4 }),
                Claim::Timer(CHIP.timer(0)),
                Claim::Timer(CHIP.timer(0)),
                Claim::Timer(CHIP.power_timer(0)),
                Claim::Bus(CHIP.i2c_bus(1)),
                Claim::Bus(CHIP.spi_bus(1)),
                Claim::Bus(CHIP.spi_bus(1)),
                Claim::Port(CHIP.uart_port(3)),
                Claim::Watchdog,
                Claim::Watchdog,
                Claim::Calendar,
                Claim::Random,
                Claim::Random,
            ];
            let given: Vec<_> = claims.map(|claim| chip.claim(claim, "a test")).into();
            *firmware_answers.lock().expect("one writer") = given;
        });
        solver.resume(solver.resume_at(0)).expect("the firmware yields");
        let taken = |kind, index| Err(ConfigError::AlreadyTaken { kind, index });
        let expected = [
            Err(ConfigError::NoSuchPin { pin: PinId(64) }),
            Err(ConfigError::PinCannot { pin: PinId(20), function: PinFunction::Adc { converter: 0, channel: 4 } }),
            Ok(()),
            taken(PeripheralKind::Timer, 0),
            Ok(()),
            Ok(()),
            Ok(()),
            taken(PeripheralKind::Spi, 1),
            Ok(()),
            Ok(()),
            taken(PeripheralKind::Watchdog, 0),
            Ok(()),
            Ok(()),
            taken(PeripheralKind::Random, 0),
        ];
        assert_eq!(*answers.lock().expect("one reader"), expected);
        // A pin is one node: its channel and its digital side are the same pin.
        let twice: [(&str, fn(&mut Simulated) -> Result<(), ConfigError>); 3] = [
            ("pin 3 (GPIO3) is given to two users: an output, then an input", |chip| {
                chip.claim(Claim::Pin(PinId(3), PinFunction::Output), "an output")?;
                chip.claim(Claim::Pin(PinId(3), PinFunction::Input), "an input")
            }),
            ("pin 5 (GPIO5) is given to two users: an ADC input, then a PWM channel", |chip| {
                chip.claim(Claim::AdcInput(CHIP.adc_pin(5)), "an ADC input")?;
                chip.claim(Claim::Pin(PinId(5), PinFunction::Output), "a PWM channel")
            }),
            ("pin 17 (GPIO17) is given to two users: an output, then the DAC", |chip| {
                chip.claim(Claim::Pin(PinId(17), PinFunction::Output), "an output")?;
                chip.claim(Claim::DacOutput(CHIP.dac_pin(17)), "the DAC")
            }),
        ];
        for (message, take) in twice {
            let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| take(chip).expect("the first claim holds"));
            let fault = solver.resume(solver.resume_at(0)).expect_err("the firmware panics");
            assert_eq!(fault, LinkFault::Panicked { message: message.to_string(), at: Tick(0) });
        }
    }

    #[test]
    fn delay_ms_then_uptime_reads_the_delay_back_at_an_odd_resolution() {
        // At 1127 fs per tick, 1127 ms is the tick 10^12 exactly: a conversion through `f64` reads 1126 ms there.
        let resolution = TickLength::new(1.127e-12).expect("1.127 ps is a resolution");
        let timing = FirmwareTiming::of(resolution, TimingParams { lookahead: 100e-9, watchdog: 30.0 }, &CostTable::uniform(10)).expect("the timing runs");
        let reads: Answers<u64> = Arc::new(Mutex::new(Vec::new()));
        let firmware_reads = Arc::clone(&reads);
        let mut solver = ScriptedSolver::run(timing, move |chip: &mut Simulated| {
            chip.delay_ms(1_127);
            firmware_reads.lock().expect("one writer").push(chip.uptime_us());
        });
        let first = solver.resume(solver.resume_at(0)).expect("the firmware delays");
        assert_eq!(first.wake.at, Some(Tick(1_000_000_000_000)));
        solver.resume(solver.resume_at(1_000_000_000_000)).expect("the firmware goes on");
        assert_eq!(*reads.lock().expect("one reader"), [1_127_000]);
    }
}

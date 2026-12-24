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
use piperine_embedded::description::{AdcPin, BusId, ChipDescription, DacPin, PinFunction, PinId, PortId, TimerId};
use piperine_embedded::hal::delay::DelayNs;

use crate::clock::FirmwareClock;
use crate::firmware::{McuLibraries, SimulatedFirmware};
use crate::interrupts::SimulatedInterrupts;
use crate::peripheral::{PadMask, Peripheral};
use crate::tick::{CallKind, Tick, TimeUnit};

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
    /// What the drivers share.
    shared: Vec<SharedHandle>,
}

impl Simulated {
    /// The chip described by `description`, over the clock of the firmware's thread.
    pub fn new(clock: Rc<FirmwareClock>, description: &'static ChipDescription) -> Simulated {
        Simulated { interrupts: SimulatedInterrupts::over(Rc::clone(&clock)), clock, description, shared: Vec::new() }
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
    pub fn claim(&mut self, what: Claim, user: &'static str) -> Result<(), ConfigError> {
        panic!("not built yet (mcu-toolkit T14): the claim of {what:?} by {user}")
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

    /// The microseconds of firmware time, rounded down. The question is a call of the kind register: a loop that asks for
    /// the time and nothing else still advances it.
    fn uptime_us(&self) -> u64 {
        let at = self.clock.call(CallKind::Register);
        self.clock.timing().resolution.whole_units(at, TimeUnit::Microsecond)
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

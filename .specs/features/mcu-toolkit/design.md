# MCU toolkit (`mcu-toolkit`) Design

**Spec**: `.specs/features/mcu-toolkit/spec.md`
**Status**: Final for approval of the tasks. Every decision is the user's (2026-12-23); no `tasks.md` yet, because
where the feature goes in the queue is not decided.

Base: `main` at 187510356. Read for this design: `crates/piperine-mcu` (source and tests), `piperine-mcu-fixtures`,
`std/mcu.msl`, `std/convert.msl`, `std/nets.msl`, `.specs/features/mcu-cosim/` (spec, design, verification),
`.specs/features/arduino-simulator/discussion.md` (the 2026-12-07 direction), Part III §8.3 and §8.5.9 to §8.5.12,
Part VII §22.2.17, ABI Part III and Annex D, ROADMAP item 17, GAPS L110, the approved Host API artifact, and the
published sources of the crates of §9 (2026-12-23). MD-90 (macros), MD-92 (a design is always compiled) and the
dependency arrows of CLAUDE.md bind this design.

What was checked and what was not: **every MSL text of this document is an excerpt of
`.specs/features/mcu-toolkit/msl-check/`, which `piperine check --project` accepts** (parse, resolve, type-check
and elaborate; §10). **No Rust of this document was compiled**: the machine's builds were reserved, and the
signatures are the contract to implement, not tested code.

---

## 1. Architecture

```mermaid
flowchart TD
    fw["the firmware crate (no_std)<br/>fn run&lt;C: Chip + …&gt;(chip: C) -> !"]
    pe["piperine-embedded (no_std, leaf)<br/>embedded-hal family re-exported<br/>Chip, capability traits, config types<br/>ChipDescription, Limits, conformance"]
    sim["piperine-mcu<br/>the simulator backend: Simulated<br/>kernel, peripherals, firmware thread, core device"]
    esp["piperine-embedded-esp32<br/>description (data, any host)<br/>Esp32 (chip target only)"]
    msl["std::mcu, std::bus (MSL)<br/>pad cells, ADC input, DAC, supervisor<br/>targets, monitors, packages"]
    abi["piperine-abi"]
    hal["esp-hal"]
    fw --> pe
    sim --> pe
    sim --> abi
    esp --> pe
    esp -.chip target only.-> hal
    sim <-->|"McuIo: bytes on discrete carriers"| msl
```

| Crate or library | Role | Depends on |
| --- | --- | --- |
| `piperine-embedded` (new) | what a firmware depends on. `#![no_std]`, a leaf (no in-tree dependency). Re-exports `embedded-hal` 1.0, `embedded-hal-async`, `embedded-hal-nb`, `embedded-io`, `embedded-io-async`, `embedded-can` (the same items, so a driver's bound is met by the same type); the traits and configuration types for what they leave out; `Chip`, the capability traits, `ChipDescription`, `Limits`; the conformance suite | the six trait crates |
| `piperine-mcu` (kept, narrowed) | the **simulator backend**: `Simulated` implements `Chip` and every capability over the kernel of §3; the firmware thread; the core device. Its `default-features = false` form goes away (the `no_std` crate is `piperine-embedded`) | `piperine-embedded`, `piperine-abi` |
| `piperine-embedded-esp32` (new) | a **support crate**: `description` (constant data, builds on any host, read by the simulator too) and, behind the feature `chip`, the type `Esp32` implementing `Chip` and the capabilities over `esp-hal`. Outside `default-members`; its binaries may use the HAL's entry attribute (D10) | `piperine-embedded`; `esp-hal` with `chip` |
| `piperine-mcu-embassy` (new, optional) | Embassy's time driver and pender over the simulator's clock (D5). Outside `default-members` | `piperine-mcu`, `embassy-executor`, `embassy-time-driver` |
| `std::mcu`, `std::bus` (MSL) | the electrical side and the other end of the wires | read only when a path names them |
| `piperine-mcu-fixtures` (grown) | the firmware libraries and MSL benches of the tests | `piperine-abi`, `piperine-embedded` |

The name is `piperine-embedded` (the user left it to the coordinator, 2026-12-23): every crate of the project
starts with `piperine-`, and `embedded-*` reads as the rust-embedded group's family. Later support crates are
`piperine-embedded-stm32` and `piperine-embedded-rp2040`.

Why a split and not a rename or a replacement: renaming `piperine-mcu` would keep the crate a firmware links on
the chip tied to the device ABI behind a feature; replacing it would discard the kernel `mcu-cosim` verified.
Arrows kept: no core crate depends on any of these; `piperine-embedded` is a leaf; the simulator never links a chip
HAL; a support crate never links the simulator.

One rule runs through the simulator backend: **a peripheral is a state machine on the hardware's timeline, and
the firmware waits in one place** (§3). One rule runs through the public side: **a firmware is generic over a
`Chip`; the simulator is one `Chip` and a real chip is another** (§2).

---

## 2. The shared contracts (`piperine-embedded`)

These signatures are what every part implements against. They are proposed, not compiled.

### 2.1 `Chip` and the capabilities

```rust
/// A microcontroller as a firmware sees it. A backend has one type that implements it.
pub trait Chip: Sized + 'static {
    /// The backend's own peripherals, for what this crate does not cover (the escape hatch).
    type Native;
    /// A delay that is the chip's.
    type Delay: embedded_hal::delay::DelayNs;
    /// What the chip is: pins and their functions, peripheral counts, clocks, limits, costs.
    fn description(&self) -> &'static ChipDescription;
    /// A delay handle.
    fn delay(&mut self) -> Self::Delay;
    /// Microseconds since the firmware started.
    fn uptime_us(&self) -> u64;
    /// Declares that the code just run takes this long on the chip. The simulator advances its clock; a chip does nothing.
    fn spend_us(&mut self, _microseconds: u32) {}
    /// The backend's own peripherals that this crate has not taken.
    fn native(&mut self) -> &mut Self::Native;
}
```

Every capability is a trait of one form: an associated driver type bound by the driver trait, and one method that
takes the instance and pins (values, checked against the description) and a configuration, and returns
`Result<_, ConfigError>`.

```rust
pub trait ProvidesGpio: Chip {
    type Input: embedded_hal::digital::InputPin;
    type Output: embedded_hal::digital::StatefulOutputPin;
    type OpenDrain: embedded_hal::digital::InputPin + embedded_hal::digital::OutputPin;
    fn input(&mut self, pin: PinId, pull: Pull) -> Result<Self::Input, ConfigError>;
    fn output(&mut self, pin: PinId, initial: Level) -> Result<Self::Output, ConfigError>;
    fn open_drain(&mut self, pin: PinId, pull: Pull) -> Result<Self::OpenDrain, ConfigError>;
}
pub trait ProvidesI2c: Chip {
    type I2c: embedded_hal::i2c::I2c;
    fn i2c(&mut self, pins: I2cPins, config: &I2cConfig) -> Result<Self::I2c, ConfigError>;
}
pub trait ProvidesSpi: Chip {
    type Spi: embedded_hal::spi::SpiBus;
    fn spi(&mut self, pins: SpiPins, config: &SpiConfig) -> Result<Self::Spi, ConfigError>;
}
pub trait ProvidesUart: Chip {
    type Uart: embedded_io::Read + embedded_io::Write + embedded_io::ReadReady + embedded_io::WriteReady;
    fn uart(&mut self, pins: UartPins, config: &UartConfig) -> Result<Self::Uart, ConfigError>;
}
pub trait ProvidesCan: Chip {
    type Can: embedded_can::blocking::Can + embedded_can::nb::Can;
    fn can(&mut self, pins: CanPins, config: &CanConfig) -> Result<Self::Can, ConfigError>;
}
pub trait ProvidesPwm: Chip {
    type Pwm: embedded_hal::pwm::SetDutyCycle;
    fn pwm(&mut self, timer: TimerId, pin: PinId, config: &PwmConfig) -> Result<Self::Pwm, ConfigError>;
}
pub trait ProvidesPowerPwm: Chip {
    type PowerPwm: PowerPwm;
    fn power_pwm(&mut self, timer: TimerId, pins: LegPins, config: &PowerPwmConfig) -> Result<Self::PowerPwm, ConfigError>;
}
pub trait ProvidesBreakInput: ProvidesPowerPwm where Self::PowerPwm: BreakInput {
    fn break_input(&mut self, pwm: &mut Self::PowerPwm, config: &BreakConfig) -> Result<(), ConfigError>;
}
pub trait ProvidesAdc: Chip {
    type Adc: adc::OneShot;
    fn adc(&mut self, pin: AdcPin, config: &AdcConfig) -> Result<Self::Adc, ConfigError>;
}
pub trait ProvidesAdcSequence: Chip {
    type Sequence: adc::Sequence;
    fn adc_sequence(&mut self, pins: &[AdcPin], config: &AdcConfig) -> Result<Self::Sequence, ConfigError>;
}
pub trait ProvidesTriggeredAdc: Chip {
    type Triggered: adc::Triggered;
    fn triggered_adc(&mut self, pin: AdcPin, source: TriggerSource, config: &AdcConfig) -> Result<Self::Triggered, ConfigError>;
}
pub trait ProvidesAdcStream: Chip {
    type Stream: adc::Stream;
    fn adc_stream(&mut self, pins: &[AdcPin], rate: Hertz, config: &AdcConfig) -> Result<Self::Stream, ConfigError>;
}
pub trait ProvidesDac: Chip {
    type Dac: dac::Output;
    fn dac(&mut self, pin: DacPin, config: &DacConfig) -> Result<Self::Dac, ConfigError>;
}
pub trait ProvidesTimer: Chip {
    type Timer: timer::Periodic;
    fn timer(&mut self, timer: TimerId, period: Duration) -> Result<Self::Timer, ConfigError>;
}
pub trait ProvidesCapture: Chip {
    type Capture: capture::Capture;
    fn capture(&mut self, timer: TimerId, pin: PinId, config: &CaptureConfig) -> Result<Self::Capture, ConfigError>;
}
pub trait ProvidesEncoder: Chip {
    type Encoder: encoder::Quadrature;
    fn encoder(&mut self, timer: TimerId, pins: EncoderPins, config: &EncoderConfig) -> Result<Self::Encoder, ConfigError>;
}
pub trait ProvidesWatchdog: Chip {
    type Watchdog: watchdog::Watchdog;
    fn watchdog(&mut self, timeout: Duration) -> Result<Self::Watchdog, ConfigError>;
}
pub trait ProvidesCalendar: Chip {
    type Calendar: calendar::Calendar;
    fn calendar(&mut self) -> Result<Self::Calendar, ConfigError>;
}
pub trait ProvidesRandom: Chip {
    type Random: random::Source;
    fn random(&mut self) -> Result<Self::Random, ConfigError>;
}
pub trait ProvidesInterrupts: Chip {
    type Interrupts: interrupt::Table;
    fn interrupts(&mut self) -> &mut Self::Interrupts;
}
```

The module `asynch` mirrors the capabilities whose driver also has an async form (`asynch::ProvidesGpio` with
`Input: embedded_hal_async::digital::Wait`, `asynch::ProvidesI2c`, `asynch::ProvidesSpi`, `asynch::ProvidesUart`
with `embedded_io_async`, `asynch::ProvidesAdc`), as `embedded-hal-async` mirrors `embedded-hal`: a HAL's blocking
and async drivers are often different types.

### 2.2 The driver traits this crate adds

```rust
pub mod adc {
    pub trait OneShot { type Error: Debug; fn read(&mut self) -> Result<u16, Self::Error>; fn max_code(&self) -> u16; }
    pub trait Sequence { type Error: Debug; fn read(&mut self, codes: &mut [u16]) -> Result<(), Self::Error>; }
    pub trait Triggered {
        type Error: Debug;
        /// The code of the last finished conversion, without waiting.
        fn latest(&self) -> Option<u16>;
        /// Blocks until the next triggered conversion finishes.
        fn next(&mut self) -> Result<u16, Self::Error>;
    }
    pub trait Stream {
        type Error: Debug;
        /// Fills `codes` with consecutive conversions, in channel order; an overrun is an error.
        fn read(&mut self, codes: &mut [u16]) -> Result<(), Self::Error>;
    }
}
pub mod dac { pub trait Output { type Error: Debug; fn write(&mut self, code: u16) -> Result<(), Self::Error>; fn max_code(&self) -> u16; } }
pub mod power_pwm {
    pub trait PowerPwm {
        type Error: Debug;
        type Leg: embedded_hal::pwm::SetDutyCycle;   // one complementary pair; the duty is the high side's
        fn leg(&mut self, index: usize) -> &mut Self::Leg;
        fn period_counts(&self) -> u32;               // timer clock / frequency: the duty resolution
        fn set_frequency(&mut self, frequency: Hertz) -> Result<(), Self::Error>;
        fn enable_outputs(&mut self);
        fn disable_outputs(&mut self);                // every leg to its idle levels
        fn trigger(&self, event: PwmEvent) -> TriggerSource;
    }
    pub trait BreakInput: PowerPwm { fn tripped(&self) -> bool; fn clear(&mut self); }
}
pub mod timer { pub trait Periodic { fn wait(&mut self); fn elapsed(&mut self) -> bool; fn source(&self) -> InterruptSource; } }
pub mod capture { pub trait Capture { fn edge(&mut self) -> Option<u32>; fn period_counts(&mut self) -> Option<u32>; fn high_counts(&mut self) -> Option<u32>; } }
pub mod encoder { pub trait Quadrature { fn count(&self) -> i32; fn reset(&mut self); } }
pub mod watchdog { pub trait Watchdog { fn feed(&mut self); } }
pub mod calendar { pub trait Calendar { fn seconds(&self) -> u64; fn set_seconds(&mut self, seconds: u64); fn alarm(&mut self, at_seconds: u64) -> InterruptSource; } }
pub mod random { pub trait Source { fn fill(&mut self, bytes: &mut [u8]); } }
pub mod interrupt {
    pub trait Table {
        fn on(&mut self, source: InterruptSource, handler: fn(InterruptSource));
        fn enable(&mut self, source: InterruptSource);
        fn disable(&mut self, source: InterruptSource);
    }
}
```

A handler is a plain `fn`: it reaches state through the firmware's own statics behind a `critical_section::Mutex`,
as on a chip. (The simulator backend also takes a closure through `Simulated`'s own method; that is not portable
and is not in the trait.)

### 2.3 The configuration types

Plain structs in real units, each with `Default` and `with_…` methods, `#[non_exhaustive]`; no register value.

```rust
pub struct Hertz(pub u32);                 // Hertz::kilo(200), Hertz::mega(8)
pub struct Duration { pub nanoseconds: u64 }
pub enum Level { Low, High }
pub enum Pull { None, Up, Down }
pub struct I2cConfig { pub frequency: Hertz }
pub struct SpiConfig { pub frequency: Hertz, pub mode: embedded_hal::spi::Mode, pub bit_order: BitOrder }
pub struct UartConfig { pub baud: u32, pub data_bits: u8, pub parity: Parity, pub stop_bits: StopBits, pub receive_buffer: usize }
pub struct CanConfig { pub bit_rate: u32, pub sample_point_percent: u8 }
pub struct PwmConfig { pub frequency: Hertz }
pub struct PowerPwmConfig { pub frequency: Hertz, pub alignment: Alignment, pub dead_time: DeadTime, pub update: UpdatePoint, pub idle: IdleLevels }
pub enum Alignment { Edge, Centre }
pub struct DeadTime { pub rising_ns: u32, pub falling_ns: u32 }
pub enum UpdatePoint { PeriodStart, PeriodCentre, Immediate }
pub enum PwmEvent { PeriodStart, PeriodCentre, Compare(u32) }
pub struct BreakConfig { pub pin: PinId, pub active: Level, pub filter_ns: u32 }
pub struct AdcConfig { pub resolution_bits: u8, pub reference: Reference, pub sample_time_ns: u32 }
pub enum Reference { Internal, Supply, Pin(PinId) }
pub struct DacConfig { pub reference: Reference }
pub struct CaptureConfig { pub edge: Edge, pub prescale: u16 }
pub struct EncoderConfig { pub filter_ns: u32 }
pub enum ConfigError {
    PinCannot { pin: PinId, function: PinFunction },
    NoSuchInstance { kind: PeripheralKind, index: u8 },
    AlreadyTaken { kind: PeripheralKind, index: u8 },
    OutOfRange { what: Quantity, asked: u64, limit: u64 },
    Native(NativeErrorCode),
}
```

Pin groups are values too: `I2cPins { bus, sda, scl }`, `SpiPins { bus, sck, mosi, miso }`, `UartPins { port, tx,
rx }`, `CanPins { port, tx, rx }`, `LegPins { high, low }`, `EncoderPins { a, b }`; `AdcPin` and `DacPin` carry
the pin with its converter and channel, and are made only by the description's accessors.

**Style (D9).** This is Embassy's shape (one constructor with the instance, the pins and one `Config`) with
`esp-hal`'s fallible result, read from the published sources: `embassy-stm32` 0.6.0
(`ComplementaryPwm::new(tim, ch1, ch1n, …, freq, counting_mode)`, `set_dead_time`, `set_break_enable`),
`embassy-rp` 0.10.0 (`Pwm::new_output_ab(slice, a, b, config)`, a `Config` of public fields), `esp-hal` 1.3.0
(`I2c::new(instance, config)?.with_sda(pin).with_scl(pin)`, `McPwm::new`, `with_linked_pins(…, DeadTimeCfg)`).
`stm32f4xx-hal` 0.23.0's extension traits over PAC types (`dp.RCC.constrain()`) are not followed. Instances and
pins are data, not one generated type each, because no macro is defined or called here (CLAUDE.md rule 7).

### 2.4 `ChipDescription`

```rust
pub struct ChipDescription {
    pub name: &'static str,
    pub package: &'static str,
    pub architecture: Architecture,             // Xtensa, RiscV32, ThumbV6, ThumbV7, Avr, Host
    pub pins: &'static [PinDescription],
    pub clocks: Clocks,                         // core, each timer family, each bus family
    pub peripherals: PeripheralCounts,          // timers, power timers and legs, I2C, SPI, UART, CAN, ADC converters and channels, DAC channels, stream buffers
    pub adc: AdcLimits,                         // bits, maximum rate, minimum sample time
    pub limits: Limits,                         // flash_bytes, ram_bytes, stack_bytes
    pub costs: CostTable,                       // the coarse cost of each kind of call (§3.4)
}
pub struct PinDescription {
    pub id: PinId,
    pub name: &'static str,                     // "GPIO34": the field's name in the MSL package
    pub bank: Bank,
    pub functions: &'static [PinFunction],      // Input, Output, OpenDrain, Adc { converter, channel }, Dac { channel }, Any
}
impl ChipDescription {
    pub const GENERIC: ChipDescription;         // 64 pins, every function on every pin, the core's counts
    pub const fn input_pin(&self, pin: u8) -> PinId;       // each panics in constant evaluation when the pin
    pub const fn output_pin(&self, pin: u8) -> PinId;      // lacks the function: the build stops at the line
    pub const fn open_drain_pin(&self, pin: u8) -> PinId;
    pub const fn adc_pin(&self, pin: u8) -> AdcPin;
    pub const fn dac_pin(&self, pin: u8) -> DacPin;
    pub const fn timer(&self, index: u8) -> TimerId;
    pub const fn power_timer(&self, index: u8) -> TimerId;
    pub const fn i2c_bus(&self, index: u8) -> BusId;
    pub const fn spi_bus(&self, index: u8) -> BusId;
    pub const fn uart_port(&self, index: u8) -> PortId;
    pub fn check(&self, pin: PinId, function: PinFunction) -> Result<(), ConfigError>;   // the run-time form
}
```

A firmware writes its wiring as constants through the accessors; a pin without the function stops the build at
that line (PIN-03). The simulator is built with a description and refuses at run time what the description
lacks, as a chip would (PIN-04, LIM-06).

### 2.5 The orphan rule, the missing peripheral, the escape hatch

- A support crate cannot write `impl piperine_embedded::adc::OneShot for esp_hal::analog::adc::Adc<…>` (E0117:
  neither the trait nor the type is its own). So the chip type (`Esp32`) and each driver the HAL lacks
  (`Esp32Adc`, `Esp32PowerPwm`) are **types of the support crate** holding the HAL's value. Where the HAL's type
  already implements the `embedded-hal` trait asked, the associated type names the HAL's type and no impl is
  written. The user's reading is the design: the base crate gives the traits, every other crate implements them
  for its own types and uses the implementations. An impl inside `piperine-embedded` behind a feature per HAL is
  refused: the leaf would depend on every HAL.
- A chip without a peripheral does not implement the capability; a firmware whose bounds name it does not build
  for that chip (`the trait bound 'Esp32: ProvidesBreakInput' is not satisfied`) (EPI-04).
- `Chip::native()` gives the HAL's peripherals not taken (ESP32) or the kernel's `Peripheral` registration
  (simulator); each wrapper has `inner_mut()`. Code that uses it names the chip.

---

## 3. Part A: the base crate, the kernel, the pins

Stories: EPI-01 to EPI-07, KER, PAD, HAL, PIN-01, PIN-03 to PIN-06. Depends on nothing. Useful alone: a firmware
generic over `Chip` with GPIO and delays runs on a simulated chip of any pinout whose pins are electrical nodes;
today's firmwares run on the new kernel.

### 3.1 The link carries one shape

Today `Effect` has five variants and `Wait` three, and `CoreRun` knows the PWM generator and the ADC handshake.
Target: the link (`link.rs`) carries

```rust
pub struct Commit { pub site: Site, pub element: u16, pub bytes: CommitBytes, pub at: Tick }
pub struct Wake   { pub at: Option<Tick>, pub pads: PadMask, pub conversions: bool }
pub struct Yield  { pub commits: Vec<Commit>, pub wake: Wake }
pub struct Resume { pub now: Tick, pub cause: Cause, pub levels: [u8; PADS], pub codes: [u32; ADCS], pub horizon: Tick }
```

`Site` is a small enum of the core's ports (`Drive`, `Pull`, `Sense`, `Watch`, `AdcSample`, `AdcConvert`,
`DacCode`, `Record(stream)`): the `out` fields of `McuIo` (§3.6). `CoreRun::react` becomes: check the cause,
resume, commit each `Commit` at its tick, commit the wake. It keeps no PWM generator and no ADC state: those move
into peripherals. The device knows no peripheral, so a new one changes neither the ABI, nor `McuIo`, nor the MSL.
The same `Yield` and `Resume` are the messages of the isolated form (§8.3).

### 3.2 `Peripheral`, the one extension point

```rust
pub trait Peripheral {
    /// Brings the hardware to `bus.now()`: samples the pads it reads, writes the pads it drives (also at later
    /// ticks, up to `bus.window()`), raises its events. Says when it needs to run next.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention;
}
pub struct Attention { pub at: Option<Tick>, pub pads: PadMask }   // idle is `at: None` and no pad
```

`PeripheralBus` gives `now`, `window` (the horizon), `level(pad)`, `drive(pad, code, at)`, `sample(channel, on,
at)`, `convert(channel, at)`, `record(stream, bytes, at)`, `raise(InterruptSource)`. Stock implementations, one
file each under `src/peripherals/`: `PwmTimer`, `AdcSequencer`, `I2cController`, `I2cTargetPort`,
`SpiController`, `SpiTargetPort`, `UartPort`, `CanController`, `EdgeDetector`, `Countdown`, `Watchdog`,
`InputCapture`, `QuadratureDecoder`. A driver type of `Simulated` holds an `Rc<RefCell<…>>` of its peripheral
(single thread, as the clock is today) and is thin: it implements the `piperine-embedded` trait by calling the
one wait.

### 3.3 The one wait

`FirmwareClock::block_until(condition)` replaces `wait`, `read_level`, `read_adc` and `advance`'s yield:

1. advance every peripheral with attention at or before `now`;
2. deliver pending interrupts if none is masked (§6.1);
3. return if `condition` holds;
4. yield with the earliest of the condition's deadline, the peripherals' next instants and the horizon, and the
   union of the pads anyone waits on; on resume set `now` and go to 1.

A digital read is `block_until(sampled at now)`; a delay `block_until(now >= end)`; a blocking transaction
`block_until(controller.done())`; an `nb` call advances one call cost and returns `WouldBlock` unless done; a
future's `poll` checks `done()` and stores its waker; an idle executor is `block_until(any waker fired)`. KER-05
follows: with every peripheral idle and no pad armed, step 4 yields the firmware's own deadline alone.

Run-ahead: as today the firmware runs past `now` up to the horizon while it only writes. The horizon is
`now + lookahead` unless a pad edge is armed (an enabled edge interrupt, a task awaiting an edge, an enabled UART
receiver, a break input, a target-mode port), in which case it is `now`: every call is a meeting point (D3).

### 3.4 Time and cost (D4)

Ticks and the exact arithmetic of `tick.rs` stay. `CostTable` (a field of the description) replaces `call_cost`:
a cost per `CallKind` (`PinWrite`, `PinRead`, `Register`, `Poll`, `LoopPass`), each at least one tick (KER-06). A
bus transaction, a conversion and a delay take their own duration and no call cost on top. `Chip::spend_us`
advances the firmware time in the simulator and is empty on a chip. Nothing finer is modelled: the user's ruling
is a coarse per-call cost.

### 3.5 Entry

A firmware is `fn run<C: Chip + …>(chip: C) -> !` in its own `no_std` library. The simulator's library is a
`cdylib` with

```rust
pub trait SimulatedFirmware: 'static {
    const DESCRIPTION: &'static ChipDescription;
    fn run(chip: Simulated) -> !;
}
impl Simulated { pub fn export<F: SimulatedFirmware>() -> *const RawLibrary; }
```

and the one ABI export `piperine_abi_1` written by hand (the allowed kind of free function). The PoC's
`setup`/`loop_once` pair stays as `Sketch`, an adapter in `piperine-mcu` that implements `SimulatedFirmware`.

### 3.6 The electrical side of a pin (`std::mcu`)

The link bundle, at the one shape of the core (64 pads, 16 ADC channels, 4 DAC channels; KER-08). Checked:

```msl
/// The link between the core and the cells: one fixed shape, bytes and counters on discrete carriers.
pub struct McuIo {
    /// What the core drives on each pad: 0 low, 1 high, 2 released.
    out drive: [Bit<u8>; 64] = [2; 64],
    /// The pull of each pad: 0 none, 1 up, 2 down.
    out pull: [Bit<u8>; 64] = [0; 64],
    /// 1 while the pad's digital input is enabled.
    out sense: [Bit<u8>; 64] = [1; 64],
    /// 1 while the core wants every crossing of the pad counted in `edge`.
    out watch: [Bit<u8>; 64] = [0; 64],
    /// The thresholded pad: 0 low, 1 high, 2 never crossed.
    in level: [Bit<u8>; 64] = [2; 64],
    /// A count of the crossings seen while `watch` is 1.
    in edge: [Bit<u32>; 64] = [0; 64],
    /// 1 while a channel's sampling switch is closed.
    out adc_sample: [Bit<u8>; 16] = [0; 16],
    /// A conversion's number; a change converts the held voltage.
    out adc_convert: [Bit<u32>; 16] = [0; 16],
    /// The number of the conversion `adc_code` belongs to.
    in adc_done: [Bit<u32>; 16] = [0; 16],
    /// The code of the last conversion.
    in adc_code: [Bit<u32>; 16] = [0; 16],
    /// The code each DAC channel holds.
    out dac_code: [Bit<u32>; 4] = [0; 4],
    /// What the electrical side is, for the core to compare with the firmware's description.
    in pads: Bit<u8>,
    in adc_channels: Bit<u8>,
    in dac_channels: Bit<u8>,
    in adc_bits: Bit<u8>,
    in dac_bits: Bit<u8>,
    /// 1 while the supply is under the brown-out level.
    in brown_out: Bit<u8> = 0,
}
```

One pad. The driver is written against the chip's own `vdd` and `vss` (today's `Bidir` references the global
ground, `mcu-cosim` R4); thresholds are fractions of the supply; open drain is a pad that is driven low or
released; `sense` off is the analog mode (no digital event on a ripple); `edge` counts only while `watch` is set,
so an unwatched pad's crossings wake nobody; an overcurrent is a record. Checked:

```msl
/// One pad: driver, pulls, leak, thresholds from the supply, a watched edge count, a current limit check.
pub module McuPadCell(
    in drive: Bit<u8>,
    in pull: Bit<u8>,
    in sense: Bit<u8>,
    in watch: Bit<u8>,
    out level: Bit<u8> = 2,
    out edge: Bit<u32> = 0,
    pad: Electrical,
    vdd: Electrical,
    vss: Electrical,
) {
    ron: f64 = 25.0 where ron > 0.0;
    rpull: f64 = 45k where rpull > 0.0;
    rleak: f64 = 1e12 where rleak > 0.0;
    vil: f64 = 0.3 where vil > 0.0 && vil < 1.0;
    vih: f64 = 0.7 where vih > vil && vih < 1.0;
    tr: f64 = 10n where tr > 0.0;
    imax: f64 = 20m where imax > 0.0;
    /// The driver's target as a fraction of the supply, with its slew.
    let ramp = transition(
        if drive == 1 {
            1.0
        } else {
            0.0
        },
        0.0,
        tr,
        tr,
    );
    let supply = v(vdd, vss);
    let driven = (v(pad, vss) - ramp * supply) / ron;
}

analog for McuPadCell {
    i(pad, vss) +> v(pad, vss) / rleak;
    if drive != 2 {
        i(pad, vss) +> driven;
    }
    if pull == 1 {
        i(pad, vdd) +> v(pad, vdd) / rpull;
    }
    if pull == 2 {
        i(pad, vss) +> v(pad, vss) / rpull;
    }
}

digital for McuPadCell {
    on above(v(pad, vss) - vih * supply) {
        if sense == 1 {
            level <- 1;
            if watch == 1 {
                edge <- edge + 1;
            }
        }
    }
    on above(vil * supply - v(pad, vss)) {
        if sense == 1 {
            level <- 0;
            if watch == 1 {
                edge <- edge + 1;
            }
        }
    }
    on above(driven.abs() - imax) {
        emit("overcurrent", amperes: driven, limit: imax);
    }
}
```

The generic chip takes its pads as an array of any length and the nodes its ADC and DAC channels sit on as two
more arrays: an index into an array of nodes must fold at elaboration (`E0188`), so the channel-to-pad map cannot
be a param and is given by the package as nodes. Checked:

```msl
/// The generic chip: `N` pads, every one electrical; `adc` and `dac` are the nodes the channels sit on
/// (a package ties them to pads; an index of a node array must fold at elaboration, so it is not a param).
pub module Mcu<F: Fn(McuIo), const N: usize, const A: usize, const D: usize>(
    pad: [Electrical; N],
    adc: [Electrical; A],
    dac: [Electrical; D],
    vdd: Electrical,
    vss: Electrical,
) {
    firmware: F;
    adc_bits: u8 = 12 where adc_bits >= 1 && adc_bits <= 16;
    dac_bits: u8 = 8 where dac_bits >= 1 && dac_bits <= 16;
    csample: f64 = 10p where csample > 0.0;
    rsample: f64 = 500.0 where rsample > 0.0;
    ron: f64 = 25.0 where ron > 0.0;
    rpull: f64 = 45k where rpull > 0.0;
    tr: f64 = 10n where tr > 0.0;
    imax: f64 = 20m where imax > 0.0;
    brown_out: f64 = 2.4;
    signal io: McuIo;
    pub let core = firmware(io);
    for k in 0..N {
        pub let cells = McuPadCell(io.drive[k], io.pull[k], io.sense[k], io.watch[k], io.level[k], io.edge[k], pad[k], vdd, vss) { ron: ron, rpull: rpull, tr: tr, imax: imax };
    }
    for k in 0..A {
        pub let inputs = McuAdcInput(io.adc_sample[k], io.adc_convert[k], io.adc_done[k], io.adc_code[k], adc[k], vdd, vss) { bits: adc_bits, csample: csample, rsample: rsample };
    }
    for k in 0..D {
        pub let outputs = McuDacOutput(io.dac_code[k], dac[k], vdd, vss) { bits: dac_bits, tr: tr };
    }
    pub let supervisor = McuSupervisor(io.brown_out, vdd, vss) { level: brown_out };
    io.pads = N as u8;
    io.adc_channels = A as u8;
    io.dac_channels = D as u8;
    io.adc_bits = adc_bits;
    io.dac_bits = dac_bits;
}
```

### 3.7 A package: names for the pins

Connections are positional (Part III §8.3.7), so the pin names are the fields of a struct of nets, and the
package module ties each name to its pad with `Short`. A board writes `chip.gpio34`. Checked (the ESP32 module,
with the pins the example uses; the full module has one field and one `Short` per pin):

```msl
use crate::mcu::{Mcu, McuIo};

/// The pins of the module by name: connections are positional, so the names are the fields of a struct of nets.
pub struct Esp32Wroom32EPins {
    pub en: Electrical,
    pub gpio16: Electrical,
    pub gpio17: Electrical,
    pub gpio18: Electrical,
    pub gpio19: Electrical,
    pub gpio21: Electrical,
    pub gpio22: Electrical,
    pub gpio23: Electrical,
    pub gpio25: Electrical,
    pub gpio26: Electrical,
    pub gpio34: Electrical,
    pub gpio35: Electrical,
}

/// The module: the generic chip with the ESP32's numbers, and each name tied to its pad.
pub module Esp32Wroom32E<F: Fn(McuIo)>(pins: Esp32Wroom32EPins, vdd: Electrical, vss: Electrical) {
    firmware: F;
    signal pad: [Electrical; 40];
    pub let chip = Mcu(pad, [pad[36], pad[37], pad[38], pad[39], pad[32], pad[33], pad[34], pad[35]], [pad[25], pad[26]], vdd, vss) {
        firmware: firmware,
        adc_bits: 12,
        ron: 30.0,
        rpull: 45k,
        tr: 5n,
        imax: 20m,
    };
    let gpio16 = Short(pins.gpio16, pad[16]);
    let gpio17 = Short(pins.gpio17, pad[17]);
    let gpio18 = Short(pins.gpio18, pad[18]);
    let gpio19 = Short(pins.gpio19, pad[19]);
    let gpio21 = Short(pins.gpio21, pad[21]);
    let gpio22 = Short(pins.gpio22, pad[22]);
    let gpio23 = Short(pins.gpio23, pad[23]);
    let gpio25 = Short(pins.gpio25, pad[25]);
    let gpio26 = Short(pins.gpio26, pad[26]);
    let gpio34 = Short(pins.gpio34, pad[34]);
    let gpio35 = Short(pins.gpio35, pad[35]);
}
```

The description compiled into the firmware and the MSL chip are held together at load: the core reads
`io.pads`, `io.adc_channels`, `io.dac_channels`, `io.adc_bits` and `io.dac_bits` and refuses the run on a
difference with `F::DESCRIPTION`, by name (PIN-06). The channel-to-pad map itself is not comparable at load (it
is nodes); the conformance suite's DAC-to-ADC and pin loopbacks catch a wrong map (§7.3).

The digital form of D2 (`McuLogic`: each pin a net resolved by strength, an electrical pad placed only where a
design wants volts) needs an array of resolved carriers, which the compiler refuses today (GAPS L110; §10). It is
specified (PAD-08, PAD-09) and scheduled after `spec-closure` phase 8.

---

## 4. Part B: the ADC, the DAC and the PWM

Stories: ADC, PWM, PPW. Depends on Part A. Useful alone: the digital buck's loop closes in simulation, with the
sample taken at the centre of the on-time and the modulator the chip will have.

### 4.1 The ADC

One `AdcSequencer` peripheral per converter holds one queue (ADC-07); `OneShot`, `Sequence`, `Triggered` and
`Stream` are four ways to put conversions in it. A conversion is: `adc_sample` to 1 at its start tick (the switch
closes), to 0 one acquisition time later (the capacitor holds), `adc_convert` to the conversion's number, and the
code back through `adc_done` and `adc_code` one conversion time later (the one meeting point). A triggered
conversion is scheduled by the peripheral at the tick of the PWM timer's event with no firmware call between
(ADC-04, PPW-05). A stream is conversions at a fixed rate into the lent buffer; reading it blocks until enough
are done; a full ring is `Overrun`.

The electrical input: a sampling capacitor behind a switch on the pad's node, the reference as a node (the
supply, a pin or an internal source the package places), offset, gain, and noise drawn from `normal` (Part VII
§22.2.17) with the generator's state in a signal seeded by a param, so a run repeats bit for bit. Checked:

```msl
/// One ADC channel: a sampling capacitor behind a switch on the pad's node, then a quantiser.
pub module McuAdcInput(
    in sample: Bit<u8>,
    in convert: Bit<u32>,
    out done: Bit<u32> = 0,
    out code: Bit<u32> = 0,
    pad: Electrical,
    reference: Electrical,
    vss: Electrical,
) {
    bits: u8 = 12 where bits >= 1 && bits <= 16;
    csample: f64 = 10p where csample > 0.0;
    rsample: f64 = 500.0 where rsample > 0.0;
    roff: f64 = 1e12 where roff > 0.0;
    offset: f64 = 0.0;
    gain: f64 = 1.0 where gain > 0.0;
    noise: f64 = 0.0 where noise >= 0.0;
    seed: u64 = 1;
    signal held: Electrical;
    signal generator: Bit<u64> = seed;
}

analog for McuAdcInput {
    i(held, vss) +> ddt(csample * v(held, vss));
    if sample == 1 {
        i(pad, held) +> v(pad, held) / rsample;
    } else {
        i(pad, held) +> v(pad, held) / roff;
    }
}

digital for McuAdcInput {
    on convert.changed() {
        if convert != 0 {
            let (error, next) = normal(generator, offset, noise);
            generator <- next;
            code <- McuCode::quantize(gain * v(held, vss) + error, v(reference, vss), bits);
            done <- convert;
        }
    }
}
```

What the numbers show: `csample` and `rsample` with the acquisition time give the settling error
`exp(−t_acq / ((R_source + rsample) · csample))` of a high-impedance source and the charge kick on the pin; the
reference gives ratiometric or absolute readings; the conversion time is the latency of a loop. INL is a
piecewise table param of the same module (ADC-02), zero by default (D8).

The DAC and the supervisor, checked:

```msl
/// One DAC channel: a level behind an output resistance.
pub module McuDacOutput(in code: Bit<u32>, pad: Electrical, reference: Electrical, vss: Electrical) {
    bits: u8 = 8 where bits >= 1 && bits <= 16;
    rdac: f64 = 1k where rdac > 0.0;
    tr: f64 = 10n where tr > 0.0;
    let fraction = transition((code as f64) / (McuCode::full_scale(bits) as f64), 0.0, tr, tr);
}

analog for McuDacOutput {
    i(pad, vss) +> (v(pad, vss) - fraction * v(reference, vss)) / rdac;
}

/// The supply supervisor: the brown-out flag the core holds the firmware in reset on.
pub module McuSupervisor(out brown_out: Bit<u8> = 0, vdd: Electrical, vss: Electrical) {
    level: f64 = 2.4;
    hysteresis: f64 = 0.1 where hysteresis >= 0.0;
}

digital for McuSupervisor {
    on above(level - v(vdd, vss)) {
        brown_out <- 1;
    }
    on above(v(vdd, vss) - level - hysteresis) {
        brown_out <- 0;
    }
}
```

### 4.2 The PWM and the power PWM

`PwmTimer` is one peripheral: a counter in ticks with a frequency, an alignment and compare values. Its edges
are committed ahead in windows up to the horizon, so a PWM costs no meeting point at any frequency. A duty
written takes effect at the configured update point and never restarts the wave (the PoC's defect, PWM-01). A
leg is two pads driven as a complementary pair with the dead time between them (PPW-01); `period_counts` is the
description's timer clock over the frequency (PPW-02), so a 200 kHz loop on an 80 MHz timer has 400 duty steps.
The break input is a watched pad of the same peripheral: its edge puts every leg to its idle levels at that tick
(PPW-04); while it is enabled the horizon is `now` (§3.3). `embedded-hal`'s `SetDutyCycle` is implemented by a
plain PWM channel and by each leg.

On the ESP32 through `esp-hal` 1.3.0 the power PWM is MCPWM (`McPwm`, an operator's `LinkedPins`, `DeadTimeCfg`);
its fault detection is documented "Not yet implemented", so `Esp32` implements `ProvidesBreakInput` only when the
support crate writes it over the registers.

---

## 5. Part C: buses and the other side of the wires

Stories: I2C, SPI, BUS, IO, TGT, DRV, LEG-01. Depends on Part A. Useful alone: unmodified driver crates run
against sensors placed in the circuit, and a bus that is wired wrong fails as on a bench.

### 5.1 Controllers

`I2cController`, `SpiController` and `UartPort` are peripherals that drive and sample pads at ticks: the I2C
controller releases and reads back SCL (stretching) and SDA (arbitration) through open-drain pads; the SPI
controller samples MISO at the mode's edge and, for a write-only transfer, samples nothing and yields nowhere;
the UART receiver arms the start edge and samples each bit's centre into a buffer of the configured depth. The
driver types implement the `embedded-hal`, `embedded-hal-nb`, `embedded-io` 0.6 and 0.7 traits of §9 over them.
`SpiDevice` is not given by the chip: `embedded-hal-bus` builds it from our `SpiBus`, an output pin and a delay
(BUS-01), as `embedded-hal` asks of a HAL.

### 5.2 `std::bus`

The far ends are MSL modules beside the circuit. The primitives, checked:

```msl
/// An open-drain line end: pulls the line to `vss` through `ron` while `low` is true.
pub module OpenDrain(in low: Bit, line: Electrical, vss: Electrical) {
    ron: f64 = 40.0 where ron > 0.0;
    roff: f64 = 1e12 where roff > 0.0;
    tf: f64 = 10n where tf > 0.0;
    let pulling = transition(
        if low {
            1.0
        } else {
            0.0
        },
        0.0,
        tf,
        tf,
    );
}

analog for OpenDrain {
    i(line, vss) +> v(line, vss) * (pulling / ron + (1.0 - pulling) / roff);
}

/// A line receiver with thresholds from the supply.
pub module LineReceiver(line: Electrical, vdd: Electrical, vss: Electrical, out high: Bit = true) {
    vil: f64 = 0.3;
    vih: f64 = 0.7;
}

digital for LineReceiver {
    on above(v(line, vss) - vih * v(vdd, vss)) {
        high <- true;
    }
    on above(vil * v(vdd, vss) - v(line, vss)) {
        high <- false;
    }
}
```

The I2C target does the wire protocol (start, address, acknowledge by pulling SDA, a not-ready target does not
acknowledge a read) and hands the bytes to the module that places it. Checked:

```msl
/// An I2C target at one address: the wire protocol; the part behind it gives the bytes.
pub module I2cTarget<const N: usize>(
    sda: Electrical,
    scl: Electrical,
    vdd: Electrical,
    vss: Electrical,
    in ready: Bit,
    in reply: [Bit<u8>; N],
    out received: Bit<u8> = 0,
    out written: Bit<u32> = 0,
) {
    address: u8 = 0x44;
    ron: f64 = 40.0 where ron > 0.0;
    signal sda_high: Bit;
    signal scl_high: Bit;
    signal pull_sda: Bit = false;
    signal shift: Bit<u8> = 0;
    signal count: Bit<u8> = 0;
    signal addressed: Bit = false;
    let data_in = LineReceiver(sda, vdd, vss, sda_high);
    let clock_in = LineReceiver(scl, vdd, vss, scl_high);
    let data_out = OpenDrain(pull_sda, sda, vss) { ron: ron };
}

digital<N> for I2cTarget<N> {
    // A start: SDA falls while SCL is high.
    on sda_high.changed() {
        if scl_high && !sda_high {
            count <- 0;
            shift <- 0;
            addressed <- false;
        }
    }
    // A bit: sampled at the rising edge of SCL; the ninth bit is the acknowledge this target drives.
    on scl_high.changed() {
        if scl_high {
            if count < 8 {
                shift <- (shift << 1) | (if sda_high { 1 } else { 0 });
                count <- count + 1;
            }
        } else {
            if count == 8 {
                if !addressed {
                    addressed <- (shift >> 1) == address;
                    pull_sda <- (shift >> 1) == address && (ready || (shift & 1) == 0);
                } else {
                    received <- shift;
                    written <- written + 1;
                    pull_sda <- true;
                }
                count <- 9;
            } else if count == 9 {
                pull_sda <- false;
                count <- 0;
                shift <- 0;
            }
        }
    }
}
```

A sensor is then a module that places the target and writes its register map; the SHT4x of the example, checked:

```msl
pub module Sht4xModel(sda: Electrical, scl: Electrical, vdd: Electrical, vss: Electrical) {
    celsius: f64 = 25.0;
    humidity: f64 = 50.0;
    signal ready: Bit = false;
    signal frame: [Bit<u8>; 6] = [0; 6];
    signal received: Bit<u8>;                  // o último byte que o mestre escreveu
    signal written: Bit<u32>;                  // quantos bytes ele já escreveu
    // Enquanto `ready` é falso, o sensor não reconhece o endereço de leitura: NACK.
    let port = I2cTarget(sda, scl, vdd, vss, ready, frame, received, written) { address: 0x44, ron: 40.0 };
}

digital for Sht4xModel {
    on written.changed() {
        if received == 0xFD {
            ready <- false;
            ready <- true after 8.3m;
            let bytes = Sht4xFrame::of(celsius, humidity);
            for k in 0..6 {
                frame[k] <- bytes[k];
            }
        }
    }
}
```

The monitor, the UART end, the SPI target and the CAN transceiver, checked:

```msl
/// An I2C analyser: one record per byte seen on the bus.
pub module I2cMonitor(sda: Electrical, scl: Electrical, vdd: Electrical, vss: Electrical) {
    signal sda_high: Bit;
    signal scl_high: Bit;
    signal shift: Bit<u8> = 0;
    signal count: Bit<u8> = 0;
    let data_in = LineReceiver(sda, vdd, vss, sda_high);
    let clock_in = LineReceiver(scl, vdd, vss, scl_high);
}

digital for I2cMonitor {
    on sda_high.changed() {
        if scl_high && !sda_high {
            emit("start");
            count <- 0;
            shift <- 0;
        }
        if scl_high && sda_high {
            emit("stop");
        }
    }
    on scl_high.changed() {
        if scl_high {
            if count < 8 {
                shift <- (shift << 1) | (if sda_high { 1 } else { 0 });
                count <- count + 1;
            } else {
                emit("byte", value: shift, acknowledged: !sda_high);
                count <- 0;
                shift <- 0;
            }
        }
    }
}

/// The far end of a UART, 8N1: the chip's TX becomes one record per byte; a change of `host_tx` is sent on the chip's RX.
pub module UartEnd(tx: Electrical, rx: Electrical, vdd: Electrical, vss: Electrical, in host_tx: Bit<u8>) {
    baud: f64 = 115200.0 where baud > 0.0;
    signal tx_high: Bit;
    signal rx_low: Bit = false;
    signal receiving: Bit = false;
    signal tick: Bit<u32> = 0;
    signal bits: Bit<u8> = 0;
    signal shift: Bit<u8> = 0;
    signal sending: Bit<u16> = 0;
    signal left: Bit<u8> = 0;
    signal clock: Bit<u32> = 0;
    let bit = 1.0 / baud;
    let receiver = LineReceiver(tx, vdd, vss, tx_high);
    let driver = OpenDrain(rx_low, rx, vss);
}

digital for UartEnd {
    // The start bit: sample at the centre of each of the eight bits that follow.
    on tx_high.changed() {
        if !tx_high && !receiving {
            receiving <- true;
            bits <- 0;
            shift <- 0;
            tick <- tick + 1 after 1.5 * bit;
        }
    }
    on tick.changed() {
        if bits < 8 {
            shift <- (shift >> 1) | (if tx_high { 0x80 } else { 0 });
            bits <- bits + 1;
            tick <- tick + 1 after bit;
        } else {
            emit("rx", byte: shift, framed: tx_high);
            receiving <- false;
        }
    }
    // A byte from the host: start bit, eight bits from the least significant, stop bit.
    on host_tx.changed() {
        sending <- ((host_tx as u16) << 1) | 0x200;
        left <- 10;
        clock <- clock + 1;
    }
    on clock.changed() {
        if left > 0 {
            rx_low <- (sending & 1) == 0;
            sending <- sending >> 1;
            left <- left - 1;
            clock <- clock + 1 after bit;
        }
    }
}

/// An SPI target, mode 0, eight bits: `reply` is shifted out on MISO while `select` is low; each byte received is committed.
pub module SpiTarget(
    sck: Electrical,
    mosi: Electrical,
    miso: Electrical,
    select: Electrical,
    vdd: Electrical,
    vss: Electrical,
    in reply: Bit<u8>,
    out received: Bit<u8> = 0,
    out count: Bit<u32> = 0,
) {
    rout: f64 = 40.0 where rout > 0.0;
    tr: f64 = 5n where tr > 0.0;
    signal sck_high: Bit;
    signal mosi_high: Bit;
    signal selected_high: Bit;
    signal shift_in: Bit<u8> = 0;
    signal shift_out: Bit<u8> = 0;
    signal bits: Bit<u8> = 0;
    let clock_in = LineReceiver(sck, vdd, vss, sck_high);
    let data_in = LineReceiver(mosi, vdd, vss, mosi_high);
    let select_in = LineReceiver(select, vdd, vss, selected_high);
    let level = transition(
        if (shift_out & 0x80) != 0 {
            1.0
        } else {
            0.0
        },
        0.0,
        tr,
        tr,
    );
}

analog for SpiTarget {
    // MISO is driven only while selected.
    if !selected_high {
        i(miso, vss) +> (v(miso, vss) - level * v(vdd, vss)) / rout;
    }
}

digital for SpiTarget {
    on selected_high.changed() {
        if !selected_high {
            bits <- 0;
            shift_out <- reply;
        }
    }
    on sck_high.changed() {
        if !selected_high {
            if sck_high {
                shift_in <- (shift_in << 1) | (if mosi_high { 1 } else { 0 });
                bits <- bits + 1;
            } else {
                if bits == 8 {
                    received <- shift_in;
                    count <- count + 1;
                    bits <- 0;
                    shift_out <- reply;
                } else {
                    shift_out <- shift_out << 1;
                }
            }
        }
    }
}

/// A CAN transceiver: TXD low pulls the pair dominant; RXD follows the differential voltage.
pub module CanTransceiver(in txd: Bit, out rxd: Bit = true, can_high: Electrical, can_low: Electrical, vdd: Electrical, vss: Electrical) {
    rdominant: f64 = 30.0 where rdominant > 0.0;
    roff: f64 = 1e9 where roff > 0.0;
    threshold: f64 = 0.7;
    tr: f64 = 20n where tr > 0.0;
    let dominant = transition(
        if txd {
            0.0
        } else {
            1.0
        },
        0.0,
        tr,
        tr,
    );
}

analog for CanTransceiver {
    i(vdd, can_high) +> v(vdd, can_high) * (dominant / rdominant + (1.0 - dominant) / roff);
    i(can_low, vss) +> v(can_low, vss) * (dominant / rdominant + (1.0 - dominant) / roff);
}

digital for CanTransceiver {
    on above(v(can_high, can_low) - threshold) {
        rxd <- false;
    }
    on above(threshold - v(can_high, can_low)) {
        rxd <- true;
    }
}
```

These sketches fix the forms and the ports; their behaviour (multi-byte reads, stretching, 10-bit addresses,
modes 1 to 3, a monitor per bus) is the work of this part and is proved by the driver tests, not by the check.
A part too complex for a `digital` block is written in Rust as a firmware on a small simulated chip with
target-mode peripherals (`I2cTargetPort`, `SpiTargetPort`) wired to the same nodes (D6, TGT-05).

---

## 6. Part D: interrupts, `nb` and async

Stories: INT, ASY, NB. Depends on Part A; the async bus forms need Part C. Useful alone: firmware in the three
styles runs unchanged.

### 6.1 Interrupts and the critical section (D3)

`InterruptTable` in the clock maps an `InterruptSource` (a peripheral's event) to a handler and an enabled flag.
`PeripheralBus::raise` marks the source pending and wakes any waker registered on it. Delivery is step 2 of the
wait and the end of every HAL call: the handler runs on the firmware thread, on the firmware's stack, as on a
chip; its own calls cost time. A cause with a known instant (a timer, the end of a conversion, the end of a
frame) is delivered at the first call boundary at or after it, or inside a wait at exactly it.

A pad edge has no known instant, and a native thread cannot be rolled back. The user's ruling (D3): while an edge
is armed the firmware does not run ahead. Example: a comparator's rising edge is armed and the firmware, at
100 µs, starts a stretch of ten pin writes. Running ahead it would execute all ten before the circuit shows the
comparator tripping at 103 µs, when the handler should have run before the fourth. With the horizon at `now`,
each write waits for the circuit; the edge is seen at 103 µs and the handler runs there. The price is one meeting
point per HAL call while an edge is armed. Rollback (the firmware out of process, a snapshot, a re-run) stays
possible for the emulators later.

`piperine-mcu` exports `_critical_section_1_0_acquire` and `_critical_section_1_0_release` (the symbols
`critical-section` 1.2.0 calls) by hand: acquire raises the clock's mask depth, release lowers it and delivers.
`embedded-hal-bus`'s `CriticalSectionDevice` then works unchanged.

### 6.2 `nb` and async (D5)

An `nb` call is one `Poll` cost and a check of the peripheral. `Simulated::block_on(future)` and `TaskSet` (a
fixed set of pinned futures polled in order, wakers as flags) are the simulator's executor; with every task
pending the thread is in the one wait. `piperine-mcu-embassy` exports `__pender`, `_embassy_time_now` and
`_embassy_time_schedule_wake` by hand and gives `Executor::run`, whose loop is `raw.poll();
clock.block_until(pended)`. On a chip the executor is the project's own.

---

## 7. Part E: the real chip (ESP32), the double target, the conformance suite

Stories: DUO, CNF, PIN-02, CHIP. Depends on Part A; each capability of the support crate needs the part that
defines it (B for the ADC and the PWM, C for the buses). Useful alone: the firmware simulated is the firmware
flashed, and a support crate can prove itself.

### 7.1 The project shape

One `#![no_std]` firmware library generic over `C: Chip + …`, with its wiring as constants checked against the
description; one binary package per target, each a few lines: a `cdylib` implementing `SimulatedFirmware` and
exporting `piperine_abi_1`, and a chip binary calling the same `run` with `Esp32::take(esp_hal::init(…))`.
Separate packages, not features of one: the two builds use different toolchains and targets, and Cargo unifies
features across a workspace. The firmware depends on the support crate without `chip` to read the description.

### 7.2 `piperine-embedded-esp32`

First module: the classic ESP32, ESP32-WROOM-32E (D11): MCPWM, two DAC channels, ADC1 on GPIO32 to 39.
`Esp32` holds `esp_hal::peripherals::Peripherals` and a record of what was taken. I2C, SPI, UART, pins and delay
name `esp-hal`'s types (they implement the `embedded-hal` traits); `Esp32Adc` and `Esp32PowerPwm` are local types.
`esp-hal` wants a typed pin where ours is a value (`AdcChannel` is implemented for each concrete `GPIOn`), so the
support crate maps a `PinId` to the typed pin in one table of its own and holds the result in an enum. `esp-hal`
puts the ADC, the DAC and MCPWM behind `unstable`, and a library asks for `requires-unstable`, so the support
crate pins an exact `esp-hal` version. Its binaries (the conformance suite, examples) use `#[esp_hal::main]`: the
rule-7 exception the user granted (D10) covers the binaries of support crates only.

What the repository's gate holds: the description half, the example firmware library on `Simulated`, and a
type-check of the same library against a second chip type of the tests (DUO-05). The cross-build, the flash and
the run on the board are the user's bench.

### 7.3 The conformance suite

`piperine_embedded::conformance::Suite::run::<C>(chip, &jig)` is a firmware: one check per capability behaviour,
reporting `PASS name` or `FAIL name: detail` on a UART. The jig is a few jumpers named by constants (an output to
an input, the DAC to an ADC channel, a PWM leg to a capture pin, UART TX to RX, an output to the break pin). In
the simulator the jig is an MSL board and the suite runs in `cargo test`; on a board the user places the jumpers
and reads the lines. Tolerances are stated in each check and never finer than §3.4 claims.

### 7.4 Chips in MSL

The package module of §3.7 with the part's numbers from its datasheet (named with its revision in the doc
comment), and the supervisor's brown-out level (CHIP-04).

---

## 8. Parts F, G and H

### 8.1 Part F: limits as an estimate

Stories: LIM. Depends on Part A; the calibration needs Part E's toolchain. Useful alone: a rough answer to "does
it fit" before the board.

| Limit | Estimate, with no chip toolchain | Its error |
| --- | --- | --- |
| Flash | the firmware's own code and constant data in the host library (symbols of the firmware crate and its drivers; `std`, the backend and the ABI left out by crate name) times a factor per `Architecture` | large; the factor and its spread are **to be measured**, no number is claimed |
| RAM, static | the firmware's own writable data symbols | reads high: host pointers are 8 bytes |
| RAM, stack | the deepest stack mark of the firmware thread in the run, read at HAL calls, times a factor | large; the mark of this run, not the worst case |
| RAM, heap | the peak of the allocations made on the firmware thread, counted by the backend's allocator | small for byte buffers |
| CPU time | §3.4 | not a cycle count |
| Counts, clocks, ADC rate and bits | exact: the description refuses (§2.4) | none |

After a run the host prints flash and RAM, estimate against limit, the margin, each marked an estimate. Over the
limit is a warning; `limits: enforce` on the chip makes it a failure of the run. A factor is fitted once per
architecture on the feature's firmwares built for both targets and recorded with its spread, which the table
prints as its margin; with no factor the table prints the raw host numbers and "not calibrated". The exact path
is optional: `piperine mcu size <elf> --chip <description>` compares the real build's sections with the same
limits; Piperine runs no cross-compiler.

### 8.2 Part G: the remaining peripherals and CAN

Stories: EPI-08, EPI-09, CAN. Depends on Part A (and D for their interrupt sources). `Countdown`, `Watchdog` (an
expiry resets the firmware: pads released, peripherals stopped, the entry run again, a record), `InputCapture`
(the count latched at the tick of the threshold crossing), `QuadratureDecoder`, a calendar from the simulated
time, a seeded random source; `CanController` on TXD and RXD pads with `std::bus::CanTransceiver` (§5.2) between
it and the bus pair.

### 8.3 Part G: the isolated firmware (OOP)

With `isolated: true` on the extern module, `McuDevice::start` spawns a runner (a small entry in the firmware
library: the child loads the same `cdylib` and runs the firmware thread), and the link's `Yield` and `Resume`
cross a socket pair in a fixed little-endian layout. A hang is a kill. Unix first; another platform refuses
`isolated` by name. The cost is one process round trip per meeting point, measured with §11.

### 8.4 Part H: the documents

Stories: DOC. Part III §8.5.11 and Part VII §22.14 are rewritten for `std::mcu` and `std::bus`; the **PARA
REVISÃO** marks of `mcu-cosim` are reviewed by the user; a Book chapter with the double-target example; the
artifacts republished.

---

## 9. What "100 % embedded-hal" is

Read on 2026-12-23 from the crates.io API and the published crate sources (the files docs.rs renders), by a research
pass whose report is kept in the feature's history; nothing below is from memory. A guard test
(`crates/piperine-mcu/tests/coverage/`) holds a table of these traits against `Cargo.lock` and fails when a version
moves or a trait has no implementation and no contract test.

### 9.1 Versions

| Crate | Version | Released | MSRV |
| --- | --- | --- | --- |
| `embedded-hal` | 1.0.0 | 2024-01-09 | 1.60 |
| `embedded-hal` (0.2 line) | 0.2.7 | 2022-02-09 | not stated |
| `embedded-hal-async` | 1.0.0 | 2024-01-09 | 1.75 |
| `embedded-hal-nb` | 1.0.0 | 2024-01-09 | 1.56 |
| `embedded-hal-bus` | 0.3.0 | 2025-01-21 | 1.81 |
| `embedded-io` | 0.7.1 (and the 0.6 line) | 2025-10-01 | 1.81 |
| `embedded-io-async` | 0.7.0 (and the 0.6 line) | 2025-09-30 | 1.81 |
| `embedded-can` | 0.4.1 | 2022-09-28 | not stated |
| `nb` | 1.1.0 | 2023-03-08 | 1.60 |
| `critical-section` | 1.2.0 (1.3.0 is yanked) | 2024-10-16 | not stated |
| `embedded-hal-compat` | 0.13.0 | 2024-05-05 | not stated |
| `embassy-executor` | 0.10.0 | 2026-03-20 | not stated |
| `embassy-time` / `embassy-time-driver` | 0.5.2 / 0.2.3 | 2026-12-07 | not stated |

### 9.2 `embedded-hal` 1.0.0: modules `delay`, `digital`, `i2c`, `pwm`, `spi`, and nothing else

| Trait | Required methods | Today | Target driver type and peripheral |
| --- | --- | --- | --- |
| `digital::OutputPin` | `set_low`, `set_high` | yes (`OutputPin`, `FlexPin`) | `Pin<Output>`; push-pull or open drain is the handle's mode, since the trait has no open-drain form |
| `digital::StatefulOutputPin` | `is_set_high`, `is_set_low` | yes | reads the handle's own state, not the pad ("this does *not* read the electrical state of the pin") |
| `digital::InputPin` | `is_high`, `is_low` (`&mut self`) | yes (`InputPin`, `FlexPin`) | a meeting point; `Unknown` maps to `ErrorKind::Other` |
| `delay::DelayNs` | `delay_ns` | yes (`McuDelay`, `Mcu`) | "at minimum `ns` nanoseconds": exact in ticks, rounded up |
| `pwm::SetDutyCycle` | `max_duty_cycle`, `set_duty_cycle` | yes, but the wave restarts at each write | `PwmChannel` of a `PwmTimer`; duty at the period boundary (PWM-01) |
| `i2c::I2c<SevenBitAddress>` | `transaction` | no | `I2c` over `I2cController` |
| `i2c::I2c<TenBitAddress>` | `transaction` | no | the same handle |
| `spi::SpiBus<u8>` and `<u16>` | `read`, `write`, `transfer`, `transfer_in_place`, `flush` | no | `Spi` over `SpiController` |
| `spi::SpiDevice` | `transaction` | no | `SpiDevice` (bus, chip select, delay); a separate struct from the bus, as the crate asks |

Contract sentences the implementation is tested against (quoted from the crate): I2C "Before executing the first
operation an ST is sent automatically", "Between adjacent operations of a different type an SR and SAD+R/W is
sent", "After executing the last operation an SP is sent automatically", "If the last operation is a `Read` the
master does not send an acknowledge for the last byte"; SPI bus "The transfer runs for
`max(read.len(), write.len())` words", `flush` "Wait until all operations have completed and the bus is idle";
SPI device "Locks the bus / Asserts the CS (Chip Select) pin. / Performs all the operations. / Flushes the bus. /
Deasserts the CS pin. / Unlocks the bus", "HALs **must** implement `SpiBus`", "Do not implement `SpiBus` and
`SpiDevice` on the same struct". Error kinds: I2C `Bus`, `ArbitrationLoss`, `NoAcknowledge(Address | Data |
Unknown)`, `Overrun`, `Other`; SPI `Overrun`, `ModeFault`, `FrameFormat`, `ChipSelectFault`, `Other`.

### 9.3 The sibling crates

| Crate | Traits | Target |
| --- | --- | --- |
| `embedded-hal-async` 1.0.0 | `delay::DelayNs`, `digital::Wait` (`wait_for_high`, `wait_for_low`, `wait_for_rising_edge`, `wait_for_falling_edge`, `wait_for_any_edge`), `i2c::I2c`, `spi::SpiBus`, `spi::SpiDevice` | the same handles; `Wait` over `EdgeDetector` |
| `embedded-hal-nb` 1.0.0 | `serial::Read`, `serial::Write` (`write`, `flush`), `spi::FullDuplex`; serial `ErrorKind { Overrun, FrameFormat, Parity, Noise, Other }` | `Uart`, `Spi` |
| `embedded-io` 0.6 and 0.7 | `Read`, `BufRead`, `Write`, `ReadReady`, `WriteReady`; `Seek` not implemented (no position on a serial line) | `Uart` and its halves |
| `embedded-io-async` 0.6 and 0.7 | `Read`, `BufRead`, `Write` | the same |
| `embedded-can` 0.4.1 | `Frame`, `nb::Can`, `blocking::Can`; `ErrorKind { Overrun, Bit, Stuff, Crc, Form, Acknowledge, Other }` | `Can` over `CanController` |
| `embedded-hal-bus` 0.3.0 | a consumer: `spi::{ExclusiveDevice, RefCellDevice, CriticalSectionDevice, MutexDevice, AtomicDevice, RcDevice}`, the same for `i2c` except `ExclusiveDevice` | run over the kit's bus, pin and delay in the tests (BUS-01) |

### 9.4 The ADC

- `embedded-hal` 1.0.0 has no ADC trait; neither do `embedded-hal-async` and `embedded-hal-nb`. The ADC traits
  existed in 0.2.x behind the feature `unproven` and in 1.0.0-alpha.1 to alpha.7; PR #376 "Remove ADC traits" was
  merged on 2022-04-12. Tracking issue #377 is open since 2022-04-13 ("The traits are quite complicated to use in
  generic code. / It seems users would be better served by inherent methods. / Also, these traits are `nb`-only.");
  PR #569 (`Voltmeter`, `Ammeter`) is open since 2024-01-17; PR #743 was closed unmerged on 2026-08-23.
- Every chip HAL has its own ADC: `esp-hal` 1.3.0 `read_oneshot(&mut AdcPin) -> nb::Result<u16, Error>` (behind
  its `unstable` feature, no 0.2 traits); `embassy-stm32` 0.6.0 `blocking_read(&mut channel, SampleTime) -> u16`;
  `embassy-rp` 0.10.0 `read(&mut Channel).await -> Result<u16, Error>`; `rp2040-hal` 0.12.0 `Adc::read(&mut pin)`
  and the 0.2 `OneShot`; `stm32f4xx-hal` 0.23.0 `convert(&pin, SampleTime) -> u16` and the 0.2 `OneShot`.
- So the user is right that "the HAL has an ADC" in two senses (0.2 had the trait; each chip's HAL has the
  type), and the portable line cannot be an `embedded-hal` 1.0 trait. The answer is `piperine-embedded`'s own
  `adc::{OneShot, Sequence, Triggered, Stream}` (§2.2), implemented by the simulator and by each support crate
  over its HAL's ADC (D1). The 0.2 traits are not implemented: 0.2-only drivers use pins, delays, SPI and I2C,
  which `embedded-hal-compat` 0.13.0 bridges from the 1.0 implementations (LEG-01); the traits it does not bridge
  (ADC, timers, capture, QEI, watchdog) are those the migration guide calls impractical for drivers.

### 9.5 The unmodified drivers of DRV-01

| Crate | Kind | What it needs (from its source) |
| --- | --- | --- |
| `sht4x` 0.2.0 (2025-03-02) | I2C temperature and humidity sensor | `I2c`, `DelayNs` |
| `ina219` 0.2.1 (2026-02-03) | I2C current and power monitor | `I2c::transaction`; a sync and an async form |
| `w25q32jv` 0.5.1 (2025-06-01) | SPI NOR flash | `SpiDevice`, two `OutputPin` |
| `one-wire-bus` 1.0.0 + `ds18b20` 1.0.0 (2026-11-26) | 1-Wire thermometer, bit-banged | one pin that is `InputPin + OutputPin` (open drain, external pull-up), `DelayNs` |
| `pmsx003` 1.0.0 (2025-09-18) | UART particle sensor | `embedded_io::{Read, Write}` 0.6 |

Further ones once their peripherals exist: `ws2812-spi` 0.5.1 (`SpiBus`, write only: the case of SPI-02),
`ads1x1x` 0.3.0 (an external ADC over I2C), `mcp2515` 0.3.0 (`SpiDevice`, implements `embedded-can`), `ssd1306`
0.10.0. Each is a `dev-dependency` of `piperine-mcu-fixtures` only.

---

## 10. The language and the ABI

Checked with `/var/tmp/verify-stack/piperine check --project .specs/features/mcu-toolkit/msl-check` (the compiler
of the verification stack; `check` parses, resolves, type-checks and elaborates the runs, and builds nothing):
`ok: kit (2 crates, 2 runs)`. The project holds the proposed `std::mcu`, `std::bus` and the ESP32 package as
modules of a local package, the example board with its power stage and sensor, and two benches.

| Form | Result | Consequence |
| --- | --- | --- |
| A struct of nets with `pub` electrical fields as a module port and a signal (`chip.gpio34`) | accepted | the package form of §3.7. There is no `bundle` keyword and no `Wire` module: a struct, and `Short` |
| A struct of directed carrier arrays of 64 with defaults (`McuIo`), elements handed to instances in a generate `for` over `0..N` with `N < 64` | accepted | one core shape, any pad count |
| `Mcu<F: Fn(McuIo), const N, const A, const D>` with `N`, `A`, `D` inferred from array arguments; an array literal of nodes as an argument | accepted | the generic chip of §3.6 |
| A node array indexed by a param value (`pad[adc_pads[k]]`) | refused, `E0188`: "the index of an array of nodes must fold at elaboration" | a rule, not a gap: the channel nodes are ports (§3.6) |
| A signal with an initial value handed whole to an `out` port | refused, `E0223` (§5.2.6) | the signal is declared without one |
| A struct field with a default that also has an undelayed definition | refused, `E0338` (§8.2.21) | the constants `pads`, `adc_bits` have no default |
| `above(…)` on a supply-relative threshold; `transition`; `emit` in a `digital` block; `x <- y after t`; `normal` with its state in a signal | accepted | pad cell, ADC noise, monitors, the UART end |
| `abs(x)`, `tanh(x)` as free functions | refused, `E0161` | the method forms `x.abs()`, `x.tanh()` |
| **An array of resolved carriers** (`signal pin: [McuPad; 4]` with `impl Resolve<Driven> for McuPad`) | **refused, `P0001`: "an array of resolved carriers is not supported yet"**, and, for the array as a port argument, `P0001`: "an expression at an `out` carrier port is not supported yet" (`msl-check/refused/resolved_array.msl`) | the spec allows it; GAPS L110, owner `spec-closure` phase 8. Needed only by the digital pin form of D2 |
| `extern "cosim" module` | refused by this binary, `P0001`: "`extern` module is not supported yet" | the binary was built without the feature `mcu-cosim`; the form is on `main` behind it and runs in its tests. The checked board uses a plain module of the same port in its place |

So the language lacks one form this feature needs, L110, and only for D2's digital pins. `check` proves form, not
behaviour: nothing was run (a run needs `rustc`).

The ABI needs nothing: the core stays one `IRREVERSIBLE` reaction over one-driver discrete ports, edges reach it
through the `edge` counters, and no rollback is asked. A wake of such a reaction that needs no analog landing
would make a digital-only bus free for the analog solver; it is a performance item of `device-plugins`, measured
here and not changed here. Text params, snapshot and restore, and `HORIZON` are not needed.

---

## 11. Speed

| Activity | Meeting points (each one analog landing) | Edges the analog solver resolves |
| --- | --- | --- |
| Idle I2C, SPI, UART, CAN, timers | 0 | 0 |
| PWM at any frequency | 0 (edges committed ahead in windows) | 2 per period per output |
| ADC conversion, software or PWM triggered | 1 (the code) | the sampling switch closing and opening |
| I2C byte | about 18 (SCL high confirmed and SDA sampled per bit) | 18 clock edges plus data edges |
| SPI word, read or transfer | 8 (one MISO sample per bit) | 16 clock edges plus data edges |
| SPI word, write only | 0 | 16 clock edges plus data edges |
| UART byte sent / received | 0 / 10 (one armed edge, then one sample per bit) | up to 10 |
| A HAL call while an edge is armed | 1 | as the call writes |

The first task of Part A measures the cost of one meeting point and one edge on the reader bench and records it;
the success criterion on idle buses is a count of accepted steps, not a time.

---

## 12. Designed for, not built here

| Later | How it enters | What changes here |
| --- | --- | --- |
| An Arduino/Wiring layer | a crate over `piperine-embedded`, generic over `C: Chip + ProvidesGpio + ProvidesAdc + …`; it runs on every backend at once | nothing |
| Cosim from a virtual machine running the real binary | another source of pin activity for the same core device, not a `Chip`: an adapter speaks the link of §3.1 to the emulator's external interface through the isolated form; the description, the package and the `std::mcu` cells are reused | nothing |
| `piperine-embedded-stm32`, `-rp2040` | one support crate each, proved by the conformance suite | nothing |

From the emulators' own documentation (read 2026-12-23): Renode has an external control API (GPIO, ADC,
`renode_run_for`) and 22 STM32 platforms, and fits the seam; upstream QEMU's STM32 page lists the GPIO
controller, I2C, DAC and watchdogs as missing; Espressif's QEMU fork has no GPIO matrix, I2C or SPI and lists no
ADC or MCPWM; Wokwi offers a custom-chips API behind a token-authorised server; rp2040js is the one open RP2040
emulator, neither upstream QEMU nor Renode having the machine. No documented emulator gives an ESP32's pins and
ADC to an outside simulator today.

---

## Code Reuse Analysis

| Existing | Reused as |
| --- | --- |
| `piperine-mcu` `tick.rs`, `clock.rs`, `link.rs`, the firmware thread and its lockstep, `device.rs`, `shape.rs` | the kernel of §3, with the link narrowed to one shape and the clock given the one wait |
| `piperine-mcu` `pwm.rs` (`PwmGenerator`) | the base of `PwmTimer`, moved to the firmware side of the link |
| `piperine-mcu` `analog.rs`, `digital.rs`, `serial.rs` | the driver types of `Simulated`; the traits move to `piperine-embedded` |
| `std/mcu.msl` (`McuIo`, `McuGpio`, `McuAdc`, `McuDac`, `GenericMcu`) | rewritten as §3.6 and §4.1; `McuDrive`'s arithmetic kept as `McuCode` |
| `std/nets.msl` (`Driven`, `Short`), `std/convert.msl` | `Short` for the package; `Bidir` no longer used by the pad |
| `piperine-mcu-fixtures`, the descriptor check (`E0373`) | grown with the new firmwares; the check extended by the description comparison of §3.7 |
| The Host API (`Session`, `run_until`, records) | unchanged: monitors and the UART end are record streams |

## Error Handling Strategy

| Scenario | Handling | What the user sees |
| --- | --- | --- |
| A pin, instance or rate outside the description | `ConfigError` from the capability method; a constant accessor stops the build | the pin and the function by name |
| The MSL chip differs from the firmware's description | the run is refused before the first step | the field and both values |
| A firmware panics | as today: the run fails with the panic's text and the simulated instant | the message, the tick |
| A firmware never yields | the watchdog of the lockstep (as today); isolated: the child is killed | a failure naming the firmware |
| Contention or overcurrent on a pad | a record of the pad cell's `overcurrent` stream; the node sits at the divider's voltage | the pad's path and the current |
| A read of a pad that never crossed a threshold | `Unknown` as the pin's error | the driver's own error path |
| A bus error (no acknowledge, arbitration lost, framing, overrun) | the trait's `ErrorKind` | the driver's own error path |
| A form not supported yet (`isolated` off Unix, the digital pin form before L110) | refused by name | the name and the owner |

## Risks & Concerns

| Risk | Where | Mitigation |
| --- | --- | --- |
| Each meeting point lands the analog solver; a busy I2C bus is about 18 per byte, and with an edge armed every HAL call is one | §11 | measured first; write-only paths and idle buses cost none; D2's digital pins for fast buses to digital models |
| A native firmware thread cannot be rolled back or killed | §6.1, §8.3 | no run-ahead while an edge is armed; the isolated form |
| The simulator's timing is not the chip's | §3.4 | said in the Book and the artifact; the conformance suite on the board |
| The support crate depends on `esp-hal` features marked unstable | §7.2 | an exact version pin; only the support crate moves with it |
| The size factors do not exist yet and may spread widely | §8.1 | the table says "not calibrated" until fitted, and prints the spread after |
| Hand-written exports of `critical-section` and Embassy symbols follow those crates' versions | §6 | a guard test pins the versions with the coverage list |
| `embedded-io` 0.6 and 0.7 both in use | §9 | both implemented; the guard lists both |
| The Rust contracts of §2 were not compiled | §2 | Part A's first tasks compile them before anything is built on them |
| MSL behaviour was checked for form only | §10 | each module's behaviour is proved by its part's tests |

## Tech Decisions

| Decision | Choice | Rationale |
| --- | --- | --- |
| The crate's name | `piperine-embedded` | the project's prefix; `embedded-*` reads as another group's family |
| Instances and pins | values checked by `const fn` and at run time | no macro; one description read by both backends |
| The core's shape | fixed 64 / 16 / 4, the chip says how many exist | `mcu-cosim` D1: a descriptor's ports are fixed; one firmware library runs on any description large enough |
| ADC and DAC channel nodes | ports of `Mcu`, tied to pads by the package | `E0188` |
| Pin names in MSL | a struct of nets and `Short` | connections are positional |
| `SpiDevice` | from `embedded-hal-bus` | the `embedded-hal` rule for HALs |
| The 0.2 traits | not implemented | D1; `embedded-hal-compat` bridges what drivers use |
| Limits | an estimate with a warning | the user's ruling |

---

## 13. PARA REVISÃO: what the trunk changes in this design (2026-12-24)

Written with the task breakdown, against `origin/all-join` af54bd8f7. Nothing above this line was edited and no
decision D1 to D12 is reopened: each row is the smallest correction that keeps the design true on the trunk, and
`tasks.md` is written on it. **T** rows were tried (how is said), **R** rows were read from the tree.

The MSL was checked and run with `/var/tmp/trunk-check/piperine` (ddbb2ca2f, 68 commits behind that head; no file of
`std`, `piperine-mcu` or `piperine-mcu-fixtures` differs between the two). `msl-check-trunk/` is the corrected copy of
`msl-check/`: `piperine check --project` answers `ok: kit (2 crates, 6 runs)`, and the six runs also run (`piperine run`,
with `rustc`; the design's own text had only been checked). `msl-check/` is kept as approved and **no longer checks**.

### 13.1 The MSL

| # | Place | On the trunk | Correction |
| --- | --- | --- | --- |
| R1 (T) | §3.6, §4.1, §5.2: `above(<expression>)`, `ddt(<expression>)` | refused, `E0187`: `above`, `cross` and `ddt` read a carrier (`N: Continuous`), not an `f64` | the form `std::convert::A2D` uses: a `signal x: Tracked`, given its value in the `analog` block by `potential(x) +> …`, and `on above(x)`; `c * ddt(p, n)` for a constant capacitance, a `Flux` for the inductor. The price is one unknown per threshold: three a pad (192 on the 64-pad chip). The 40-pad board with the I2C monitor and the UART end runs 1 µs in about 2 s once built. T21 may share the two thresholds of a chip as nodes if the measure of T67 asks for it |
| R2 (T) | §3.6, `McuPadCell::driven` | a **wrong record**: `driven` is computed while the pad is released, so a released pad that its pull-up raises over `imax · ron` = 0.5 V emits `overcurrent` with a current that does not flow | `driven` is 0 while `drive == 2` |
| R3 (T) | PAD-06 and §3.6, `overcurrent` | an ordinary open-drain falling edge (100 pF behind 25 Ω, from 3.3 V) peaks at 0.12 A for a few ns, over `imax`. PAD-06 asks for a `require` record, and a failed `require` fails the run: every I2C bus would fail. The design's text writes `emit("overcurrent")`, not `require` | the cell writes both, once the excess has lasted `timax` (a new param, default 1 µs). **The user confirms `timax` and its default** |
| R4 (T) | §4.1, `McuAdcInput` | a **wrong value**: at the operating point the open switch (`roff`) has charged `csample` to the pad, so the first conversion of a high-impedance source reads the settled code (2047) and the settling error of the story's independent test never shows | while `is_static()`, `held` is tied to `vss` by `rsample`: the capacitor starts empty. The run then reads 1765, the analytic value |
| R5 (T) | §3.7, the field `en` | a package pin with no pad behind it is a floating node: `E0503`, singular Jacobian, at any run | `McuPinLeak(pins.en, vss)`, one per such field (PAD-09 for a pin without a pad) |
| R6 (T) | §3.6 `edge`; §5.2 `I2cMonitor` | `above` also fires at the operating point when its carrier is already over 0 (§13 rule 5): `edge` is already 1 at the start of a watched low pad, and the monitor writes a false `stop` at t = 0 | the core takes the counts of its first resume as the base and reports only what changes after; a monitor ignores the first settling (T43) |
| R7 (T) | §3.7, §10, spec D2: the digital pin form waits for GAPS L110 | **the trunk accepts arrays of resolved carriers**: `refused/resolved_array.msl` elaborates, and `msl-check-trunk/benches/logic.msl` runs two chips on one array of four nets, giving 1, X, 0 and Z. L110 is no longer in `GAPS.md` | `McuLogic` is scheduled with the pins (T23), with no refusal. (§3.7 cites PAD-08 and PAD-09 for it; the criterion is PAD-07) |
| R8 (R) | §3.6, `Mcu` | the ADC and DAC reference is always `vdd`, where ADC-02 lets the description choose and defaults to an internal value; `offset`, `gain`, `noise`, `seed`, INL and `rleak`, `vil`, `vih` are not passed on; and one `seed` for all channels makes their noise the same draw | `Mcu` gains the port `reference: Electrical` (the package places an internal source, the supply or a pin) and the params, with `seed + k` for channel `k`. `ChipDescription::adc` names the reference the package wires; an `AdcConfig` that asks for another is a `ConfigError` |
| R9 (R) | §1, §8.4: one file `std/mcu.msl`; Part VII "§22.14" | the section is §22.15 (§22.14 is `std::complex`). A test holds every item of a file directly in `std/` verbatim in the specification, so lanes that fill `std/mcu.msl` would all edit Part VII | directories, as `std/spice/`: `std/mcu/` and `std/bus/`, one file per part. §22.15 is reduced to its rules in T4 and written in full, with a §22.16 for `std::bus`, in T69 |

### 13.2 The Rust

| # | Place | On the trunk | Correction |
| --- | --- | --- | --- |
| R10 (R) | §2: type names | the guard `no_bare_type_name_is_declared_twice` counts traits, across all crates and modules, and no allowance may hold a finding. `Limits`, `Quantity`, `Output`, `Stream`, `Capture`, `Table` are taken, and `asynch::ProvidesX` repeats `ProvidesX` | `ChipLimits`, `ConfigQuantity`, `dac::AnalogOutput`, `adc::SampleStream`, `capture::EdgeCapture`, `interrupt::InterruptTable`, `asynch::ProvidesAsyncX`, `asynch::AsyncOneShot`; the simulator's own table is `InterruptDispatch`. The spec's `dac::Output` and `adc::Stream` are these |
| R11 (T) | §2.1, `ProvidesBreakInput … where Self::PowerPwm: BreakInput` | a firmware generic over it does not build: a `where` clause on a supertrait's type is not implied (`rustc` 1.100: `E0277`) | `trait ProvidesBreakInput: ProvidesPowerPwm<PowerPwm: BreakInput>`, which builds |
| R12 (R) | §5.1 ("`SpiDevice` is not given by the chip") against §9.2 and HAL-01, SPI-03, BUS-01 | the design contradicts itself; the spec asks for the kit's own handle | `piperine-mcu` has a `SpiDevice` of its own over bus, chip select and delay; `Chip` has no capability for it |
| R13 (R) | §1, §9: the dependencies | of all the crates named, only `embedded-hal` 1.0.0 is in this machine's cargo registry, and the fixture libraries are built with `--offline` | T1 resolves and fetches them once, over the network. A version that does not resolve is reported, not replaced |
| R14 (R) | §7.1, D10: where the ESP32 half is built | `cargo build --workspace --all-targets` builds every member for the host, and an `#[esp_hal::main]` binary does not build there | `piperine-embedded-esp32` is a member with `esp-hal` optional behind `chip`; the two chip binaries are packages in the workspace's `exclude`, each with its own lock. **Nothing in the repository compiles the `chip` half** (Xtensa needs the `esp` toolchain): it is unproven until the user's bench |
| R15 (R) | §8.1: the peak heap "counted by the backend's allocator" | a `#[global_allocator]` inside `piperine-mcu` would apply to every binary that links it and clash with `piperine-heap-fixtures` | `piperine-mcu` gives the type `FirmwareHeap`; the firmware's `cdylib` declares it in one line. Without it the row says "not measured" |
| R16 (R) | §8.1: the table printed after the run; `piperine mcu size` | a device is not told that an analysis ends (`mcu-cosim` A4), so it cannot write a table then; and no core crate may depend on `piperine-mcu`. `piperine <name>` as an external program is of `cli-packages`, not yet on the trunk | the core writes a record on its stream `limits` at the start and each time a mark rises; the last of each resource is the table, which any host prints as records. `enforce` faults at the moment of the excess. The binary `piperine-mcu` (`size`, `limits`) formats it, and becomes `piperine mcu …` when `cli-packages` lands |
| R17 (R) | §8.3: "the child loads the same `cdylib`" | a `cdylib` is not a program, and the host process may be Python or a test | the child is `piperine-mcu runner <library>`, found by `PIPERINE_MCU_RUNNER`, then beside the current program, then on `PATH`; not found is a fault that names the three |
| R18 (R) | §8.2, CHIP-04, EPI-08: a reset "starts the firmware again from its entry" | in process, the `static` values of the library keep what they held, where a chip initialises them again; there is no way to undo this in process | the record of the reset says `statics: kept` (`cleared` with `isolated: true`, a new process), and the Book says it. **The user confirms** |
| R19 (R) | §9: the guard in `crates/piperine-mcu/tests/coverage/` | the plan of targets gives `piperine-mcu` one target and is never raised | a module, `coverage`, of the target `device` |
| R20 (R) | §1: three new crates | a guard holds the crate table of `CLAUDE.md` equal to the crates kept, and no lane edits `CLAUDE.md` | T72, the orchestrator's, changes the two together |
| R21 (R) | §11: the cost of a meeting point is measured first | the lanes write without running | measured after the joint build (T67), before the documents |
| R22 (R) | spec, "Coverage: 89 total" | the spec holds 119 criteria | `tasks.md` counts 119, and each has a check |

What agrees: `extern "cosim"` modules (the trunk's binary opens them and names a missing library `E0372`), a struct of
nets, `McuIo` at 64 elements, the templated `Mcu`, `E0188`, `E0223`, `E0338`, `emit`, `normal`, delayed commits, the
host's `run_until`, `Wait`, `read` and `drive`, and the ABI, which needs nothing.

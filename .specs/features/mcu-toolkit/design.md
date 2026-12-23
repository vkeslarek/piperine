# MCU toolkit (`mcu-toolkit`) Design

**Spec**: `.specs/features/mcu-toolkit/spec.md`
**Status**: Draft (waits for the user's rulings D1 to D8; written with the recommended option of each)

Base: `main` at 187510356. Read for this design: `crates/piperine-mcu` (source and tests), `piperine-mcu-fixtures`,
`std/mcu.msl`, `std/convert.msl`, `std/nets.msl`, `.specs/features/mcu-cosim/` (spec, design, verification),
`.specs/features/arduino-simulator/discussion.md` (the 2026-12-07 direction), Part III §8.5.9 to §8.5.12, ABI
Part III and Annex D, ROADMAP item 17, GAPS L110, the approved Host API artifact. `.specs/STATE.md` holds MD-numbers;
MD-90 (macros), MD-92 (a design is always compiled) and the dependency arrows of CLAUDE.md bind this design.

---

## 1. Architecture Overview

One rule carries the design: **a peripheral is a state machine on the hardware's timeline, and the firmware waits
in one place.** A blocking call, a polled (`nb`) call, an awaited call and an interrupt handler are four ways to
reach the same peripheral; a delay, an idle executor and a blocking bus call are the same wait.

```mermaid
flowchart LR
    subgraph FW["firmware thread (or child process)"]
        APP["application crate<br/>no_std, generic over the traits"] --> DRV["driver crates<br/>from crates.io, unmodified"]
        DRV --> H["handles: Pin, Pwm, Adc, I2c, Spi, Uart, Can<br/>embedded-hal 1.0 / async / nb / io / can / 0.2"]
        APP --> H
        H --> P["peripherals (trait Peripheral)<br/>PwmTimer AdcSequencer I2cController SpiController<br/>UartPort CanController EdgeDetector Countdown Watchdog ..."]
        P --> K["FirmwareClock: time, costs, interrupts,<br/>the one wait"]
    end
    K -- "Yield { commits at ticks, wake at tick or on pads }" --> CORE
    CORE -- "Resume { now, cause, pad levels, ADC codes }" --> K
    subgraph SIM["solver thread"]
        CORE["McuDevice / CoreRun<br/>extern cosim device, names no peripheral"] --> IO["McuIo bundle<br/>bytes on one-driver discrete carriers"]
        IO --> PADS["std::mcu in MSL: pad cells, ADC sample-and-hold,<br/>DAC, reference, brown-out"]
        PADS --> NETS["the design's nets"]
        NETS --> TGT["std::bus targets and monitors (MSL),<br/>other Mcu instances, the analog circuit"]
    end
```

What is where:

| Layer | Written in | Holds |
| --- | --- | --- |
| Electrical | MSL, `std::mcu` and `std::bus` | everything with volts and amperes: pad driver, thresholds, pulls, leakage, `imax` check, ADC sampling capacitor and reference, DAC, brown-out, bus transceivers, pull-up helpers |
| Protocol targets and monitors | MSL, `std::bus` | I2C target, SPI target, UART end, CAN transceiver, one monitor per bus that emits records |
| MCU peripherals | Rust, `piperine-mcu` | the sequencing of each peripheral in ticks: which pad is driven or sampled when |
| HAL handles | Rust, `piperine-mcu` | the trait implementations, thin over the peripherals |
| Firmware and drivers | Rust, the user's crates | unchanged between the simulator and the chip |
| Core device | Rust, `piperine-mcu` | the lockstep, the commits; no knowledge of any peripheral |

Why the MCU's peripherals are Rust and not MSL: they are tied to the firmware's clock (a blocking call must take
the bus's time on the firmware's own timeline), they may be mapped to any pad, and keeping them behind the core
keeps the core's ports one fixed shape, so no peripheral changes the ABI shape or the MSL bundle. Why the targets
are MSL: they sit in the circuit, need no firmware clock, and a register-map part is a few `on` blocks.

---

## 2. What "100 % embedded-hal" is

Read on 2026-12-23 from the crates.io API and the published crate sources (the files docs.rs renders), by a research
pass whose report is kept in the feature's history; nothing below is from memory. A guard test
(`crates/piperine-mcu/tests/coverage/`) holds a table of these traits against `Cargo.lock` and fails when a version
moves or a trait has no implementation and no contract test.

### 2.1 Versions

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

### 2.2 `embedded-hal` 1.0.0: modules `delay`, `digital`, `i2c`, `pwm`, `spi`, and nothing else

| Trait | Required methods | Today | Target handle and peripheral |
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

### 2.3 The sibling crates

| Crate | Traits | Target |
| --- | --- | --- |
| `embedded-hal-async` 1.0.0 | `delay::DelayNs`, `digital::Wait` (`wait_for_high`, `wait_for_low`, `wait_for_rising_edge`, `wait_for_falling_edge`, `wait_for_any_edge`), `i2c::I2c`, `spi::SpiBus`, `spi::SpiDevice` | the same handles; `Wait` over `EdgeDetector` |
| `embedded-hal-nb` 1.0.0 | `serial::Read`, `serial::Write` (`write`, `flush`), `spi::FullDuplex`; serial `ErrorKind { Overrun, FrameFormat, Parity, Noise, Other }` | `Uart`, `Spi` |
| `embedded-io` 0.6 and 0.7 | `Read`, `BufRead`, `Write`, `ReadReady`, `WriteReady`; `Seek` not implemented (no position on a serial line) | `Uart` and its halves |
| `embedded-io-async` 0.6 and 0.7 | `Read`, `BufRead`, `Write` | the same |
| `embedded-can` 0.4.1 | `Frame`, `nb::Can`, `blocking::Can`; `ErrorKind { Overrun, Bit, Stuff, Crc, Form, Acknowledge, Other }` | `Can` over `CanController` |
| `embedded-hal-bus` 0.3.0 | a consumer: `spi::{ExclusiveDevice, RefCellDevice, CriticalSectionDevice, MutexDevice, AtomicDevice, RcDevice}`, the same for `i2c` except `ExclusiveDevice` | run over the kit's bus, pin and delay in the tests (BUS-01) |

### 2.4 `embedded-hal` 0.2.7 (D1)

The migration guide of the crate: "These traits have been removed in the 1.0.0 release, with no replacement for
now: `adc::OneShot`, `adc::Channel`, `capture::Capture`, `digital::IoPin`, `pwm::Pwm`, `qei::Qei`, `timer::Cancel`,
`timer::CountDown`, `timer::Periodic`, `watchdog::Disable`, `watchdog::Enable`, `watchdog::Watchdog`" and "HAL
implementation crates are encouraged to provide their own APIs for functionality for the removed traits".

Under D1 (c) the kit implements all of 0.2.7 on the same handles, as `stm32f4xx-hal` 0.23.0 and `rp2040-hal` 0.12.0
do for their chips (both depend on 0.2 and 1.0 at once): the buses, pins, delays and serial lines as second skins,
and each dropped trait over a peripheral: `adc::OneShot` over `AdcSequencer`, `timer::CountDown` over `Countdown`,
`Watchdog*` over `Watchdog` (which resets the firmware, LEG-03), `Capture` over `InputCapture`, `Qei` over
`QuadratureDecoder`, `Pwm`/`PwmPin` over `PwmTimer`, `blocking::rng::Read` over a seeded generator.
`embedded-hal-compat` bridges neither the ADC nor PWM nor timers, so it is no substitute.

### 2.5 The ADC

- `embedded-hal` 1.0.0 has no ADC trait; neither do `embedded-hal-async` and `embedded-hal-nb`. The ADC traits
  existed in 0.2.x behind the feature `unproven` and in 1.0.0-alpha.1 to alpha.7; PR #376 "Remove ADC traits" was
  merged on 2022-04-12. Tracking issue #377 is open since 2022-04-13 ("The traits are quite complicated to use in
  generic code. / It seems users would be better served by inherent methods. / Also, these traits are `nb`-only.");
  PR #569 (`Voltmeter`, `Ammeter`) is open since 2024-01-17; PR #743 was closed unmerged on 2026-08-23.
- Every chip HAL has its own ADC: `esp-hal` 1.3.0 `read_oneshot(&mut AdcPin) -> nb::Result<u16, Error>` (behind
  its `unstable` feature, no 0.2 traits); `embassy-stm32` 0.6.0 `blocking_read(&mut channel, SampleTime) -> u16`;
  `embassy-rp` 0.10.0 `read(&mut Channel).await -> Result<u16, Error>`; `rp2040-hal` 0.12.0 `Adc::read(&mut pin)`
  and the 0.2 `OneShot`; `stm32f4xx-hal` 0.23.0 `convert(&pin, SampleTime) -> u16` and the 0.2 `OneShot`.
- So the user is right that "the HAL has an ADC" in two senses (0.2 had the trait; each chip's HAL has the type),
  and the portable line cannot be an `embedded-hal` 1.0 trait. The kit's answer:

```rust
// piperine_mcu::analog, in the no_std build too
pub trait AnalogInput {
    type Error: core::fmt::Debug;
    /// The code of the next conversion of this channel: 0 to `max_code()`.
    fn read(&mut self) -> Result<u16, Self::Error>;
    fn max_code(&self) -> u16;
}
// analog::asynch::AnalogInput is the same with `async fn read`.
```

  The simulated `AdcChannel` implements it, its async form, and 0.2 `OneShot`; a chip needs an adapter of under
  twenty lines over its HAL (PORT-03). Sample time, resolution, reference and trigger are set at bring-up, which is
  per chip anyway.

### 2.6 The unmodified drivers of DRV-01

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

## 3. The kernel (`piperine-mcu`)

### 3.1 The link carries one shape

Today `Effect` has five variants and `Wait` three, and `CoreRun` knows the PWM generator and the ADC handshake.
Target: the link (`link.rs`) carries

```rust
pub struct Commit { pub site: Site, pub element: u16, pub bytes: CommitBytes, pub at: Tick }
pub struct Wake   { pub at: Option<Tick>, pub pads: PadMask, pub conversions: bool }
pub struct Yield  { pub commits: Vec<Commit>, pub wake: Wake }
pub struct Resume { pub now: Tick, pub cause: Cause, pub levels: [u8; PADS], pub codes: [u32; ADCS], pub horizon: Tick }
```

`Site` is a small enum of the core's ports (`Drive`, `Pull`, `Mode`, `Watch`, `AdcStart`, `AdcAcquire`, `DacCode`,
`Record(stream)`). `CoreRun::react` becomes: check the cause, resume, commit each `Commit` at its tick, commit the
wake. It keeps no PWM generator and no ADC state: those move into peripherals. The same `Yield` and `Resume` are
the messages of the out-of-process form (section 7).

### 3.2 `Peripheral`, the one extension point

```rust
pub trait Peripheral {
    /// Brings the hardware to `bus.now()`: samples the pads it reads, writes the pads it drives (also at later
    /// ticks, up to `bus.window()`), raises its events. Says when it needs to run next.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention;
}
pub struct Attention { pub at: Option<Tick>, pub pads: PadMask }   // idle is `at: None` and no pad
```

`PeripheralBus` gives `now`, `window` (the horizon), `level(pad)`, `drive(pad, code, at)`, `start_conversion`,
`record(stream, bytes, at)`, `raise(InterruptSource)`. Stock implementations, one file each under
`src/peripherals/`: `PwmTimer`, `AdcSequencer`, `I2cController`, `I2cTargetPort`, `SpiController`, `SpiTargetPort`,
`UartPort`, `CanController`, `EdgeDetector`, `Countdown`, `Watchdog`, `InputCapture`, `QuadratureDecoder`. A handle
holds an `Rc<RefCell<…>>` of its peripheral (single thread, as the clock is today).

### 3.3 The one wait

`FirmwareClock::block_until(condition)` replaces `wait`, `read_level`, `read_adc` and `advance`'s yield:

1. advance every peripheral with attention at or before `now`;
2. deliver pending interrupts if none is masked (section 3.5);
3. return if `condition` holds;
4. yield with the earliest of the condition's deadline, the peripherals' next instants and the horizon, and the
   union of the pads anyone waits on; on resume set `now` and go to 1.

A digital read is `block_until(sampled at now)`; a delay `block_until(now >= end)`; a blocking transaction
`block_until(controller.done())`; an `nb` call advances one call cost and returns `WouldBlock` unless done; a
future's `poll` checks `done()` and stores its waker; an idle executor is `block_until(any waker fired)`. KER-05
follows: with every peripheral idle and no pad armed, step 4 yields the firmware's own deadline alone.

Run-ahead: as today the firmware runs past `now` up to the horizon while it only writes. The horizon is
`now + lookahead` unless a pad edge is armed (an enabled edge interrupt, a task awaiting an edge, an enabled UART
receiver, a target-mode port), in which case it is `now`: every call is a meeting point (INT-02, D3).

### 3.4 Time and cost (D4)

Ticks and the exact arithmetic of `tick.rs` stay. `CostTable` replaces `call_cost` alone: a cost per `CallKind`
(`PinWrite`, `PinRead`, `Register`, `Poll`, `LoopPass`), read from inputs the chip description drives, each at
least one tick (KER-06). A bus transaction, a conversion and a delay take their own duration and no call cost on
top. `Cost::spend_us(n)` (in the `no_std` build an empty method) advances the firmware time through a thread-local
handle to the clock.

### 3.5 Interrupts and the critical section (D3)

`InterruptTable` in the clock maps an `InterruptSource` (a peripheral's event) to a boxed handler and an enabled
flag. `PeripheralBus::raise` marks the source pending and wakes any waker registered on it. Delivery is step 2 of
the wait and the end of every HAL call: the handler runs on the firmware thread, on the firmware's stack, as on a
chip; its own calls cost time. A cause with a known instant (a timer, the end of a conversion, the end of a frame)
is delivered at the first call boundary at or after it, or inside a wait at exactly it. A pad edge is delivered
the same way because the horizon is `now` while it is armed.

The kit exports `_critical_section_1_0_acquire` and `_critical_section_1_0_release` (the symbols
`critical-section` 1.2.0 calls) by hand: acquire raises the clock's mask depth, release lowers it and delivers.
`embedded-hal-bus`'s `CriticalSectionDevice` and Embassy's primitives then work unchanged.

### 3.6 Async (D5)

`Mcu::block_on(future)` and `TaskSet` (a fixed set of pinned futures polled in order, wakers as flags) live in
`src/executor.rs`; a poll costs `Poll`. `piperine-mcu-embassy` (a new crate outside `default-members`, depending on
`piperine-mcu`, `embassy-executor` 0.10 with no platform feature, `embassy-time-driver` 0.2) exports `__pender`,
`_embassy_time_now` and `_embassy_time_schedule_wake` by hand and gives `Executor::run`, whose loop is
`raw.poll(); clock.block_until(pended)`. No core crate depends on it.

### 3.7 Entry points

`Firmware` gains the general entry and keeps the sketch style as a provided form:

```rust
pub trait Firmware: 'static {
    /// Runs the firmware; returns only by a panic or the stop.
    fn run(mcu: &mut Mcu) -> !;
    fn export() -> *const RawLibrary { McuLibraries::of::<Self>() }
}
pub trait Sketch: Sized + 'static { fn setup(mcu: &mut Mcu) -> Self; fn loop_once(&mut self, mcu: &mut Mcu); }
pub struct SketchFirmware<S>(PhantomData<S>);   // impl<S: Sketch> Firmware: setup, then loop_once and LoopPass forever
```

---

## 4. The electrical side (`std::mcu`)

| Module | Replaces | What it models |
| --- | --- | --- |
| `McuIo` | today's `McuIo` | the core's bundle at the one shape: 64 pads (`drive`, `pull`, `mode`, `watch` out; `level`, `edge` in), 16 ADC channels (`adc_start`, `adc_acquire` out; `adc_done`, `adc_code` in), 4 DAC codes, the chip's constants in (`pads`, `adc_count`, `dac_count`, `adc_bits`, `dac_bits`, the cost table) |
| `McuPadCell` | `McuGpio` | push-pull or released driver through `ron` with slew `tr`, written against `vdd` and `vss` directly (today's `Bidir` references the global ground, `mcu-cosim` R4); pulls; `rleak`; thresholds `vil`, `vih` as fractions of the supply; `edge` counted only while `watch` is set, so an unwatched pad's crossings wake nobody; a `require` on the pad current against `imax` (PAD-06) |
| `McuAdcInput` | `McuAdc` | a switch `rsample` into `csample` closed for the acquisition, the held voltage quantized against the selected reference with offset, gain, INL and seeded noise, `adc_done` one conversion time later |
| `McuDacOutput` | `McuDac` | unchanged in substance |
| `McuSupervisor` | new | brown-out: a reset input of the core from `v(vdd, vss)` with hysteresis (CHIP-04) |
| `McuLogic<F>` | new (D2) | the core and the pad logic with each pin a net resolved by strength (`McuPad`); no electrical node |
| `Mcu<F>` | `GenericMcu` | `McuLogic` plus one `McuPadCell` per pin: every pin electrical |
| chip descriptions | new | modules that place `Mcu` with a part's numbers and pin map (CHIP-01, CHIP-02) |

`std::bus` (new file, read only when a path names it, as `std::mcu`): `OpenDrain` (a pad cell that only pulls
low), `I2cTarget`, `SpiTarget`, `UartEnd`, `CanTransceiver`, `I2cMonitor`, `SpiMonitor`, `UartMonitor`. A target
gives its placer the received bytes as events and takes the bytes to send, so a sensor is a module that places
`I2cTarget` and writes its register map in a `digital` block.

The ADC numbers a description sets, and what each shows: `csample` and `rsample` with the acquisition time give
the settling error `exp(−t_acq / ((R_source + rsample) · csample))` of a high-impedance source, and the charge
kick on the pin; the reference (internal volts, the supply, a pin) gives ratiometric or absolute readings; `bits`
the code range; the conversion time the latency of a loop.

---

## 5. What the language and the ABI must gain

Nothing that blocks. The design was shaped to fit the ABI as it is: the core stays one `IRREVERSIBLE` reaction
over one-driver discrete ports, edges reach it through a digital function over `edge` (as `adc_reply_changed`
does today), and no rollback is asked of it.

| Item | Kind | Need | Owner |
| --- | --- | --- | --- |
| An array of resolved carriers (GAPS L110) | language | needed by `McuLogic`'s pins (D2) | `spec-closure` phase 8, assumed landed |
| Part III §8.5.11, Part VII §22.14 | spec text | `std::mcu` rewritten, `std::bus` added; the **PARA REVISÃO** marks resolved | this feature (DOC-01, DOC-03) |
| A bundle field that is an array of 64 one-driver carriers with a default, and `watch`-gated events | language | already legal by §8.5.11 and §7; to be confirmed by the first task as a probe | this feature, first task |
| A text or bytes param (`device-plugins` gap) | ABI | not needed: options are numbers and booleans (`isolated`) | `device-plugins` |
| Cheap wakes (a wake of an `IRREVERSIBLE` reaction that needs no analog landing) | ABI, performance | would make a digital-only bus (D2) cost no analog step per sample; today each meeting point lands the analog solver (`mcu-cosim` R1) | `device-plugins`; measured here, not changed here |
| A process-wide count of detached threads (`mcu-cosim` A7) | ABI | not needed once a firmware can run isolated (OOP-02) | closed by this feature another way |

---

## 6. Speed

| Activity | Meeting points (each one analog landing) | Edges the analog solver resolves |
| --- | --- | --- |
| Idle I2C, SPI, UART, CAN, timers | 0 | 0 |
| PWM at any frequency | 0 (edges committed ahead in windows) | 2 per period |
| ADC conversion, software or PWM triggered | 1 (the code) | the sampling switch closing and opening |
| I2C byte | about 18 (SCL high confirmed and SDA sampled per bit) | 18 clock edges plus data edges |
| SPI word, read or transfer | 8 (one MISO sample per bit) | 16 clock edges plus data edges |
| SPI word, write only | 0 | 16 clock edges plus data edges |
| UART byte sent / received | 0 / 10 (one armed edge, then one sample per bit) | up to 10 |
| A HAL call while an edge is armed | 1 | as the call writes |

The first task of the feature measures the cost of one meeting point and one edge on the reader bench and records
it (the user's rule: a perf feature reports each task's gain); the success criterion on idle buses is a count of
accepted steps, not a time.

---

## 7. Out of process (OOP-01 to OOP-03)

With `isolated: true` on the extern module, `McuDevice::start` spawns the host's own executable path given by
the library (`piperine-mcu` ships a small runner entry in the firmware library: the child `dlopen`s the same
`cdylib` and runs the firmware thread), and the link's `Yield` and `Resume` cross a socket pair in a fixed
little-endian layout. A hang is a kill. Unix first; another platform refuses `isolated` by name. The cost is one
process round trip per meeting point, measured in the same task as section 6.

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --- | --- | --- |
| `Tick`, `TickLength`, `TickRatio`, `FirmwareTiming` | `crates/piperine-mcu/src/tick.rs` | unchanged; `TimingParams` grows into `CostTable` |
| `FirmwareLink`, `FirmwarePort`, the stop and panic protocol | `src/link.rs` | kept; `Effect` and `Wait` become `Commit` and `Wake` |
| `FirmwareClock` | `src/clock.rs` | its `wait` becomes `block_until`; it gains the peripheral list and the interrupt table |
| `PwmGenerator` | `src/pwm.rs` | moves behind `Peripheral` as `PwmTimer`, with the period boundary rule |
| `CommitPlan`, `McuShape`, `DescriptorCheck` | `src/reaction.rs`, `src/shape.rs`, `piperine-transpile` | kept; the shape grows to the one core shape |
| `ScriptedSolver`, the `Bench` of `tests/device` | `src/scripted.rs`, `tests/device/bench.rs` | every peripheral's contract test runs against them, no transient needed |
| `McuFixtureLibrary` | `crates/piperine-mcu-fixtures` | the driver tests' libraries, built once per process |
| `Pullup`, `Tribuf`, `Driven`, `Strength` | `std/nets.msl` | the digital form of an open-drain bus (D2) |
| `transition`, `above`, `require`, the seeded random source | the language | pad slew, thresholds, the `imax` check, ADC noise |

### Integration Points

| System | Integration Method |
| --- | --- |
| Host API (`run_until`, `Wait::Record`, `read`, `drive`) | monitors and the console are record streams; a UART end's send port is a discrete `in` port the host drives |
| `tests/book/` | the Book chapter's listings (DOC-02) |
| Repository guards | `boundaries` (the new crate's arrows), `macro_exception` (no macro defined or called), the coverage guard of section 2 |

---

## Components

### `piperine-mcu` (grown)

- **Purpose**: the kit: kernel, peripherals, handles, entry points; with `default-features = false`, the portable traits alone.
- **Location**: `crates/piperine-mcu/src/` (`clock.rs`, `link.rs`, `peripherals/*.rs`, `handles/*.rs`, `executor.rs`, `interrupts.rs`, `analog.rs`, `cost.rs`)
- **Interfaces**: `Mcu::{pad, pwm_timer, adc, dac, i2c, spi, uart, can, countdown, watchdog, console, block_on, on_interrupt}`; `Peripheral`; `Firmware`, `Sketch`; `analog::{AnalogInput, AnalogOutput}`; `Cost`
- **Dependencies**: `piperine-abi` (feature `simulator`), `embedded-hal` 1 and 0.2, `embedded-hal-async`, `embedded-hal-nb`, `embedded-io` 0.6 and 0.7 with their async crates, `embedded-can`, `nb`, `critical-section`; all `no_std` leaf crates
- **Reuses**: everything of the table above

### `piperine-mcu-embassy` (new, outside `default-members`)

- **Purpose**: Embassy's executor and time driver over the firmware clock.
- **Location**: `crates/piperine-mcu-embassy/`
- **Interfaces**: `Executor::run(mcu, init: impl FnOnce(Spawner)) -> !`
- **Dependencies**: `piperine-mcu`, `embassy-executor`, `embassy-time-driver`
- **Reuses**: `FirmwareClock::block_until`

### `std::mcu` and `std::bus`

- **Purpose**: section 4.
- **Location**: `crates/piperine-language/std/mcu.msl`, `std/bus.msl`
- **Interfaces**: the modules of section 4
- **Dependencies**: the prelude, `std::nets`
- **Reuses**: `McuDrive`'s byte codes and formulas

### `piperine-mcu-fixtures` (grown)

- **Purpose**: the test firmwares, the unmodified drivers as `dev-dependencies`, the example application with its two bring-up crates.
- **Location**: `crates/piperine-mcu-fixtures/`
- **Interfaces**: `McuFixtureLibrary::path`, `BenchDesigns::*`
- **Dependencies**: `piperine-abi` and `piperine-mcu`; the driver crates
- **Reuses**: the fixture library build

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| --- | --- | --- |
| A bus fault (no acknowledge, arbitration, stuck clock, framing) | the trait's `ErrorKind`, returned to the driver | the driver's own error, as on the chip |
| A resource taken twice or missing | firmware panic naming it (KER-08) | the run fails with the message and firmware time |
| A configuration under two ticks | call error or panic naming value and resolution (HAL-02) | as above |
| A panic in firmware, handler or task | `McuFault::FIRMWARE` | as today |
| A spin with no call | watchdog fault; killed when isolated | as today, without the leaked core |
| A pad over `imax`, a reference at 0 V | a `require` record; a run fault for the reference | a failing check in `piperine test`, or the failure |
| A library of another shape or ABI revision | `E0372`, `E0373` at open | as today |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| --- | --- | --- | --- |
| Every wake of an `IRREVERSIBLE` reaction lands the analog solver | `crates/piperine-digital-solver/src/landing.rs:77` (`mcu-cosim` R1) | a bus transfer costs one landing per sampled bit; a firmware with an armed edge one per call | SPI-02 and KER-04 remove the wakes that carry no input; D2 keeps fast buses digital; the cost is measured first (section 6) |
| A PWM wave restarts at each duty write | `crates/piperine-mcu/src/reaction.rs:316` | a control loop that writes every period moves the switching phase | PWM-01 |
| `Bidir` references the global ground, not `vss` | `crates/piperine-language/std/convert.msl:53` (`mcu-cosim` R4) | wrong levels on a chip whose `vss` is not ground | `McuPadCell` writes its own driver between `vdd` and `vss` |
| A native thread cannot be rolled back or stopped | `crates/piperine-mcu/src/link.rs:340` | no optimistic run-ahead under interrupts; a leaked core on a spin | D3 (a); the isolated form |
| A bundle of 64-element arrays, `watch`-gated events and the sampling switch may meet a refused form | `std/mcu.msl` | a `P0001` while writing `std::mcu` | the first task probes each form; a refusal is fixed in this feature, as `mcu-cosim` R5 ruled |
| Two versions of `embedded-hal` and of `embedded-io` in one crate | `crates/piperine-mcu/Cargo.toml` | renamed dependencies, longer builds of firmware libraries | features per generation, all on in `simulator`; the fixture libraries are built once per process |
| The kit's timing is not the chip's | the whole feature | a loop that works here may miss a deadline on the chip | stated in the Book; D4 lets the author put measured costs in; the emulators are the next features |
| The contention check adds a `require` per pad | `std/mcu.msl` | records in every run | the check is on the pad current, evaluated at accepted steps only |
| Async drivers of the ecosystem use Embassy macros | the user's crates | none in the repository | the fixtures use `TaskSet`; the Embassy crate is outside `default-members` |

---

## Tech Decisions

| Decision | Choice | Rationale |
| --- | --- | --- |
| Where peripherals run | on the firmware thread, inside the clock | one thread owns all MCU state; the core device stays a pump; the same messages serve the isolated form |
| The core's shape | one fixed shape, the chip says how many exist | `mcu-cosim` D1; one library runs on any chip description |
| Open drain | a mode of the pin handle (`into_open_drain_output`) | `embedded-hal` 1.0 has no open-drain trait; drivers ask for `InputPin + OutputPin` |
| The portable ADC trait | the kit's own, with an associated error | section 2.5 |
| Macros of foreign crates | none called in the repository; the three registration symbols are exported by hand | MD-90, CLAUDE.md rule 7 |
| Sharing a bus | left to `embedded-hal-bus`, tested | "HALs **must not** add infrastructure for sharing at the `SpiBus` level" |
| A Rust target | a firmware on its own `Mcu` with target-mode peripherals | no second device kind |

---

## Phases (for `tasks.md`, after approval)

| Phase | Content | Stories |
| --- | --- | --- |
| 0 | the user's review of the **PARA REVISÃO** marks; the probe of the MSL forms; the measurement of a meeting point and an edge | DOC-01 |
| 1 | kernel: one link shape, `Peripheral`, `block_until`, costs, the core shape; PWM and the edge detector moved onto it | KER |
| 2 | `std::mcu`: pad cell, logic form, ADC input, supervisor; pins and the ADC handles; the buck loop with a PWM-triggered sample | PAD, ADC, PWM |
| 3 | I2C, SPI, UART controllers and handles; `std::bus` targets and monitors; the five drivers | HAL, I2C, SPI, IO, TGT, DRV |
| 4 | interrupts, the critical section, `nb`, async, the executor, the Embassy crate | INT, ASY, NB |
| 5 | portability: the example application and its two bring-ups, the 0.2 surface and its peripherals | PORT, LEG |
| 6 | chip descriptions; CAN; the isolated form | CHIP, CAN, OOP |
| 7 | Part VII, the Book chapter, the artifacts | DOC |
